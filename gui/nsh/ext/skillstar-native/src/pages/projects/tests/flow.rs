//! 项目页流程（`flow.rs`）的单元测试：桥同步回包 → 状态落账。
//!
//! 迁自原 Kit 的集成测试 `projects_flow.rs`（那边在 crate 外，这边
//! 并进页面自己的测试模块）：假桥不给 worker，流程就走同步的那一条路，直接看状态。

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::{
    events::{self, ToastRequest, ToastTone},
    i18n::Locale,
    pages::projects::{
        bridge::{ProjectsBridge, SaveAndSyncResult, SkillsListSnapshot},
        flow,
        model::{
            CopyRecord, CopyStateTag, CopyStatusSnapshot, DeployMode, ProjectEntry,
            RegistrySnapshot,
        },
        state::ProjectsState,
    },
};

fn entry(name: &str) -> ProjectEntry {
    ProjectEntry {
        name: name.into(),
        path: format!("/w/{name}"),
        created_at: String::new(),
    }
}

#[derive(Default)]
struct Fake {
    registry: RegistrySnapshot,
    registry_result: Option<Result<RegistrySnapshot, String>>,
    skills: BTreeMap<String, SkillsListSnapshot>,
    copies: BTreeMap<String, CopyStatusSnapshot>,
    save_result: Option<Result<SaveAndSyncResult, String>>,
    retry_result: Option<Result<Vec<CopyRecord>, String>>,
    forget_result: Option<Result<(), String>>,
    register_result: Option<Result<ProjectEntry, String>>,
    update_result: Option<Result<(), String>>,
    remove_result: Option<Result<(), String>>,
    save_calls: Cell<usize>,
}

impl ProjectsBridge for Fake {
    fn registry(&self) -> Result<RegistrySnapshot, String> {
        self.registry_result
            .clone()
            .unwrap_or_else(|| Ok(self.registry.clone()))
    }

    fn skills_list(&self, project: &str) -> Result<SkillsListSnapshot, String> {
        self.skills
            .get(project)
            .cloned()
            .ok_or_else(|| "no skills".to_string())
    }

    fn copy_status(&self, project: &str) -> Result<CopyStatusSnapshot, String> {
        self.copies
            .get(project)
            .cloned()
            .ok_or_else(|| "no copy status".to_string())
    }

    fn save_and_sync(
        &self,
        _path: &str,
        _agents: &BTreeMap<String, Vec<String>>,
        _deploy_modes: &BTreeMap<String, DeployMode>,
    ) -> Result<SaveAndSyncResult, String> {
        self.save_calls.set(self.save_calls.get() + 1);
        self.save_result
            .clone()
            .unwrap_or(Ok(SaveAndSyncResult { count: 0 }))
    }

    fn retry_copies(&self, _project: &str) -> Result<Vec<CopyRecord>, String> {
        self.retry_result.clone().unwrap_or(Ok(vec![]))
    }

    fn forget_copy(&self, _project: &str, _rel: &str, _skill: &str) -> Result<(), String> {
        self.forget_result.clone().unwrap_or(Ok(()))
    }

    fn register(&self, _path: &str) -> Result<ProjectEntry, String> {
        self.register_result
            .clone()
            .unwrap_or_else(|| Err("unused".into()))
    }

    fn update_path(&self, _name: &str, _path: &str) -> Result<(), String> {
        self.update_result.clone().unwrap_or(Ok(()))
    }

    fn remove(&self, _name: &str) -> Result<(), String> {
        self.remove_result.clone().unwrap_or(Ok(()))
    }
}

fn alpha_fixture() -> Fake {
    let mut skills = BTreeMap::new();
    skills.insert(
        "alpha".to_string(),
        SkillsListSnapshot {
            agents: BTreeMap::from([("codex".to_string(), vec!["a".to_string()])]),
            deploy_modes: BTreeMap::new(),
        },
    );
    Fake {
        registry: RegistrySnapshot {
            projects: vec![entry("alpha")],
            profiles: vec![],
            hub_skills: vec!["a".into()],
        },
        skills,
        copies: BTreeMap::from([(
            "alpha".to_string(),
            CopyStatusSnapshot {
                project: entry("alpha"),
                agents: BTreeMap::from([("codex".to_string(), vec!["a".to_string()])]),
                deploy_modes: BTreeMap::new(),
                copies: vec![],
                rules: vec!["CLAUDE.md".into()],
            },
        )]),
        ..Default::default()
    }
}

fn add_project(fake: &mut Fake, name: &str) {
    fake.skills.insert(
        name.to_string(),
        SkillsListSnapshot {
            agents: BTreeMap::from([("codex".to_string(), vec!["a".to_string()])]),
            deploy_modes: BTreeMap::new(),
        },
    );
    fake.copies.insert(
        name.to_string(),
        CopyStatusSnapshot {
            project: entry(name),
            agents: BTreeMap::from([("codex".to_string(), vec!["a".to_string()])]),
            deploy_modes: BTreeMap::new(),
            copies: vec![],
            rules: vec![],
        },
    );
}

/// 激活第一个项目、展开第一个启用的 agent，副本状态回填，检测到的规则落账。
#[test]
fn refresh_activates_first_project_and_backfills_copies() {
    let fake = alpha_fixture();
    let mut state = ProjectsState::default();
    let result = flow::refresh(&mut state, &fake, None);
    assert!(result.is_ok());
    assert!(state.ready);
    assert_eq!(state.selected.as_ref().unwrap().name, "alpha");
    assert_eq!(state.expanded_agent.as_deref(), Some("codex"));
    assert_eq!(state.detected_rules, vec!["CLAUDE.md".to_string()]);
    assert!(state.copy_error.is_none());
}

/// 保存成功：脏标记清掉、不忙、状态条写着同步了几项；保存失败：状态条是错误、带着原因。
#[test]
fn save_and_sync_success_sets_message_and_clears_dirty() {
    let mut fake = alpha_fixture();
    fake.save_result = Some(Ok(SaveAndSyncResult { count: 3 }));
    let mut state = ProjectsState {
        selected: Some(entry("alpha")),
        dirty: true,
        ..Default::default()
    };
    flow::save_and_sync(&mut state, &fake, Locale::En);
    assert_eq!(fake.save_calls.get(), 1);
    assert!(!state.dirty);
    assert!(!state.busy);
    assert!(!state.status_is_error);
    assert!(state.status_message.as_deref().unwrap().contains('3'));

    fake.save_result = Some(Err("boom".into()));
    state.dirty = true;
    flow::save_and_sync(&mut state, &fake, Locale::En);
    assert_eq!(fake.save_calls.get(), 2);
    assert!(state.status_is_error);
    assert!(state.status_message.as_deref().unwrap().contains("boom"));
}

/// 正忙着、或者没有要保存的改动：保存不去打桥。
#[test]
fn save_and_sync_gate_blocks_when_busy_or_clean() {
    let fake = alpha_fixture();
    let mut state = ProjectsState {
        selected: Some(entry("alpha")),
        busy: true,
        ..Default::default()
    };
    flow::save_and_sync(&mut state, &fake, Locale::En);
    assert_eq!(fake.save_calls.get(), 0);

    let mut clean = ProjectsState {
        selected: Some(entry("alpha")),
        ..Default::default()
    };
    flow::save_and_sync(&mut clean, &fake, Locale::En);
    assert_eq!(fake.save_calls.get(), 0);
}

/// 重试副本回来还有没好的：状态条提示「需要注意」，副本记录跟着更新；忘掉一条副本记录
/// 不报错、状态条留着。
#[test]
fn retry_copies_sets_attention_message_and_forget_copy_clears_the_record() {
    let record = CopyRecord {
        project_name: "alpha".into(),
        relative_path: ".agents/skills".into(),
        skill_name: "a".into(),
        state: CopyStateTag::Stale,
        detail: None,
    };
    let mut fake = alpha_fixture();
    fake.retry_result = Some(Ok(vec![record.clone()]));
    if let Some(copy) = fake.copies.get_mut("alpha") {
        copy.copies = vec![record];
    }
    let mut state = ProjectsState {
        selected: Some(entry("alpha")),
        ..Default::default()
    };
    flow::retry_copies(&mut state, &fake, Locale::En);
    assert!(state
        .status_message
        .as_deref()
        .unwrap()
        .contains("need attention"));
    assert_eq!(state.copy_records.len(), 1);

    state.dirty = false;
    flow::forget_copy(&mut state, &fake, Locale::En, "alpha", ".agents/skills", "a");
    assert!(!state.status_is_error);
    assert!(state.status_message.is_some());
}

/// 注册成功：项目进列表并被选中，不忙，没有多余的状态条。
#[test]
fn commit_register_adds_the_project_and_activates_it() {
    let mut fake = alpha_fixture();
    add_project(&mut fake, "beta");
    fake.register_result = Some(Ok(entry("beta")));
    let mut state = ProjectsState::default();
    let added = flow::commit_register(&mut state, &fake, Locale::En, "/w/beta").unwrap();
    assert_eq!(added.name, "beta");
    assert_eq!(state.projects.len(), 1);
    assert_eq!(state.selected.as_ref().unwrap().name, "beta");
    assert!(!state.busy);
    assert!(state.status_message.is_none());
}

/// 注册失败：列表不变，状态条是错误、带着原因，不忙。
#[test]
fn commit_register_failure_keeps_state_and_sets_status() {
    let mut fake = alpha_fixture();
    fake.register_result = Some(Err("nope".into()));
    let mut state = ProjectsState::default();
    let result = flow::commit_register(&mut state, &fake, Locale::En, "/w/beta");
    assert!(result.is_err());
    assert!(state.projects.is_empty());
    assert!(state.status_is_error);
    assert!(state.status_message.as_deref().unwrap().contains("nope"));
    assert!(!state.busy);
}

/// 删掉选中的项目之后，剩下的是第一个被选中。
#[test]
fn commit_remove_activates_the_first_remaining_project() {
    let mut fake = alpha_fixture();
    add_project(&mut fake, "beta");
    fake.registry.projects = vec![entry("alpha"), entry("beta")];
    let mut state = ProjectsState::default();
    flow::refresh(&mut state, &fake, None).unwrap();
    assert_eq!(state.selected.as_ref().unwrap().name, "alpha");

    flow::commit_remove(&mut state, &fake, Locale::En, "alpha").unwrap();
    assert_eq!(state.projects.len(), 1);
    assert_eq!(state.selected.as_ref().unwrap().name, "beta");
}

/// 读列表失败、忘掉副本记录失败：各发一条错误通知（通知带上原因）。
#[test]
fn refresh_and_forget_copy_failures_publish_an_error_toast() {
    let seen: Rc<RefCell<Vec<(ToastTone, String)>>> = Rc::new(RefCell::new(Vec::new()));
    let seen_clone = seen.clone();
    let id = events::subscribe_notify(Rc::new(move |request: &ToastRequest| {
        seen_clone
            .borrow_mut()
            .push((request.tone, request.message.clone()));
    }));
    let failing = Fake {
        registry_result: Some(Err("boom".into())),
        ..Default::default()
    };
    let mut state = ProjectsState::default();
    assert!(flow::refresh(&mut state, &failing, None).is_err());
    assert_eq!(seen.borrow().len(), 1);
    assert_eq!(
        seen.borrow()[0],
        (ToastTone::Error, "boom".to_string())
    );
    seen.borrow_mut().clear();
    let mut fake = alpha_fixture();
    fake.forget_result = Some(Err("nope".into()));
    let mut state = ProjectsState::default();
    flow::refresh(&mut state, &fake, None).unwrap();
    flow::forget_copy(&mut state, &fake, Locale::ZhCn, "alpha", "a/r", "a");
    assert_eq!(seen.borrow().len(), 1);
    assert_eq!(seen.borrow()[0].0, ToastTone::Error);
    assert!(seen.borrow()[0].1.contains("nope"));
    events::unsubscribe_notify(id);
}
