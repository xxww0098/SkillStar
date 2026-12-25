//! CreateGroupDialog 状态。
//!
//! 对位：name / desc / filter / icon / emojiOpen / members / all / existingNames /
//! busy / error 的同步状态，以及 duplicate / filtered / createEnabled /
//! isAllMarked / toggle / toggleAll / pickEmoji / create 的状态机。

use std::collections::HashSet;

use crate::pages::skill_cards::create_group_logic::{
    DeckDraft, DeckSkillRow, all_marked, can_create, commit_members, filter_rows,
    is_duplicate_name, toggle_all, toggle_member,
};

/// `bridge.commitDeck` 的参数（`editingId` 为 None 即新建）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommitPayload {
    pub editing_id: Option<String>,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub members: Vec<String>,
}

/// CreateGroupDialog 的同步状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreateGroupState {
    pub editing_id: Option<String>,
    pub name: String,
    pub description: String,
    pub filter: String,
    pub icon: String,
    pub emoji_open: bool,
    pub members: Vec<String>,
    pub all: Vec<DeckSkillRow>,
    pub existing_names: Vec<String>,
    pub busy: bool,
    pub error: Option<String>,
}

impl Default for CreateGroupState {
    fn default() -> Self {
        Self {
            editing_id: None,
            name: String::new(),
            description: String::new(),
            filter: String::new(),
            icon: "💻".into(),
            emoji_open: false,
            members: Vec::new(),
            all: Vec::new(),
            existing_names: Vec::new(),
            busy: false,
            error: None,
        }
    }
}

impl CreateGroupState {
    /// `CreateGroupDialog` 的初值：编辑态预填（name/desc/icon/skills），否则
    /// seed / initialMembers。编辑态优先（TS 的 `editing?.x ?? seed`）。
    pub fn new(
        seed: Option<&str>,
        initial_members: Option<&[String]>,
        editing: Option<&DeckDraft>,
    ) -> Self {
        let mut state = Self::default();
        if let Some(draft) = editing {
            state.editing_id = Some(draft.id.clone());
            state.name = draft.name.clone();
            state.description = draft.description.clone();
            state.icon = draft.icon.clone();
            state.members = draft.skills.clone();
        } else {
            state.name = seed.unwrap_or("").to_string();
            state.members = initial_members.unwrap_or(&[]).to_vec();
        }
        state
    }

    /// `duplicate` computed。
    pub fn duplicate(&self) -> bool {
        is_duplicate_name(&self.name, &self.existing_names)
    }

    /// `filtered` computed（filterRows(all, filter)）。
    pub fn filtered(&self) -> Vec<DeckSkillRow> {
        filter_rows(&self.all, &self.filter)
    }

    /// `createEnabled` computed。
    pub fn create_enabled(&self) -> bool {
        can_create(&self.name, &self.members, self.duplicate(), self.busy)
    }

    /// `installedSet` computed。
    pub fn installed_set(&self) -> HashSet<String> {
        self.all.iter().map(|row| row.name.clone()).collect()
    }

    /// `isAllMarked` computed。
    pub fn is_all_marked(&self) -> bool {
        all_marked(&self.filtered(), &self.members)
    }

    /// 成员行点击：busy 时吞掉，否则 toggleMember。
    pub fn toggle(&mut self, skill: &str) {
        if self.busy {
            return;
        }
        self.members = toggle_member(&self.members, skill);
    }

    /// 全选 / 取消全选（`pack-select-all`）：只作用于当前筛选结果。
    pub fn toggle_all(&mut self) {
        if self.busy {
            return;
        }
        let marked = self.is_all_marked();
        let filtered = self.filtered();
        self.members = toggle_all(&filtered, &self.members, marked);
    }

    /// `pickEmoji`：设 icon 并收起 emoji 网格。
    pub fn pick_emoji(&mut self, emoji: &str) {
        self.icon = emoji.to_string();
        self.emoji_open = false;
    }

    /// `create` 的门 + 提交载荷：不可创建时 None（不置 busy）。
    /// 可创建时置 busy、清 error、收 emoji 网格，返回 trim + 字典序成员的载荷。
    pub fn begin_submit(&mut self) -> Option<CommitPayload> {
        if !self.create_enabled() {
            return None;
        }
        self.busy = true;
        self.error = None;
        self.emoji_open = false;
        Some(CommitPayload {
            editing_id: self.editing_id.clone(),
            name: self.name.trim().to_string(),
            description: self.description.trim().to_string(),
            icon: self.icon.clone(),
            members: commit_members(&self.members),
        })
    }

    /// 提交成功：busy 落回 false（TS 的 then 段）。
    #[allow(dead_code, reason = "成功路径直接关弹窗（Kit 的 submit 分支同款），Kit 里也没有调用方；TS 的 then 段 parity 原样搬来")]
    pub fn commit_ok(&mut self) {
        self.busy = false;
    }

    /// 提交失败：busy 落回 false，保留输入并记错误原因。
    pub fn commit_failed(&mut self, message: impl Into<String>) {
        self.busy = false;
        self.error = Some(message.into());
    }

    pub fn set_rows(&mut self, rows: Vec<DeckSkillRow>) {
        self.all = rows;
    }

    pub fn set_existing_names(&mut self, names: Vec<String>) {
        self.existing_names = names;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_prefers_the_editing_draft_over_seed_and_initial_members() {
        let draft = DeckDraft {
            id: "d1".into(),
            name: "Edit".into(),
            description: "desc".into(),
            icon: "🎨".into(),
            skills: vec!["b".into(), "a".into()],
        };
        let state = CreateGroupState::new(Some("seed"), Some(&["x".to_string()]), Some(&draft));
        assert_eq!(state.editing_id.as_deref(), Some("d1"));
        assert_eq!(state.name, "Edit");
        assert_eq!(state.icon, "🎨");
        assert_eq!(state.members, vec!["b".to_string(), "a".to_string()]);

        let fresh = CreateGroupState::new(Some("seed"), Some(&["x".to_string()]), None);
        assert_eq!(fresh.editing_id, None);
        assert_eq!(fresh.name, "seed");
        assert_eq!(fresh.icon, "💻");
        assert_eq!(fresh.members, vec!["x".to_string()]);
    }

    #[test]
    fn toggle_all_only_touches_the_filtered_scope_and_respects_busy() {
        let mut state = CreateGroupState::new(None, None, None);
        state.set_rows(vec![
            DeckSkillRow {
                name: "a".into(),
                description: "".into(),
            },
            DeckSkillRow {
                name: "b".into(),
                description: "".into(),
            },
        ]);
        state.toggle("a");
        assert_eq!(state.members, vec!["a".to_string()]);
        state.toggle_all();
        assert_eq!(state.members, vec!["a".to_string(), "b".to_string()]);
        state.busy = true;
        state.toggle("a");
        assert_eq!(state.members.len(), 2);
    }

    #[test]
    fn begin_submit_gates_on_create_enabled_and_returns_the_sorted_payload() {
        let mut state = CreateGroupState::new(None, None, None);
        state.set_existing_names(vec!["taken".into()]);
        state.name = "taken".into();
        assert!(state.begin_submit().is_none());
        state.name = " fresh ".into();
        state.description = "  d ".into();
        state.members = vec!["b".into(), "a".into()];
        let job = state.begin_submit().unwrap();
        assert!(state.busy);
        assert_eq!(
            job,
            CommitPayload {
                editing_id: None,
                name: "fresh".into(),
                description: "d".into(),
                icon: "💻".into(),
                members: vec!["a".into(), "b".into()]
            }
        );
        state.commit_failed("boom");
        assert!(!state.busy);
        assert_eq!(state.error.as_deref(), Some("boom"));
    }

    #[test]
    fn pick_emoji_sets_the_icon_and_closes_the_grid() {
        let mut state = CreateGroupState::new(None, None, None);
        state.emoji_open = true;
        state.pick_emoji("🚀");
        assert_eq!(state.icon, "🚀");
        assert!(!state.emoji_open);
    }

    #[test]
    fn installed_set_and_is_all_marked_follow_the_rows() {
        let mut state = CreateGroupState::new(None, None, None);
        state.set_rows(vec![DeckSkillRow {
            name: "a".into(),
            description: "".into(),
        }]);
        assert!(state.installed_set().contains("a"));
        assert!(!state.is_all_marked());
        state.members = vec!["a".into()];
        assert!(state.is_all_marked());
    }
}
