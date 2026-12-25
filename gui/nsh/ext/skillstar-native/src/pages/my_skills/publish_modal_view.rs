//! 发布本地技能。预检、推送和重试都由页面持有，不随重绘触发
//! （Kit 的 `publish_modal_view.rs`）。
//!
//! 卡片整卡自己滚：[`crate::chrome::modal_scroll_card`] + [`crate::chrome::modal_fit`]
//! （Kit 写 `max_w/max_h(relative(..))`；nsh 的百分比对着外面的包装算，弹窗卡片不写）。

use nsh_core::prelude::*;

use super::publish_strings::{pt, ptf};
use super::{MySkillsPage, view::PageCx};
use crate::{
    chrome,
    pages::my_skills::residual_actions,
    theme::Token,
};

pub(crate) fn publish_modal_host(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    if !page.publish_open {
        return view().into_element();
    }
    let mode = crate::theme::mode().get();
    let phase = page.publish_phase.as_str();
    let label = |key| pt(page.locale, key);
    let skill = |key| ptf(page.locale, key, &[("name", &page.publish_skill_name)]);
    let note = |text_value: String| {
        view()
            .text_size(px(11.))
            .line_height(px(16.))
            .text_color(Token::FgMuted.color(mode))
            .child(text(text_value))
    };
    let group = |id: &'static str| {
        view()
            .test_id(id)
            .flex()
            .flex_col()
            .gap(px(12.))
            .w_full()
    };
    let valid = residual_actions::valid_repo_name(&page.publish_repo_input);
    let panel = |bg: Token, edge: Token| {
        view()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(12.))
            .rounded(px(8.))
            .bg(bg.color(mode))
            .border_1()
            .border_color(edge.color(mode))
    };
    let heading = |color: Token, key: &'static str| {
        view()
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color.color(mode))
            .child(text(label(key)))
    };
    let actions = || {
        view()
            .w_full()
            .flex()
            .gap(px(8.))
            .items_center()
            .justify_end()
    };
    let button = |id: &'static str, key: &'static str, primary: bool| {
        view()
            .test_id(id)
            .flex()
            .h(px(30.))
            .items_center()
            .justify_center()
            .px(px(14.))
            .rounded(px(6.))
            .border_1()
            .border_color(
                if primary {
                    Token::Accent
                } else {
                    Token::Border
                }
                .color(mode),
            )
            .bg(if primary { Token::Accent } else { Token::Well }.color(mode))
            .text_color(if primary { Token::OnAccent } else { Token::Fg }.color(mode))
            .text_size(px(12.))
            .cursor_pointer()
            .hover(|s| s.opacity(0.85))
            .child(text(label(key)))
    };
    let input = |id: &'static str| {
        view()
            .test_id(id)
            .flex()
            .items_center()
            .px(px(10.))
            .h(px(32.))
            .rounded(px(6.))
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Input.color(mode))
    };
    let recheck = |primary| {
        button("publish-recheck", "publish.recheck", primary).on_press(cx.listener(
            |page, cx, _event: &PressEvent| page.run_publish_recheck(cx),
        ))
    };
    let card = view()
        .flex()
        .flex_col()
        .gap(px(0.))
        .w(px(460.))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(24.))
                .pt(px(16.))
                .pb(px(12.))
                .border_b_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(
                    view()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(32.))
                        .rounded(px(10.))
                        .bg(Token::AccentSoft.color(mode))
                        .child(crate::icons::icon(
                            "gitBranch",
                            16.,
                            Token::Accent.color(mode),
                        )),
                )
                .child(
                    view()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .min_w(px(0.))
                        .child(
                            view()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(14.))
                                .child(text(label("publish.title"))),
                        )
                        .child(
                            view()
                                .text_size(px(11.))
                                .line_height(px(16.))
                                .text_color(Token::FgMuted.color(mode))
                                .child(text(skill("publish.skillLabel")).truncate()),
                        ),
                )
                .child({
                    let mut close = chrome::detail::close(mode, "publish-modal-close");
                    if phase == "publishing" {
                        close = close.opacity(0.4).cursor(Cursor::Default);
                    }
                    close.on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.dismiss_publish(cx)
                    }))
                }),
        );
    let content = match phase {
        "checking" | "publishing" => {
            let (id, key) = if phase == "checking" {
                ("publish-phase-checking", "publish.checking")
            } else {
                ("publish-phase-publishing", "publish.submitting")
            };
            group(id)
                .flex_row()
                .items_center()
                .gap(px(8.))
                .py(px(12.))
                .text_color(Token::FgMuted.color(mode))
                // icons::spin 不带 id：包一层把测试锚点挂上。
                .child(view().child(crate::icons::spin(
                    format!("{id}-loader"),
                    "loader",
                    14.,
                    Token::FgMuted.color(mode),
                )))
                .child(text(label(key)))
        }
        "not_installed" => {
            let mut content = group("publish-phase-not-installed").child(
                panel(Token::WarnBg, Token::WarnBorder)
                    .child(heading(Token::Warn, "publish.gitMissingTitle"))
                    .child(note(label("publish.gitMissingBody")).text_color(Token::Fg.color(mode))),
            );
            for (i, (name, command)) in page.publish_install_instructions.iter().enumerate() {
                content = content.child(
                    panel(Token::Card, Token::Border)
                        .test_id(&format!("publish-install-{i}"))
                        .gap(px(2.))
                        .px(px(10.))
                        .py(px(8.))
                        .child(note(name.clone()).text_size(px(10.)))
                        .child(
                            view()
                                .font_family("font-mono")
                                .text_size(px(11.))
                                .child(text(command.clone())),
                        ),
                );
            }
            let mut footer = actions();
            if !page.publish_git_download_url.is_empty() {
                footer = footer.child(
                    button("publish-git-download", "publish.gitDownload", false).on_press(
                        cx.listener(|page, cx, _event: &PressEvent| {
                            page.run_publish_git_download(cx)
                        }),
                    ),
                );
            }
            content.child(footer.child(recheck(true)))
        }
        "not_authenticated" => group("publish-phase-not-authenticated")
            .child(
                panel(Token::InfoBg, Token::InfoBorder)
                    .child(heading(Token::Info, "publish.authRequiredTitle"))
                    .child(
                        note(label(if page.channels_auth_expired {
                            "publish.authExpiredBody"
                        } else {
                            "publish.authSignedOutBody"
                        }))
                        .text_color(Token::Fg.color(mode)),
                    )
                    .child(note(skill("publish.permissionNotice")).text_size(px(10.))),
            )
            .child(
                actions()
                    .child(recheck(false))
                    .child(
                        button("publish-sign-in", "publish.signInBtn", true).on_press(cx.listener(
                            |page, cx, _event: &PressEvent| page.open_github_sign_in(cx),
                        )),
                    ),
            ),
        "done" => group("publish-phase-done")
            .child(
                panel(Token::OkBg, Token::OkBorder)
                    .child(heading(Token::Ok, "publish.doneTitle"))
                    .child(
                        view()
                            .test_id("publish-done-url")
                            .font_family("font-mono")
                            .text_size(px(11.))
                            .child(text(page.publish_done_url.clone())),
                    )
                    .child(
                        note(ptf(
                            page.locale,
                            "publish.doneFolder",
                            &[("folder", &page.publish_source_folder)],
                        ))
                        .test_id("publish-done-folder")
                        .text_size(px(10.)),
                    ),
            )
            .child(
                actions()
                    .child(
                        button(
                            "publish-copy-url",
                            if page.publish_copied {
                                "publish.copied"
                            } else {
                                "publish.copyUrl"
                            },
                            false,
                        )
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.run_publish_copy_url(cx)
                        })),
                    )
                    .child(
                        button("publish-open-url", "publish.openRepo", false).on_press(cx.listener(
                            |page, cx, _event: &PressEvent| page.run_publish_open_url(cx),
                        )),
                    )
                    .child(
                        button("publish-done-close", "publish.close", true).on_press(cx.listener(
                            |page, cx, _event: &PressEvent| page.dismiss_publish(cx),
                        )),
                    ),
            ),
        "error" => group("publish-phase-error")
            .child(
                view()
                    .test_id("publish-error-msg")
                    .p(px(12.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(Token::DangerBorder.color(mode))
                    .bg(Token::DangerBg.color(mode))
                    .text_size(px(11.))
                    .text_color(Token::DangerFg.color(mode))
                    .child(text(page.publish_error.clone())),
            )
            .child(
                actions()
                    .child(
                        button("publish-cancel", "publish.cancel", false).on_press(cx.listener(
                            |page, cx, _event: &PressEvent| page.dismiss_publish(cx),
                        )),
                    )
                    .child(
                        button("publish-retry", "publish.retry", true).on_press(cx.listener(
                            |page, cx, _event: &PressEvent| page.run_publish_recheck(cx),
                        )),
                    ),
            ),
        _ => group("publish-phase-ready")
            .child(
                view()
                    .test_id("publish-ready-user")
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(Token::OkBorder.color(mode))
                    .bg(Token::OkBg.color(mode))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::Ok.color(mode))
                    .child(text(ptf(
                        page.locale,
                        "publish.readyBadge",
                        &[("username", &page.publish_ready_user)],
                    ))),
            )
            .child(
                view()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .child(text(label("publish.repoNameLabel")))
                    .child({
                        let mut field_input = input("publish-repo-input");
                        if !valid {
                            field_input = field_input.border_color(Token::Danger.color(mode));
                        }
                        field_input.child(
                            chrome::field::field(
                                cx,
                                "publish_repo_input-editor",
                                &page.publish_repo_input,
                                label("publish.repoNamePlaceholder"),
                                |page, text, _| {
                                    page.publish_repo_input = text;
                                    page.publish_repo_error.clear();
                                },
                            ),
                        )
                    })
                    .children((!valid).then(|| {
                        view()
                            .test_id("publish-repo-error")
                            .text_color(Token::DangerFg.color(mode))
                            .text_size(px(10.))
                            .child(text(label("publish.repoNameError")))
                    })),
            )
            .child(
                view()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(view().flex_1().child(text(label("publish.visibilityLabel"))))
                    .child(
                        view()
                            .test_id("publish-visibility-label")
                            .child(text(label(if page.publish_private {
                                "publish.privateRepo"
                            } else {
                                "publish.publicRepo"
                            }))),
                    )
                    .child(crate::slide_switch::track(
                        "publish-private-switch",
                        page.publish_private,
                        false,
                        mode,
                    ).on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.publish_private = !page.publish_private;
                        cx.notify();
                    }))),
            )
            .child(
                view()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .child(text(label("publish.descriptionLabel")))
                    .child(
                        input("publish-desc-input").child(
                            chrome::field::field(
                                cx,
                                "publish_desc-editor",
                                &page.publish_desc,
                                label("publish.descriptionPlaceholder"),
                                |page, text, _| page.publish_desc = text,
                            ),
                        ),
                    ),
            )
            .child(note(skill("publish.permissionNotice")).text_size(px(10.)))
            .child(
                actions()
                    .child(
                        button("publish-cancel", "publish.cancel", false).on_press(cx.listener(
                            |page, cx, _event: &PressEvent| page.dismiss_publish(cx),
                        )),
                    )
                    .child({
                        let mut submit = button("publish-submit", "publish.submit", true);
                        if !valid {
                            submit = submit.opacity(0.45).cursor(Cursor::Default);
                        }
                        submit.on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.run_publish_submit(cx)
                        }))
                    }),
            ),
    };
    let closer = cx.clone();
    chrome::modal(
        chrome::modal_fit(
            chrome::modal_scroll_card(mode)
                .test_id("publish-modal-card")
                .w(px(460.))
                .text_color(Token::Fg.color(mode))
                .text_size(px(12.))
                .child(card.child(view().px(px(24.)).py(px(16.)).child(content))),
        ),
        move || closer.with(|page, cx| page.dismiss_publish(cx)),
    )
}
