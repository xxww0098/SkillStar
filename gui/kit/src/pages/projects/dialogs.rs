//! 项目弹窗状态、文案和路径校验。渲染与异步提交在 dialog_view。

use crate::i18n::{self, Locale};
use crate::pages::projects::model::{CopyRecord, ProjectEntry};
use crate::pages::projects::state::ProjectsState;

/// 注册 / 更改路径共用一块路径表单（`openPathDialog` 的 kind）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathDialogKind {
    Register,
    Change,
}

impl PathDialogKind {
    pub fn title_key(self) -> &'static str {
        match self {
            PathDialogKind::Register => "projects.registerDialogTitle",
            PathDialogKind::Change => "projects.changePathTitle",
        }
    }

    pub fn ok_key(self) -> &'static str {
        match self {
            PathDialogKind::Register => "projects.registerProject",
            PathDialogKind::Change => "common.update",
        }
    }

    pub fn prompt_key(self) -> &'static str {
        match self {
            PathDialogKind::Register => "projects.chooseDir",
            PathDialogKind::Change => "projects.chooseNewDir",
        }
    }

    pub fn input_test_id(self) -> &'static str {
        match self {
            PathDialogKind::Register => "projects-path-input",
            PathDialogKind::Change => "project-change-path-input",
        }
    }

    pub fn error_test_id(self) -> &'static str {
        match self {
            PathDialogKind::Register => "projects-register-error",
            PathDialogKind::Change => "project-change-path-error",
        }
    }
}

/// `PathDialogState`：一次路径弹窗的全部本地状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathDialogState {
    pub kind: PathDialogKind,
    /// Target for `commit_update_path`（change 时是 entry 的名字；register 为 None）。
    pub target_name: Option<String>,
    pub input: String,
    pub error: Option<String>,
    pub running: bool,
}

impl PathDialogState {
    /// `onOk` 的同步校验：空串（trim 后）报 `projects.registerEmptyPath`。
    pub fn submit_error(&self, locale: Locale) -> Option<String> {
        if self.input.trim().is_empty() {
            Some(i18n::t(locale, "projects.registerEmptyPath").to_string())
        } else {
            None
        }
    }
}

/// `dialogs.rs open_path`：`mutation_blocked` 时不开；change 预填 entry.path。
pub fn open_path_dialog(
    state: &ProjectsState,
    kind: PathDialogKind,
    entry: Option<&ProjectEntry>,
) -> Option<PathDialogState> {
    if state.mutation_blocked() {
        return None;
    }
    let input = match (kind, entry) {
        (PathDialogKind::Change, Some(entry)) => entry.path.clone(),
        _ => String::new(),
    };
    Some(PathDialogState {
        kind,
        target_name: entry.map(|entry| entry.name.clone()),
        input,
        error: None,
        running: false,
    })
}

/// 注册项目（工具栏「注册项目」）。
pub fn open_register_dialog(state: &ProjectsState) -> Option<PathDialogState> {
    open_path_dialog(state, PathDialogKind::Register, None)
}

/// 更改路径（详情头「更改路径」）。
pub fn open_change_path_dialog(
    state: &ProjectsState,
    entry: &ProjectEntry,
) -> Option<PathDialogState> {
    open_path_dialog(state, PathDialogKind::Change, Some(entry))
}

/// `MutationDialogState`：无输入的确认弹窗本地状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MutationDialogState {
    pub error: Option<String>,
    pub running: bool,
}

/// `openRemoveDialog` 的开窗结果（破坏性确认）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoveDialogState {
    pub name: String,
    pub local: MutationDialogState,
}

pub fn open_remove_dialog(state: &ProjectsState, name: &str) -> Option<RemoveDialogState> {
    if state.mutation_blocked() {
        return None;
    }
    Some(RemoveDialogState {
        name: name.to_string(),
        local: MutationDialogState::default(),
    })
}

/// `openForgetCopyConfirm` 的入参快照（无门）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForgetCopyConfirm {
    pub project_name: String,
    pub relative_path: String,
    pub skill_name: String,
}

pub fn open_forget_copy_confirm(record: &CopyRecord) -> ForgetCopyConfirm {
    ForgetCopyConfirm {
        project_name: record.project_name.clone(),
        relative_path: record.relative_path.clone(),
        skill_name: record.skill_name.clone(),
    }
}

pub fn forget_copy_title(locale: Locale, skill_name: &str) -> String {
    i18n::tf(locale, "projects.forgetCopyTitle", &[("name", skill_name)])
}

pub fn forget_copy_body(locale: Locale, relative_path: &str, skill_name: &str) -> String {
    i18n::tf(
        locale,
        "projects.forgetCopyBody",
        &[("path", &format!("{relative_path}/{skill_name}"))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::projects::model::CopyStateTag;

    fn entry() -> ProjectEntry {
        ProjectEntry {
            name: "alpha".into(),
            path: "/w/alpha".into(),
            created_at: String::new(),
        }
    }

    #[test]
    fn path_dialog_kinds_map_to_the_right_keys_and_test_ids() {
        assert_eq!(
            PathDialogKind::Register.title_key(),
            "projects.registerDialogTitle"
        );
        assert_eq!(PathDialogKind::Change.ok_key(), "common.update");
        assert_eq!(PathDialogKind::Change.prompt_key(), "projects.chooseNewDir");
        assert_eq!(
            PathDialogKind::Register.input_test_id(),
            "projects-path-input"
        );
        assert_eq!(
            PathDialogKind::Change.error_test_id(),
            "project-change-path-error"
        );
    }

    #[test]
    fn open_path_dialog_prefills_change_and_gates_mutation_blocked() {
        let state = ProjectsState::default();
        let change = open_change_path_dialog(&state, &entry()).unwrap();
        assert_eq!(change.input, "/w/alpha");
        assert_eq!(change.target_name.as_deref(), Some("alpha"));
        assert_eq!(open_register_dialog(&state).unwrap().input, "");

        let blocked = ProjectsState {
            busy: true,
            ..Default::default()
        };
        assert!(open_register_dialog(&blocked).is_none());
        assert!(open_remove_dialog(&blocked, "alpha").is_none());
    }

    #[test]
    fn empty_path_input_reports_the_register_empty_path_error() {
        let mut dialog = open_register_dialog(&ProjectsState::default()).unwrap();
        assert!(dialog.submit_error(Locale::En).is_some());
        dialog.input = "   ".into();
        assert!(dialog.submit_error(Locale::En).is_some());
        dialog.input = "/w/beta".into();
        assert!(dialog.submit_error(Locale::En).is_none());
    }

    #[test]
    fn forget_copy_confirm_snapshots_the_record() {
        let record = CopyRecord {
            project_name: "alpha".into(),
            relative_path: ".agents/skills".into(),
            skill_name: "demo".into(),
            state: CopyStateTag::Stale,
            detail: None,
        };
        let confirm = open_forget_copy_confirm(&record);
        assert_eq!(confirm.skill_name, "demo");
        assert!(forget_copy_title(Locale::En, "demo").contains("demo"));
        assert!(
            forget_copy_body(Locale::En, ".agents/skills", "demo").contains(".agents/skills/demo")
        );
    }
}
