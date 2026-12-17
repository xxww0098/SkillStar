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

    use crate::pages::projects::{model::PlanApprovalSource, view::ProjectsPage};
    use gpui_kit::{AppContext, TestAppContext};
    use std::sync::{Arc, Mutex};

    type ReadHook = Arc<dyn Fn(&str) + Send + Sync>;

    #[derive(Default, Clone)]
    struct FakeBridge {
        on_read: Option<ReadHook>,
        on_copy: Option<ReadHook>,
        save_error: Option<String>,
        registry: RegistrySnapshot,
        skills: SkillsListSnapshot,
        window_thread: Option<std::thread::ThreadId>,
        plan: Arc<Mutex<Option<PendingProjectSkillPlan>>>,
        approvals: Arc<Mutex<usize>>,
    }

    impl ProjectsBridge for FakeBridge {
        fn worker(&self) -> Option<Box<dyn ProjectsBridge + Send>> {
            Some(Box::new(self.clone()))
        }

        fn pending_project_skill_plan(&self, root: &str) -> Option<PendingProjectSkillPlan> {
            assert_ne!(self.window_thread, Some(std::thread::current().id()));
            if let Some(read) = &self.on_read {
                read(root);
            }
            self.plan
                .lock()
                .unwrap()
                .clone()
                .filter(|plan| plan.canonical_root == root)
        }

        fn approve_project_skill_plan(
            &self,
            id: &str,
            hash: &str,
        ) -> Option<Result<ProjectPlanApprovalRecord, String>> {
            assert_ne!(self.window_thread, Some(std::thread::current().id()));
            let mut guard = self.plan.lock().unwrap();
            let plan = guard.as_mut()?;
            assert_eq!((id, hash), (plan.plan_id.as_str(), plan.plan_hash.as_str()));
            *self.approvals.lock().unwrap() += 1;
            plan.approved = true;
            plan.owner = "refreshed".into();
            plan.approval_source = Some(PlanApprovalSource::Skillstar);
            Some(Ok(ProjectPlanApprovalRecord {
                plan_id: id.into(),
                plan_hash: hash.into(),
                source: PlanApprovalSource::Skillstar,
                recorded_at: String::new(),
            }))
        }

        fn registry(&self) -> Result<RegistrySnapshot, String> {
            assert_ne!(self.window_thread, Some(std::thread::current().id()));
            if let Some(read) = &self.on_read {
                read("registry");
            }
            Ok(self.registry.clone())
        }

        fn skills_list(&self, project: &str) -> Result<SkillsListSnapshot, String> {
            assert_ne!(self.window_thread, Some(std::thread::current().id()));
            if let Some(read) = &self.on_read {
                read(project);
            }
            Ok(self.skills.clone())
        }

        fn copy_status(&self, project: &str) -> Result<CopyStatusSnapshot, String> {
            assert_ne!(self.window_thread, Some(std::thread::current().id()));
            if let Some(read) = &self.on_copy {
                read(project);
            }
            let project = self
                .registry
                .projects
                .iter()
                .find(|p| p.name == project)
                .unwrap()
                .clone();
            Ok(CopyStatusSnapshot {
                project,
                agents: self.skills.agents.clone(),
                deploy_modes: BTreeMap::new(),
                copies: vec![],
                rules: vec!["AGENTS.md".into()],
            })
        }

        fn save_and_sync(
            &self,
            _path: &str,
            _agents: &BTreeMap<String, Vec<String>>,
            _deploy_modes: &BTreeMap<String, DeployMode>,
        ) -> Result<SaveAndSyncResult, String> {
            assert_ne!(self.window_thread, Some(std::thread::current().id()));
            if let Some(error) = self.save_error.as_ref() {
                return Err(error.clone());
            }
            Ok(SaveAndSyncResult { count: 2 })
        }

        fn retry_copies(&self, _project: &str) -> Result<Vec<CopyRecord>, String> {
            Ok(vec![])
        }

        fn forget_copy(&self, _project: &str, _rel: &str, _skill: &str) -> Result<(), String> {
            Ok(())
        }

        fn register(&self, path: &str) -> Result<ProjectEntry, String> {
            Ok(ProjectEntry {
                name: "alpha".into(),
                path: path.into(),
                created_at: String::new(),
            })
        }

        fn update_path(&self, _name: &str, _path: &str) -> Result<(), String> {
            Ok(())
        }

        fn remove(&self, _name: &str) -> Result<(), String> {
            Ok(())
        }
    }

    fn wait(
        cx: &mut TestAppContext,
        view: &gpui_kit::Entity<ProjectsPage>,
        ready: impl Fn(&ProjectsPage) -> bool,
    ) {
        for _ in 0..400 {
            cx.run_until_parked();
            if cx.update(|cx| ready(view.read(cx))) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(cx.update(|cx| ready(view.read(cx))));
    }

    #[gpui_kit::test]
    fn save_unlocks_before_copy_probe_and_keeps_later_edits(cx: &mut TestAppContext) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let _guard = runtime.enter();
        cx.executor().allow_parking();
        cx.update(gpui_kit::init);
        for failed in [false, true] {
            let (release, waiting) = std::sync::mpsc::channel();
            let waiting = Mutex::new(waiting);
            let mut bridge = FakeBridge {
                window_thread: Some(std::thread::current().id()),
                save_error: failed.then(|| "save failed".to_owned()),
                on_copy: Some(Arc::new(move |_| {
                    waiting
                        .lock()
                        .unwrap()
                        .recv_timeout(std::time::Duration::from_secs(5))
                        .unwrap();
                })),
                ..Default::default()
            };
            let entry = bridge.register("/alpha").unwrap();
            bridge.registry.projects.push(entry.clone());
            let view = cx.new(|cx| {
                let mut page = ProjectsPage::default();
                page.set_bridge(std::rc::Rc::new(bridge));
                page.state_mut().selected = Some(entry);
                page.state_mut().toggle_agent("codex");
                page.state_mut().add_skill_to_agent("codex", "original");
                page.save_project(cx);
                assert!(page.state().busy);
                page
            });
            wait(cx, &view, |p| p.state().copy_loading && !p.state().busy);
            view.update(cx, |page, _| {
                assert_eq!(page.state().dirty, failed);
                assert_eq!(page.state().status_is_error, failed);
                assert!(page.state().status_message.is_some());
                page.state_mut().add_skill_to_agent("codex", "later");
            });
            release.send(()).unwrap();
            wait(cx, &view, |p| !p.state().copy_loading);
            cx.update(|cx| {
                let state = view.read(cx).state();
                assert!(state.dirty);
                assert_eq!(state.assigned_skills("codex"), ["original", "later"]);
                assert_eq!(state.detected_rules, ["AGENTS.md"]);
            });
        }
    }

    #[gpui_kit::test]
    fn latest_selection_wins_while_first_list_and_second_plan_are_pending(cx: &mut TestAppContext) {
        use std::sync::mpsc;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let _guard = runtime.enter();
        cx.executor().allow_parking();
        cx.update(gpui_kit::init);

        let calls = Arc::new(Mutex::new(Vec::<String>::new()));
        let log = calls.clone();
        let (release_list, list) = mpsc::channel();
        let (release_plan, plan) = mpsc::channel();
        let (list, plan) = (Mutex::new(list), Mutex::new(plan));
        let mut bridge = FakeBridge {
            window_thread: Some(std::thread::current().id()),
            on_read: Some(Arc::new(move |name| {
                log.lock().unwrap().push(name.to_owned());
                let gate = match name {
                    "alpha" => &list,
                    "/beta" => &plan,
                    _ => return,
                };
                gate.lock()
                    .unwrap()
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .unwrap();
                log.lock().unwrap().push(format!("finished {name}"));
            })),
            ..Default::default()
        };
        let beta = ProjectEntry {
            name: "beta".into(),
            path: "/beta".into(),
            created_at: String::new(),
        };
        bridge.registry.projects = vec![bridge.register("/alpha").unwrap(), beta.clone()];
        let view = cx.new(|cx| {
            let mut page = ProjectsPage::default();
            page.set_bridge(std::rc::Rc::new(bridge));
            page.set_page_active(false, cx);
            assert!(calls.lock().unwrap().is_empty());
            page.set_page_active(true, cx);
            page.set_page_active(false, cx);
            page.set_page_active(true, cx);
            page
        });
        let called = |name| calls.lock().unwrap().iter().any(|s| s == name);
        wait(cx, &view, |_| called("alpha"));
        view.update(cx, |page, cx| {
            assert!(page.state().ready && !page.state().busy);
            page.set_page_active(false, cx);
            page.set_page_active(true, cx);
            page.choose_project(&beta, cx);
        });
        wait(cx, &view, |page| {
            called("/beta") && page.state().detected_rules == ["AGENTS.md"]
        });
        view.update(cx, |page, _| {
            assert_eq!(page.state().selected.as_ref(), Some(&beta));
            assert!(!page.state().busy && !page.state().copy_loading);
            page.state_mut().toggle_agent("codex");
            page.state_mut().add_skill_to_agent("codex", "draft");
        });
        release_list.send(()).unwrap();
        wait(cx, &view, |_| called("finished alpha"));
        release_plan.send(()).unwrap();
        wait(cx, &view, |_| called("finished /beta"));
        cx.run_until_parked();
        cx.update(|cx| {
            let state = view.read(cx).state();
            assert_eq!(state.selected.as_ref(), Some(&beta));
            assert_eq!(state.assigned_skills("codex"), ["draft"]);
            assert!(state.dirty);
            assert_eq!(
                *calls.lock().unwrap(),
                [
                    "registry",
                    "alpha",
                    "beta",
                    "/beta",
                    "finished alpha",
                    "finished /beta"
                ]
            );
        });
    }

    #[gpui_kit::test]
    fn activation_refreshes_plans_and_preserves_edits_across_background_approval(
        cx: &mut TestAppContext,
    ) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let _guard = runtime.enter();
        // 真实 Tokio 工作线程需要从测试调度器以外唤醒 GPUI 任务。
        cx.executor().allow_parking();
        cx.update(gpui_kit::init);
        let mut bridge = FakeBridge {
            window_thread: Some(std::thread::current().id()),
            ..Default::default()
        };
        let first = bridge.register("/alpha").unwrap();
        bridge.registry.projects.push(first.clone());
        let view = cx.new(|cx| {
            let mut page = ProjectsPage::default();
            page.set_bridge(std::rc::Rc::new(bridge.clone()));
            page.state_mut()
                .apply_registry_snapshot(bridge.registry.clone());
            page.set_page_active(true, cx);
            page
        });
        wait(cx, &view, |p| {
            p.state().selected.is_some() && !p.state().copy_loading
        });
        view.update(cx, |p, cx| {
            assert_eq!(p.state().selected.as_ref(), Some(&first));
            assert!(p.state().pending_plan.is_none());
            p.state_mut().toggle_agent("codex");
            p.state_mut().add_skill_to_agent("codex", "draft");
            p.set_page_active(false, cx);
            *bridge.plan.lock().unwrap() = Some(PendingProjectSkillPlan {
                plan_id: "plan".into(),
                plan_hash: "hash".into(),
                canonical_root: first.path,
                is_registered: true,
                owner: "user".into(),
                affected_agents: vec![],
                operations: vec![],
                expires_at: String::new(),
                approved: false,
                approval_source: None,
            });
            p.state_mut().detected_rules.clear();
            p.set_page_active(true, cx);
        });
        wait(cx, &view, |p| {
            p.state().pending_plan.is_some() && !p.state().copy_loading
        });
        view.update(cx, |p, cx| {
            assert_eq!(p.state().detected_rules, ["AGENTS.md"]);
            assert_eq!(p.state().assigned_skills("codex"), ["draft"]);
            p.approve_plan(cx);
            p.approve_plan(cx);
            assert!(p.state().plan_approving);
            p.state_mut().add_skill_to_agent("codex", "second");
        });
        wait(cx, &view, |p| {
            !p.state().plan_approving
                && p.state()
                    .pending_plan
                    .as_ref()
                    .is_some_and(|plan| plan.owner == "refreshed")
        });
        view.update(cx, |p, _| {
            assert!(p.state().pending_plan.as_ref().unwrap().approved);
            assert_eq!(p.state().assigned_skills("codex"), ["draft", "second"]);
            assert!(p.state().dirty);
            assert_eq!(*bridge.approvals.lock().unwrap(), 1);
        });
    }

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
