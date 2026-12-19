//! 关于页的「环境与工具链诊断」：git / gh 的检出结果与安装指引。
use super::about::{column, mono, muted, row};
use super::*;
use crate::icons::icon;
use crate::pages::settings::{
    about_state::{self, GH_INSTALL_PAGE_URL, GitStatus},
    actions,
    parts::StatusTone,
};

impl SettingsPage {
    fn command(
        &self,
        id: String,
        label: &str,
        value: &str,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let m = self.mode;
        let copied = self.copied_command.as_deref() == Some(&id);
        let command = value.to_owned();
        self.reveal_group(
            row(10.)
                .id(format!("{id}-row"))
                .rounded(px(8.))
                .border_1()
                .border_color(Token::Border.color(m))
                .bg(Token::Well.color(m))
                .px(px(12.))
                .py(px(8.))
                .child(
                    column(3.)
                        .flex_1()
                        .when(!label.is_empty(), |s| {
                            s.child(
                                muted(m)
                                    .text_size(px(10.))
                                    .line_height(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(label.to_string()),
                            )
                        })
                        .child(
                            row(6.)
                                .font_family(mono(cx))
                                .text_size(px(11.))
                                .line_height(px(14.))
                                .child(div().text_color(Token::FgFaint.color(m)).child("$"))
                                .child(
                                    div()
                                        .min_w(px(0.))
                                        .truncate()
                                        .id(format!("{id}-value"))
                                        .tooltip(crate::chrome::tip(command.clone()))
                                        .child(command.clone()),
                                ),
                        ),
                )
                .child(
                    row(0.)
                        .id(id.clone())
                        .role(Role::Button)
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(move |s| s.bg(Token::AccentSoft.color(m)))
                        .justify_center()
                        .size(px(28.))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .hover(move |s| s.bg(Token::PanelHover.color(m)))
                        .aria_label(st(self.locale, "common.copy"))
                        .child(if copied {
                            div()
                                .id(format!("{id}-copied"))
                                .child(icon("check", 14., Token::Ok.color(m)))
                                .test_support()
                                .into_any_element()
                        } else {
                            icon("copy", 14., Token::FgMuted.color(m))
                        })
                        .on_click(cx.listener(move |page, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(command.clone()));
                            page.copied_command = Some(id.clone());
                            cx.notify();
                        }))
                        .test_support(),
                ),
        )
    }

    fn command_group(&self, caption: String) -> Div {
        let m = self.mode;
        column(8.)
            .px(px(18.))
            .py(px(12.))
            .border_t_1()
            .border_color(Token::BorderSoft.color(m))
            .bg(Token::Well.color(m))
            .child(
                row(6.)
                    .child(icon("terminal", 14., Token::FgMuted.color(m)))
                    .child(muted(m).child(caption)),
            )
    }

    pub(super) fn environment(&self, cx: &Context<Self>) -> Div {
        let (l, m) = (self.locale, self.mode);
        let about = &self.state.about;
        let tool = |name: &'static str, glyph: &str, tone, divider| {
            row(12.)
                .px(px(18.))
                .py(px(14.))
                .when(divider, |s| {
                    s.border_t_1().border_color(Token::BorderSoft.color(m))
                })
                .child(self.tool_icon(glyph, tone))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(name),
                )
        };
        let installed =
            |key: &str| self.status_pill(StatusTone::Ok, st(l, key), Some("check"), false, cx);
        let mut group = self.preference_group("settings.group.toolchain");
        match &about.git_status {
            Some(GitStatus::Installed { version }) => {
                group = group.child(
                    tool("Git", "gitBranch", StatusTone::Ok, false).child(
                        row(8.)
                            .min_w(px(0.))
                            .flex_shrink_1()
                            .child(
                                muted(m)
                                    .font_family(mono(cx))
                                    .truncate()
                                    .child(version.clone()),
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
                group = group.child(tool("Git", "gitBranch", StatusTone::Danger, false).child(
                    self.external_button("git-install", "settings.gitInstall", download_url, false),
                ));
                if !install_instructions.is_empty() {
                    let mut commands = self.command_group(stf(
                        l,
                        "settings.gitInstallCommandLabel",
                        &[("os", os)],
                    ));
                    for (i, item) in install_instructions.iter().enumerate() {
                        commands = commands.child(self.command(
                            format!("copy-git-command-{i}"),
                            &item.label,
                            &item.command,
                            cx,
                        ));
                    }
                    group = group.child(commands);
                }
            }
            None => group = group.child(tool("Git", "gitBranch", StatusTone::Neutral, false)),
        }
        if self.about_pending {
            return group.child(
                tool("GitHub CLI", "terminal", StatusTone::Neutral, true)
                    .child(muted(m).child(st(l, "common.loading"))),
            );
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
            let mut commands = self.command_group(caption);
            commands = if let Some(cmd) = &about.gh_install_command {
                commands.child(self.command("copy-gh-command".into(), "", cmd, cx))
            } else {
                commands.child(muted(m).child(st(l, "settings.ghInstallCommandUnavailable")))
            };
            group = group
                .child(
                    tool("GitHub CLI", "terminal", StatusTone::Danger, true).child(
                        self.external_button(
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
            self.reveal_group(
                row(12.)
                    .id("about-data-row")
                    .border_t_1()
                    .border_color(Token::BorderSoft.color(m))
                    .px(px(18.))
                    .py(px(14.))
                    .child(self.tool_icon("hardDrive", StatusTone::Neutral))
                    .child(
                        row(8.)
                            .flex_1()
                            .min_w(px(0.))
                            .child(self.status_pill(
                                StatusTone::Neutral,
                                about_state::platform_label(std::env::consts::OS).into(),
                                None,
                                false,
                                cx,
                            ))
                            .child(
                                div()
                                    .id("copy-data-root")
                                    .role(Role::Button)
                                    .focusable()
                                    .tab_stop(true)
                                    .focus_visible(move |s| s.bg(Token::AccentSoft.color(m)))
                                    .font_family(mono(cx))
                                    .text_size(px(11.))
                                    .truncate()
                                    .cursor_pointer()
                                    .aria_label(display.clone())
                                    .tooltip(crate::chrome::tip(path.clone()))
                                    .child(display)
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            path.clone(),
                                        ))
                                    })
                                    .test_support(),
                            ),
                    )
                    .child(
                        self.about_icon_button("about-open-data", "folderOpen", open)
                            .on_click(cx.listener(|page, _, _, _| {
                                actions::reveal_path(&page.state.about.data_root)
                            }))
                            .test_support(),
                    ),
            ),
        )
    }
}
