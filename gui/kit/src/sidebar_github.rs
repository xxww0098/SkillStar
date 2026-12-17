//! Sidebar 的 GitHub 登录入口。
//!
//! 摘要（state / login / polling / userCode）→ 文案与 tip；connected 时出
//! `sidebar-github-refresh` / `sidebar-github-logout` 两个小动作。

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use std::rc::Rc;
use std::sync::OnceLock;

use crate::i18n::Locale;
use crate::theme::{ThemeMode, Token};

/// Sidebar 与外部入口共享的 GitHub 连接摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubAuthSummary {
    pub state: String,
    pub login: Option<String>,
    pub polling: bool,
    pub user_code: Option<String>,
}

impl Default for GitHubAuthSummary {
    fn default() -> Self {
        Self {
            state: "unknown".into(),
            login: None,
            polling: false,
            user_code: None,
        }
    }
}

/// 入口的文案与 tip（`labelFor`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubEntryLabel {
    pub text: String,
    pub tip: String,
}

/// `labelFor`：polling / connected / expired / 未登录 四态。
pub fn github_entry_label(summary: &GitHubAuthSummary, locale: Locale) -> GitHubEntryLabel {
    let zh = matches!(locale, Locale::ZhCn);
    if summary.polling {
        let text = if zh { "等待授权" } else { "Authorizing…" }.to_string();
        let tip = match &summary.user_code {
            Some(code) if zh => format!("等待 GitHub 授权 ({code})，点击查看"),
            Some(code) => format!("Waiting for GitHub authorization ({code})"),
            None => text.clone(),
        };
        return GitHubEntryLabel { text, tip };
    }
    if summary.state == "connected" {
        let login = summary.login.as_deref().unwrap_or("").trim();
        let handle = if login.is_empty() {
            "GitHub".to_string()
        } else {
            format!("@{login}")
        };
        let tip = if zh {
            format!("{handle} · 点击打开共享频道")
        } else {
            format!("{handle} · Open shared channels")
        };
        return GitHubEntryLabel { text: handle, tip };
    }
    if summary.state == "expired" {
        let text = if zh { "已过期" } else { "Expired" }.to_string();
        let tip = if zh {
            "GitHub 会话已过期，点击重新登录".to_string()
        } else {
            "GitHub session expired, click to sign in".to_string()
        };
        return GitHubEntryLabel { text, tip };
    }
    let text = if zh { "未登录" } else { "Sign in" }.to_string();
    let tip = if zh {
        "未登录 GitHub，点击授权登录"
    } else {
        "Sign in with GitHub"
    }
    .to_string();
    GitHubEntryLabel { text, tip }
}

/// `showRefresh`：非 polling 且 connected / expired。
pub fn sidebar_github_show_refresh(summary: &GitHubAuthSummary) -> bool {
    !summary.polling && (summary.state == "connected" || summary.state == "expired")
}

/// `isConnected`：非 polling 且 connected。
pub fn sidebar_github_is_connected(summary: &GitHubAuthSummary) -> bool {
    !summary.polling && summary.state == "connected"
}

/// Sidebar GitHub 入口的点击回调（`sidebar-github-entry` / `-refresh` / `-logout`）。
pub type SidebarGitHubHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// `sidebar_github_entry` 的三个点击回调；不传时只渲染（旧无头测试用）。
#[derive(Clone, Default)]
pub struct SidebarGitHubHandlers {
    pub on_entry: Option<SidebarGitHubHandler>,
    pub on_refresh: Option<SidebarGitHubHandler>,
    pub on_logout: Option<SidebarGitHubHandler>,
}

/// Sidebar GitHub 的域桥：连接摘要 + 登录 / 刷新 / 登出。
/// 真实现走 `ss_skills::github_auth::GitHubAuthFacade`，测试注入假桥。
pub trait SidebarGitHubBridge {
    fn worker(&self) -> Option<Box<dyn SidebarGitHubBridge + Send>> {
        None
    }
    fn summary(&self) -> GitHubAuthSummary;
    /// 发起设备授权（首次点击入口）。
    fn login(&self) -> Result<GitHubAuthSummary, String>;
    /// 后续轮询一次设备授权（已在等待授权时再点入口）。
    ///
    /// 设备授权的 pending 存在共享 facade 的 runtime 里，`login()` 之后的一次
    /// 点击走这里：返回 polling 表示还在等，返回 connected 即登录完成。
    fn poll(&self) -> Result<GitHubAuthSummary, String> {
        Ok(self.summary())
    }
    fn refresh(&self) -> Result<GitHubAuthSummary, String>;
    fn logout(&self) -> Result<GitHubAuthSummary, String>;
    /// 显式中止待处理的设备授权（只有登录弹层的「取消」会调用）。
    fn cancel(&self) -> Result<GitHubAuthSummary, String> {
        Ok(self.summary())
    }
}

fn summary_from_status(
    status: ss_skills::github_auth::GitHubConnectionStatus,
) -> GitHubAuthSummary {
    match status {
        ss_skills::github_auth::GitHubConnectionStatus::SignedOut => GitHubAuthSummary {
            state: "signed_out".into(),
            ..Default::default()
        },
        ss_skills::github_auth::GitHubConnectionStatus::Connected { identity, .. } => {
            GitHubAuthSummary {
                state: "connected".into(),
                login: Some(identity.login),
                ..Default::default()
            }
        }
        ss_skills::github_auth::GitHubConnectionStatus::Expired { identity } => GitHubAuthSummary {
            state: "expired".into(),
            login: identity.map(|identity| identity.login),
            ..Default::default()
        },
    }
}

pub type SharedGitHubAuthFacade = ss_skills::github_auth::GitHubAuthFacade<
    ss_skills::github_auth::ProductionGitHubGateway,
    ss_skills::github_auth::FileCredentialStore,
    ss_skills::github_auth::SystemClock,
>;

/// 全进程共享同一份 GitHubAuthFacade。
///
/// 设备授权的 device code 存在 facade 的 runtime.pending 里，每次
/// GitHubAuthFacade::new 都会丢：侧栏、频道工作区与发布弹窗的登录入口必须
/// 共用这一份。
pub fn shared_github_auth_facade() -> &'static SharedGitHubAuthFacade {
    static FACADE: OnceLock<SharedGitHubAuthFacade> = OnceLock::new();
    FACADE.get_or_init(|| {
        ss_skills::github_auth::GitHubAuthFacade::new(
            ss_skills::github_auth::ProductionGitHubGateway::from_environment(),
            ss_skills::github_auth::FileCredentialStore::default(),
            ss_skills::github_auth::SystemClock,
        )
    })
}

/// DeviceFlowPoll → 侧栏摘要：仍在等待就返回 polling，Connected 即 connected。
/// Denied / Expired 作为错误交给调用处 toast。
pub fn summary_from_device_flow_poll(
    poll: ss_skills::github_auth::DeviceFlowPoll,
) -> Result<GitHubAuthSummary, String> {
    match poll {
        ss_skills::github_auth::DeviceFlowPoll::Pending { .. }
        | ss_skills::github_auth::DeviceFlowPoll::SlowDown { .. } => Ok(GitHubAuthSummary {
            polling: true,
            ..Default::default()
        }),
        ss_skills::github_auth::DeviceFlowPoll::Connected { connection } => {
            Ok(summary_from_status(connection))
        }
        ss_skills::github_auth::DeviceFlowPoll::Denied => {
            Err("GitHub authorization was denied".to_string())
        }
        ss_skills::github_auth::DeviceFlowPoll::Expired => {
            Err("GitHub device authorization expired".to_string())
        }
    }
}

/// `ss_skills::github_auth` 的真实桥。
pub struct RealSidebarGitHubBridge;

impl SidebarGitHubBridge for RealSidebarGitHubBridge {
    fn worker(&self) -> Option<Box<dyn SidebarGitHubBridge + Send>> {
        Some(Box::new(Self))
    }
    fn summary(&self) -> GitHubAuthSummary {
        match futures::executor::block_on(shared_github_auth_facade().status()) {
            Ok(status) => summary_from_status(status),
            Err(_) => GitHubAuthSummary::default(),
        }
    }

    fn login(&self) -> Result<GitHubAuthSummary, String> {
        let authorization =
            futures::executor::block_on(shared_github_auth_facade().start_device_flow())
                .map_err(|error| error.message)?;
        Ok(GitHubAuthSummary {
            state: "unknown".into(),
            login: None,
            polling: true,
            user_code: Some(authorization.user_code),
        })
    }

    fn poll(&self) -> Result<GitHubAuthSummary, String> {
        let poll = futures::executor::block_on(shared_github_auth_facade().poll_device_flow())
            .map_err(|error| error.message)?;
        summary_from_device_flow_poll(poll)
    }

    fn refresh(&self) -> Result<GitHubAuthSummary, String> {
        futures::executor::block_on(shared_github_auth_facade().refresh())
            .map(summary_from_status)
            .map_err(|error| error.message)
    }

    fn logout(&self) -> Result<GitHubAuthSummary, String> {
        shared_github_auth_facade()
            .logout()
            .map_err(|error| error.message)?;
        Ok(GitHubAuthSummary {
            state: "signed_out".into(),
            ..Default::default()
        })
    }

    fn cancel(&self) -> Result<GitHubAuthSummary, String> {
        shared_github_auth_facade().cancel_device_flow();
        Ok(self.summary())
    }
}

/// Sidebar GitHub 入口的视图骨架（可点 id：entry / refresh / logout）。
pub fn sidebar_github_entry(
    summary: &GitHubAuthSummary,
    collapsed: bool,
    locale: Locale,
    mode: ThemeMode,
    handlers: &SidebarGitHubHandlers,
) -> AnyElement {
    let info = github_entry_label(summary, locale);
    let connected = sidebar_github_is_connected(summary);
    let show_refresh = sidebar_github_show_refresh(summary);
    let accent = if summary.polling {
        Token::AmberFg.color(mode)
    } else if summary.state == "connected" {
        Token::AccentFg.color(mode)
    } else if summary.state == "expired" {
        Token::Danger.color(mode)
    } else {
        Token::FgMuted.color(mode)
    };
    let text_color = if connected {
        Token::Fg.color(mode)
    } else {
        accent
    };
    let mut entry = div()
        .id("sidebar-github-entry")
        .flex()
        .flex_row()
        .items_center()
        .justify_start()
        .when(collapsed, |this| this.justify_center())
        .when(!collapsed, |this| this.flex_1())
        .gap(px(6.0))
        .when(collapsed, |this| this.w(px(28.0)).h(px(28.0)))
        .when(!collapsed, |this| this.h_full())
        .rounded(px(6.0))
        .aria_label(info.tip.clone())
        .when_some(handlers.on_entry.clone(), |this, handler| {
            this.on_click(move |event, window, cx| {
                cx.stop_propagation();
                handler(event, window, cx)
            })
        })
        .child(crate::icons::icon("gitBranch", 14.0, accent))
        .child(
            div()
                .id("sidebar-github-status")
                .text_size(px(10.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(text_color)
                .flex_1()
                .min_w(px(0.0))
                .when(collapsed, |this| this.hidden())
                .child(info.text)
                .test_support(),
        );
    if !collapsed && show_refresh {
        entry = entry.child(
            div()
                .id("sidebar-github-refresh")
                .size(px(20.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.0))
                .child(crate::icons::icon(
                    "refresh",
                    12.0,
                    Token::FgMuted.color(mode),
                ))
                .when_some(handlers.on_refresh.clone(), |this, handler| {
                    this.on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        handler(event, window, cx)
                    })
                })
                .test_support(),
        );
    }
    if !collapsed && connected {
        entry = entry.child(
            div()
                .id("sidebar-github-logout")
                .size(px(20.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.0))
                .child(crate::icons::icon("x", 12.0, Token::FgMuted.color(mode)))
                .when_some(handlers.on_logout.clone(), |this, handler| {
                    this.on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        handler(event, window, cx)
                    })
                })
                .test_support(),
        );
    }
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .w_full()
        .relative()
        .left(px(if collapsed { 0.0 } else { -8.0 }))
        .mx(px(if collapsed { 6.0 } else { 8.0 }))
        .mb(px(6.0))
        .flex_shrink_0()
        .px(px(if collapsed { 0.0 } else { 8.0 }))
        .h(px(30.0))
        .rounded(px(8.0))
        .when(!collapsed, |this| {
            this.justify_between()
                .border_1()
                .border_color(Token::Border.color(mode))
                .bg(Token::Well.color(mode))
        })
        .child(entry.test_support())
        .into_any_element()
}
