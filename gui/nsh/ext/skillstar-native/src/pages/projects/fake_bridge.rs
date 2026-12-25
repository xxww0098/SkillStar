//! 项目页流程测试用的假桥：读和写都在 worker（阻塞线程）上做，每一次都断言没落在
//! 引擎线程上；调用可以由测试用闸门卡住（`on_read` / `on_copy`），每一次调用都记进
//! `calls`（「方法名:参数」）。

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

use crate::pages::projects::{
    bridge::{ProjectsBridge, SaveAndSyncResult, SkillsListSnapshot},
    model::{
        CopyRecord, CopyStatusSnapshot, DeployMode, PendingProjectSkillPlan, PlanApprovalSource,
        ProjectEntry, ProjectPlanApprovalRecord, RegistrySnapshot,
    },
};

pub(super) type ReadHook = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Clone, Default)]
pub(super) struct FakeBridge {
    pub on_read: Option<ReadHook>,
    pub on_copy: Option<ReadHook>,
    pub save_error: Option<String>,
    pub registry: RegistrySnapshot,
    /// 所有项目共用的技能表；某个项目在 `skills_by_project` 里另有给的就用它。
    pub skills: SkillsListSnapshot,
    pub skills_by_project: BTreeMap<String, SkillsListSnapshot>,
    /// 副本检查报的规则文件；空的是 `["AGENTS.md"]`。
    pub rules: Vec<String>,
    /// 副本检查报的副本记录。
    pub copies: Vec<CopyRecord>,
    /// 保存同步了几项；`None` 是 2。
    pub save_count: Option<usize>,
    /// 重试副本回来的记录。
    pub retry_records: Vec<CopyRecord>,
    /// 每一次调用：「方法名:参数」。
    pub calls: Arc<Mutex<Vec<String>>>,
    /// 页面所在的线程：worker 的每一步都不许在这儿跑。
    pub window_thread: Option<ThreadId>,
    pub plan: Arc<Mutex<Option<PendingProjectSkillPlan>>>,
    pub approvals: Arc<Mutex<usize>>,
}

impl FakeBridge {
    /// 不在页面的线程上：真正去了后台。
    fn off_the_page(&self) {
        assert_ne!(self.window_thread, Some(std::thread::current().id()));
    }

    fn record(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }
}

impl ProjectsBridge for FakeBridge {
    fn worker(&self) -> Option<Box<dyn ProjectsBridge + Send>> {
        Some(Box::new(self.clone()))
    }

    fn pending_project_skill_plan(&self, root: &str) -> Option<PendingProjectSkillPlan> {
        self.off_the_page();
        self.record(format!("pending:{root}"));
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
        self.off_the_page();
        self.record(format!("approve:{id}:{hash}"));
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
        self.off_the_page();
        self.record("registry".to_string());
        if let Some(read) = &self.on_read {
            read("registry");
        }
        Ok(self.registry.clone())
    }

    fn skills_list(&self, project: &str) -> Result<SkillsListSnapshot, String> {
        self.off_the_page();
        self.record(format!("skills_list:{project}"));
        if let Some(read) = &self.on_read {
            read(project);
        }
        Ok(self
            .skills_by_project
            .get(project)
            .cloned()
            .unwrap_or_else(|| self.skills.clone()))
    }

    fn copy_status(&self, project: &str) -> Result<CopyStatusSnapshot, String> {
        self.off_the_page();
        self.record(format!("copy_status:{project}"));
        if let Some(read) = &self.on_copy {
            read(project);
        }
        let project = self
            .registry
            .projects
            .iter()
            .find(|entry| entry.name == project)
            .cloned()
            .unwrap_or(ProjectEntry {
                name: project.into(),
                path: String::new(),
                created_at: String::new(),
            });
        let rules = if self.rules.is_empty() {
            vec!["AGENTS.md".to_string()]
        } else {
            self.rules.clone()
        };
        Ok(CopyStatusSnapshot {
            project,
            agents: self.skills.agents.clone(),
            deploy_modes: BTreeMap::new(),
            copies: self.copies.clone(),
            rules,
        })
    }

    fn save_and_sync(
        &self,
        path: &str,
        _agents: &BTreeMap<String, Vec<String>>,
        _deploy_modes: &BTreeMap<String, DeployMode>,
    ) -> Result<SaveAndSyncResult, String> {
        self.off_the_page();
        self.record(format!("save_and_sync:{path}"));
        if let Some(error) = self.save_error.as_ref() {
            return Err(error.clone());
        }
        Ok(SaveAndSyncResult {
            count: self.save_count.unwrap_or(2),
        })
    }

    fn retry_copies(&self, project: &str) -> Result<Vec<CopyRecord>, String> {
        self.off_the_page();
        self.record(format!("retry_copies:{project}"));
        Ok(self.retry_records.clone())
    }

    fn forget_copy(&self, project: &str, rel: &str, skill: &str) -> Result<(), String> {
        self.off_the_page();
        self.record(format!("forget_copy:{project}:{rel}:{skill}"));
        Ok(())
    }

    fn register(&self, path: &str) -> Result<ProjectEntry, String> {
        self.off_the_page();
        self.record(format!("register:{path}"));
        Ok(ProjectEntry {
            name: "alpha".into(),
            path: path.into(),
            created_at: String::new(),
        })
    }

    fn update_path(&self, name: &str, path: &str) -> Result<(), String> {
        self.off_the_page();
        self.record(format!("update_path:{name}:{path}"));
        Ok(())
    }

    fn remove(&self, name: &str) -> Result<(), String> {
        self.off_the_page();
        self.record(format!("remove:{name}"));
        Ok(())
    }
}

/// 闸门：测试线程放行（[`Gate::release`]）之前，走到这儿的工作一直等着。
#[derive(Clone, Default)]
pub(super) struct Gate(Arc<Mutex<Option<std::sync::mpsc::Receiver<()>>>>);

impl Gate {
    pub fn new() -> (Self, std::sync::mpsc::Sender<()>) {
        let (release, waiting) = std::sync::mpsc::channel();
        (
            Self(Arc::new(Mutex::new(Some(waiting)))),
            release,
        )
    }

    /// 等测试放行（最多五秒）。
    pub fn wait(&self) {
        self.0
            .lock()
            .unwrap()
            .as_ref()
            .expect("a gate waits only once")
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
    }
}
