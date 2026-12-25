//! 配置备份弹窗的数据装填与恢复。恢复成功后即使重读快照失败，恢复结果也要可见
//! （错误合并进弹窗错误条）。

use super::*;

pub(crate) fn open_backups(page: &mut McpPage, cx: &PageCx) {
    page.state.modal = Some(McpModalKind::Backups);
    page.state.modal_info = None;
    page.state.modal_error = None;
    if page.bridge.is_none() {
        return;
    }
    page.dispatch(
        cx,
        |worker| worker.list_backups(Some(40)),
        move |page, result, _cx| match result {
            Ok(entries) => {
                // 弹窗可能已被用户关掉：只在没有别的弹窗时落数据。
                if page.state.modal == Some(McpModalKind::Backups) {
                    page.state.backups = entries;
                }
            }
            Err(error) => {
                if page.state.modal == Some(McpModalKind::Backups) {
                    page.state.modal_error = Some(error);
                }
            }
        },
    );
}

/// 一次后台任务把恢复、重读快照、重列备份做完，回来按 Kit 的次序落状态：
/// 先清反馈、填列表，再给恢复提示，最后快照失败才报错。
pub(crate) fn restore_backup(page: &mut McpPage, backup_id: &str, cx: &PageCx) {
    if page.bridge.is_none() {
        return;
    }
    let backup_id = backup_id.to_owned();
    page.dispatch(
        cx,
        move |worker| {
            let restored = worker.restore_backup(&backup_id)?;
            Ok(RestoreOutcome {
                restored,
                snapshot: worker.snapshot(),
                backups: worker.list_backups(Some(40)),
            })
        },
        |page, result, _cx| {
            // 只在备份弹窗还开着时落状态；关了就什么都不改。
            if page.state.modal != Some(McpModalKind::Backups) {
                return;
            }
            let Ok(outcome) = result else {
                // dispatch 的 work 不会失败到这一步（restore 的错在 outcome 里）。
                return;
            };
            page.state.modal_info = None;
            page.state.modal_error = None;
            match outcome.backups {
                Ok(entries) => page.state.backups = entries,
                Err(list_error) => page.state.modal_error = Some(list_error),
            }
            page.state.modal_info = Some(ms(
                page.locale,
                if outcome.restored.removed_new_file {
                    "backupsRemovedToast"
                } else {
                    "backupsRestoredToast"
                },
            ));
            match outcome.snapshot {
                Ok(snapshot) => apply_snapshot(page, snapshot),
                Err(error) => {
                    let message = match page.state.modal_error.take() {
                        Some(list_error) => format!("{error}\n{list_error}"),
                        None => error,
                    };
                    page.state.modal_error = Some(message);
                }
            }
        },
    );
}

/// 恢复一轮的后台结果。
struct RestoreOutcome {
    restored: crate::pages::mcp::types::BackupRestoreResult,
    snapshot: Result<LibrarySnapshot, String>,
    backups: Result<Vec<crate::pages::mcp::types::BackupEntry>, String>,
}
