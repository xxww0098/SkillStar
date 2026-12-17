//! 关于页的版本卡和本机工具信息。
use super::*;
use crate::icons::{brand_icon_image, icon, spin};
use crate::pages::settings::{
    about_state::{self, GH_INSTALL_PAGE_URL, GitStatus, RELEASES_PAGE_URL, ReleaseOutcome, UpdateState},
    actions,
    parts::StatusTone,
    storage_state::fmt_bytes,
};

fn row(gap: f32) -> Div {
    div().flex().items_center().gap(px(gap)).flex_shrink_0()
}
fn column(gap: f32) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w(px(0.))
        .gap(px(gap))
        .flex_shrink_0()
}
fn muted(mode: ThemeMode) -> Div {
    div()
        .text_size(px(11.))
        .line_height(px(14.))
        .text_color(Token::FgMuted.color(mode))
}
fn mono(cx: &App) -> SharedString {
    gpui_kit::component::Theme::global(cx)
        .mono_font_family
        .clone()
}

impl SettingsPage {
    fn about_button(&self, id: &'static str, key: &str, accent: bool) -> Stateful<Div> {
        let m = self.mode;
        row(6.)
            .id(id)
            .role(Role::Button)
            .justify_center()
            .h(px(30.))
            .px(px(11.))
            .rounded(px(9.))
            .border_1()
            .border_color(
                if accent {
                    Token::AccentSoftEdge
                } else {
                    Token::Border
                }
                .color(m),
            )
            .text_color(if accent { Token::AccentFg } else { Token::Fg }.color(m))
            .bg(if accent {
                Token::AccentSoft
            } else {
                Token::Card
            }
            .color(m))
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(11.))
            .aria_label(st(self.locale, key))
            .cursor_pointer()
            .hover(move |el| el.bg(Token::PanelHover.color(m)))
    }

    fn external_button(&self, id: &'static str, key: &str, url: &str, accent: bool) -> AnyElement {
        let url = if id == "about-view-release" && !url.starts_with("https://") {
            RELEASES_PAGE_URL.to_owned()
        } else {
            url.to_owned()
        };
        let available = url.starts_with("https://");
        let glyph = if id == "about-download" {
            "download"
        } else {
            "externalLink"
        };
        self.about_button(id, key, accent)
            .when(available, |s| crate::toolbar::focus_ring(s, self.mode))
            .when(!available, |s| s.opacity(0.5).cursor_default())
            .child(icon(
                glyph,
                13.,
                if accent {
                    Token::AccentFg
                } else {
                    Token::FgMuted
                }
                .color(self.mode),
            ))
            .child(st(self.locale, key))
            .on_click(move |_, _, cx| {
                if available {
                    cx.open_url(&url)
                }
            })
            .test_support()
            .a11y_disabled(!available)
            .into_any_element()
    }

    fn about_icon_button(&self, id: &'static str, name: &str, label: String) -> Stateful<Div> {
        let m = self.mode;
        crate::toolbar::focus_ring(row(0.).id(id), m)
            .role(Role::Button)
            .size(px(30.))
            .rounded(px(9.))
            .justify_center()
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Well.color(m))
            .cursor_pointer()
            .hover(move |s| s.bg(Token::PanelHover.color(m)))
            .aria_label(label.clone())
            .tooltip(crate::chrome::tip(label))
            .child(icon(name, 14., Token::FgMuted.color(m)))
    }

    fn brand(&self, cx: &App) -> Div {
        let m = self.mode;
        let mark = row(0.)
            .size(px(48.))
            .rounded(px(12.))
            .border_1()
            .border_color(Token::Border.color(m))
            .justify_center()
            .bg(Token::Well.color(m))
            .child(match brand_icon_image() {
                Some(image) => img(move |_: &mut Window, _: &mut App| Some(Ok(image.clone())))
                    .size(px(38.))
                    .into_any_element(),
                None => div().text_size(px(17.)).child("S").into_any_element(),
            });
        let version = self.state.about.version.clone();
        let tag = if version.is_empty() {
            super::super::bridge::product_version()
        } else {
            version
        };
        let raw = tag.clone();
        let badge = row(0.)
            .id("copy-version")
            .role(Role::Button)
            .focusable()
            .tab_stop(true)
            .rounded(px(7.))
            .focus_visible(move |s| s.bg(Token::Accent.color(m)))
            .cursor_pointer()
            .aria_label(tag.clone())
            .tooltip(crate::chrome::tip(st(self.locale, "common.copy")))
            .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(raw.clone())))
            .child(
                self.status_pill(StatusTone::Accent, format!("v{tag}"), None, true, cx)
                    .text_color(Token::AccentFg.color(m))
                    .id("about-env")
                    .aria_label(format!("v{tag}"))
                    .test_support(),
            )
            .test_support();
        row(14.).child(mark).child(
            column(3.)
                .child(
                    row(8.)
                        .child(
                            div()
                                .text_size(px(17.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("SkillStar"),
                        )
                        .child(badge),
                )
                .child(
                    muted(m)
                        .line_height(px(18.))
                        .child(st(self.locale, "sidebar.tagline")),
                ),
        )
    }

    fn release_controls(&self, cx: &Context<Self>) -> Div {
        let (l, m) = (self.locale, self.mode);
        let outcome = self.state.about.release_check.as_ref().map(|r| &r.outcome);
        let chip = match outcome {
            Some(ReleaseOutcome::UpToDate) => {
                Some((StatusTone::Ok, "settings.upToDate", Some("check")))
            }
            Some(ReleaseOutcome::NoPublishedRelease) => {
                Some((StatusTone::Neutral, "settings.noPublishedRelease", None))
            }
            Some(ReleaseOutcome::Failed { .. }) => {
                Some((StatusTone::Danger, "settings.updateCheckFailed", None))
            }
            _ => None,
        };
        let busy = self.state.about_checking;
        row(8.)
            .flex_wrap()
            .justify_end()
            .when_some(chip, |s, (tone, key, glyph)| {
                s.child(
                    self.status_pill(tone, st(l, key), glyph, false, cx)
                        .id("about-checks")
                        .aria_label(st(l, key))
                        .test_support(),
                )
            })
            .child(
                self.about_icon_button(
                    "about-releases",
                    "externalLink",
                    st(l, "settings.updateViewRelease"),
                )
                .on_click(|_, _, cx| cx.open_url(RELEASES_PAGE_URL))
                .test_support(),
            )
            .child(
                self.about_button("about-check-update", "settings.checkUpdate", false)
                    .child(if busy {
                        spin(
                            "about-check-spin".into(),
                            "refresh",
                            13.,
                            Token::FgMuted.color(m),
                            cx,
                        )
                    } else {
                        icon("refresh", 13., Token::FgMuted.color(m))
                    })
                    .child(st(l, "settings.checkUpdate"))
                    .when(busy, |s| s.opacity(0.6).cursor_default())
                    .when(!busy, |s| {
                        crate::toolbar::focus_ring(s, m).on_click(cx.listener(|p, _, _, cx| {
                            actions::check_update(p, cx);
                            cx.notify();
                        }))
                    })
                    .test_support()
                    .a11y_disabled(busy),
            )
    }

    fn update_panel(&self, outcome: &ReleaseOutcome, cx: &Context<Self>) -> Option<AnyElement> {
        let (l, m) = (self.locale, self.mode);
        let ReleaseOutcome::Available {
            tag,
            url,
            name,
            notes,
            published_at,
            asset_name,
            asset_url,
            ..
        } = outcome
        else {
            return None;
        };
        let mut metadata = Vec::new();
        if let Some(day) = published_at
            .trim()
            .get(..10)
            .filter(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok())
        {
            metadata.push(stf(l, "settings.updatePublished", &[("date", day)]));
        }
        if !asset_name.is_empty() {
            metadata.push(stf(l, "settings.updateAsset", &[("name", asset_name)]));
        }
        let has_asset = asset_url.starts_with("https://");
        // 能自己更新的那份 SkillStar：安装包在后台悄悄下载，卡片跟进度、
        // 下载完给「安装并重启」。不能的（裸可执行文件、Linux）照旧给链接。
        let in_app = has_asset && self.state.about.update_supported;
        let update = &self.state.about.update;
        let info = metadata.join(" · ");
        Some(
            self.reveal_group(
                column(8.)
                    .id("about-upgrade")
                    .px(px(18.))
                    .pt(px(4.))
                    .pb(px(16.))
                    .border_t_1()
                    .border_color(Token::BorderSoft.color(m))
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(stf(l, "settings.updateAvailableTitle", &[("version", tag)])),
                    )
                    .when(!name.is_empty() && name != tag, |s| {
                        s.child(
                            muted(m)
                                .id("about-release-name")
                                .aria_label(name.clone())
                                .text_size(px(12.))
                                .line_height(px(15.))
                                .child(name.clone())
                                .test_support(),
                        )
                    })
                    .when(!notes.is_empty(), |s| {
                        s.child(
                            div()
                                .id("about-release-notes")
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .line_clamp(4)
                                .overflow_hidden()
                                .child(notes.clone())
                                .test_support(),
                        )
                    })
                    .when(!info.is_empty(), |s| {
                        s.child(
                            muted(m)
                                .id("about-published")
                                .aria_label(info.clone())
                                .child(info)
                                .test_support(),
                        )
                    })
                    .children(self.update_progress(update).filter(|_| in_app))
                    .child(
                        row(8.)
                            .flex_wrap()
                            .when(in_app, |s| s.children(self.update_actions(update, cx)))
                            .when(has_asset && !in_app, |s| {
                                s.child(self.external_button(
                                    "about-download",
                                    "settings.updateDownload",
                                    asset_url,
                                    true,
                                ))
                            })
                            .child(self.external_button(
                                "about-view-release",
                                "settings.updateViewRelease",
                                url,
                                !has_asset,
                            )),
                    )
                    .when(!has_asset, |s| {
                        s.child(
                            muted(m)
                                .id("about-no-asset")
                                .line_height(px(16.))
                                .child(st(l, "settings.updateNoAsset"))
                                .test_support(),
                        )
                    }),
            )
            .into_any_element(),
        )
    }

    /// 升级卡上跟随后台下载的那一行：进度条，或者已就绪 / 失败的说明。
    fn update_progress(&self, update: &UpdateState) -> Option<AnyElement> {
        let (l, m) = (self.locale, self.mode);
        match update {
            UpdateState::Idle => None,
            UpdateState::Downloading { received, total, .. } => {
                let fraction = total
                    .filter(|total| *total > 0)
                    .map(|total| (*received as f32 / total as f32).clamp(0., 1.));
                let percent = fraction.map(|fraction| (fraction * 100.).floor() as u32);
                let caption = match percent {
                    Some(percent) => stf(
                        l,
                        "settings.updateDownloading",
                        &[("percent", &percent.to_string())],
                    ),
                    None => st(l, "settings.updateDownloadingUnknown"),
                };
                let size = match total {
                    Some(total) => stf(
                        l,
                        "settings.updateSize",
                        &[
                            ("received", &fmt_bytes(*received as f64)),
                            ("total", &fmt_bytes(*total as f64)),
                        ],
                    ),
                    None => fmt_bytes(*received as f64),
                };
                Some(
                    column(6.)
                        .id("about-update-progress")
                        .w_full()
                        .test_support()
                        .when_some(fraction, |s, fraction| {
                            s.child(
                                div()
                                    .w_full()
                                    .h(px(4.))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .bg(Token::Well.color(m))
                                    .child(
                                        div()
                                            .id("about-update-bar")
                                            .h_full()
                                            .w(relative(fraction))
                                            .rounded_full()
                                            .bg(Token::Accent.color(m))
                                            .test_support(),
                                    ),
                            )
                        })
                        .child(
                            row(6.)
                                .justify_between()
                                .text_size(px(11.))
                                .line_height(px(14.))
                                .child(
                                    muted(m)
                                        .id("about-update-status")
                                        .aria_label(caption.clone())
                                        .child(caption)
                                        .test_support(),
                                )
                                .child(
                                    muted(m)
                                        .id("about-update-size")
                                        .aria_label(size.clone())
                                        .child(size)
                                        .test_support(),
                                ),
                        )
                        .into_any_element(),
                )
            }
            UpdateState::Ready { .. } => {
                let line = st(l, "settings.updateReady");
                Some(
                    muted(m)
                        .id("about-update-ready")
                        .aria_label(line.clone())
                        .child(line)
                        .test_support()
                        .into_any_element(),
                )
            }
            UpdateState::Failed { reason, .. } => Some(
                div()
                    .id("about-update-failed")
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(Token::Danger.color(m))
                    .line_clamp(2)
                    .overflow_hidden()
                    .aria_label(stf(l, "settings.updateFailed", &[("reason", reason)]))
                    .tooltip(crate::chrome::tip(reason.clone()))
                    .child(stf(l, "settings.updateFailed", &[("reason", reason)]))
                    .test_support()
                    .into_any_element(),
            ),
        }
    }

    /// 升级卡的主按钮，随下载状态：还没开始是「后台下载」，下完了是
    /// 「安装并重启」，失败是「重试下载」；下载中不给按钮。
    fn update_actions(&self, update: &UpdateState, cx: &Context<Self>) -> Option<AnyElement> {
        if matches!(update, UpdateState::Downloading { .. }) {
            return None;
        }
        let (id, key, restart) = match update {
            UpdateState::Ready { .. } => ("about-update-install", "settings.updateInstall", true),
            UpdateState::Failed { .. } => ("about-update-retry", "settings.updateRetry", false),
            _ => ("about-update-download", "settings.updateDownloadNow", false),
        };
        Some(
            self.about_button(id, key, true)
                .child(icon(
                    if restart { "refresh" } else { "download" },
                    13.,
                    Token::AccentFg.color(self.mode),
                ))
                .child(st(self.locale, key))
                .on_click(cx.listener(move |page, _, _, cx| {
                    if restart {
                        actions::install_update(page, cx);
                    } else {
                        actions::start_update_download(page, cx);
                    }
                    cx.notify();
                }))
                .test_support()
                .into_any_element(),
        )
    }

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

    fn environment(&self, cx: &Context<Self>) -> Div {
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

    pub(super) fn about_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        let outcome = self.state.about.release_check.as_ref().map(|r| &r.outcome);
        let error = self.state.about_error.as_deref().or(match outcome {
            Some(ReleaseOutcome::Failed { reason }) if !reason.is_empty() => Some(reason.as_str()),
            _ => None,
        });
        let product = column(0.)
            .children(self.setting_anchor("settings.checkUpdate"))
            .rounded(px(16.))
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Card.color(mode))
            .child(
                self.reveal_group(
                    row(14.)
                        .id("about-product-controls")
                        .px(px(18.))
                        .py(px(18.))
                        .justify_between()
                        .flex_wrap()
                        .child(self.brand(cx))
                        .child(self.release_controls(cx)),
                ),
            )
            .children(outcome.and_then(|o| self.update_panel(o, cx)))
            .when_some(error, |s, e| {
                s.child(
                    muted(mode)
                        .id("about-update-failed")
                        .px(px(18.))
                        .pb(px(14.))
                        .line_height(px(16.))
                        .line_clamp(2)
                        .overflow_hidden()
                        .aria_label(e.to_owned())
                        .tooltip(crate::chrome::tip(e.to_owned()))
                        .child(e.to_owned())
                        .test_support(),
                )
            });
        column(16.)
            .id("settings-about-section")
            .w_full()
            .child(product)
            .child(self.environment(cx))
            .test_support()
    }
}
