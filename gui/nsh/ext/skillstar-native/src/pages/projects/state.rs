//! 项目编辑状态保留在窗口中，异步操作通过激活序号和副本检查序号核对结果。
use std::collections::BTreeMap;

use crate::pages::projects::bridge::SkillsListSnapshot;
use crate::pages::projects::model::{
    AgentProfileRecord, CopyRecord, CopyStatusSnapshot, DeployMode, PendingProjectSkillPlan,
    ProjectEntry, RegistrySnapshot, can_apply, filtered_projects, mutation_blocked, needs_deploy,
    pending_copy_count, visible_agents,
};

/// `ProjectsState` 的同步子集：字段与 `createProjectsState` 的信号一一对位。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectsState {
    pub projects: Vec<ProjectEntry>,
    pub profiles: Vec<AgentProfileRecord>,
    pub hub_skills: Vec<String>,
    pub selected: Option<ProjectEntry>,
    pub search_query: String,
    /// agentId → 选中的 skill 名（TS `Record<string, string[]>`）。
    pub agent_skills: BTreeMap<String, Vec<String>>,
    /// 相对路径 → 部署方式。
    pub deploy_modes: BTreeMap<String, DeployMode>,
    pub expanded_agent: Option<String>,
    pub dirty: bool,
    pub status_message: Option<String>,
    pub status_is_error: bool,
    pub detected_rules: Vec<String>,
    pub busy: bool,
    /// 第一次 refresh 落定前是 false。
    pub ready: bool,
    pub copy_records: Vec<CopyRecord>,
    pub copy_loading: bool,
    pub copy_error: Option<String>,
    /// 选中项目的未过期 MCP 计划。
    pub pending_plan: Option<PendingProjectSkillPlan>,
    pub plan_approving: bool,
    pub plan_error: Option<String>,
    /// 代际门：copyEpoch / planEpoch / activationToken。
    pub copy_epoch: u64,
    pub plan_epoch: u64,
    pub activation_token: u64,
}

impl ProjectsState {
    // ---- 派生读取 -------------------------

    pub fn visible_agents(&self) -> Vec<&AgentProfileRecord> {
        visible_agents(&self.profiles)
    }

    #[allow(dead_code, reason = "Kit 同形（Kit 的 pages/projects/state.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
    pub fn filtered_projects(&self) -> Vec<&ProjectEntry> {
        filtered_projects(&self.projects, &self.search_query)
    }

    pub fn pending_copy_count(&self) -> usize {
        pending_copy_count(&self.copy_records)
    }

    pub fn needs_deploy(&self) -> bool {
        needs_deploy(&self.copy_records)
    }

    pub fn can_apply(&self) -> bool {
        can_apply(self.dirty, &self.copy_records)
    }

    pub fn mutation_blocked(&self) -> bool {
        mutation_blocked(self.busy || self.plan_approving, self.dirty)
    }

    pub fn is_agent_expanded(&self, agent_id: &str) -> bool {
        self.expanded_agent.as_deref() == Some(agent_id)
    }

    /// 折叠头：点整行展开 / 收合。
    pub fn toggle_agent_expanded(&mut self, agent_id: &str) {
        if self.is_agent_expanded(agent_id) {
            self.expanded_agent = None;
        } else {
            self.expanded_agent = Some(agent_id.to_string());
        }
    }

    /// 未启用（不在表里）的 agent 是空表。
    pub fn assigned_skills(&self, agent_id: &str) -> &[String] {
        self.agent_skills
            .get(agent_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn assigned_count(&self, agent_id: &str) -> usize {
        self.assigned_skills(agent_id).len()
    }

    pub fn is_agent_enabled(&self, agent_id: &str) -> bool {
        self.agent_skills.contains_key(agent_id)
    }

    /// hub 里还没分给该 agent 的 skill。
    pub fn available_skills(&self, agent_id: &str) -> Vec<&str> {
        let assigned = self.assigned_skills(agent_id);
        self.hub_skills
            .iter()
            .filter(|name| !assigned.contains(name))
            .map(String::as_str)
            .collect()
    }

    /// 该 agent 的部署方式是 copy。
    pub fn is_copy_mode(&self, rel_path: &str) -> bool {
        self.deploy_modes.get(rel_path) == Some(&DeployMode::Copy)
    }

    /// 页脚：所有 agent 的 skill 总数。
    pub fn total_skill_count(&self) -> usize {
        self.agent_skills.values().map(Vec::len).sum()
    }

    /// 页脚：已启用 agent 数（agentSkills 的键数）。
    pub fn enabled_agent_count(&self) -> usize {
        self.agent_skills.len()
    }

    // ---- 桥回包的回填 -------

    /// `activate` 同步段：skillsList 回包后整组重置工作态
    /// （expandedAgent 默认第一个有 skill 的 agent）。
    pub fn activate_with_skills_list(&mut self, entry: ProjectEntry, list: SkillsListSnapshot) {
        self.agent_skills = list.agents;
        self.deploy_modes = list.deploy_modes;
        self.detected_rules.clear();
        self.copy_records.clear();
        self.copy_error = None;
        self.copy_loading = false;
        self.pending_plan = None;
        self.plan_approving = false;
        self.plan_error = None;
        self.expanded_agent = self.agent_skills.keys().next().cloned();
        self.dirty = false;
        self.status_message = None;
        self.status_is_error = false;
        self.selected = Some(entry);
    }

    /// `refresh` 成功的第一步：注册表三件套落进工作态。
    pub fn apply_registry_snapshot(&mut self, snapshot: RegistrySnapshot) {
        self.projects = snapshot.projects;
        self.profiles = snapshot.profiles;
        self.hub_skills = snapshot.hub_skills;
    }

    /// `refreshCopyStatus` 的成功回填（upkeep.rs:46-50）：
    /// 记录与规则总落；`!dirty && !busy` 时才把快照里的 agents/deployModes/选中项回填进工作态。
    pub fn apply_copy_status_snapshot(&mut self, snapshot: CopyStatusSnapshot) {
        self.copy_loading = false;
        self.copy_records = snapshot.copies;
        self.detected_rules = snapshot.rules;
        if !self.dirty && !self.busy {
            self.selected = Some(snapshot.project);
            self.agent_skills = snapshot.agents;
            self.deploy_modes = snapshot.deploy_modes;
        }
    }

    /// 代际门：开始一次激活。
    pub fn begin_activation(&mut self) -> u64 {
        self.plan_approving = false;
        self.activation_token += 1;
        self.copy_epoch += 1;
        self.plan_epoch += 1;
        self.activation_token
    }

    pub fn is_current_activation(&self, token: u64) -> bool {
        token == self.activation_token
    }

    /// 代际门：开始一次 copyStatus（`const epoch = ++copyEpoch`）。
    pub fn begin_copy_status(&mut self) -> u64 {
        self.copy_epoch += 1;
        self.copy_epoch
    }

    pub fn is_current_copy_epoch(&self, epoch: u64) -> bool {
        epoch == self.copy_epoch
    }

    /// 代际门：开始一次 pending plan 读取（`const epoch = ++planEpoch`）。
    pub fn begin_plan(&mut self) -> u64 {
        self.plan_epoch += 1;
        self.plan_epoch
    }

    pub fn is_current_plan_epoch(&self, epoch: u64) -> bool {
        epoch == self.plan_epoch
    }

    /// `actions.rs begin_mutation`：busy 上弦、清状态、副本门自增。
    pub fn begin_mutation(&mut self) {
        // 以当前可见项目提交，先前仍在读取的项目不能随后替换它。
        self.activation_token += 1;
        self.busy = true;
        self.copy_epoch += 1;
        self.copy_loading = false;
        self.status_message = None;
    }

    pub fn clear_selection(&mut self) {
        self.activation_token += 1;
        self.copy_epoch += 1;
        self.plan_epoch += 1;
        self.selected = None;
        self.agent_skills.clear();
        self.deploy_modes.clear();
        self.expanded_agent = None;
        self.detected_rules.clear();
        self.copy_records.clear();
        self.copy_error = None;
        self.copy_loading = false;
        self.pending_plan = None;
        self.plan_approving = false;
        self.plan_error = None;
        self.dirty = false;
    }

    // ---- 编辑动作（mod.rs） ------------------------------------------------

    /// `toggleAgent`：不在 agent_skills 里就加上（空清单）并展开；在就整组移除。
    pub fn toggle_agent(&mut self, agent_id: &str) {
        if self.busy {
            return;
        }
        if self.agent_skills.contains_key(agent_id) {
            self.agent_skills.remove(agent_id);
            if self.expanded_agent.as_deref() == Some(agent_id) {
                self.expanded_agent = None;
            }
        } else {
            self.agent_skills.insert(agent_id.to_string(), Vec::new());
            self.expanded_agent = Some(agent_id.to_string());
        }
        self.dirty = true;
    }

    /// `toggleDeployMode`：copy ↔ symlink（未知路径按 copy 起手，与 TS 的 `=== "copy"` 一致）。
    pub fn toggle_deploy_mode(&mut self, rel_path: &str) {
        if self.busy {
            return;
        }
        let next = if self.deploy_modes.get(rel_path) == Some(&DeployMode::Copy) {
            DeployMode::Symlink
        } else {
            DeployMode::Copy
        };
        self.deploy_modes.insert(rel_path.to_string(), next);
        self.dirty = true;
    }

    pub fn add_skill_to_agent(&mut self, agent_id: &str, skill: &str) {
        if self.busy {
            return;
        }
        let Some(list) = self.agent_skills.get_mut(agent_id) else {
            return;
        };
        if list.iter().any(|name| name == skill) {
            return;
        }
        list.push(skill.to_string());
        self.dirty = true;
    }

    pub fn add_all_skills_to_agent(&mut self, agent_id: &str, skills: &[String]) {
        if self.busy || skills.is_empty() {
            return;
        }
        let Some(list) = self.agent_skills.get_mut(agent_id) else {
            return;
        };
        let mut added = 0usize;
        for name in skills {
            if !list.iter().any(|existing| existing == name) {
                list.push(name.clone());
                added += 1;
            }
        }
        if added == 0 {
            return;
        }
        self.dirty = true;
    }

    pub fn remove_skill_from_agent(&mut self, agent_id: &str, skill: &str) {
        if self.busy {
            return;
        }
        let Some(list) = self.agent_skills.get_mut(agent_id) else {
            return;
        };
        list.retain(|name| name != skill);
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::projects::model::{CopyRecord, CopyStateTag};

    fn record(state: CopyStateTag) -> CopyRecord {
        CopyRecord {
            project_name: "alpha".into(),
            relative_path: ".agents/skills".into(),
            skill_name: "demo".into(),
            state,
            detail: None,
        }
    }

    #[test]
    fn toggle_agent_adds_then_removes_and_collapses_expanded() {
        let mut state = ProjectsState::default();
        state.toggle_agent("codex");
        assert_eq!(state.agent_skills.get("codex"), Some(&Vec::new()));
        assert_eq!(state.expanded_agent.as_deref(), Some("codex"));
        assert!(state.dirty);

        state.toggle_agent("codex");
        assert!(!state.agent_skills.contains_key("codex"));
        assert_eq!(state.expanded_agent, None);
    }

    #[test]
    fn toggle_deploy_mode_flips_between_copy_and_symlink() {
        let mut state = ProjectsState::default();
        state.toggle_deploy_mode(".agents/skills");
        assert_eq!(
            state.deploy_modes.get(".agents/skills"),
            Some(&DeployMode::Copy)
        );
        state.toggle_deploy_mode(".agents/skills");
        assert_eq!(
            state.deploy_modes.get(".agents/skills"),
            Some(&DeployMode::Symlink)
        );
        assert!(state.dirty);
    }

    #[test]
    fn add_skill_ignores_duplicates_and_unknown_agents() {
        let mut state = ProjectsState::default();
        state.toggle_agent("codex");
        state.add_skill_to_agent("codex", "demo");
        state.add_skill_to_agent("codex", "demo");
        assert_eq!(
            state.agent_skills.get("codex"),
            Some(&vec!["demo".to_string()])
        );

        state.add_skill_to_agent("ghost", "demo");
        assert!(!state.agent_skills.contains_key("ghost"));
    }

    #[test]
    fn add_all_skills_adds_only_new_ones() {
        let mut state = ProjectsState::default();
        state.toggle_agent("codex");
        state.add_skill_to_agent("codex", "a");
        state.add_all_skills_to_agent("codex", &["a".into(), "b".into(), "c".into()]);
        assert_eq!(
            state.agent_skills.get("codex"),
            Some(&vec!["a".to_string(), "b".to_string(), "c".to_string()])
        );
        // 全是重复 → 不算 dirty（先清掉 dirty 再验证）。
        state.dirty = false;
        state.add_all_skills_to_agent("codex", &["a".into()]);
        assert!(!state.dirty);
    }

    #[test]
    fn remove_skill_from_agent_filters_and_dirties() {
        let mut state = ProjectsState::default();
        state.toggle_agent("codex");
        state.add_skill_to_agent("codex", "a");
        state.add_skill_to_agent("codex", "b");
        state.dirty = false;
        state.remove_skill_from_agent("codex", "a");
        assert_eq!(
            state.agent_skills.get("codex"),
            Some(&vec!["b".to_string()])
        );
        assert!(state.dirty);
    }

    #[test]
    fn busy_gates_the_edit_actions() {
        let mut state = ProjectsState {
            busy: true,
            ..Default::default()
        };
        state.toggle_agent("codex");
        state.toggle_deploy_mode("x");
        assert!(state.agent_skills.is_empty());
        assert!(state.deploy_modes.is_empty());
        assert!(!state.dirty);
    }

    #[test]
    fn agent_derived_helpers_follow_the_agent_item_semantics() {
        let mut state = ProjectsState {
            hub_skills: vec!["a".into(), "b".into(), "c".into()],
            ..Default::default()
        };
        state.toggle_agent("codex");
        assert!(state.is_agent_enabled("codex"));
        assert_eq!(state.assigned_count("codex"), 0);
        assert_eq!(state.available_skills("codex"), vec!["a", "b", "c"]);

        state.add_skill_to_agent("codex", "a");
        assert_eq!(state.assigned_skills("codex"), ["a".to_string()]);
        assert_eq!(state.available_skills("codex"), vec!["b", "c"]);
        assert_eq!(state.total_skill_count(), 1);
        assert_eq!(state.enabled_agent_count(), 1);
        assert!(!state.is_copy_mode(".agents/skills"));
        state.toggle_deploy_mode(".agents/skills");
        assert!(state.is_copy_mode(".agents/skills"));
    }

    #[test]
    fn activate_with_skills_list_resets_the_working_state() {
        let mut state = ProjectsState {
            dirty: true,
            status_message: Some("boom".into()),
            status_is_error: true,
            detected_rules: vec!["CLAUDE.md".into()],
            copy_records: vec![record(CopyStateTag::Missing)],
            ..Default::default()
        };
        let entry = ProjectEntry {
            name: "alpha".into(),
            path: "/w/alpha".into(),
            created_at: String::new(),
        };
        state.activate_with_skills_list(
            entry.clone(),
            SkillsListSnapshot {
                agents: BTreeMap::from([("codex".to_string(), vec!["a".to_string()])]),
                deploy_modes: BTreeMap::from([(".agents/skills".to_string(), DeployMode::Copy)]),
            },
        );
        assert_eq!(state.selected, Some(entry));
        assert_eq!(state.expanded_agent.as_deref(), Some("codex"));
        assert_eq!(
            state.agent_skills.get("codex"),
            Some(&vec!["a".to_string()])
        );
        assert!(!state.dirty);
        assert!(state.status_message.is_none());
        assert!(state.detected_rules.is_empty());
        assert!(state.copy_records.is_empty());
    }

    #[test]
    fn copy_status_backfill_respects_dirty_and_busy() {
        fn snapshot() -> CopyStatusSnapshot {
            CopyStatusSnapshot {
                project: ProjectEntry {
                    name: "alpha".into(),
                    path: "/w/alpha".into(),
                    created_at: String::new(),
                },
                agents: BTreeMap::from([("codex".to_string(), vec!["a".to_string()])]),
                deploy_modes: BTreeMap::from([(".agents/skills".to_string(), DeployMode::Copy)]),
                copies: vec![record(CopyStateTag::Missing)],
                rules: vec!["CLAUDE.md".into()],
            }
        }

        let mut state = ProjectsState::default();
        state.apply_copy_status_snapshot(snapshot());
        assert_eq!(state.selected.as_ref().unwrap().name, "alpha");
        assert_eq!(
            state.agent_skills.get("codex"),
            Some(&vec!["a".to_string()])
        );
        assert_eq!(
            state.deploy_modes.get(".agents/skills"),
            Some(&DeployMode::Copy)
        );
        assert_eq!(state.copy_records.len(), 1);
        assert_eq!(state.detected_rules, vec!["CLAUDE.md".to_string()]);

        let mut dirty_state = ProjectsState {
            dirty: true,
            ..Default::default()
        };
        dirty_state.apply_copy_status_snapshot(snapshot());
        assert!(dirty_state.selected.is_none());
        assert!(dirty_state.agent_skills.is_empty());
        assert_eq!(dirty_state.copy_records.len(), 1);

        let mut busy_state = ProjectsState {
            busy: true,
            ..Default::default()
        };
        busy_state.apply_copy_status_snapshot(snapshot());
        assert!(busy_state.selected.is_none());
    }

    #[test]
    fn registry_snapshot_and_begin_mutation_and_clear_selection() {
        let mut state = ProjectsState::default();
        state.apply_registry_snapshot(RegistrySnapshot {
            projects: vec![ProjectEntry {
                name: "alpha".into(),
                path: "/w/alpha".into(),
                created_at: String::new(),
            }],
            profiles: vec![],
            hub_skills: vec!["a".into()],
        });
        assert_eq!(state.projects.len(), 1);
        assert_eq!(state.hub_skills, vec!["a".to_string()]);

        state.begin_mutation();
        assert!(state.busy);
        assert!(state.status_message.is_none());

        state.toggle_agent("codex");
        assert!(state.agent_skills.is_empty(), "busy blocks edits");
        state.busy = false;
        state.toggle_agent("codex");
        state.clear_selection();
        assert!(state.selected.is_none());
        assert!(state.agent_skills.is_empty());
        assert!(!state.dirty);
    }

    #[test]
    fn derived_reads_use_the_model_helpers() {
        let mut state = ProjectsState::default();
        assert!(!state.can_apply());
        state.dirty = true;
        assert!(state.can_apply());
        assert!(state.mutation_blocked());
        state.dirty = false;
        state.copy_records = vec![record(CopyStateTag::Missing)];
        assert!(state.needs_deploy());
        assert!(state.can_apply());
        assert_eq!(state.pending_copy_count(), 1);
    }
    #[test]
    fn epoch_gates_discard_out_of_order_results() {
        let mut state = ProjectsState::default();
        let copy = state.begin_copy_status();
        assert!(state.is_current_copy_epoch(copy));
        let newer = state.begin_copy_status();
        assert!(!state.is_current_copy_epoch(copy));
        assert!(state.is_current_copy_epoch(newer));
        let plan = state.begin_plan();
        assert!(state.is_current_plan_epoch(plan));
        state.plan_approving = true;
        let token = state.begin_activation();
        assert!(!state.plan_approving);
        assert!(state.is_current_activation(token));
        assert!(!state.is_current_plan_epoch(plan));
        let token2 = state.begin_activation();
        assert!(!state.is_current_activation(token));
        assert!(state.is_current_activation(token2));
        let copy_before = state.copy_epoch;
        state.begin_mutation();
        assert_eq!(state.copy_epoch, copy_before + 1);
        assert!(!state.is_current_activation(token2));
        state.clear_selection();
        assert!(!state.is_current_activation(token2));
    }
}
