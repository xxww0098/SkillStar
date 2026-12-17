//! 发布本地技能。预检、推送和重试都由页面持有，不随重绘触发。
use super::publish_strings::{pt, ptf};
use super::view::MySkillsPage;
use crate::theme::Token;
use gpui_kit::{TestSupportExt as _, prelude::FluentBuilder as _, *};

pub fn publish_modal_host(page: &MySkillsPage, cx: &mut Context<MySkillsPage>) -> impl IntoElement {
    let root = div().id("publish-modal-host");
    if !page.publish_open {
        return root.test_support();
    }
    let mode = page.mode;
    let phase = page.publish_phase.as_str();
    let label = |key| pt(page.locale, key);
    let skill = |key| ptf(page.locale, key, &[("name", &page.publish_skill_name)]);
    let note = |text| {
        div()
            .text_size(px(11.))
            .line_height(px(16.))
            .text_color(Token::FgMuted.color(mode))
            .child(text)
    };
    let group = |id: &'static str| div().id(id).flex().flex_col().gap(px(12.)).w_full();
    let valid = super::residual_actions::valid_repo_name(&page.publish_repo_input);
    let mono = component::Theme::global(cx).mono_font_family.clone();
    let panel = |bg: Token, edge: Token| {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(12.))
            .rounded(px(8.))
            .bg(bg.color(mode))
            .border_1()
            .border_color(edge.color(mode))
    };
    let heading = |color: Token, key| {
        div()
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color.color(mode))
            .child(label(key))
    };
    let actions = || {
        div()
            .w_full()
            .flex()
            .gap(px(8.))
            .items_center()
            .justify_end()
    };
    let button = |id: &'static str, key: &'static str, primary: bool| {
        div()
            .id(id)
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
            .child(label(key))
    };
    let input = |id: &'static str| {
        div()
            .id(id)
            .flex()
            .items_center()
            .px(px(10.))
            .h(px(32.))
            .rounded(px(6.))
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Input.color(mode))
    };
    let dismiss =
        cx.listener(|page: &mut MySkillsPage, _: &ClickEvent, _, cx| page.dismiss_publish(cx));
    let recheck = |primary| {
        button("publish-recheck", "publish.recheck", primary)
            .on_click(cx.listener(|this, _, _, cx| this.run_publish_recheck(cx)))
            .test_support()
    };
    let mut card = group("publish-modal-card")
        .gap(px(0.))
        .w(px(460.))
        .occlude()
        .max_w(relative(0.92))
        .max_h(relative(0.90))
        .overflow_y_scroll()
        .rounded(px(12.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .text_color(Token::Fg.color(mode))
        .text_size(px(12.))
        .shadow_lg()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(24.))
                .pt(px(16.))
                .pb(px(12.))
                .border_b_1()
                .border_color(Token::BorderSoft.color(mode))
                .child(
                    div()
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
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .min_w(px(0.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(14.))
                                .child(label("publish.title")),
                        )
                        .child(note(skill("publish.skillLabel")).truncate()),
                )
                .child(
                    crate::chrome::detail::close(mode, "publish-modal-close")
                        .when(phase == "publishing", |el| el.opacity(0.4).cursor_default())
                        .on_click(dismiss)
                        .test_support(),
                ),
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
                .child(crate::icons::spin(
                    format!("{id}-loader"),
                    "loader",
                    14.,
                    Token::FgMuted.color(mode),
                    cx,
                ))
                .child(label(key))
        }
        "not_installed" => group("publish-phase-not-installed")
            .child(
                panel(Token::WarnBg, Token::WarnBorder)
                    .child(heading(Token::Warn, "publish.gitMissingTitle"))
                    .child(note(label("publish.gitMissingBody")).text_color(Token::Fg.color(mode))),
            )
            .children(page.publish_install_instructions.iter().enumerate().map(
                |(i, (name, command))| {
                    panel(Token::Card, Token::Border)
                        .id(format!("publish-install-{i}"))
                        .gap(px(2.))
                        .px(px(10.))
                        .py(px(8.))
                        .child(note(name.clone()).text_size(px(10.)))
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .child(command.clone()),
                        )
                        .test_support()
                },
            ))
            .child(
                actions()
                    .when(!page.publish_git_download_url.is_empty(), |actions| {
                        actions.child(
                            button("publish-git-download", "publish.gitDownload", false)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.run_publish_git_download(cx)),
                                )
                                .test_support(),
                        )
                    })
                    .child(recheck(true)),
            ),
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
                actions().child(recheck(false)).child(
                    button("publish-sign-in", "publish.signInBtn", true)
                        .on_click(cx.listener(|this, _, _, cx| this.open_github_sign_in(cx)))
                        .test_support(),
                ),
            ),
        "done" => group("publish-phase-done")
            .child(
                panel(Token::OkBg, Token::OkBorder)
                    .child(heading(Token::Ok, "publish.doneTitle"))
                    .child(
                        div()
                            .id("publish-done-url")
                            .font_family(mono)
                            .text_size(px(11.))
                            .child(page.publish_done_url.clone())
                            .test_support(),
                    )
                    .child(
                        note(ptf(
                            page.locale,
                            "publish.doneFolder",
                            &[("folder", &page.publish_source_folder)],
                        ))
                        .id("publish-done-folder")
                        .text_size(px(10.))
                        .test_support(),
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
                        .on_click(cx.listener(|this, _, _, cx| this.run_publish_copy_url(cx)))
                        .test_support(),
                    )
                    .child(
                        button("publish-open-url", "publish.openRepo", false)
                            .on_click(cx.listener(|this, _, _, cx| this.run_publish_open_url(cx)))
                            .test_support(),
                    )
                    .child(
                        button("publish-done-close", "publish.close", true)
                            .on_click(cx.listener(|this, _, _, cx| this.dismiss_publish(cx)))
                            .test_support(),
                    ),
            ),
        "error" => group("publish-phase-error")
            .child(
                div()
                    .id("publish-error-msg")
                    .p(px(12.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(Token::DangerBorder.color(mode))
                    .bg(Token::DangerBg.color(mode))
                    .text_size(px(11.))
                    .text_color(Token::DangerFg.color(mode))
                    .child(page.publish_error.clone())
                    .test_support(),
            )
            .child(
                actions()
                    .child(
                        button("publish-cancel", "publish.cancel", false)
                            .on_click(cx.listener(|this, _, _, cx| this.dismiss_publish(cx)))
                            .test_support(),
                    )
                    .child(
                        button("publish-retry", "publish.retry", true)
                            .on_click(cx.listener(|this, _, _, cx| this.run_publish_recheck(cx)))
                            .test_support(),
                    ),
            ),
        _ => group("publish-phase-ready")
            .child(
                div()
                    .id("publish-ready-user")
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(Token::OkBorder.color(mode))
                    .bg(Token::OkBg.color(mode))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::Ok.color(mode))
                    .child(ptf(
                        page.locale,
                        "publish.readyBadge",
                        &[("username", &page.publish_ready_user)],
                    ))
                    .test_support(),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .child(label("publish.repoNameLabel"))
                    .child(
                        input("publish-repo-input")
                            .when(!valid, |input| {
                                input.border_color(Token::Danger.color(mode))
                            })
                            .child(crate::chrome::field::field(
                                cx,
                                "publish_repo_input-editor",
                                &page.publish_repo_input,
                                label("publish.repoNamePlaceholder"),
                                |page, text, _| {
                                    page.publish_repo_input = text;
                                    page.publish_repo_error.clear();
                                },
                            ))
                            .test_support(),
                    )
                    .when(!valid, |el| {
                        el.child(
                            div()
                                .id("publish-repo-error")
                                .text_color(Token::DangerFg.color(mode))
                                .text_size(px(10.))
                                .child(label("publish.repoNameError"))
                                .test_support(),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().child(label("publish.visibilityLabel")))
                    .child(
                        div()
                            .id("publish-visibility-label")
                            .child(label(if page.publish_private {
                                "publish.privateRepo"
                            } else {
                                "publish.publicRepo"
                            }))
                            .test_support(),
                    )
                    .child(
                        crate::slide_switch::track(
                            "publish-private-switch".into(),
                            page.publish_private,
                            false,
                            mode,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.publish_private = !this.publish_private;
                            cx.notify();
                        }))
                        .test_support(),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .child(label("publish.descriptionLabel"))
                    .child(
                        input("publish-desc-input")
                            .child(crate::chrome::field::field(
                                cx,
                                "publish_desc-editor",
                                &page.publish_desc,
                                label("publish.descriptionPlaceholder"),
                                |page, text, _| page.publish_desc = text,
                            ))
                            .test_support(),
                    ),
            )
            .child(note(skill("publish.permissionNotice")).text_size(px(10.)))
            .child(
                actions()
                    .child(
                        button("publish-cancel", "publish.cancel", false)
                            .on_click(cx.listener(|this, _, _, cx| this.dismiss_publish(cx)))
                            .test_support(),
                    )
                    .child(
                        button("publish-submit", "publish.submit", true)
                            .when(!valid, |el| el.opacity(0.45).cursor_default())
                            .on_click(cx.listener(|this, _, _, cx| this.run_publish_submit(cx)))
                            .test_support(),
                    ),
            ),
    };
    card = card
        .child(div().px(px(24.)).py(px(16.)).child(content.test_support()))
        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()));
    root.absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .id("publish-modal-veil")
                .absolute()
                .inset_0()
                .bg(mode.veil())
                .on_click(cx.listener(|this, _, _, cx| this.dismiss_publish(cx)))
                .test_support(),
        )
        .child(card.test_support())
        .test_support()
}
