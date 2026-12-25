//! 项目域接口。真实桥通过 worker 在后台处理磁盘操作，测试可注入同步实现。

use std::collections::BTreeMap;

use crate::pages::projects::model::{
    AgentProfileRecord, CopyRecord, CopyStatusSnapshot, DeployMode, PendingProjectSkillPlan,
    ProjectEntry, ProjectPlanApprovalRecord, RegistrySnapshot,
};

/// `skillsList(project)` 的回包：agent 技能表 + 部署方式表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillsListSnapshot {
    pub agents: BTreeMap<String, Vec<String>>,
    pub deploy_modes: BTreeMap<String, DeployMode>,
}

/// `saveAndSync` 的回包：count 进页脚文案。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SaveAndSyncResult {
    pub count: usize,
}

pub trait ProjectsBridge {
    fn worker(&self) -> Option<Box<dyn ProjectsBridge + Send>> {
        None
    }
    /// `mod.rs refresh` → list_projects + list_profiles + installed_names。
    fn registry(&self) -> Result<RegistrySnapshot, String>;

    /// 仅重读 agent 名册（未实现时同 refresh 的 `registry().profiles`）。
    fn profiles(&self) -> Result<Vec<AgentProfileRecord>, String> {
        self.registry().map(|snapshot| snapshot.profiles)
    }

    /// `mod.rs set_active_project` → load_skills_list（缺失降级为空表）。
    fn skills_list(&self, project: &str) -> Result<SkillsListSnapshot, String>;

    /// `upkeep.rs refresh_copy_status` → inspect_project_copy_status。
    fn copy_status(&self, project: &str) -> Result<CopyStatusSnapshot, String>;

    /// `actions.rs save_and_sync_current` → save_and_sync。
    fn save_and_sync(
        &self,
        path: &str,
        agents: &BTreeMap<String, Vec<String>>,
        deploy_modes: &BTreeMap<String, DeployMode>,
    ) -> Result<SaveAndSyncResult, String>;

    /// `actions.rs retry_copies` → retry_project_copies。
    fn retry_copies(&self, project: &str) -> Result<Vec<CopyRecord>, String>;

    /// `actions.rs forget_copy` → forget_project_copy（只清记录不动文件）。
    fn forget_copy(&self, project: &str, rel: &str, skill: &str) -> Result<(), String>;

    /// `dialogs.rs PathAction::Register` → register_project。
    fn register(&self, path: &str) -> Result<ProjectEntry, String>;

    /// `dialogs.rs PathAction::Change` → update_project_path。
    fn update_path(&self, name: &str, path: &str) -> Result<(), String>;

    /// `dialogs.rs open_remove` → remove_project。
    fn remove(&self, name: &str) -> Result<(), String>;

    /// `dialogs.rs 路径弹窗「选择目录」` → Projects.pickFolder（可选）。
    fn pick_folder(&self, prompt: &str) -> Option<String> {
        let _ = prompt;
        None
    }

    /// 检验项目根目录是否存在未过期且未应用的 MCP 计划（可选）。
    fn pending_project_skill_plan(&self, project_root: &str) -> Option<PendingProjectSkillPlan> {
        let _ = project_root;
        None
    }

    /// 仅写入 SkillStar 桌面批准（可选；不部署、不修改项目文件）。
    fn approve_project_skill_plan(
        &self,
        plan_id: &str,
        plan_hash: &str,
    ) -> Option<Result<ProjectPlanApprovalRecord, String>> {
        let _ = (plan_id, plan_hash);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::projects::fake_bridge::FakeBridge;

    #[test]
    fn the_trait_object_dispatches_and_optional_methods_default_to_none() {
        let bridge: &dyn ProjectsBridge = &FakeBridge::default();
        assert!(bridge.registry().unwrap().projects.is_empty());
        assert_eq!(
            bridge
                .save_and_sync("p", &BTreeMap::new(), &BTreeMap::new())
                .unwrap()
                .count,
            2
        );
        assert_eq!(bridge.profiles().unwrap(), vec![]);
        assert_eq!(bridge.pick_folder("x"), None);
        assert_eq!(bridge.pending_project_skill_plan("/w"), None);
        assert!(bridge.approve_project_skill_plan("p", "h").is_none());
    }
}
