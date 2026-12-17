//! 编辑和导入等弹层由窗口统一承载。独立页面也可挂载同一个视图。
use super::*;
use crate::pages::mcp::{actions, types::ConflictStrategy};

impl McpPage {
    pub(crate) fn modal_host(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(kind) = self.state.modal else {
            return div().into_any_element();
        };
        let m = self.mode;
        let notice = |id: &'static str, text: &String, tone: Token, background: Token| {
            div()
                .id(id)
                .rounded(px(8.))
                .p(px(10.))
                .text_size(px(11.))
                .text_color(tone.color(m))
                .bg(background.color(m))
                .child(text.clone())
                .test_support()
        };
        let info = self
            .state
            .modal_info
            .as_ref()
            .filter(|_| kind != McpModalKind::Editor);
        let feedback = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .when(
                matches!(kind, McpModalKind::Backups | McpModalKind::ImportConflict),
                |s| s.mx(px(18.)).mt(px(12.)),
            )
            .children(
                info.map(|text| notice("mcp-modal-info", text, Token::AccentFg, Token::AccentSoft)),
            )
            .children(
                self.state
                    .modal_error
                    .as_ref()
                    .map(|text| notice("mcp-modal-error", text, Token::DangerFg, Token::DangerBg)),
            );
        let content = match kind {
            McpModalKind::Editor => self.editor_form(cx),
            McpModalKind::StoreInstall => self.store_form(cx),
            McpModalKind::Backups => self.backups_modal(cx),
            McpModalKind::ImportConflict => self.conflict_modal(cx),
        };
        let form = matches!(kind, McpModalKind::Editor | McpModalKind::StoreInstall);
        let card = div()
            .id("mcp-modal-card")
            .w(px(if kind == McpModalKind::Backups {
                640.
            } else {
                560.
            }))
            .max_w_full()
            .max_h(relative(0.9))
            .flex()
            .flex_col()
            .min_h(px(0.))
            .when(form, |el| el.overflow_hidden())
            .when(!form, |el| el.overflow_y_scroll())
            .occlude()
            .rounded(px(16.))
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Card.color(m))
            .child(
                div()
                    .id("mcp-modal-body")
                    .when(form, |el| el.min_h(px(0.)))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .when(info.is_some() || self.state.modal_error.is_some(), |root| {
                        root.child(feedback)
                    })
                    .child(content)
                    .test_support(),
            )
            .test_support();
        div()
            .absolute()
            .inset_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .bg(m.veil())
            .child(
                self.modal_close(
                    div()
                        .id("mcp-modal-backdrop")
                        .absolute()
                        .inset_0()
                        .occlude(),
                    cx,
                ),
            )
            .child(card)
            .into_any_element()
    }

    fn modal_close(&self, button: Stateful<Div>, cx: &Context<Self>) -> AnyElement {
        button
            .on_click(cx.listener(|page, _, _, cx| {
                page.dismiss_modal();
                cx.notify();
            }))
            .test_support()
            .into_any_element()
    }

    pub(in crate::pages::mcp) fn modal_header(
        &self,
        title: String,
        close: &'static str,
        cx: &Context<Self>,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .flex_shrink_0()
            .px(px(18.))
            .pt(px(16.))
            .pb(px(12.))
            .border_b_1()
            .border_color(Token::BorderSoft.color(self.mode))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                self.modal_close(
                    div()
                        .id(close)
                        .role(Role::Button)
                        .aria_label(crate::i18n::t(self.locale, "common.close"))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .size(px(26.))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .hover({
                            let color = Token::PanelHover.color(self.mode);
                            move |s| s.bg(color)
                        })
                        .child(crate::icons::icon(
                            "x",
                            15.,
                            Token::FgMuted.color(self.mode),
                        )),
                    cx,
                ),
            )
    }

    fn conflict_modal(&self, cx: &Context<Self>) -> AnyElement {
        let (m, l) = (self.mode, self.locale);
        let name = &self.state.conflict_name;
        let agent = &self.state.conflict_agent;
        let existing = self.state.servers.iter().find(|s| &s.name == name);
        let discovered = self
            .state
            .found
            .iter()
            .find(|f| &f.agent_id == agent && &f.server.name == name)
            .map(|f| &f.server);
        let summary = |id: &'static str, heading: String, server: Option<&McpServerRecord>| {
            div()
                .id(id)
                .flex()
                .flex_col()
                .gap(px(3.))
                .text_size(px(10.))
                .line_height(px(13.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::Fg.color(m))
                        .child(heading),
                )
                .children(server.map(|s| {
                    div()
                        .font_family(component::Theme::global(cx).mono_font_family.clone())
                        .text_color(Token::FgMuted.color(m))
                        .line_clamp(2)
                        .child(server_summary(s))
                }))
                .test_support()
        };
        let options = [
            (
                "mcp-conflict-keep",
                "importConflictKeepBtn",
                "importConflictKeepDesc",
                ConflictStrategy::Keep,
            ),
            (
                "mcp-conflict-replace",
                "importConflictReplaceBtn",
                "importConflictReplaceDesc",
                ConflictStrategy::Replace,
            ),
            (
                "mcp-conflict-rename",
                "importConflictRenameBtn",
                "importConflictRenameDesc",
                ConflictStrategy::Rename,
            ),
        ];
        let buttons = options.into_iter().map(|(id, title, desc, strategy)| {
            let primary = strategy == ConflictStrategy::Replace;
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(ms(l, title))
                .flex()
                .flex_col()
                .gap(px(2.))
                .px(px(14.))
                .py(px(10.))
                .rounded(px(10.))
                .border_1()
                .cursor_pointer()
                .bg(if primary {
                    Token::AccentSoft
                } else {
                    Token::Bg
                }
                .color(m))
                .border_color(
                    if primary {
                        Token::AccentSoftEdge
                    } else {
                        Token::Border
                    }
                    .color(m),
                )
                .hover(move |s| {
                    s.bg(if primary {
                        Token::PanelActive
                    } else {
                        Token::PanelHover
                    }
                    .color(m))
                        .border_color(if primary { Token::Accent } else { Token::Edge }.color(m))
                })
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if primary { Token::AccentFg } else { Token::Fg }.color(m))
                        .child(ms(l, title)),
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .line_height(px(13.))
                        .text_color(Token::FgMuted.color(m))
                        .child(ms(l, desc)),
                )
                .on_click(cx.listener(move |page, _, _, cx| {
                    actions::resolve_import_conflict(page, strategy);
                    cx.notify();
                }))
                .test_support()
        });
        div()
            .id("mcp-import-conflict-modal")
            .flex()
            .flex_col()
            .child(self.modal_header(
                format!("{}: {name}", ms(l, "importConflictModalTitle")),
                "mcp-conflict-close",
                cx,
            ))
            .child(
                div()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .line_height(px(18.))
                            .text_color(Token::FgMuted.color(m))
                            .child(ms(l, "importConflictDesc")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .p(px(12.))
                            .rounded(px(12.))
                            .gap(px(8.))
                            .border_1()
                            .border_color(Token::Border.color(m))
                            .bg(Token::Bg.color(m))
                            .child(summary(
                                "mcp-conflict-library",
                                ms(l, "importConflictLibraryHeading"),
                                existing,
                            ))
                            .child(div().h(px(1.)).bg(Token::BorderSoft.color(m)))
                            .child(summary(
                                "mcp-conflict-found",
                                format!("{} ({agent})", ms(l, "importConflictFoundHeading")),
                                discovered,
                            )),
                    )
                    .child(div().flex().flex_col().gap(px(8.)).children(buttons)),
            )
            .test_support()
            .into_any_element()
    }

    fn backups_modal(&self, cx: &Context<Self>) -> AnyElement {
        let (m, l) = (self.mode, self.locale);
        div()
            .id("mcp-backups-modal")
            .flex()
            .flex_col()
            .child(self.modal_header(ms(l, "backupsModalTitle"), "mcp-backups-close", cx))
            .child(
                div()
                    .mx(px(18.))
                    .mt(px(12.))
                    .mb(px(8.))
                    .rounded(px(8.))
                    .p(px(10.))
                    .bg(Token::AccentSoft.color(m))
                    .text_color(Token::AccentFg.color(m))
                    .text_size(px(11.))
                    .child(ms(l, "backupsSubtitle")),
            )
            .child(
                div()
                    .id("mcp-backup-list")
                    .max_h(px(380.))
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .px(px(18.))
                            .pb(px(16.))
                            .when(self.state.backups.is_empty(), |s| {
                                s.child(
                                    div()
                                        .id("mcp-backups-empty")
                                        .py(px(18.))
                                        .text_center()
                                        .text_color(Token::FgMuted.color(m))
                                        .text_size(px(12.))
                                        .child(ms(l, "backupsEmpty"))
                                        .test_support(),
                                )
                            })
                            .children(
                                self.state
                                    .backups
                                    .iter()
                                    .map(|entry| self.backup_row(entry, cx)),
                            ),
                    ),
            )
            .test_support()
            .into_any_element()
    }

    fn backup_row(&self, entry: &BackupEntry, cx: &Context<Self>) -> AnyElement {
        let (m, l) = (self.mode, self.locale);
        let full = backup_target(entry);
        let (dir, title) = full
            .rsplit_once(['/', '\\'])
            .filter(|(dir, _)| !dir.is_empty())
            .unwrap_or(("", full));
        let (badge, date) = if entry.existed {
            (
                "backupsSnapshotBadge",
                format!("{} B · {}", entry.size_bytes, entry.created_at),
            )
        } else {
            ("backupsAbsentBadge", entry.created_at.clone())
        };
        let details = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .flex_1()
            .min_w(px(0.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.to_owned()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .rounded_full()
                            .px(px(6.))
                            .py(px(1.))
                            .text_size(px(10.))
                            .text_color(
                                if entry.existed {
                                    Token::FgMuted
                                } else {
                                    Token::Warn
                                }
                                .color(m),
                            )
                            .bg(if entry.existed {
                                Token::Well
                            } else {
                                Token::WarnBg
                            }
                            .color(m))
                            .child(ms(l, badge)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(10.))
                    .when(!dir.is_empty(), |s| {
                        s.child(
                            div()
                                .min_w(px(0.))
                                .truncate()
                                .text_color(Token::FgFaint.color(m))
                                .child(dir.to_owned()),
                        )
                    })
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(Token::FgMuted.color(m))
                            .child(date),
                    ),
            );
        let backup = entry.clone();
        let restore = div()
            .id(format!("mcp-backup-restore-{}", entry.id))
            .cursor_pointer()
            .flex_shrink_0()
            .px(px(11.))
            .py(px(6.))
            .rounded(px(8.))
            .text_size(px(11.))
            .bg(Token::AccentSoft.color(m))
            .text_color(Token::AccentFg.color(m))
            .hover(move |s| s.bg(Token::CardHover.color(m)))
            .child(ms(l, "backupsRestoreBtn"))
            .on_click(cx.listener(move |page, _, window, cx| {
                let expected = backup.clone();
                crate::dialog::Confirm {
                    title: ms(l, "backupsRestoreConfirmTitle"),
                    body: format!(
                        "{}\n{}",
                        ms(l, "backupsRestoreConfirmBody"),
                        backup_target(&expected)
                    ),
                    ok: ms(l, "backupsRestoreBtn"),
                }
                .open(l, page.mode, window, cx, move |page, _| {
                    if page.state.modal == Some(McpModalKind::Backups)
                        && page.state.backups.contains(&expected)
                    {
                        actions::restore_backup(page, &expected.id);
                    }
                });
            }))
            .test_support();
        div()
            .id(format!("mcp-backup-row-{}", entry.id))
            .flex()
            .items_center()
            .gap(px(10.))
            .p(px(12.))
            .border_1()
            .border_color(Token::Border.color(m))
            .rounded(px(10.))
            .bg(Token::Bg.color(m))
            .child(details)
            .child(restore)
            .test_support()
            .into_any_element()
    }
}

fn backup_target(entry: &BackupEntry) -> &str {
    entry.target_path.as_deref().unwrap_or(&entry.file_name)
}

fn server_summary(server: &McpServerRecord) -> String {
    let location = crate::pages::mcp::detail_helpers::endpoint_for_server(server);
    format!("{} · {location}", server.transport.as_str())
}
