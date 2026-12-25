//! MCP 页流程测试用的假桥：读和写都在 worker（阻塞线程）上做，每一次都断言没落在
//! 引擎线程上；调用可由测试用闸门卡住（`on_read` / `on_write`）。Kit 的
//! `RecordingBridge` 是同步替身，这里的形状照 [`crate::pages::skill_cards::fake_bridge`]：
//! worker 在派发那一刻冻结快照，写仍落回共享数据。

use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

use super::{
    bridge::McpBridge,
    types::{
        BackupEntry, BackupRestoreResult, CheckResult, ConflictStrategy, FoundServer,
        LibraryDelta, LibrarySnapshot, McpActivity, McpAgentTarget, McpPeriod, McpRouterConfigResult,
        McpRouterStatus, McpServerRecord, ParsedPasteResult, ProjectSnippet, StoreInputSpec,
        StoreInstallRequest, StoreItem, StoreSearchResponse, SyncWarning,
    },
};

pub(super) type ReadHook = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Clone, Default)]
pub(super) struct FakeBridge {
    /// 每次域调用前钩一下（参数是调用的名字）；闸门在这里卡。
    pub on_read: Option<ReadHook>,
    /// 每次写入前钩一下。
    pub on_write: Option<ReadHook>,
    /// 出错口径在调用时读：测试在请求飞着的时候换它也来得及（下一笔才用新值）。
    pub save_error: Arc<Mutex<Option<String>>>,
    pub remove_error: Arc<Mutex<Option<String>>>,
    pub sync_error: Arc<Mutex<Option<String>>>,
    pub parse_error: Arc<Mutex<Option<String>>>,
    pub install_error: Arc<Mutex<Option<String>>>,
    pub store_error: Arc<Mutex<Option<String>>>,
    pub router_error: Arc<Mutex<Option<String>>>,
    /// 路由配置成功的告警（取一次就没了，Kit 的 `router_warning`）。
    pub router_warning: Arc<Mutex<Option<String>>>,
    pub restore_error: Arc<Mutex<Option<String>>>,
    pub calls_error: Arc<Mutex<Option<String>>>,
    /// 写入的回包：所有 save / pause / install / toggle 落这一份（Kit 的 `delta`）。
    pub delta: Arc<Mutex<LibraryDelta>>,
    /// snapshot / sync_all / import_found 的回包。
    pub snapshot: Arc<Mutex<LibrarySnapshot>>,
    /// 解析粘贴的回包（None 时按空解析成功）。
    pub parsed: Arc<Mutex<Option<Result<ParsedPasteResult, String>>>>,
    /// 商店查询的回包。
    pub store_response: Arc<Mutex<StoreSearchResponse>>,
    /// 监控读数的回包。
    pub activity: Arc<Mutex<McpActivity>>,
    /// 路由状态的回包；set_router_config 也写它（端口 / 开关落下来）。
    pub router: Arc<Mutex<McpRouterStatus>>,
    /// 备份列表与恢复结果。
    pub backups: Arc<Mutex<Vec<BackupEntry>>>,
    pub restored_removed_new_file: Arc<Mutex<bool>>,
    /// 项目片段的回包。
    pub snippets: Arc<Mutex<Vec<ProjectSnippet>>>,
    /// 安装请求落在哪儿（Kit 的 `last_install`）。
    pub last_install: Arc<Mutex<Option<StoreInstallRequest>>>,
    /// 调用记录：名字按 Kit 的口径拼（`set_server_paused:alpha:true`）。
    pub calls: Arc<Mutex<Vec<String>>>,
    /// 页面所在的线程：worker 的每一步都不许在这儿跑。
    pub window_thread: Option<ThreadId>,
    /// worker 里带走的快照：定在派发那一刻。
    pub frozen: Option<LibrarySnapshot>,
    pub frozen_delta: Option<LibraryDelta>,
}

impl FakeBridge {
    /// 一份最简快照：一个 agent（codex，已装），没有服务。
    #[allow(dead_code, reason = "最小快照是写新用例时的起手式；当前用例都自备快照")]
    pub(super) fn empty_snapshot() -> LibrarySnapshot {
        LibrarySnapshot {
            servers: Vec::new(),
            agents: vec![McpAgentTarget {
                id: "codex".into(),
                name: "Codex".into(),
                installed: true,
                ..Default::default()
            }],
            found: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub(super) fn server(name: &str, paused: bool) -> McpServerRecord {
        McpServerRecord {
            name: name.into(),
            paused,
            ..Default::default()
        }
    }

    /// 不在页面的线程上：真正去了后台。
    fn off_the_page(&self) {
        assert_ne!(self.window_thread, Some(std::thread::current().id()));
    }

    fn frozen_snapshot(&self) -> LibrarySnapshot {
        self.snapshot
            .lock()
            .expect("the fake snapshot locks")
            .clone()
    }

    fn frozen_delta(&self) -> LibraryDelta {
        self.delta.lock().expect("the fake delta locks").clone()
    }

    /// worker 冻结读：回包内容定在派发那一刻；写仍落在共享数据上。
    fn frozen_worker(&self) -> Self {
        let mut worker = self.clone();
        worker.frozen = Some(self.frozen_snapshot());
        worker.frozen_delta = Some(self.frozen_delta());
        worker
    }

    fn read(&self, name: &str) {
        self.off_the_page();
        self.record(name);
        if let Some(hook) = &self.on_read {
            hook(name);
        }
    }

    fn write(&self, name: &str) {
        self.off_the_page();
        self.record(name);
        if let Some(hook) = &self.on_write {
            hook(name);
        }
    }

    fn record(&self, name: &str) {
        self.calls
            .lock()
            .expect("the fake calls lock")
            .push(name.to_string());
    }

    fn delta(&self) -> LibraryDelta {
        self.frozen_delta
            .clone()
            .unwrap_or_else(|| self.frozen_delta())
    }

    fn snapshot(&self) -> LibrarySnapshot {
        self.frozen.clone().unwrap_or_else(|| self.frozen_snapshot())
    }
}

fn names(servers: &[McpServerRecord]) -> String {
    servers
        .iter()
        .map(|server| server.name.as_str())
        .collect::<Vec<_>>()
        .join(",")
}

fn conflict(strategy: ConflictStrategy) -> &'static str {
    match strategy {
        ConflictStrategy::Rename => "Rename",
        ConflictStrategy::Replace => "Replace",
        ConflictStrategy::Keep => "Keep",
    }
}

impl McpBridge for FakeBridge {
    fn worker(&self) -> Option<Box<dyn McpBridge + Send>> {
        Some(Box::new(self.frozen_worker()))
    }

    fn snapshot(&self) -> Result<LibrarySnapshot, String> {
        self.read("snapshot");
        if let Some(error) = self.sync_error.lock().expect("the fake errors lock").take() {
            return Err(error);
        }
        Ok(self.snapshot())
    }

    fn save_server(
        &self,
        server: &McpServerRecord,
        original_name: Option<&str>,
        conflict_strategy: ConflictStrategy,
    ) -> Result<LibraryDelta, String> {
        self.write(&format!(
            "save_server:{}:{}:{}",
            server.name,
            original_name.unwrap_or("-"),
            conflict(conflict_strategy)
        ));
        if let Some(error) = self.save_error.lock().expect("the fake errors lock").take() {
            return Err(error);
        }
        Ok(self.delta())
    }

    fn save_servers(
        &self,
        servers: &[McpServerRecord],
        conflict_strategy: ConflictStrategy,
    ) -> Result<LibraryDelta, String> {
        self.write(&format!(
            "save_servers:{}:{}",
            names(servers),
            conflict(conflict_strategy)
        ));
        if let Some(error) = self.save_error.lock().expect("the fake errors lock").take() {
            return Err(error);
        }
        Ok(self.delta())
    }

    fn toggle_server_agent(
        &self,
        name: &str,
        agent_id: &str,
        enabled: bool,
    ) -> Result<LibraryDelta, String> {
        self.write(&format!("toggle_server_agent:{name}:{agent_id}:{enabled}"));
        Ok(self.delta())
    }

    fn set_server_agents(
        &self,
        name: &str,
        agent_ids: &[String],
    ) -> Result<LibraryDelta, String> {
        self.write(&format!("set_server_agents:{name}:{}", agent_ids.join(",")));
        Ok(self.delta())
    }

    fn set_server_paused(&self, name: &str, paused: bool) -> Result<LibraryDelta, String> {
        self.write(&format!("set_server_paused:{name}:{paused}"));
        Ok(self.delta())
    }

    fn batch_set_paused(&self, names: &[String], paused: bool) -> Result<LibraryDelta, String> {
        self.write(&format!("batch_set_paused:{}:{}", names.join(","), paused));
        Ok(self.delta())
    }

    fn remove_server(&self, name: &str) -> Result<LibraryDelta, String> {
        self.write(&format!("remove_server:{name}"));
        if let Some(error) = self
            .remove_error
            .lock()
            .expect("the fake errors lock")
            .take()
        {
            return Err(error);
        }
        Ok(self.delta())
    }

    fn batch_remove_servers(&self, names: &[String]) -> Result<LibraryDelta, String> {
        self.write(&format!("batch_remove_servers:{}", names.join(",")));
        if let Some(error) = self
            .remove_error
            .lock()
            .expect("the fake errors lock")
            .take()
        {
            return Err(error);
        }
        Ok(self.delta())
    }

    fn import_found_server(
        &self,
        agent_id: &str,
        name: &str,
        conflict_strategy: ConflictStrategy,
    ) -> Result<LibrarySnapshot, String> {
        self.write(&format!(
            "import_found_server:{agent_id}:{name}:{}",
            conflict(conflict_strategy)
        ));
        if let Some(error) = self.sync_error.lock().expect("the fake errors lock").take() {
            return Err(error);
        }
        Ok(self.snapshot())
    }

    fn remove_found_server(&self, agent_id: &str, name: &str) -> Result<LibrarySnapshot, String> {
        self.write(&format!("remove_found_server:{agent_id}:{name}"));
        Ok(self.snapshot())
    }

    fn sync_all(&self) -> Result<LibrarySnapshot, String> {
        self.write("sync_all");
        if let Some(error) = self.sync_error.lock().expect("the fake errors lock").take() {
            return Err(error);
        }
        Ok(self.snapshot())
    }

    fn parse_paste(&self, raw: &str) -> Result<ParsedPasteResult, String> {
        self.write(&format!("parse_paste:{raw}"));
        if let Some(error) = self
            .parse_error
            .lock()
            .expect("the fake errors lock")
            .take()
        {
            return Err(error);
        }
        if let Some(parsed) = self.parsed.lock().expect("the fake parsed lock").clone() {
            return parsed;
        }
        Ok(ParsedPasteResult {
            servers: Vec::new(),
            detected_kind: String::new(),
        })
    }

    fn check_server(&self, name: &str) -> Result<CheckResult, String> {
        self.write(&format!("check_server:{name}"));
        Ok(CheckResult {
            ok: true,
            server_name: name.into(),
            tools: vec![crate::pages::mcp::types::DiscoveredTool {
                name: "list".into(),
                description: String::new(),
            }],
            ..Default::default()
        })
    }

    fn list_backups(&self, limit: Option<u32>) -> Result<Vec<BackupEntry>, String> {
        self.read(&format!(
            "list_backups:{}",
            limit.map(|n| n.to_string()).unwrap_or_else(|| "-".into())
        ));
        Ok(self
            .backups
            .lock()
            .expect("the fake backups lock")
            .clone())
    }

    fn restore_backup(&self, backup_id: &str) -> Result<BackupRestoreResult, String> {
        self.write(&format!("restore_backup:{backup_id}"));
        if let Some(error) = self
            .restore_error
            .lock()
            .expect("the fake errors lock")
            .take()
        {
            return Err(error);
        }
        Ok(BackupRestoreResult {
            id: backup_id.to_string(),
            target_path: String::new(),
            removed_new_file: *self
                .restored_removed_new_file
                .lock()
                .expect("the fake restore flag locks"),
            restored_bytes: 0,
        })
    }

    fn install_store_server(&self, request: &StoreInstallRequest) -> Result<LibraryDelta, String> {
        self.write(&format!("install_store_server:{}", request.item.id));
        if let Some(error) = self
            .install_error
            .lock()
            .expect("the fake errors lock")
            .take()
        {
            return Err(error);
        }
        *self
            .last_install
            .lock()
            .expect("the fake install lock") = Some(request.clone());
        Ok(self.delta())
    }

    fn query_store(
        &self,
        query: &str,
        online: bool,
        limit: u32,
    ) -> Result<StoreSearchResponse, String> {
        self.read(&format!("query_store:{query}:{online}:{limit}"));
        if let Some(error) = self
            .store_error
            .lock()
            .expect("the fake errors lock")
            .take()
        {
            return Err(error);
        }
        Ok(self
            .store_response
            .lock()
            .expect("the fake store lock")
            .clone())
    }

    fn project_snippets(
        &self,
        agents: &[String],
        project_root: Option<&str>,
    ) -> Result<Vec<ProjectSnippet>, String> {
        self.read(&format!(
            "project_snippets:{}:{}",
            agents.join(","),
            project_root.unwrap_or("-")
        ));
        Ok(self
            .snippets
            .lock()
            .expect("the fake snippets lock")
            .clone())
    }

    fn calls_activity(&self, period: &str) -> Result<McpActivity, String> {
        self.read(&format!("calls_activity:{period}"));
        if let Some(error) = self
            .calls_error
            .lock()
            .expect("the fake errors lock")
            .take()
        {
            return Err(error);
        }
        Ok(self
            .activity
            .lock()
            .expect("the fake activity lock")
            .clone())
    }

    fn calls_clear(&self) -> Result<(), String> {
        self.write("calls_clear");
        Ok(())
    }

    fn router_status(&self) -> Result<McpRouterStatus, String> {
        self.read("router_status");
        Ok(self.router.lock().expect("the fake router lock").clone())
    }

    fn set_router_config(
        &self,
        enabled: bool,
        port: Option<u16>,
    ) -> Result<McpRouterConfigResult, String> {
        self.write(&format!(
            "set_router_config:{enabled}:{}",
            match port {
                Some(port) => format!("Some({port})"),
                None => "None".to_string(),
            }
        ));
        let mut router = self.router.lock().expect("the fake router lock");
        router.enabled = enabled;
        if let Some(port) = port {
            router.port = u32::from(port);
            router.url = format!("http://127.0.0.1:{port}");
        }
        if let Some(error) = self
            .router_error
            .lock()
            .expect("the fake errors lock")
            .take()
        {
            return Err(error);
        }
        let warning = self
            .router_warning
            .lock()
            .expect("the fake errors lock")
            .take();
        Ok(McpRouterConfigResult {
            status: router.clone(),
            warning,
        })
    }
}

/// 测试用的一只发现项。
#[allow(dead_code, reason = "发现项构造器：现有用例直接摆 FoundServer 结构，后续发现条用例用它")]
pub(super) fn found(agent_id: &str, agent_name: &str, server: McpServerRecord) -> FoundServer {
    FoundServer {
        agent_id: agent_id.into(),
        agent_name: agent_name.into(),
        config_path: String::new(),
        format: String::new(),
        server,
    }
}

/// 测试用的一条商店条目。
pub(super) fn store_item(id: &str, title: &str) -> StoreItem {
    StoreItem {
        id: id.into(),
        name: title.into(),
        title: title.into(),
        ..Default::default()
    }
}

/// 测试用的一条配置项规格。
pub(super) fn input_spec(key: &str, required: bool, secret: bool) -> StoreInputSpec {
    StoreInputSpec {
        key: key.into(),
        required,
        secret,
        ..Default::default()
    }
}

/// 测试用的一条备份条目。
pub(super) fn backup(id: &str) -> BackupEntry {
    BackupEntry {
        id: id.into(),
        file_name: format!("{id}.json"),
        target_path: Some(format!("/tmp/backups/{id}.json")),
        existed: true,
        size_bytes: 12,
        created_at: "2026-01-01 00:00:00".into(),
    }
}

#[allow(dead_code, reason = "测试要构造不同周期的聚合（period 测试）")]
pub(super) fn period(p: McpPeriod) -> McpPeriod {
    p
}

#[allow(dead_code, reason = "测试要构造告警（同步失败条）")]
pub(super) fn warning(agent_id: &str, message: &str) -> SyncWarning {
    SyncWarning {
        agent_id: agent_id.into(),
        path: String::new(),
        code: "demo".into(),
        message: message.into(),
    }
}
