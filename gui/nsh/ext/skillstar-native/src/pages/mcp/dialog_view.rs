//! MCP 页的弹窗层：编辑器 / 商店安装 / 导入冲突 / 配份四张，都压住整窗
//! （[`crate::chrome::modal`]，nsh 的 dialog 带自己的 Esc 和遮罩）。表单本体在
//! `forms/`；备份列表和冲突对比在这里。

use nsh_core::prelude::*;

use super::{
    detail_helpers,
    forms,
    mcp_strings::ms,
    types::{BackupEntry, ConflictStrategy, McpServerRecord},
    view::{McpModalKind, McpPage, PageCx},
};
use crate::{
    chrome,
    pages::mcp::actions,
    theme::{ThemeMode, Token},
};

/// 弹窗层（host 的 `layer_view`）。
pub(in crate::pages::mcp) fn layer(page: &McpPage, cx: &PageCx) -> AnyElement {
    if page.state.modal.is_none() {
        return view().into_element();
    }
    crate::chrome::modal(
        modal_card(page, cx, crate::theme::mode().get()),
        cx.callback(|page, cx| {
            page.dismiss_modal();
            cx.notify();
        }),
    )
}

fn modal_card(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    let Some(kind) = page.state.modal else {
        return view().into_element();
    };
    let scrolls = matches!(kind, McpModalKind::Backups | McpModalKind::ImportConflict);
    // 编辑器和安装表单卡内部自己滚；备份列表和冲突对比整卡自己滚（[`chrome::modal_fit`]
    // 把卡收进窗口，[`chrome::modal_scroll_card`] 给它自己的滚动面）。
    let info = page.state.modal_info.clone().filter(|_| scrolls);
    let has_feedback =
        info.is_some() || page.state.modal_error.is_some();
    let feedback = view()
        .flex()
        .flex_col()
        .gap(px(6.))
        .children(info.map(|message| {
            view()
                .test_id("mcp-modal-info")
                .rounded(px(8.))
                .p(px(10.))
                .text_size(px(11.))
                .text_color(Token::AccentFg.color(mode))
                .bg(Token::AccentSoft.color(mode))
                .child(text(message))
                .into_element()
        }))
        .children(page.state.modal_error.clone().map(|message| {
            view()
                .test_id("mcp-modal-error")
                .rounded(px(8.))
                .p(px(10.))
                .text_size(px(11.))
                .text_color(Token::DangerFg.color(mode))
                .bg(Token::DangerBg.color(mode))
                .child(text(message))
                .into_element()
        }));
    let content = match kind {
        McpModalKind::Editor => forms::editor::editor_form(page, cx, mode),
        McpModalKind::StoreInstall => forms::store::store_form(page, cx, mode),
        McpModalKind::Backups => backups_modal(page, cx, mode),
        McpModalKind::ImportConflict => conflict_modal(page, cx, mode),
    };
    let mut body = view()
        .test_id("mcp-modal-body")
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(has_feedback.then(|| feedback.into_element()))
        .child(content);
    if !scrolls {
        // Kit 的正文 `min_h(0)` + GPUI 默认的 `flex-shrink: 1`：卡顶到上限时它让位
        // （让的是字段区，见 `forms`）。nsh 默认不让，不写的话窗口矮了底栏被挤出窗口。
        body = body.min_h(px(0.0)).flex_shrink(1.0);
    }
    if scrolls {
        chrome::modal_fit(chrome::modal_scroll_card(mode))
            .test_id("mcp-modal-card")
            .w(px(640.))
            .child(body)
            .into_element()
    } else {
        // Kit 的表单卡写 `max_w_full`、`max_h(relative(0.9))`、`min_h(0)`：卡不整卡滚，字段区
        // 自己滚，窗口矮的时候一路让位，底栏一直在窗口里。nsh 的百分比对着卡外那层包装算
        // （[`chrome::modal_fit`]），这里按窗口给。
        chrome::modal_card(mode)
            .test_id("mcp-modal-card")
            .w(px(560.))
            .min_h(px(0.))
            .max_w(move || px(window().width.0))
            .max_h(move || px(window().height.0 * 0.9))
            .overflow_hidden()
            .child(body)
            .into_element()
    }
}

fn conflict_modal(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    let (m, l) = (mode, page.locale);
    let name = page.state.conflict_name.clone();
    let agent = page.state.conflict_agent.clone();
    let existing = page
        .state
        .servers
        .iter()
        .find(|s| s.name == name)
        .cloned();
    let discovered = page
        .state
        .found
        .iter()
        .find(|f| f.agent_id == agent && f.server.name == name)
        .map(|f| f.server.clone());
    let summary = |id: &'static str, heading: String, server: Option<McpServerRecord>| {
        view()
            .test_id(id)
            .flex()
            .flex_col()
            .gap(px(3.))
            .text_size(px(10.))
            .line_height(px(13.))
            .child(
                view()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Token::Fg.color(m))
                    .child(text(heading)),
            )
            .children(server.map(|server| {
                // Kit 两行截断；nsh 没有行数钳制，用两行的高度硬裁。
                view()
                    .font_family(crate::theme::MONO_FONT)
                    .text_color(Token::FgMuted.color(m))
                    .max_h(px(26.))
                    .overflow_hidden()
                    .child(text(server_summary(&server)))
            }))
            .into_element()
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
        view()
            .test_id(id)
            .role(AccessibilityRole::Button)
            .label(ms(l, title))
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(14.))
            .py(px(10.))
            .rounded(px(10.))
            .border_1()
            .cursor_pointer()
            .bg(if primary { Token::AccentSoft } else { Token::Bg }.color(m))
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
                view()
                    .text_size(px(12.))
                    .line_height(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if primary { Token::AccentFg } else { Token::Fg }.color(m))
                    .child(text(ms(l, title))),
            )
            .child(
                view()
                    .text_size(px(10.))
                    .line_height(px(13.))
                    .text_color(Token::FgMuted.color(m))
                    .child(text(ms(l, desc))),
            )
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.resolve_import_conflict(strategy, cx);
                cx.notify();
            }))
    });
    view()
        .test_id("mcp-import-conflict-modal")
        .flex()
        .flex_col()
        .child(forms::modal_header(
            page,
            cx,
            m,
            format!("{}: {name}", ms(l, "importConflictModalTitle")),
            "mcp-conflict-close",
        ))
        .child(
            view()
                .p(px(18.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    view()
                        .text_size(px(11.))
                        .line_height(px(18.))
                        .text_color(Token::FgMuted.color(m))
                        .child(text(ms(l, "importConflictDesc"))),
                )
                .child(
                    view()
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
                        .child(view().h(px(1.)).bg(Token::BorderSoft.color(m)))
                        .child(summary(
                            "mcp-conflict-found",
                            format!("{} ({agent})", ms(l, "importConflictFoundHeading")),
                            discovered,
                        )),
                )
                .child(view().flex().flex_col().gap(px(8.)).children(buttons)),
        )
        .into_element()
}

fn backups_modal(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    let (m, l) = (mode, page.locale);
    view()
        .test_id("mcp-backups-modal")
        .flex()
        .flex_col()
        .child(forms::modal_header(page, cx, m, ms(l, "backupsModalTitle"), "mcp-backups-close"))
        .child(
            view()
                .mx(px(18.))
                .mt(px(12.))
                .mb(px(8.))
                .rounded(px(8.))
                .p(px(10.))
                .bg(Token::AccentSoft.color(m))
                .text_color(Token::AccentFg.color(m))
                .text_size(px(11.))
                .child(text(ms(l, "backupsSubtitle"))),
        )
        .child(
            view()
                .test_id("mcp-backup-list")
                .child(
                    view()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .px(px(18.))
                        .pb(px(16.))
                        .children(page.state.backups.is_empty().then(|| {
                            view()
                                .test_id("mcp-backups-empty")
                                .py(px(18.))
                                .justify_center()
                                .text_color(Token::FgMuted.color(m))
                                .text_size(px(12.))
                                .child(text(ms(l, "backupsEmpty")))
                                .into_element()
                        }))
                        .children(
                            page.state
                                .backups
                                .iter()
                                .map(|entry| backup_row(page, entry, cx, m)),
                        ),
                ),
        )
        .into_element()
}

fn backup_row(page: &McpPage, entry: &BackupEntry, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    let (m, l) = (mode, page.locale);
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
    let details = view()
        .flex()
        .flex_col()
        .gap(px(4.))
        .flex_1()
        .min_w(px(0.))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    view()
                        .min_w(px(0.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text(title.to_owned()).truncate()),
                )
                .child(
                    view()
                        .flex_shrink_0()
                        .rounded_full()
                        .px(px(6.))
                        .py(px(1.))
                        .text_size(px(10.))
                        .text_color(if entry.existed { Token::FgMuted } else { Token::Warn }.color(m))
                        .bg(if entry.existed { Token::Well } else { Token::WarnBg }.color(m))
                        .child(text(ms(l, badge))),
                ),
        )
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(10.))
                .children((!dir.is_empty()).then(|| {
                    view()
                        .min_w(px(0.))
                        .text_color(Token::FgFaint.color(m))
                        .child(text(dir.to_owned()).truncate())
                        .into_element()
                }))
                .child(
                    view()
                        .flex_shrink_0()
                        .text_color(Token::FgMuted.color(m))
                        .child(text(date)),
                ),
        );
    let backup = entry.clone();
    let restore = view()
        .test_id(&format!("mcp-backup-restore-{}", entry.id))
        .cursor_pointer()
        .flex_shrink_0()
        .px(px(11.))
        .py(px(6.))
        .rounded(px(8.))
        .text_size(px(11.))
        .bg(Token::AccentSoft.color(m))
        .text_color(Token::AccentFg.color(m))
        .hover(move |s| s.bg(Token::CardHover.color(m)))
        .child(text(ms(l, "backupsRestoreBtn")))
        .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            let expected = backup.clone();
            let locale = page.locale;
            crate::dialog::Confirm {
                title: ms(locale, "backupsRestoreConfirmTitle"),
                body: format!(
                    "{}\n{}",
                    ms(locale, "backupsRestoreConfirmBody"),
                    backup_target(&expected)
                ),
                ok: ms(locale, "backupsRestoreBtn"),
            }
            .open(cx, move |page, cx| {
                // 弹窗已关或该备份已不在列表里就不恢复（Kit 的守卫）。
                if page.state.modal == Some(McpModalKind::Backups)
                    && page.state.backups.contains(&expected)
                {
                    actions::restore_backup(page, &expected.id, cx);
                }
            });
            cx.notify();
        }));
    view()
        .test_id(&format!("mcp-backup-row-{}", entry.id))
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
        .into_element()
}

fn backup_target(entry: &BackupEntry) -> &str {
    entry.target_path.as_deref().unwrap_or(&entry.file_name)
}

fn server_summary(server: &McpServerRecord) -> String {
    let location = detail_helpers::endpoint_for_server(server);
    format!("{} · {location}", server.transport.as_str())
}
