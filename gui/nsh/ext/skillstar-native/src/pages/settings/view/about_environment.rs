//! 关于页的「环境与工具链诊断」：git / gh 的检出结果与安装指引。

use nsh_core::prelude::*;

use crate::pages::settings::about_state::{self, GH_INSTALL_PAGE_URL, GitStatus};
use crate::pages::settings::parts::{MONO_FONT, StatusTone};
use crate::pages::settings::settings_strings::{st, stf};
use crate::pages::settings::view::{PageCx, SettingsPage, controls};
use crate::theme::Token;

use super::actions;
use super::about::{about_icon_button, column, external_button, muted, row};

fn mode() -> crate::theme::ThemeMode {
    crate::theme::mode().get()
}

fn command(
    page: &SettingsPage,
    cx: &PageCx,
    id: String,
    label: &str,
    value: &str,
) -> AnyElement {
    let m = mode();
    let copied = page.copied_command.as_deref() == Some(id.as_str());
    let command = value.to_owned();
    let clipboard = command.clone();
    let copy_id = id.clone();
    let mut name_row = column(3.0).flex_1();
    if !label.is_empty() {
        name_row = name_row.child(
            muted(m)
                .text_size(px(10.0))
                .line_height(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .child(text(label.to_owned())),
        );
    }
    let mut button = row(0.0)
        .test_id(&id)
        .role(AccessibilityRole::Button)
        .label(st(page.locale, "common.copy").to_owned())
        .justify_center()
        .size(px(28.0))
        .rounded(px(7.0))
        .cursor_pointer()
        .hover(move |s| s.bg(Token::PanelHover.color(m)))
        .child(if copied {
            view()
                .test_id(&format!("{id}-copied"))
                .child(crate::icons::icon("check", 14.0, Token::Ok.color(m)))
                .into_element()
        } else {
            crate::icons::icon("copy", 14.0, Token::FgMuted.color(m))
        })
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            drop_answer_in_page(set_clipboard_text(clipboard.clone()), cx);
            page.copied_command = Some(copy_id.clone());
            cx.notify();
        }));
    if copied {
        button = button.border_color(Token::Ok.color(m));
    }
    row(10.0)
        .test_id(&format!("{id}-row"))
        .rounded(px(8.0))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Well.color(m))
        .px(px(12.0))
        .py(px(8.0))
        .child(name_row.child(
            row(6.0)
                .font_family(MONO_FONT)
                .text_size(px(11.0))
                .line_height(px(14.0))
                .child(view().text_color(Token::FgFaint.color(m)).child(text("$")))
                .child(
                    view()
                        .test_id(&format!("{id}-value"))
                        .label(command.clone())
                        .flex_1()
                        .min_w(px(0.0))
                        .tooltip(crate::chrome::tip(command.clone()))
                        .child(text(command).truncate()),
                ),
        ))
        .child(button)
        .into_element()
}

fn command_group(caption: String) -> nsh_core::element::View {
    let m = mode();
    column(8.0)
        .px(px(18.0))
        .py(px(12.0))
        .border_t_1()
        .border_color(Token::BorderSoft.color(m))
        .bg(Token::Well.color(m))
        .child(
            row(6.0)
                .child(crate::icons::icon("terminal", 14.0, Token::FgMuted.color(m)))
                .child(muted(m).child(text(caption))),
        )
}

pub(super) fn environment(page: &SettingsPage, cx: &PageCx) -> AnyElement {
    let (l, m) = (page.locale, mode());
    let about = &page.state.about;
    let tool = |name: &'static str, glyph: &str, tone, divider| {
        let mut line = row(12.0)
            .px(px(18.0))
            .py(px(14.0))
            .child(controls::tool_icon(glyph, tone, m))
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .child(text(name)),
            );
        if divider {
            line = line
                .border_t_1()
                .border_color(Token::BorderSoft.color(m));
        }
        line
    };
    let installed =
        |key: &str| controls::status_pill(m, StatusTone::Ok, st(l, key), Some("check"), false);
    let mut group = controls::preference_group(page, "settings.group.toolchain", m);
    match &about.git_status {
        Some(GitStatus::Installed { version }) => {
            group = group.child(
                tool("Git", "gitBranch", StatusTone::Ok, false).child(
                    row(8.0)
                        .min_w(px(0.0))
                        .flex_shrink(1.0)
                        .child(
                            muted(m)
                                .font_family(MONO_FONT)
                                .child(text(version.clone()).truncate()),
                        )
                        .child(installed("settings.gitInstalled")),
                ),
            );
        }
        Some(GitStatus::NotInstalled {
            os,
            download_url,
            install_instructions,
        }) => {
            group = group.child(
                tool("Git", "gitBranch", StatusTone::Danger, false).child(external_button(
                    page,
                    cx,
                    "git-install",
                    "settings.gitInstall",
                    download_url,
                    false,
                )),
            );
            if !install_instructions.is_empty() {
                let mut commands = command_group(stf(
                    l,
                    "settings.gitInstallCommandLabel",
                    &[("os", os)],
                ));
                for (i, item) in install_instructions.iter().enumerate() {
                    commands = commands.child(command(
                        page,
                        cx,
                        format!("copy-git-command-{i}"),
                        &item.label,
                        &item.command,
                    ));
                }
                group = group.child(commands);
            }
        }
        None => group = group.child(tool("Git", "gitBranch", StatusTone::Neutral, false)),
    }
    if page.about_pending {
        return group
            .child(
                tool("GitHub CLI", "terminal", StatusTone::Neutral, true)
                    .child(muted(m).child(text(st(l, "common.loading")))),
            )
            .into_element();
    }
    if about.gh_installed {
        group = group.child(
            tool("GitHub CLI", "terminal", StatusTone::Ok, true)
                .child(installed("settings.ghInstalled")),
        );
    } else {
        let platform = about_state::platform_key(std::env::consts::OS);
        let caption = stf(
            l,
            "settings.ghInstallCommandLabel",
            &[(
                "platform",
                &st(l, &format!("settings.ghInstallPlatform_{platform}")),
            )],
        );
        let mut commands = command_group(caption);
        commands = if let Some(cmd) = &about.gh_install_command {
            commands.child(command(page, cx, "copy-gh-command".into(), "", cmd))
        } else {
            commands.child(muted(m).child(text(st(l, "settings.ghInstallCommandUnavailable"))))
        };
        group = group
            .child(
                tool("GitHub CLI", "terminal", StatusTone::Danger, true).child(
                    external_button(
                        page,
                        cx,
                        "gh-install",
                        "settings.ghInstall",
                        GH_INSTALL_PAGE_URL,
                        false,
                    ),
                ),
            )
            .child(commands);
    }
    let home = ss_core::infra::paths::home_dir();
    let path = about.data_root.clone();
    let display = about_state::display_home(&path, &home.to_string_lossy());
    let open = st(l, "detailPanel.openFolder");
    group.child(
        row(12.0)
            .test_id("about-data-row")
            .border_t_1()
            .border_color(Token::BorderSoft.color(m))
            .px(px(18.0))
            .py(px(14.0))
            .child(controls::tool_icon("hardDrive", StatusTone::Neutral, m))
            .child(
                row(8.0)
                    .flex_1()
                    .min_w(px(0.0))
                    .child(controls::status_pill(
                        m,
                        StatusTone::Neutral,
                        about_state::platform_label(std::env::consts::OS).to_owned(),
                        None,
                        false,
                    ))
                    .child(
                        view()
                            .test_id("copy-data-root")
                            .role(AccessibilityRole::Button)
                            .label(display.clone())
                            .font_family(MONO_FONT)
                            .text_size(px(11.0))
                            .flex_1()
                            .min_w(px(0.0))
                            .cursor_pointer()
                            .tooltip(crate::chrome::tip(path.clone()))
                            .child(text(display).truncate())
                            .on_press(cx.listener(move |_page, cx, _event: &PressEvent| {
                                drop_answer_in_page(set_clipboard_text(path.clone()), cx);
                            })),
                    ),
            )
            .child(
                about_icon_button("about-open-data", "folderOpen", open)
                    .on_press(cx.listener(|page, _cx, _event: &PressEvent| {
                        actions::reveal_path(&page.state.about.data_root);
                    })),
            ),
    )
    .into_element()
}

/// 落地的回话（must_use）：写没写进去不管，等它落是为了把回话收走。
fn drop_answer_in_page<A: Future<Output = T> + 'static, T>(answer: A, cx: &PageCx) {
    cx.spawn_with(|_cx| async move {
        answer.await;
    });
}
