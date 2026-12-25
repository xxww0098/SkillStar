//! 存储分区的健康卡（修复/纳管）、目录卡（卸载/删除/打开）和备份卡。

use nsh_core::prelude::*;

use crate::pages::settings::parts::{MONO_FONT, StatusTone};
use crate::pages::settings::settings_strings::{st, stf};
use crate::pages::settings::storage_state::{
    BackupReason, DeleteTarget, StorageOverviewDto, fmt_bytes,
};
use crate::pages::settings::view::{PageCx, SettingsPage, controls};
use crate::theme::Token;

use super::super::actions;
use super::super::actions::storage::Operation;
use super::{card, column, drawer, note, operation_button, row, storage_button};

fn mode() -> crate::theme::ThemeMode {
    crate::theme::mode().get()
}

pub(super) fn storage_health(
    page: &SettingsPage,
    data: &StorageOverviewDto,
    cx: &PageCx,
) -> AnyElement {
    let m = mode();
    let l = page.locale;
    let n = data
        .intake
        .iter()
        .filter(|item| matches!(item.kind.as_str(), "adopt" | "relink"))
        .count();
    let mut summary = stf(
        l,
        "settings.healthSummary",
        &[
            ("count", &data.health_issue_count.to_string()),
            ("repairable", &data.health_repairable.to_string()),
        ],
    );
    if !data.intake.is_empty() {
        summary.push_str(" · ");
        summary.push_str(&stf(
            l,
            "settings.intakeSummary",
            &[
                ("actionable", &n.to_string()),
                ("reported", &(data.intake.len() - n).to_string()),
            ],
        ));
    }
    let mut title = row().child(
        view()
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text(st(l, "settings.skillHealth"))),
    );
    if data.broken_count > 0.0 {
        title = title.child(
            controls::status_pill(
                m,
                StatusTone::Warn,
                stf(l, "settings.healthBroken", &[("count", &data.broken_count.to_string())]),
                None,
                false,
            )
            .test_id("storage-broken-count"),
        );
    }
    let mut summary_note = note(m)
        .line_height(px(16.0))
        .font_weight(FontWeight::MEDIUM)
        .test_id("storage-health-summary")
        .child(text(summary.clone()));
    if n > 0 || data.health_issue_count > 0.0 {
        summary_note = summary_note.text_color(Token::Warn.color(m));
    }
    let info = column()
        .flex_1()
        .gap(px(3.0))
        .child(title)
        .child(note(m).line_height(px(18.0)).child(text(st(l, "settings.repairHint"))))
        .child(summary_note);
    let anchor = page.anchor_for("settings.skillHealth");
    let mut group = card(m)
        .children(anchor.into_iter().collect::<Vec<_>>())
        .border_color(Token::WarnBorder.color(m))
        .child(
            row()
                .items_start()
                .flex_wrap()
                .gap(px(12.0))
                .px(px(18.0))
                .py(px(15.0))
                .test_id("storage-health-heading")
                .child(
                    view()
                        .flex()
                        .items_start()
                        .gap(px(12.0))
                        .flex_1()
                        .min_w(px(220.0))
                        .child(controls::tool_icon("stethoscope", StatusTone::Warn, m))
                        .child(info),
                )
                .child(
                    view()
                        .flex()
                        .gap(px(6.0))
                        .flex_shrink_0()
                        .child(operation_button(page, cx, "storage-repair-preview", "settings.repairPreview", Operation::RepairPreview))
                        .child(operation_button(page, cx, "storage-repair", "settings.repairAll", Operation::Repair)),
                ),
        );
    if !data.intake.is_empty() {
        let mut lines = column().gap(px(6.0));
        for (index, item) in data.intake.iter().take(8).enumerate() {
            let key = match item.kind.as_str() {
                "adopt" => "settings.intakeAdopt",
                "relink" => "settings.intakeRelink",
                "conflict" => "settings.intakeConflict",
                "excluded" => "settings.intakeExcluded",
                "foreign" => "settings.intakeForeign",
                _ => "settings.intakeOccupied",
            };
            lines = lines.child(
                row()
                    .test_id(&format!("storage-intake-row-{index}"))
                    .flex_wrap()
                    .py(px(2.0))
                    .child(crate::chrome::agent_rail::sized_badge(
                        &item.agent_id,
                        &item.agent_id,
                        None,
                        m,
                        22.0,
                    ))
                    .child(note(m).font_weight(FontWeight::MEDIUM).child(text(item.agent_id.clone())))
                    .child(
                        view()
                            .test_id(&format!("storage-intake-name-{index}"))
                            .label(item.skill.clone())
                            .max_w(relative(0.6))
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .font_family(MONO_FONT)
                            .tooltip(crate::chrome::tip(item.skill.clone()))
                            .child(text(item.skill.clone()).truncate()),
                    )
                    .child(
                        note(m)
                            .min_w(px(120.0))
                            .flex_1()
                            .child(text(format!("— {}", st(l, key)))),
                    ),
            );
        }
        let mut body = drawer(m)
            .rounded_bl(px(15.0))
            .rounded_br(px(15.0))
            .child(note(m).line_height(px(18.0)).child(text(st(l, "settings.intakeHint"))))
            .child(lines);
        if data.intake.len() > 8 {
            body = body.child(note(m).child(text(stf(
                l,
                "settings.intakeMore",
                &[("count", &(data.intake.len() - 8).to_string())],
            ))));
        }
        let mut buttons = row().gap(px(6.0)).child(operation_button(
            page,
            cx,
            "storage-intake-preview",
            "settings.intakePreview",
            Operation::IntakePreview,
        ));
        if n > 0 {
            buttons = buttons.child(operation_button(
                page,
                cx,
                "storage-intake",
                "settings.intakeApply",
                Operation::Intake,
            ));
        }
        group = group.child(body.child(buttons.test_id("storage-intake-actions")));
    }
    group.into_element()
}

pub(super) fn directories(page: &SettingsPage, d: &StorageOverviewDto, cx: &PageCx) -> AnyElement {
    let m = mode();
    let l = page.locale;
    let mut group = controls::preference_group(page, "settings.group.storageDirectories", m);
    let count = |key: &str, n: f64| stf(l, key, &[("count", &n.to_string())]);
    let mut hub = format!(
        "{} · {}",
        fmt_bytes(d.hub_bytes),
        count("settings.storageHubCount", d.hub_count)
    );
    if d.broken_count > 0.0 {
        hub.push_str(&format!(
            " · ({})",
            count("settings.healthBroken", d.broken_count)
        ));
    }
    let empty = || st(l, "settings.storageEmpty");
    let mut cache = if d.cache_count > 0.0 {
        format!(
            "{} · {}",
            fmt_bytes(d.cache_bytes),
            count("settings.cacheRepos", d.cache_count)
        )
    } else {
        empty()
    };
    if d.cache_count > 0.0 && d.cache_unused_count > 0.0 {
        cache.push_str(&format!(
            " · {} · ({})",
            count("settings.cacheUnused", d.cache_unused_count),
            fmt_bytes(d.cache_unused_bytes)
        ));
    }
    let local = if d.local_count > 0.0 {
        format!(
            "{} · {}",
            fmt_bytes(d.local_bytes),
            count("settings.storageLocalCount", d.local_count)
        )
    } else {
        empty()
    };
    let history = if d.history_count > 0.0 {
        count("settings.storageHistoryCount", d.history_count)
    } else {
        empty()
    };
    let rows = [
        (
            "hub",
            "settings.storageHub",
            "database",
            StatusTone::Accent,
            d.hub_path.clone(),
            hub,
            Some(DeleteTarget::Hub),
        ),
        (
            "cache",
            "settings.repoCache",
            "folderGit2",
            StatusTone::Amber,
            d.cache_path.clone(),
            cache,
            Some(DeleteTarget::Cache),
        ),
        (
            "local",
            "settings.storageLocal",
            "folderOpen",
            StatusTone::Cyan,
            d.local_path.clone(),
            local,
            None,
        ),
        (
            "config",
            "settings.storageConfig",
            "sliders",
            StatusTone::Neutral,
            d.config_path.clone(),
            fmt_bytes(d.config_bytes),
            None,
        ),
        (
            "history",
            "settings.storageHistory",
            "fileClock",
            StatusTone::Ok,
            if d.skills_data_path.is_empty() {
                d.config_path.clone()
            } else {
                d.skills_data_path.clone()
            },
            history,
            None,
        ),
    ];
    for (folder, key, glyph, tone, path, desc, target) in rows {
        let source = if matches!(folder, "history" | "config") {
            "settings.storageSourceData"
        } else {
            "settings.storageSourceHub"
        };
        let highlight = match folder {
            "hub" => d.broken_count > 0.0,
            "cache" => d.cache_unused_count > 0.0,
            "history" => d.history_count > 0.0,
            _ => false,
        };
        let label = st(l, key);
        let mut detail = note(m)
            .test_id(&format!("storage-detail-{folder}"))
            .label(desc.clone())
            .font_family(MONO_FONT)
            .line_height(px(if folder == "config" { 13.5 } else { 16.0 }))
            .tooltip(crate::chrome::tip(desc.clone()));
        if highlight {
            detail = detail.text_color(Token::Warn.color(m));
        }
        let info = column()
            .flex_1()
            .min_w(px(0.0))
            .gap(px(3.0))
            .child(
                row()
                    .child(
                        view()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .child(text(label.clone())),
                    )
                    .child(controls::status_pill(
                        m,
                        StatusTone::Neutral,
                        st(l, source),
                        None,
                        false,
                    )),
            )
            .child(detail.child(text(desc).truncate()));
        let mut line = row().test_id(&format!("storage-folder-{folder}"))
            .py(px(14.0))
            .px(px(18.0))
            .gap(px(12.0))
            .child(controls::tool_icon(glyph, tone, m))
            .child(info);
        if folder != "hub" {
            line = line
                .border_t_1()
                .border_color(Token::BorderSoft.color(m));
        }
        let mut controls_row = view().flex().items_center().gap(px(6.0)).flex_shrink_0();
        if let Some(target) = target {
            let action = st(
                l,
                if target == DeleteTarget::Hub {
                    "common.uninstall"
                } else {
                    "common.delete"
                },
            );
            let title = format!("{} · {}", action, st(l, key));
            let busy = page.state.storage_busy.is_some();
            let spinning =
                page.state.storage_busy.as_deref() == Some(format!("storage-del-{folder}").as_str());
            let mut del = view()
                .test_id(&format!("storage-del-{folder}"))
                .role(AccessibilityRole::Button)
                .label(title.clone())
                .tooltip(crate::chrome::tip(title.clone()))
                .flex()
                .items_center()
                .justify_center()
                .size(px(30.0))
                .rounded(px(8.0))
                .child(if spinning {
                    crate::icons::spin(
                        format!("storage-spin-{folder}"),
                        "loader",
                        14.0,
                        Token::Danger.color(m),
                    )
                } else {
                    crate::icons::icon("trash", 14.0, Token::FgMuted.color(m))
                });
            if busy {
                del = del.opacity(0.55);
            } else {
                del = del
                    .cursor_pointer()
                    .hover(move |s| s.bg(Token::PanelHover.color(m)))
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        if page.state.storage_busy.is_some() {
                            return;
                        }
                        if target == DeleteTarget::Hub {
                            page.preview_uninstall(cx);
                            return;
                        }
                        let body = st(l, "settings.confirmForceDelete");
                        crate::dialog::Confirm {
                            title: title.clone(),
                            body,
                            ok: action.clone(),
                        }
                        .open(cx, move |page, cx| {
                            page.request_storage(Operation::DeleteCaches, cx)
                        });
                    }));
            }
            controls_row = controls_row.child(del);
        }
        let open = crate::toolbar::keyboard_target(
            view().test_id(&format!("storage-open-{folder}")),
            m,
        )
        .role(AccessibilityRole::Button)
        .label(format!("{} · {label}", st(l, "settings.backupsOpenFolder")))
        .flex()
        .items_center()
        .justify_center()
        .size(px(30.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(Token::BorderSoft.color(m))
        .bg(Token::Well.color(m))
        .cursor_pointer()
        .hover(move |s| {
            s.bg(Token::PanelHover.color(m))
                .border_color(Token::Border.color(m))
        })
        .tooltip(crate::chrome::tip(path.clone()))
        .child(crate::icons::icon("folderOpen", 14.0, Token::FgMuted.color(m)))
        .on_press(cx.listener(move |page, _cx, _event: &PressEvent| {
            actions::open_storage_folder(page, folder);
        }));
        group = group.child(line.child(controls_row.child(open)));
    }
    group.into_element()
}

pub(super) fn backups(page: &SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let l = page.locale;
    let entries = &page.state.storage_backups;
    let busy = page.state.storage_busy.is_some();
    let unavailable = page.state.backup_error.is_some();
    let disabled = busy || unavailable;
    let caption = format!(
        "{} · {}",
        entries.len(),
        fmt_bytes(entries.iter().map(|e| e.size_bytes).sum())
    );
    let anchor = page.anchor_for("settings.backupsTitle");
    let mut group = card(m)
        .children(anchor.into_iter().collect::<Vec<_>>())
        .child(
            row()
                .rounded_tl(px(15.0))
                .rounded_tr(px(15.0))
                .px(px(18.0))
                .py(px(11.0))
                .bg(Token::Well.color(m))
                .border_b_1()
                .border_color(Token::BorderSoft.color(m))
                .child(
                    view()
                        .flex_1()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text(st(l, "settings.backupsTitle"))),
                )
                .child(
                    controls::status_pill(
                        m,
                        if entries.is_empty() {
                            StatusTone::Neutral
                        } else {
                            StatusTone::Accent
                        },
                        caption.clone(),
                        None,
                        true,
                    )
                    .test_id("storage-backups-count")
                    .label(caption),
                )
                .child((!unavailable || !entries.is_empty()).then(|| {
                    let mut clear = storage_button(
                        page,
                        cx,
                        "storage-backups-clear",
                        "settings.backupsClearAll",
                        StatusTone::Danger,
                        Some("trash"),
                        disabled,
                    );
                    if disabled {
                        clear = clear.opacity(0.6);
                    } else {
                        clear = clear.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                            if page.state.storage_busy.is_some() {
                                return;
                            }
                            let entries = &page.state.storage_backups;
                            let ids = entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
                            let size = fmt_bytes(entries.iter().map(|b| b.size_bytes).sum());
                            crate::dialog::Confirm {
                                title: st(l, "settings.backupsClearConfirmTitle"),
                                body: stf(
                                    l,
                                    "settings.backupsClearConfirmDesc",
                                    &[("count", &ids.len().to_string()), ("size", &size)],
                                ),
                                ok: st(l, "settings.backupsClearConfirmBtn"),
                            }
                            .open(cx, move |page, cx| {
                                page.request_storage(Operation::ClearBackups(ids), cx)
                            });
                        }));
                    }
                    clear
                }))
                .test_id("storage-backups-header"),
        )
        .child(
            note(m)
                .px(px(18.0))
                .py(px(10.0))
                .line_height(px(13.0))
                .border_b_1()
                .border_color(Token::BorderSoft.color(m))
                .bg(Token::Well.color(m))
                .child(text(st(l, "settings.backupsSubtitle"))),
        );
    if let Some(error) = &page.state.backup_error {
        let label = stf(l, "settings.backupsReadFailed", &[("error", error)]);
        let mut retry = storage_button(
            page,
            cx,
            "storage-backups-retry",
            "common.retry",
            StatusTone::Neutral,
            Some("refresh"),
            busy,
        );
        if !busy {
            retry = retry.on_press(cx.listener(|page, cx, _event: &PressEvent| page.retry_backups(cx)));
        }
        group = group.child(
            row()
                .test_id("storage-backups-error")
                .role(AccessibilityRole::Alert)
                .label(label.clone())
                .px(px(18.0))
                .py(px(12.0))
                .child(
                    note(m)
                        .flex_1()
                        .min_w(px(0.0))
                        .number_of_lines(3)
                        .text_color(Token::DangerFg.color(m))
                        .tooltip(crate::chrome::tip(label.clone()))
                        .child(text(label)),
                )
                .child(retry),
        );
    } else if entries.is_empty() {
        group = group.child(
            note(m)
                .test_id("storage-backups-empty")
                .px(px(18.0))
                .py(px(16.0))
                .child(text(st(l, "settings.backupsEmpty"))),
        );
    }
    for (index, entry) in entries.iter().enumerate() {
        let slug = crate::pages::settings::managed_skills_state::slug(&entry.id);
        let reveal = entry.id.clone();
        let restore = entry.id.clone();
        let (reason, tone) = match entry.reason {
            BackupReason::Uninstall => ("settings.backupReasonUninstall", StatusTone::Neutral),
            BackupReason::UpdateOverwrite => ("settings.backupReasonUpdate", StatusTone::Info),
            BackupReason::CopyConflict => ("settings.backupReasonCopyConflict", StatusTone::Warn),
        };
        let mut title = row().gap(px(6.0)).flex_wrap().child(
            view()
                .test_id(&format!("backup-name-{slug}"))
                .label(entry.skill_name.clone())
                .min_w(px(0.0))
                .max_w(relative(1.0))
                .tooltip(crate::chrome::tip(entry.skill_name.clone()))
                .child(text(entry.skill_name.clone()).truncate()),
        );
        if let Some(called) = entry
            .called
            .as_deref()
            .filter(|s| !s.is_empty() && *s != entry.skill_name)
        {
            let label = stf(l, "settings.backupFromCalled", &[("called", called)]);
            title = title.child(
                view()
                    .test_id(&format!("backup-called-{slug}"))
                    .label(label.clone())
                    .rounded(px(7.0))
                    .px(px(7.0))
                    .h(px(22.0))
                    .flex()
                    .items_center()
                    .border_1()
                    .border_color(Token::InfoBorder.color(m))
                    .bg(Token::InfoBg.color(m))
                    .text_color(Token::Info.color(m))
                    .text_size(px(10.0))
                    .max_w(relative(1.0))
                    .tooltip(crate::chrome::tip(label.clone()))
                    .child(
                        view()
                            .min_w(px(0.0))
                            .child(text(label).truncate()),
                    ),
            );
        }
        let label = st(l, reason);
        title = title.child(
            controls::status_pill(m, tone, label.clone(), None, false)
                .test_id(&format!("backup-reason-{slug}"))
                .label(label),
        );
        let value = || {
            note(m)
                .font_family(MONO_FONT)
                .text_size(px(10.0))
                .line_height(px(13.0))
        };
        let mut meta = row()
            .gap(px(10.0))
            .flex_wrap()
            .child(value().child(text(entry.created_at.clone())))
            .child(value().child(text(fmt_bytes(entry.size_bytes))));
        if let Some(source) = entry.source.as_ref().filter(|s| !s.is_empty()) {
            meta = meta.child(
                note(m)
                    .test_id(&format!("backup-source-{slug}"))
                    .text_size(px(10.0))
                    .line_height(px(13.0))
                    .max_w(relative(1.0))
                    .tooltip(crate::chrome::tip(source.clone()))
                    .child(text(source.clone()).truncate()),
            );
        }
        let restore_button = {
            let mut button = storage_button(
                page,
                cx,
                &format!("backup-restore-{slug}"),
                "settings.backupsRestore",
                StatusTone::Neutral,
                Some("rotateCcw"),
                disabled,
            );
            if !disabled {
                button = button.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.request_storage(Operation::Restore(restore.clone()), cx)
                }));
            }
            button
        };
        let reveal_button = storage_button(
            page,
            cx,
            &format!("backup-reveal-{slug}"),
            "settings.backupsOpenFolder",
            StatusTone::Neutral,
            Some("folderOpen"),
            false,
        )
        .bg(Token::Well.color(m))
        .border_color(Token::BorderSoft.color(m))
        .text_color(Token::FgMuted.color(m))
        .on_press(cx.listener(move |page, _cx, _event: &PressEvent| {
            actions::reveal_backup(page, &reveal);
        }));
        let controls = view()
            .flex()
            .items_center()
            .gap(px(6.0))
            .flex_shrink_0()
            .child(reveal_button)
            .child(restore_button);
        let mut row = row()
            .test_id(&format!("backup-row-{slug}"))
            .px(px(18.0))
            .py(px(12.0))
            .flex_wrap()
            .gap(px(10.0))
            .justify_between()
            .child(column().flex_1().min_w(px(220.0)).child(title).child(meta))
            .child(controls);
        if index > 0 {
            row = row
                .border_t_1()
                .border_color(Token::BorderSoft.color(m));
        }
        group = group.child(row);
    }
    group.into_element()
}
