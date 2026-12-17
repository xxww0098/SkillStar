//! Keep the restore outcome visible even when reloading the snapshot fails.
use super::*;

pub fn open_backups(page: &mut McpPage) {
    page.state.modal = Some(McpModalKind::Backups);
    page.state.modal_info = None;
    page.state.modal_error = None;
    if let Some(bridge) = page.bridge.clone() {
        page.state.backups.clear();
        match bridge.list_backups(Some(40)) {
            Ok(entries) => page.state.backups = entries,
            Err(error) => page.state.modal_error = Some(error),
        }
    }
}

pub fn restore_backup(page: &mut McpPage, backup_id: &str) {
    let Some(bridge) = page.bridge.clone() else {
        return;
    };
    page.state.modal_info = None;
    page.state.modal_error = None;
    match bridge.restore_backup(backup_id) {
        Ok(result) => {
            let snapshot = bridge.snapshot();
            open_backups(page);
            page.state.modal_info = Some(ms(
                page.locale,
                if result.removed_new_file {
                    "backupsRemovedToast"
                } else {
                    "backupsRestoredToast"
                },
            ));
            match snapshot {
                Ok(snapshot) => apply_snapshot(page, snapshot),
                Err(error) => {
                    let message = match page.state.modal_error.take() {
                        Some(list_error) => format!("{error}\n{list_error}"),
                        None => error,
                    };
                    page.state.modal_error = Some(message);
                }
            }
        }
        Err(error) => page.state.modal_error = Some(error),
    }
}
