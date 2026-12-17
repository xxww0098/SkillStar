//! Run maintenance in the background and load the resulting overview once.
use super::*;
use crate::events::{ToastTone, toast};
use crate::i18n::{Locale, t, tf};
use crate::pages::settings::{
    settings_strings::{st, stf},
    storage_state::{BackupEntryDto, RepairApplyDto, fmt_bytes},
};
fn force_delete_hub_status(
    locale: crate::i18n::Locale,
    report: &crate::pages::settings::storage_state::ForceDeleteReportDto,
) -> String {
    let count = report.removed.len().to_string();
    if !report.failed.is_empty() {
        i18n::tf(
            locale,
            "settings.forceDeleteHubPartial",
            &[
                ("count", &count),
                ("failed", &report.failed.len().to_string()),
            ],
        )
    } else if report.removed.is_empty() && report.kept.is_empty() {
        i18n::t(locale, "settings.forceDeleteHubEmpty").to_string()
    } else if !report.kept.is_empty() {
        i18n::tf(
            locale,
            "settings.forceDeleteHubKept",
            &[("count", &count), ("kept", &report.kept.len().to_string())],
        )
    } else {
        i18n::tf(locale, "settings.forceDeleteHubDone", &[("count", &count)])
    }
}

#[derive(Clone)]
pub(crate) enum Operation {
    Load,
    Clean,
    RepairPreview,
    Repair,
    IntakePreview,
    Intake,
    Uninstall(Vec<String>),
    DeleteCaches,
    Restore(String),
    ClearBackups(Vec<String>),
}

fn applied(locale: Locale, report: RepairApplyDto, prefix: &str) -> String {
    let suffix = if !report.failed.is_empty() {
        "Partial"
    } else if report.applied == 0 {
        "None"
    } else {
        "Done"
    };
    tf(
        locale,
        &format!("settings.{prefix}{suffix}"),
        &[
            ("count", &report.applied.to_string()),
            ("details", &report.failed.join("\n")),
        ],
    )
}

impl Operation {
    pub(super) fn id(&self) -> String {
        match self {
            Self::Load => "storage-load".into(),
            Self::Clean => "storage-clean".into(),
            Self::RepairPreview => "storage-repair-preview".into(),
            Self::Repair => "storage-repair".into(),
            Self::IntakePreview => "storage-intake-preview".into(),
            Self::Intake => "storage-intake".into(),
            Self::Uninstall(_) => "storage-del-hub".into(),
            Self::DeleteCaches => "storage-del-cache".into(),
            Self::Restore(id) => format!(
                "backup-restore-{}",
                crate::pages::settings::managed_skills_state::slug(id)
            ),
            Self::ClearBackups(_) => "storage-backups-clear".into(),
        }
    }

    fn execute(&self, b: &dyn SettingsBridge, l: Locale) -> Result<Option<String>, String> {
        let status = match self {
            Self::Load => return Ok(None),
            Self::Clean => {
                let cleaned = b.clear_all_caches()?;
                let total = cleaned.repos_removed + cleaned.history_cleared;
                if total == 0 {
                    t(l, "settings.cacheEmpty").to_owned()
                } else {
                    tf(
                        l,
                        "settings.cacheCleanDone",
                        &[("count", &total.to_string())],
                    )
                }
            }
            Self::RepairPreview => {
                let preview = b.preview_skill_repair()?;
                let details = preview
                    .steps
                    .iter()
                    .chain(&preview.untouched)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n");
                tf(
                    l,
                    "settings.repairPreviewBody",
                    &[
                        ("issues", &preview.issues.to_string()),
                        ("steps", &preview.steps.len().to_string()),
                        ("untouched", &preview.untouched.len().to_string()),
                        ("details", &details),
                    ],
                )
            }
            Self::IntakePreview => {
                let preview = b.preview_agent_intake()?;
                let details = preview
                    .steps
                    .iter()
                    .chain(&preview.reported)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n");
                tf(
                    l,
                    "settings.intakePreviewBody",
                    &[
                        ("steps", &preview.would_apply.to_string()),
                        ("reported", &preview.reported.len().to_string()),
                        ("details", &details),
                    ],
                )
            }
            Self::Repair => applied(l, b.apply_skill_repair()?, "repair"),
            Self::Intake => applied(l, b.apply_agent_intake()?, "intake"),
            Self::Uninstall(names) => {
                let Some(report) = b.uninstall_previewed_skills(names.clone())? else {
                    return Err(st(l, "settings.uninstallListChanged"));
                };
                force_delete_hub_status(l, &report)
            }
            Self::DeleteCaches => match b.force_delete_repo_caches()? {
                0 => t(l, "settings.forceDeleteCacheEmpty").to_owned(),
                n => tf(
                    l,
                    "settings.forceDeleteCacheDone",
                    &[("count", &n.to_string())],
                ),
            },
            Self::Restore(id) => {
                let name = b.restore_backup(id)?;
                stf(
                    l,
                    "settings.backupsRestored",
                    &[("name", if name.is_empty() { id } else { &name })],
                )
            }
            Self::ClearBackups(ids) => {
                if !b.list_backups()?.iter().map(|b| &b.id).eq(ids.iter()) {
                    return Err(st(l, "settings.backupsClearFailed"));
                }
                let report = b.clear_all_backups()?;
                stf(
                    l,
                    "settings.backupsCleared",
                    &[
                        ("count", &report.removed_count.to_string()),
                        ("size", &fmt_bytes(report.freed_bytes as f64)),
                    ],
                )
            }
        };
        Ok(Some(status))
    }

    fn failure(&self, l: Locale, error: &str) -> String {
        let key = match self {
            Self::Clean => "settings.cacheCleanFailed",
            Self::Repair | Self::RepairPreview => "settings.repairFailed",
            Self::Intake | Self::IntakePreview => "settings.intakeFailed",
            Self::DeleteCaches | Self::Uninstall(_) => "settings.forceDeleteFailed",
            Self::Restore(_) => "settings.backupsRestoreFailed",
            Self::ClearBackups(_) => "settings.backupsClearFailed",
            Self::Load => "settings.storageNoData",
        };
        let msg = stf(l, key, &[("error", error)]);
        if matches!(self, Self::Restore(_) | Self::ClearBackups(_)) {
            if msg != error {
                eprintln!("{msg} · {error}");
            }
            return msg;
        }
        if msg.contains(error) {
            msg
        } else {
            format!("{msg} · {error}")
        }
    }
}

impl SettingsPage {
    pub(crate) fn cancel_storage_preview(&mut self) {
        if self.storage_preview.take().is_some() {
            self.state.storage_busy = None;
        }
    }

    pub(in crate::pages::settings) fn preview_uninstall(
        &mut self,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        if self.state.storage_busy.is_some() {
            return;
        }
        self.state.storage_status = None;
        let Some(worker) = bridge.worker() else {
            self.show_uninstall_preview(bridge.preview_force_delete_installed_skills(), window, cx);
            return;
        };
        self.state.storage_busy = Some("storage-del-hub".into());
        let task = cx
            .background_executor()
            .spawn(async move { worker.preview_force_delete_installed_skills() });
        self.storage_preview = Some(cx.spawn_in(window, async move |page, cx| {
            let result = task.await;
            // Closing the window discards its pending read-only preview.
            page.update_in(cx, |page, window, cx| {
                page.show_uninstall_preview(result, window, cx)
            })
            .ok();
        }));
        cx.notify();
    }

    fn show_uninstall_preview(
        &mut self,
        result: Result<Vec<String>, String>,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        self.cancel_storage_preview();
        let l = self.locale;
        match result {
            Ok(names) if !names.is_empty() => {
                let action = st(l, "common.uninstall");
                crate::dialog::Confirm {
                    title: format!("{} · {}", action, st(l, "settings.storageHub")),
                    body: stf(
                        l,
                        "settings.confirmForceDeleteHub",
                        &[("names", &names.join(&st(l, "settings.skillNameSeparator")))],
                    ),
                    ok: action,
                }
                .open(l, self.mode, window, cx, move |page, cx| {
                    page.request_storage(Operation::Uninstall(names), cx)
                });
            }
            Ok(_) => self.state.storage_status = Some(st(l, "settings.forceDeleteHubEmpty")),
            Err(error) => {
                self.state.storage_status =
                    Some(format!("{} · {error}", st(l, "settings.forceDeleteFailed")))
            }
        }
        cx.notify();
    }

    fn apply_backup_list(&mut self, result: Result<Vec<BackupEntryDto>, String>) {
        match result {
            Ok(entries) => {
                self.state.storage_backups = entries;
                self.state.backup_error = None;
            }
            Err(error) => self.state.backup_error = Some(error),
        }
    }

    pub(in crate::pages::settings) fn retry_backups(&mut self, cx: &mut Context<Self>) {
        if self.state.storage_busy.is_some() || self.bridge.is_none() {
            return;
        }
        self.state.storage_busy = Some("storage-backups-retry".into());
        self.file_job(
            cx,
            |b| b.list_backups(),
            |page, result, _| {
                page.state.storage_busy = None;
                page.apply_backup_list(result);
            },
        );
    }

    pub(crate) fn request_storage(&mut self, op: Operation, cx: &mut Context<Self>) {
        if self.state.storage_busy.is_some() || self.bridge.is_none() {
            return;
        }
        let locale = self.locale;
        let backup = matches!(op, Operation::Restore(_) | Operation::ClearBackups(_));
        let refresh = !matches!(op, Operation::RepairPreview | Operation::IntakePreview);
        let changed = matches!(
            op,
            Operation::Repair | Operation::Intake | Operation::Restore(_) | Operation::Uninstall(_)
        );
        self.state.storage_requested = true;
        self.state.storage_busy = Some(op.id());
        self.state.storage_loading = matches!(op, Operation::Load);
        if !backup {
            self.state.storage_status = None;
        }
        let run = op.clone();
        self.file_job(
            cx,
            move |bridge| {
                let result = run.execute(bridge, locale);
                let snapshot = refresh.then(|| (bridge.storage_overview(), bridge.list_backups()));
                Ok((result, snapshot))
            },
            move |page, result, _| {
                page.state.storage_busy = None;
                page.state.storage_loading = false;
                let (result, snapshot) = match result {
                    Ok(pair) => pair,
                    Err(error) => (Err(error), None),
                };
                let mut messages = Vec::new();
                match result {
                    Ok(message) => {
                        // 清空已确认成功时，即使随后重读失败也不能显示已删除的行。
                        if matches!(op, Operation::ClearBackups(_)) {
                            page.state.storage_backups.clear();
                        }
                        if changed {
                            page.agent_revision = page.agent_revision.wrapping_add(1);
                        }
                        if let Some(message) = message {
                            if backup {
                                toast(message, ToastTone::Success);
                            } else {
                                messages.push(message);
                            }
                        }
                    }
                    Err(error) if backup => {
                        toast(op.failure(page.locale, &error), ToastTone::Error);
                    }
                    Err(error) => messages.push(op.failure(page.locale, &error)),
                }
                if let Some((overview, backups)) = snapshot {
                    match overview {
                        Ok(data) => page.state.storage = Some(data),
                        Err(error) if backup => toast(
                            Operation::Load.failure(page.locale, &error),
                            ToastTone::Error,
                        ),
                        Err(error) => messages.push(Operation::Load.failure(page.locale, &error)),
                    }
                    page.apply_backup_list(backups);
                }
                if !messages.is_empty() {
                    page.state.storage_status = Some(messages.join("\n"));
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repair_and_intake_keep_partial_details_even_when_no_step_succeeded() {
        for locale in [Locale::ZhCn, Locale::En] {
            for prefix in ["repair", "intake"] {
                let report = |count, failed| {
                    applied(
                        locale,
                        RepairApplyDto {
                            applied: count,
                            failed,
                        },
                        prefix,
                    )
                };
                assert_eq!(
                    report(0, vec![]),
                    t(locale, &format!("settings.{prefix}None"))
                );
                let done = report(5, vec![]);
                assert!(done.contains('5') && !done.contains("{{"));
                for count in [0, 2] {
                    let partial = report(count, vec!["a".into(), "b".into()]);
                    assert!(partial.contains(&count.to_string()));
                    assert!(partial.ends_with("a\nb"));
                }
            }
        }
    }
}
