//! Shared GitHub device authorization for the sidebar, publishing and channels.
//!
//! 页面动作与域桥原样搬来；弹层视图（Kit 的 `github_sign_in_host`）随页面视图批搬。
use std::rc::Rc;

use nsh_core::prelude::*;

use crate::pages::my_skills::view::{MySkillsPage, PageCx};
use crate::theme::Token;

/// GitHub 设备授权登录弹层的域桥：真实现走 `ss_skills::github_auth`，测试注入假桥。
pub trait GitHubSignInBridge {
    fn worker(&self) -> Option<Box<dyn GitHubSignInBridge + Send>> {
        None
    }
    /// 发起设备授权：`GitHubAuthFacade::start_device_flow`。
    fn start(&self) -> Result<ss_skills::github_auth::DeviceAuthorization, String>;
    /// 轮询一次：`GitHubAuthFacade::poll_device_flow`。
    fn poll(&self) -> Result<ss_skills::github_auth::DeviceFlowPoll, String>;
    /// 显式中止待处理授权：`GitHubAuthFacade::cancel_device_flow`（返回有无 pending）。
    fn cancel(&self) -> bool;
}

/// 真实 GitHub 登录桥：走与侧栏共享的进程内 facade（pending 才不会丢）。
pub struct RealGitHubSignInBridge;

impl GitHubSignInBridge for RealGitHubSignInBridge {
    fn worker(&self) -> Option<Box<dyn GitHubSignInBridge + Send>> {
        Some(Box::new(Self))
    }
    fn start(&self) -> Result<ss_skills::github_auth::DeviceAuthorization, String> {
        futures::executor::block_on(
            crate::pages::my_skills::sidebar_github::shared_github_auth_facade().start_device_flow(),
        )
        .map_err(|error| error.message)
    }

    fn poll(&self) -> Result<ss_skills::github_auth::DeviceFlowPoll, String> {
        futures::executor::block_on(
            crate::pages::my_skills::sidebar_github::shared_github_auth_facade().poll_device_flow(),
        )
        .map_err(|error| error.message)
    }

    fn cancel(&self) -> bool {
        crate::pages::my_skills::sidebar_github::shared_github_auth_facade().cancel_device_flow()
    }
}

pub fn real_github_sign_in_bridge() -> Rc<dyn GitHubSignInBridge> {
    Rc::new(RealGitHubSignInBridge)
}

impl MySkillsPage {
    /// 注入 GitHub 登录弹层的设备授权桥（测试用假桥；产品入口走 `wire_real_actions`）。
    pub fn set_github_sign_in_bridge(&mut self, bridge: Rc<dyn GitHubSignInBridge>) {
        self.github_sign_in_bridge = Some(bridge);
    }

    fn github_changed(&self, cx: &PageCx) {
        cx.emit(crate::events::ShellEvent::GitHubFlowChanged);
        cx.notify();
    }

    fn github_expiry_label(&self) -> String {
        let left = (self.github_expires_at - chrono::Utc::now().timestamp()).max(0);
        let time = format!("{:02}:{:02}", left / 60, left % 60);
        crate::i18n::tf(
            self.locale,
            "settings.githubAuthExpiresIn",
            &[("time", &time)],
        )
    }

    pub fn open_github_sign_in(&mut self, cx: &PageCx) {
        self.github_sign_in_open = true;
        if matches!(self.github_sign_in_phase.as_str(), "starting" | "waiting") {
            self.github_changed(cx);
        } else {
            self.start_github_sign_in(cx);
        }
    }

    pub fn start_github_sign_in(&mut self, cx: &PageCx) {
        self.github_generation = self.github_generation.wrapping_add(1);
        let generation = self.github_generation;
        self.github_copied = false;
        self.github_poll_busy = false;
        self.github_sign_in_error.clear();
        self.github_sign_in_uri.clear();
        self.github_sign_in_code.clear();
        let Some(bridge) = self.github_sign_in_bridge.clone() else {
            self.github_sign_in_phase = "waiting".into();
            self.github_changed(cx);
            return;
        };
        self.github_sign_in_phase = "starting".into();
        self.github_changed(cx);
        let done = move |page: &mut Self,
                         result: Result<ss_skills::github_auth::DeviceAuthorization, String>,
                         cx: &PageCx| {
            if generation != page.github_generation {
                return;
            }
            match result {
                Ok(grant) => {
                    page.github_sign_in_code = grant.user_code;
                    page.github_sign_in_uri = grant.verification_uri;
                    page.github_expires_at = grant.expires_at.timestamp();
                    page.github_next_poll = grant.interval_seconds.max(1);
                    page.github_sign_in_phase = "waiting".into();
                    page.github_clock(generation, cx);
                }
                Err(error) => page.github_failed(error),
            }
            page.github_changed(cx);
        };
        if let Some(worker) = bridge.worker() {
            crate::domain_task::run(cx, move || worker.start(), done);
        } else {
            done(self, bridge.start(), cx);
        }
    }

    fn github_failed(&mut self, error: String) {
        self.github_sign_in_phase = "failed".into();
        self.github_sign_in_error = error;
    }

    fn github_clock(&self, generation: u64, cx: &PageCx) {
        cx.spawn_with(|cx| async move {
            loop {
                timer(std::time::Duration::from_secs(1)).await;
                // Kit 的 `page.update(cx, ..)` 在这里对应 `cx.with`：既要改状态，
                // 又要在到期的那一秒回头调页面动作。
                let active = cx.with(|page, cx| {
                    if generation != page.github_generation
                        || page.github_sign_in_phase != "waiting"
                    {
                        return false;
                    }
                    if !page.github_poll_busy {
                        page.github_next_poll = page.github_next_poll.saturating_sub(1);
                        if page.github_next_poll == 0
                            || chrono::Utc::now().timestamp() >= page.github_expires_at
                        {
                            page.poll_github_sign_in(cx);
                        } else if page.github_sign_in_open {
                            page.github_changed(cx);
                        }
                    }
                    true
                });
                if !active {
                    break;
                }
            }
        });
    }

    pub fn poll_github_sign_in(&mut self, cx: &PageCx) {
        use ss_skills::github_auth::{DeviceFlowPoll as Poll, GitHubConnectionStatus};
        if self.github_sign_in_phase != "waiting" || self.github_poll_busy {
            return;
        }
        let Some(bridge) = self.github_sign_in_bridge.clone() else {
            return;
        };
        let generation = self.github_generation;
        self.github_poll_busy = true;
        let done = move |page: &mut Self, result: Result<Poll, String>, cx: &PageCx| {
            if generation != page.github_generation {
                return;
            }
            page.github_poll_busy = false;
            match result {
                Ok(
                    Poll::Pending {
                        retry_after_seconds,
                    }
                    | Poll::SlowDown {
                        retry_after_seconds,
                    },
                ) => page.github_next_poll = retry_after_seconds.max(1),
                Ok(Poll::Connected {
                    connection: GitHubConnectionStatus::Connected { identity, .. },
                }) => {
                    page.channels_connected = true;
                    page.channels_auth_expired = false;
                    page.state.github = Some(super::state::GitHubStatus {
                        state: "connected".into(),
                        login: Some(identity.login),
                    });
                    page.github_sign_in_open = false;
                    page.github_sign_in_phase = "connected".into();
                    page.resume_publish_after_sign_in(cx);
                    if page.state.scope == super::filters::MySkillsScope::Channels {
                        page.run_channels_refresh(cx);
                    }
                }
                Ok(Poll::Denied) => page.github_failed(
                    crate::i18n::t(page.locale, "settings.githubAuthDenied").to_string(),
                ),
                Ok(Poll::Expired | Poll::Connected { .. }) => page.github_failed(
                    crate::i18n::t(page.locale, "settings.githubAuthExpired").to_string(),
                ),
                Err(error) => page.github_failed(error),
            }
            page.github_changed(cx);
        };
        if let Some(worker) = bridge.worker() {
            crate::domain_task::run(cx, move || worker.poll(), done);
        } else {
            done(self, bridge.poll(), cx);
        }
    }

    pub fn cancel_github_sign_in(&mut self, cx: &PageCx) {
        self.github_generation = self.github_generation.wrapping_add(1);
        if let Some(bridge) = &self.github_sign_in_bridge {
            bridge.cancel();
        }
        self.github_sign_in_phase.clear();
        self.github_sign_in_error.clear();
        self.github_sign_in_uri.clear();
        self.github_sign_in_code.clear();
        self.github_poll_busy = false;
        self.dismiss_github_sign_in(cx);
    }

    pub fn dismiss_github_sign_in(&mut self, cx: &PageCx) {
        self.github_sign_in_open = false;
        self.github_changed(cx);
    }
}

/// GitHub 登录弹层：420 定宽的卡片，`modal_fit` 给窗口上限兜底
/// （Kit 写 `max_w(relative(0.95))`；nsh 的百分比对着外面的包装算，弹窗卡片不写）。
pub(crate) fn github_sign_in_host(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    if !page.github_sign_in_open {
        return view().into_element();
    }
    let mode = crate::theme::mode().get();
    let phase = page.github_sign_in_phase.as_str();
    let control = |id: &'static str, text_value: String| {
        view()
            .test_id(id)
            .flex()
            .justify_center()
            .items_center()
            .cursor_pointer()
            .h(px(32.))
            .rounded(px(8.))
            .child(text(text_value))
    };
    let cancel = control(
        "github-sign-in-cancel",
        crate::pages::my_skills::extras_strings::et(page.locale, "githubSignIn.cancelAuth"),
    )
    .border_1()
    .border_color(Token::Border.color(mode))
    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
        page.cancel_github_sign_in(cx);
    }));
    let mut card = view()
        .test_id("github-sign-in-card")
        .flex()
        .flex_col()
        .w(px(420.0))
        .gap(px(12.))
        .p(px(24.))
        .text_size(px(13.))
        .text_color(Token::Fg.color(mode))
        .rounded(px(12.0))
        .map(|el| crate::material::Surface::Modal.style(el, mode))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(crate::icons::icon(
                    "gitBranch",
                    16.,
                    Token::Accent.color(mode),
                ))
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(crate::i18n::t(
                    page.locale,
                    "sharedChannels.signInTitle",
                ))),
        );
    match phase {
        "waiting" => {
            card = card
                .child(text(crate::i18n::t(
                    page.locale,
                    "settings.githubAuthStepOpen",
                )))
                .child(text(crate::i18n::t(
                    page.locale,
                    "settings.githubAuthStepApprove",
                )))
                .child(
                    view()
                        .test_id("github-sign-in-code")
                        .flex()
                        .justify_center()
                        .p(px(10.))
                        .text_size(px(19.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .rounded(px(8.))
                        .bg(Token::Well.color(mode))
                        .child(text(page.github_sign_in_code.clone())),
                )
                .child(
                    control(
                        "github-sign-in-copy",
                        crate::i18n::t(
                            page.locale,
                            if page.github_copied {
                                "settings.githubAuthCopied"
                            } else {
                                "settings.githubAuthCopy"
                            },
                        )
                        .to_string(),
                    )
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        std::mem::drop(nsh_core::element::set_clipboard_text(
                            page.github_sign_in_code.clone(),
                        ));
                        page.github_copied = true;
                        page.github_changed(cx);
                    })),
                )
                .child(
                    control(
                        "github-sign-in-open",
                        crate::i18n::t(page.locale, "settings.githubAuthStart").to_string(),
                    )
                    .bg(Token::Accent.color(mode))
                    .text_color(Token::OnAccent.color(mode))
                    .on_press(cx.listener(|page, _cx, _event: &PressEvent| {
                        // Kit 不查这条回执：`Answer` 是 Future，显式丢掉即不等待打开结果。
                        if !page.github_sign_in_uri.is_empty() {
                            std::mem::drop(open_url(page.github_sign_in_uri.clone()));
                        }
                    })),
                )
                .child(
                    control(
                        "github-sign-in-poll",
                        crate::i18n::t(page.locale, "settings.githubAuthWaiting").to_string(),
                    )
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.poll_github_sign_in(cx);
                    })),
                )
                .child(
                    view()
                        .test_id("github-sign-in-expiry")
                        .flex()
                        .justify_center()
                        .text_color(Token::FgMuted.color(mode))
                        .child(text(page.github_expiry_label())),
                )
                .child(cancel);
        }
        "failed" => {
            card = card
                .child(
                    view()
                        .test_id("github-sign-in-error")
                        .child(text(page.github_sign_in_error.clone())),
                )
                .child(
                    control(
                        "github-sign-in-retry",
                        crate::i18n::t(page.locale, "common.retry").to_string(),
                    )
                    .bg(Token::Accent.color(mode))
                    .text_color(Token::OnAccent.color(mode))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.start_github_sign_in(cx);
                    })),
                )
                .child(cancel);
        }
        _ => {
            card = card
                .child(text(crate::i18n::t(page.locale, "common.loading")))
                .child(cancel);
        }
    }
    let closer = cx.clone();
    crate::chrome::modal(crate::chrome::modal_fit(card), move || {
        closer.with(|page, cx| page.dismiss_github_sign_in(cx))
    })
}
