//! 市场页流程测试用的假桥：所有状态放在 `Arc` / `Mutex` / 原子里，桥本体在引擎线程
//! 和 worker（阻塞线程）上都能用；每个调用都记进测试线程读得到的记录。
//!
//! 和 Kit 的 `FakeMarketplaceBridge` 同形：同步桥（[`Self::worker`] 返回 `None`）时
//! [`super::bridge::dispatch`] 当场跑，流程测试确定性最好；`sync` 关掉就走 worker。

use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::ThreadId,
};

use super::bridge::{MarketplaceBridge, TranslationFillReport};
use super::detail_state::{SkillDetailPayload, SkillDetails};
use super::detail_translate::ModelRejection;
use super::publisher::read_side::PublisherState;
use super::read_side::{PageCacheEntry, ReadSideState};
use super::types::{MarketSkill, MarketTabId, SnapshotStatusTag};

pub(super) struct FakeBridge {
    /// 同步桥：worker 返回 `None`，dispatch 当场跑（默认）；关掉则走阻塞线程。
    pub sync: bool,
    /// 页面所在的线程：worker 路径的每一步都不许在这儿跑。
    pub window_thread: Option<ThreadId>,

    pub install_calls: Arc<Mutex<Vec<(String, String)>>>,
    pub uninstall_calls: Arc<Mutex<Vec<(String, String)>>>,
    pub install_outcome: Arc<Mutex<Option<Result<String, String>>>>,
    pub detail_queue: Arc<Mutex<VecDeque<Result<SkillDetailPayload, String>>>>,
    pub detail_calls: Arc<Mutex<Vec<(String, String)>>>,
    pub sync_calls: Arc<Mutex<Vec<String>>>,
    pub sync_error: Arc<Mutex<Option<String>>>,
    pub loader_calls: Arc<Mutex<Vec<(MarketTabId, String)>>>,
    pub loader_page: Arc<Mutex<Option<PageCacheEntry>>>,
    pub seed_calls: Arc<Mutex<Vec<String>>>,
    pub seed_result: Arc<AtomicBool>,

    pub descriptions_enabled: Arc<AtomicBool>,
    pub description_choices: Arc<Mutex<HashMap<String, bool>>>,
    pub needs: Arc<AtomicBool>,
    pub lookups: Arc<Mutex<HashMap<String, String>>>,
    pub blocked: Arc<AtomicBool>,
    pub set_choice_calls: Arc<Mutex<Vec<(String, bool)>>>,
    pub fill_calls: Arc<Mutex<Vec<Vec<String>>>>,
    pub fill_done: Arc<Mutex<Option<String>>>,
    pub fill_rejection: Arc<Mutex<Option<ModelRejection>>>,
    pub fill_error: Arc<AtomicBool>,
    /// 发布者详情页的首读 / 仓库下钻：收到的名字和回包（`None` 回「没接线」的错误）。
    pub publisher_calls: Arc<Mutex<Vec<String>>>,
    pub publisher_state: Arc<Mutex<Option<PublisherState>>>,
    pub repo_calls: Arc<Mutex<Vec<String>>>,
    pub repo_state: Arc<Mutex<Option<PublisherState>>>,
}

impl Default for FakeBridge {
    fn default() -> Self {
        Self {
            // 同步桥：dispatch 当场跑，流程测试确定性最好（文档同款默认）。
            sync: true,
            window_thread: None,
            install_calls: Default::default(),
            uninstall_calls: Default::default(),
            install_outcome: Default::default(),
            detail_queue: Default::default(),
            detail_calls: Default::default(),
            sync_calls: Default::default(),
            sync_error: Default::default(),
            loader_calls: Default::default(),
            loader_page: Default::default(),
            seed_calls: Default::default(),
            seed_result: Default::default(),
            descriptions_enabled: Default::default(),
            description_choices: Default::default(),
            needs: Default::default(),
            lookups: Default::default(),
            blocked: Default::default(),
            set_choice_calls: Default::default(),
            fill_calls: Default::default(),
            fill_done: Default::default(),
            fill_rejection: Default::default(),
            fill_error: Default::default(),
            publisher_calls: Default::default(),
            publisher_state: Default::default(),
            repo_calls: Default::default(),
            repo_state: Default::default(),
        }
    }
}

// Arc 字段克隆共享；`sync` / `window_thread` 跟着复制。
impl Clone for FakeBridge {
    fn clone(&self) -> Self {
        Self {
            sync: self.sync,
            window_thread: self.window_thread,
            install_calls: self.install_calls.clone(),
            uninstall_calls: self.uninstall_calls.clone(),
            install_outcome: self.install_outcome.clone(),
            detail_queue: self.detail_queue.clone(),
            detail_calls: self.detail_calls.clone(),
            sync_calls: self.sync_calls.clone(),
            sync_error: self.sync_error.clone(),
            loader_calls: self.loader_calls.clone(),
            loader_page: self.loader_page.clone(),
            seed_calls: self.seed_calls.clone(),
            seed_result: self.seed_result.clone(),
            descriptions_enabled: self.descriptions_enabled.clone(),
            description_choices: self.description_choices.clone(),
            needs: self.needs.clone(),
            lookups: self.lookups.clone(),
            blocked: self.blocked.clone(),
            set_choice_calls: self.set_choice_calls.clone(),
            fill_calls: self.fill_calls.clone(),
            fill_done: self.fill_done.clone(),
            fill_rejection: self.fill_rejection.clone(),
            fill_error: self.fill_error.clone(),
            publisher_calls: self.publisher_calls.clone(),
            publisher_state: self.publisher_state.clone(),
            repo_calls: self.repo_calls.clone(),
            repo_state: self.repo_state.clone(),
        }
    }
}

impl FakeBridge {
    pub(super) fn set_sync_error(&self, error: Option<&str>) {
        *self.sync_error.lock().unwrap_or_else(|poison| poison.into_inner()) =
            error.map(str::to_owned);
    }
}

impl MarketplaceBridge for FakeBridge {
    fn worker(&self) -> Option<Box<dyn MarketplaceBridge + Send>> {
        if self.sync {
            return None;
        }
        if let Some(window_thread) = self.window_thread {
            assert_ne!(window_thread, std::thread::current().id());
        }
        Some(Box::new(self.clone()))
    }

    fn load_page(&self, tab: MarketTabId, query: &str) -> Result<PageCacheEntry, String> {
        self.loader_calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push((tab, query.to_owned()));
        match self
            .loader_page
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
        {
            Some(entry) => Ok(entry),
            None => Ok(PageCacheEntry {
                kind: "skills".into(),
                skills: Vec::new(),
                publishers: Vec::new(),
                snapshot_status: SnapshotStatusTag::Miss,
                snapshot_updated_at: None,
                snapshot_error: None,
            }),
        }
    }

    fn maybe_seed_search(&self, query: &str) -> Result<bool, String> {
        self.seed_calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(query.to_owned());
        Ok(self.seed_result.load(Ordering::SeqCst))
    }

    fn publisher_state(&self, publisher_name: &str) -> Result<PublisherState, String> {
        self.publisher_calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(publisher_name.to_owned());
        self.publisher_state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
            .ok_or_else(|| "publisher bridge is not wired".to_owned())
    }

    fn repo_state(&self, source: &str) -> Result<PublisherState, String> {
        self.repo_calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(source.to_owned());
        self.repo_state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
            .ok_or_else(|| "publisher repo bridge is not wired".to_owned())
    }

    fn install_skill(&self, url: &str, name: &str) -> Result<String, String> {
        self.install_calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push((url.to_owned(), name.to_owned()));
        match self
            .install_outcome
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
        {
            Some(outcome) => outcome,
            None => Ok(name.to_owned()),
        }
    }

    fn uninstall_skill(&self, source: &str, name: &str) -> Result<String, String> {
        self.uninstall_calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push((source.to_owned(), name.to_owned()));
        match self
            .install_outcome
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
        {
            Some(outcome) => outcome,
            None => Ok(name.to_owned()),
        }
    }

    fn skill_detail(&self, source: &str, name: &str) -> Result<SkillDetailPayload, String> {
        self.detail_calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push((source.to_owned(), name.to_owned()));
        self.detail_queue
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .pop_front()
            .unwrap_or_else(|| Err("no detail queued".to_owned()))
    }

    fn sync_scope(&self, scope: &str) -> Result<(), String> {
        self.sync_calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(scope.to_owned());
        match self
            .sync_error
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
        {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn descriptions_enabled(&self) -> bool {
        self.descriptions_enabled.load(Ordering::SeqCst)
    }

    fn description_choice(&self, name: &str) -> Option<bool> {
        self.description_choices
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .get(name)
            .copied()
    }

    fn needs_translation(&self, _text: &str) -> bool {
        self.needs.load(Ordering::SeqCst)
    }

    fn translation_lookup(&self, source: &str) -> Option<String> {
        self.lookups
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .get(source)
            .cloned()
    }

    fn descriptions_blocked(&self) -> bool {
        self.blocked.load(Ordering::SeqCst)
    }

    fn set_description_choice(&self, name: &str, translated: bool) -> Result<(), String> {
        self.set_choice_calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push((name.to_owned(), translated));
        self.description_choices
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .insert(name.to_owned(), translated);
        Ok(())
    }

    fn fill_descriptions(&self, sources: &[String]) -> Result<TranslationFillReport, String> {
        self.fill_calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(sources.to_vec());
        if self.fill_error.load(Ordering::SeqCst) {
            return Err("fill failed".to_owned());
        }
        let done_text = self
            .fill_done
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
            .unwrap_or_default();
        if !done_text.is_empty() {
            let mut lookups = self
                .lookups
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            for source in sources {
                lookups.insert(source.clone(), done_text.clone());
            }
        }
        Ok(TranslationFillReport {
            done: sources
                .iter()
                .map(|source| (source.clone(), done_text.clone()))
                .collect(),
            rejection: self
                .fill_rejection
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .clone(),
        })
    }
}

/// 一次详情载荷。
pub(super) fn detail_payload(status: &str, summary: Option<&str>) -> SkillDetailPayload {
    SkillDetailPayload {
        data: SkillDetails {
            summary: summary.map(str::to_string),
            ..Default::default()
        },
        snapshot_status: status.to_owned(),
        snapshot_updated_at: None,
        error: None,
    }
}

/// 市场页的技能夹具（`a` / hello / src）。
pub(super) fn skill_fixture() -> MarketSkill {
    MarketSkill {
        name: "a".into(),
        source: Some("src".into()),
        description: "hello".into(),
        ..Default::default()
    }
}

/// 只装着这张卡的读侧状态。
pub(super) fn skill_state(skill: MarketSkill) -> ReadSideState {
    ReadSideState {
        loading: false,
        skills: vec![skill.clone()],
        loaded_skills: vec![skill],
        ..Default::default()
    }
}
