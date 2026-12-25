//! 卡组页流程测试用的假桥：四个域桥一份实现，读和写都在 worker（阻塞线程）上做，
//! 每一次都断言没落在引擎线程上；调用可以由测试用闸门卡住（`on_read` / `on_write`）。

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

use crate::pages::skill_cards::{
    bridge::{CreateGroupBridge, DeckImportBridge, DeckShareBridge, SkillCardsBridge},
    create_group_logic::DeckSkillRow,
    create_group_state::CommitPayload,
    deck_import_state::{ImportDone, ParsedShareCode},
    deck_query::{AgentRailProfile, DeckRecord, DeckSnapshot, LinkReport},
    share_sheet_state::{ShareCodeOutcome, ShareDeck},
};

pub(super) type ReadHook = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Clone, Default)]
pub(super) struct FakeBridge {
    /// 每次域调用前钩一下（参数是调用的名字）；闸门在这里卡。
    pub on_read: Option<ReadHook>,
    /// 每次写入（toggle / 行操作 / 安装）前钩一下。
    pub on_write: Option<ReadHook>,
    /// 出错口径在调用时读：测试在请求飞着的时候换它也来得及（下一笔才用新值）。
    pub snapshot_error: Arc<Mutex<Option<String>>>,
    pub toggle_error: Arc<Mutex<Option<String>>>,
    pub commit_error: Arc<Mutex<Option<String>>>,
    pub import_error: Arc<Mutex<Option<String>>>,
    /// 快照可变：测试在请求飞着的时候改它，验证页面只认最新一代。
    pub snapshot: Arc<Mutex<DeckSnapshot>>,
    /// worker 里读的快照：定在派发那一刻（写仍落在共享的 [`Self::snapshot`] 上）。
    pub frozen: Option<DeckSnapshot>,
    pub rows: Vec<DeckSkillRow>,
    pub existing_names: Vec<String>,
    pub share_code: String,
    /// 分享码里不含的本机成员数（`local_count`）：大于 0 时卡上出「不含」那一行。
    pub share_local: usize,
    pub export_path: String,
    /// 页面所在的线程：worker 的每一步都不许在这儿跑。
    pub window_thread: Option<ThreadId>,
    pub commits: Arc<Mutex<Vec<CommitPayload>>>,
    pub duplicates: Arc<Mutex<Vec<String>>>,
    pub deletes: Arc<Mutex<Vec<String>>>,
    /// 安装过什么（分享码的卡组名 / .agd 的路径）。
    pub installs: Arc<Mutex<Vec<String>>>,
}

impl FakeBridge {
    /// 把一份卡组表装进快照：装了 demo / extra 两个成员技能，agent 只有 codex。
    pub(super) fn with_decks(decks: Vec<DeckRecord>) -> Self {
        Self {
            snapshot: Arc::new(Mutex::new(DeckSnapshot {
                decks,
                installed_skills: vec!["demo".into(), "extra".into()],
                agents: vec![agent("codex", "Codex")],
            })),
            share_code: "nsh://share/demo-deck".into(),
            export_path: "/tmp/demo-deck.agd".into(),
            ..Default::default()
        }
    }

    /// 不在页面的线程上：真正去了后台。
    fn off_the_page(&self) {
        assert_ne!(self.window_thread, Some(std::thread::current().id()));
    }

    /// worker 里带走的快照在派发那一刻冻结：请求飞着的时候测试改共享快照，
    /// 在飞的读也不会看到（页面「只认最新一代」的验证因此是确定的）。
    fn frozen_snapshot(&self) -> DeckSnapshot {
        self.snapshot
            .lock()
            .expect("the fake snapshot locks")
            .clone()
    }
    /// worker 冻结读：快照内容定在派发那一刻；Arc 与句柄共享，worker 里的写
    /// （toggle / 删除 / 复制）落回同一份，事后的补读看得见（真实桥同款）。
    fn frozen_worker(&self) -> Self {
        let mut worker = self.clone();
        worker.frozen = Some(self.frozen_snapshot());
        worker
    }

    fn read(&self, name: &str) {
        self.off_the_page();
        if let Some(hook) = &self.on_read {
            hook(name);
        }
    }

    fn write(&self, name: &str) {
        self.off_the_page();
        if let Some(hook) = &self.on_write {
            hook(name);
        }
    }
}

/// 测试用的一张卡组：成员技能、链接到的 agent。
pub(super) fn deck(id: &str, name: &str, skills: &[&str], agents: &[&str]) -> DeckRecord {
    DeckRecord {
        id: id.into(),
        name: name.into(),
        description: format!("the {name} deck"),
        icon: "*".into(),
        skills: skills.iter().map(|skill| (*skill).into()).collect(),
        skill_sources: BTreeMap::new(),
        default_agent: "codex".into(),
        agent_links: Some(agents.iter().map(|agent| (*agent).into()).collect()),
        member_agent_links: None,
        agent_link_states: None,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

pub(super) fn agent(id: &str, display_name: &str) -> AgentRailProfile {
    AgentRailProfile {
        id: id.into(),
        display_name: display_name.into(),
        icon: None,
    }
}

pub(super) fn skill_row(name: &str) -> DeckSkillRow {
    DeckSkillRow {
        name: name.into(),
        description: format!("the {name} skill"),
    }
}

impl SkillCardsBridge for FakeBridge {
    fn worker(&self) -> Option<Box<dyn SkillCardsBridge + Send>> {
        Some(Box::new(self.frozen_worker()))
    }

    fn snapshot(&self) -> Result<DeckSnapshot, String> {
        self.read("snapshot");
        if self.snapshot_error.lock().expect("the fake errors lock").is_some() {
            return Err("snapshot failed".into());
        }
        if let Some(frozen) = &self.frozen {
            return Ok(frozen.clone());
        }
        Ok(self.frozen_snapshot())
    }

    fn toggle_deck_agent(
        &self,
        deck_id: &str,
        agent_id: &str,
        enable: bool,
    ) -> Result<LinkReport, String> {
        self.write("toggle");
        if self.toggle_error.lock().expect("the fake errors lock").is_some() {
            return Err("link failed".into());
        }
        // 写落在快照上：事后的补读看到的才是写完的状态（真实桥同款）。
        let mut snapshot = self.snapshot.lock().expect("the fake snapshot locks");
        if let Some(deck) = snapshot.decks.iter_mut().find(|deck| deck.id == deck_id) {
            let mut links = deck.agent_links.clone().unwrap_or_default();
            if enable {
                if !links.iter().any(|link| link == agent_id) {
                    links.push(agent_id.to_string());
                }
            } else {
                links.retain(|link| link != agent_id);
            }
            deck.agent_links = Some(links);
        }
        Ok(LinkReport {
            applied: vec![(deck_id.to_string(), agent_id.to_string())],
            ..Default::default()
        })
    }

    fn link_all(&self, deck_id: &str) -> Result<LinkReport, String> {
        self.write("link-all");
        // 写落在快照上（真实桥同款）：整组的成员都链上快照里的每个 agent。
        let mut snapshot = self.snapshot.lock().expect("the fake snapshot locks");
        let agents: Vec<String> = snapshot.agents.iter().map(|agent| agent.id.clone()).collect();
        let mut applied = Vec::new();
        if let Some(deck) = snapshot.decks.iter_mut().find(|deck| deck.id == deck_id) {
            for skill in &deck.skills {
                for agent in &agents {
                    applied.push((skill.clone(), agent.clone()));
                }
            }
            deck.agent_links = Some(agents);
        }
        Ok(LinkReport {
            applied,
            ..Default::default()
        })
    }

    fn duplicate_deck(&self, deck_id: &str) -> Result<(), String> {
        self.write("duplicate");
        self.duplicates
            .lock()
            .expect("the fake duplicates lock")
            .push(deck_id.to_string());
        let mut snapshot = self.snapshot.lock().expect("the fake snapshot locks");
        let source = snapshot.decks.iter().find(|deck| deck.id == deck_id).cloned();
        if let Some(mut copy) = source {
            copy.id = format!("{deck_id}-copy");
            copy.name = format!("{} copy", copy.name);
            snapshot.decks.push(copy);
        }
        Ok(())
    }

    fn delete_deck(&self, deck_id: &str) -> Result<(), String> {
        self.write("delete");
        self.deletes
            .lock()
            .expect("the fake deletes lock")
            .push(deck_id.to_string());
        self.snapshot
            .lock()
            .expect("the fake snapshot locks")
            .decks
            .retain(|deck| deck.id != deck_id);
        Ok(())
    }
}

impl CreateGroupBridge for FakeBridge {
    fn worker(&self) -> Option<Box<dyn CreateGroupBridge + Send>> {
        Some(Box::new(self.frozen_worker()))
    }

    fn installed_skill_rows(&self) -> Result<Vec<DeckSkillRow>, String> {
        self.read("create-read");
        Ok(self.rows.clone())
    }

    fn existing_deck_names(&self, _exclude_id: Option<&str>) -> Result<Vec<String>, String> {
        self.read("create-names");
        Ok(self.existing_names.clone())
    }


    fn commit_deck(&self, payload: CommitPayload) -> Result<(), String> {
        self.write("commit");
        self.commits
            .lock()
            .expect("the fake commits lock")
            .push(payload);
        if self.commit_error.lock().expect("the fake errors lock").is_some() {
            return Err("commit failed".into());
        }
        Ok(())
    }
}

impl DeckShareBridge for FakeBridge {
    fn worker(&self) -> Option<Box<dyn DeckShareBridge + Send>> {
        Some(Box::new(self.frozen_worker()))
    }

    fn build_deck_share_code(&self, deck: &ShareDeck) -> Result<ShareCodeOutcome, String> {
        self.read("share");
        Ok(ShareCodeOutcome {
            code: format!("{}#{}", self.share_code, deck.name),
            remote_count: deck.skills.len().saturating_sub(self.share_local),
            local_count: self.share_local,
        })
    }

    fn export_deck_bundle(&self, deck: &ShareDeck, _out_dir: Option<&str>) -> Result<String, String> {
        self.write("export");
        Ok(format!("{}#{}", self.export_path, deck.name))
    }

    fn reveal_in_file_manager(&self, _folder: &str) -> Result<(), String> {
        self.off_the_page();
        Ok(())
    }
}

impl DeckImportBridge for FakeBridge {
    /// 假桥只认夹具自己的写法 `nsh://share/<名字>`；别的都当解析不了。
    fn parse_share_code(&self, text: &str) -> Result<ParsedShareCode, String> {
        // Kit 同款：解析在页面上同步做（便宜、不出进程），只有安装去后台。
        let Some(name) = text.trim().strip_prefix("nsh://share/") else {
            return Err(format!("not a share code: {}", text.trim()));
        };
        Ok(ParsedShareCode {
            kind: "deck".into(),
            name: name.to_string(),
            description: String::new(),
            icon: String::new(),
            skills: vec![],
        })
    }

    /// 像不像分享码 / 仓库来源用域里真正的识别器（弹窗上的「检测到」提示条也读它们）。
    fn looks_like_share_code(&self, text: &str) -> bool {
        ss_skills::share_install::looks_like_share_code(text)
    }

    fn looks_like_repo_source(&self, text: &str) -> bool {
        ss_skills::source_resolver::looks_like_remote_source(text)
    }

    fn install_share_code(&self, parsed: &ParsedShareCode) -> Result<ImportDone, String> {
        self.write("install");
        self.installs
            .lock()
            .expect("the fake installs lock")
            .push(parsed.name.clone());
        if self.import_error.lock().expect("the fake errors lock").is_some() {
            return Err("install failed".into());
        }
        Ok(ImportDone {
            flavor: "share-code".into(),
            requested: 1,
            installed: vec!["demo".into()],
            ..Default::default()
        })
    }

    fn install_bundle(&self, path: &str) -> Result<ImportDone, String> {
        self.write("install-bundle");
        self.installs
            .lock()
            .expect("the fake installs lock")
            .push(path.to_string());
        if self.import_error.lock().expect("the fake errors lock").is_some() {
            return Err("install failed".into());
        }
        Ok(ImportDone {
            flavor: "bundle".into(),
            requested: 2,
            installed: vec!["demo".into(), "extra".into()],
            ..Default::default()
        })
    }

    fn worker(&self, _locale: crate::i18n::Locale) -> Option<Box<dyn DeckImportBridge + Send>> {
        Some(Box::new(self.frozen_worker()))
    }
}

/// 闸门：测试线程放行（[`Gate::release`]）之前，走到这儿的工作一直等着。
#[derive(Clone, Default)]
pub(super) struct Gate(Arc<Mutex<Option<std::sync::mpsc::Receiver<()>>>>);

impl Gate {
    pub fn new() -> (Self, std::sync::mpsc::Sender<()>) {
        let (release, waiting) = std::sync::mpsc::channel();
        (Self(Arc::new(Mutex::new(Some(waiting)))), release)
    }

    /// 等测试放行（最多五秒）。
    pub fn wait(&self) {
        self.0
            .lock()
            .expect("a gate is never poisoned")
            .as_ref()
            .expect("a gate waits only once")
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("the gate was not released in time");
    }
}
