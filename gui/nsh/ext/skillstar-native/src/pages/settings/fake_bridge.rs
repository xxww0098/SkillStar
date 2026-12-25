//! 设置页测试用的假桥：读写都记进共享日志，结果可由测试改写；阻塞调用可以由
//! 闸门卡住（[`Gate`]）。worker 上做的每一步都断言没落在引擎线程上。

use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

use super::bridge::{
    LinkCommand, LinkResult, ModeChange, SettingsBridge,
};
use super::about_state::{AboutSnapshot, GitStatus, ReleaseOutcome, ReleaseRecord, UpdateState};
use super::agent_connections_state::{AgentProfileDto, ManagedStateDto};
use super::gh_mirror_state::MirrorConfigDto;
use super::network_doctor_state::{DiagnosisDto, HostCheckDto};
use super::settings_state::{PrefsDto, ProxyDto};
use super::skill_updates_state::SkillUpdatesDto;
use super::storage_state::{
    BackupEntryDto, BackupReason, CacheCleanDto, ClearBackupsReportDto, ForceDeleteReportDto,
    IntakePreviewDto, RepairApplyDto, RepairPreviewDto, StorageOverviewDto,
};
use super::translation_state::TranslationConfigDto;

/// 一个测试关心的调用日志（线程共享）。
pub(super) type Log<T> = Arc<Mutex<Vec<T>>>;

fn log<T>() -> Log<T> {
    Arc::new(Mutex::new(Vec::new()))
}

/// 假桥：所有可变答案都是 `Arc<Mutex<..>>`，测试线程随手改。
#[derive(Clone)]
pub(super) struct FakeBridge {
    /// 页面所在的线程：worker 的每一步都不许在这儿跑。
    pub window_thread: Option<ThreadId>,
    pub prefs: Log<PrefsDto>,
    pub tray: Log<bool>,
    pub proxies: Log<ProxyDto>,
    pub updates: Log<SkillUpdatesDto>,
    pub translations: Log<TranslationConfigDto>,
    pub mirrors: Log<MirrorConfigDto>,
    pub toggles: Log<String>,
    pub deploys: Log<ModeChange>,
    pub link_calls: Log<(String, LinkCommand)>,
    pub llm_keys: Log<String>,
    pub mirror_tests: Log<String>,
    pub downloads: Log<String>,
    pub storage_ops: Log<String>,
    pub restores: Log<String>,
    pub clears: Log<()>,
    pub cache_clears: Log<()>,
    pub diagnoses: Log<()>,
    /// `storage_overview` 的读数（「只重试那一次读」的用例数它）。
    pub overview_reads: Log<()>,
    /// `list_backups` 的读数。
    pub backup_reads: Log<()>,
    /// `run_release_check` 的次数（检查挂起时键盘不碰它的用例数它）。
    pub release_checks: Log<()>,
    // ---- 可改写的答案 ----
    pub profiles: Vec<AgentProfileDto>,
    pub managed: BTreeMapOf,
    pub about: AboutSnapshot,
    pub overview: Result<StorageOverviewDto, String>,
    pub backups: Result<Vec<BackupEntryDto>, String>,
    pub models: Result<Vec<String>, String>,
    pub mirror_latency: Result<u64, String>,
    pub restore_error: Option<String>,
    pub doctor_error: Option<String>,
    /// 共享目录读的固定错误：`links(.., Inspect)` 一直返回它。
    pub link_error: Option<String>,
    /// 卡住的诊断：测试放行前 `run_doctor` 一直不回来。
    pub doctor_gate: Option<Gate>,
    /// 卡住的存储作业。
    pub storage_gate: Option<Gate>,
}

impl Default for FakeBridge {
    /// 默认答案都「能读出一份空的」：具体用例自己改写字段。
    fn default() -> Self {
        Self {
            window_thread: None,
            prefs: log(),
            tray: log(),
            proxies: log(),
            updates: log(),
            translations: log(),
            mirrors: log(),
            toggles: log(),
            deploys: log(),
            link_calls: log(),
            llm_keys: log(),
            mirror_tests: log(),
            downloads: log(),
            storage_ops: log(),
            restores: log(),
            clears: log(),
            cache_clears: log(),
            diagnoses: log(),
            overview_reads: log(),
            backup_reads: log(),
            release_checks: log(),
            profiles: Vec::new(),
            managed: Default::default(),
            about: Default::default(),
            overview: Ok(Default::default()),
            backups: Ok(Vec::new()),
            models: Ok(Vec::new()),
            mirror_latency: Ok(0),
            restore_error: None,
            doctor_error: None,
            link_error: None,
            doctor_gate: None,
            storage_gate: None,
        }
    }
}

impl FakeBridge {
    /// 不在页面的线程上：真正去了后台。
    pub fn off(&self) {
        assert_ne!(
            self.window_thread,
            Some(std::thread::current().id()),
            "bridge work must not run on the page thread"
        );
    }

}

pub(super) type BTreeMapOf = std::collections::BTreeMap<String, ManagedStateDto>;

/// 一份 agent 档；`enabled` 给开关的初值。
pub(super) fn profile(id: &str, enabled: bool) -> AgentProfileDto {
    AgentProfileDto {
        id: id.to_string(),
        display_name: id.to_string(),
        icon: "bot".to_string(),
        global_skills_dir: format!("/home/u/.{id}/skills"),
        project_skills_rel: ".skillstar/skills".to_string(),
        installed: true,
        enabled,
        synced_count: 2.0,
    }
}

/// 一份像样的存储总览。
pub(super) fn overview() -> StorageOverviewDto {
    StorageOverviewDto {
        data_root_path: "/home/u/.skillstar".into(),
        hub_root_path: "/home/u/.skillstar/skills".into(),
        is_hub_under_data: true,
        config_bytes: 1024.0,
        config_path: "/home/u/.skillstar/config".into(),
        skills_data_path: "/home/u/.skillstar/skills-data".into(),
        hub_bytes: 4096.0,
        hub_path: "/home/u/.skillstar/skills".into(),
        hub_count: 12.0,
        broken_count: 1.0,
        local_count: 3.0,
        local_bytes: 512.0,
        local_path: "/home/u/.skillstar/local".into(),
        cache_bytes: 8192.0,
        cache_path: "/home/u/.skillstar/cache".into(),
        cache_count: 5.0,
        cache_unused_count: 2.0,
        cache_unused_bytes: 2048.0,
        health_issue_count: 1.0,
        health_repairable: 1.0,
        intake: vec![],
        history_count: 4.0,
        backups_count: 2.0,
        backups_bytes: 256.0,
    }
}

/// 一份备份条目；`id` 同时是 skill 名。
pub(super) fn backup(id: &str) -> BackupEntryDto {
    BackupEntryDto {
        id: id.to_string(),
        skill_name: id.to_string(),
        reason: BackupReason::Uninstall,
        created_at: "2026-01-01 00:00".into(),
        source: Some("hub".into()),
        source_url: None,
        called: None,
        size_bytes: 128.0,
        path: format!("/home/u/.skillstar/backups/{id}"),
    }
}

/// 一份网络诊断：一个 ok、一个 fail。
pub(super) fn diagnosis() -> DiagnosisDto {
    DiagnosisDto {
        proxy_enabled: false,
        proxy_type: None,
        checks: vec![
            HostCheckDto {
                id: "api".into(),
                label: "API".into(),
                url: "https://api.github.com".into(),
                status: "ok".into(),
                latency_ms: Some(42),
                detail: None,
            },
            HostCheckDto {
                id: "release".into(),
                label: "Release".into(),
                url: "https://github.com".into(),
                status: "fail".into(),
                latency_ms: None,
                detail: Some("timed out".into()),
            },
        ],
        recommendations: vec!["turn on the proxy".into()],
    }
}

/// 一份关于快照（版本 v1.2.3、git 已装）。
pub(super) fn about_snapshot() -> AboutSnapshot {
    AboutSnapshot {
        data_root: "/home/u/.skillstar".into(),
        gh_installed: false,
        gh_install_command: Some("brew install gh".into()),
        git_status: Some(GitStatus::Installed {
            version: "git version 2.40".into(),
        }),
        release_check: None,
        update: UpdateState::Idle,
        update_supported: true,
        version: "1.2.3".into(),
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

    /// 等测试放行（最多五秒）；放行一次后这道闸就拆了（`take`），
    /// 后续同桥的调用不再等。
    pub fn wait(&self) {
        let waiting = self.0.lock().expect("a gate waits only once").take();
        if let Some(waiting) = waiting {
            waiting
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
        }
    }
}

impl SettingsBridge for FakeBridge {
    fn worker(&self) -> Option<Box<dyn SettingsBridge + Send>> {
        Some(Box::new(self.clone()))
    }

    fn save_prefs(&self, prefs: &PrefsDto) -> Result<(), String> {
        self.prefs.lock().expect("log").push(prefs.clone());
        Ok(())
    }

    fn save_tray_quota_enabled(&self, enabled: bool) -> Result<(), String> {
        self.tray.lock().expect("log").push(enabled);
        Ok(())
    }

    fn save_proxy(&self, proxy: &ProxyDto) -> Result<(), String> {
        self.proxies.lock().expect("log").push(proxy.clone());
        Ok(())
    }

    fn save_skill_updates(&self, updates: &SkillUpdatesDto) -> Result<(), String> {
        self.updates.lock().expect("log").push(updates.clone());
        Ok(())
    }

    fn save_translation(&self, config: &TranslationConfigDto) -> Result<(), String> {
        self.translations.lock().expect("log").push(config.clone());
        Ok(())
    }

    fn toggle_profile(&self, agent_id: &str) -> Result<bool, String> {
        self.off();
        self.toggles.lock().expect("log").push(agent_id.to_string());
        Ok(self
            .profiles
            .iter()
            .find(|profile| profile.id == agent_id)
            .map(|profile| !profile.enabled)
            .unwrap_or(true))
    }

    fn deploy(&self, change: &ModeChange) -> Result<ss_skills::deployment::ReconcileModeReport, String> {
        self.off();
        self.deploys.lock().expect("log").push(change.clone());
        // 报告页面不深究内容，只看成功与否。
        Ok(Default::default())
    }

    fn links(&self, id: &str, _global: bool, command: LinkCommand) -> Result<LinkResult, String> {
        self.off();
        self.link_calls
            .lock()
            .expect("log")
            .push((id.to_string(), command));
        if let Some(error) = &self.link_error {
            return Err(error.clone());
        }
        Ok(LinkResult {
            snapshot: self.managed.get(id).cloned().unwrap_or_default(),
            report: None,
            removed: None,
        })
    }

    fn save_mirror_config(&self, config: &MirrorConfigDto) -> Result<(), String> {
        self.mirrors.lock().expect("log").push(config.clone());
        Ok(())
    }

    fn storage_overview(&self) -> Result<StorageOverviewDto, String> {
        self.off();
        if let Some(gate) = &self.storage_gate {
            gate.wait();
        }
        self.storage_ops.lock().expect("log").push("load".into());
        self.overview_reads.lock().expect("log").push(());
        self.overview.clone()
    }

    fn clear_all_caches(&self) -> Result<CacheCleanDto, String> {
        self.off();
        self.cache_clears.lock().expect("log").push(());
        Ok(CacheCleanDto {
            repos_removed: 3,
            history_cleared: 1,
        })
    }

    fn preview_skill_repair(&self) -> Result<RepairPreviewDto, String> {
        self.off();
        Ok(RepairPreviewDto::default())
    }

    fn apply_skill_repair(&self) -> Result<RepairApplyDto, String> {
        self.off();
        Ok(RepairApplyDto::default())
    }

    fn preview_agent_intake(&self) -> Result<IntakePreviewDto, String> {
        self.off();
        Ok(IntakePreviewDto::default())
    }

    fn apply_agent_intake(&self) -> Result<RepairApplyDto, String> {
        self.off();
        Ok(RepairApplyDto::default())
    }

    fn preview_force_delete_installed_skills(&self) -> Result<Vec<String>, String> {
        self.off();
        Ok(vec!["alpha".into(), "beta".into(), "gamma".into()])
    }

    fn uninstall_previewed_skills(
        &self,
        confirmed: Vec<String>,
    ) -> Result<Option<ForceDeleteReportDto>, String> {
        self.off();
        self.storage_ops
            .lock()
            .expect("log")
            .push(format!("uninstall:{}", confirmed.join(",")));
        Ok(Some(ForceDeleteReportDto {
            removed: confirmed,
            failed: vec![],
            kept: vec![],
        }))
    }

    fn force_delete_repo_caches(&self) -> Result<usize, String> {
        self.off();
        self.cache_clears.lock().expect("log").push(());
        Ok(4)
    }

    fn list_backups(&self) -> Result<Vec<BackupEntryDto>, String> {
        self.off();
        self.backup_reads.lock().expect("log").push(());
        self.backups.clone()
    }

    fn restore_backup(&self, id: &str) -> Result<String, String> {
        self.off();
        self.restores.lock().expect("log").push(id.to_string());
        match &self.restore_error {
            Some(error) => Err(error.clone()),
            None => Ok(format!("restored {id}")),
        }
    }

    fn clear_all_backups(&self) -> Result<ClearBackupsReportDto, String> {
        self.off();
        self.clears.lock().expect("log").push(());
        Ok(ClearBackupsReportDto {
            removed_count: 2,
            freed_bytes: 256,
        })
    }

    fn about_snapshot(&self) -> Result<AboutSnapshot, String> {
        self.off();
        Ok(self.about.clone())
    }

    fn run_release_check(&self) -> Result<ReleaseRecord, String> {
        self.off();
        self.release_checks.lock().expect("log").push(());
        Ok(ReleaseRecord {
            last_checked_unix: 0,
            current_version: "1.2.3".into(),
            outcome: ReleaseOutcome::UpToDate,
        })
    }

    fn release_record(&self) -> Result<Option<ReleaseRecord>, String> {
        self.off();
        Ok(self.about.release_check.clone())
    }

    fn start_update_download(&self, current: &str) {
        self.downloads.lock().expect("log").push(current.to_string());
    }

    fn diagnose_network(&self) -> Result<DiagnosisDto, String> {
        self.off();
        self.diagnoses.lock().expect("log").push(());
        if let Some(gate) = &self.doctor_gate {
            gate.wait();
        }
        match &self.doctor_error {
            Some(error) => Err(error.clone()),
            None => Ok(diagnosis()),
        }
    }

    fn save_llm_key(&self, key: &str) -> Result<(), String> {
        self.llm_keys.lock().expect("log").push(key.to_string());
        Ok(())
    }

    fn pull_llm_models(&self, _base_url: &str) -> Result<Vec<String>, String> {
        self.off();
        self.models.clone()
    }

    fn test_mirror(&self, url: &str) -> Result<u64, String> {
        self.off();
        self.mirror_tests.lock().expect("log").push(url.to_string());
        self.mirror_latency.clone()
    }
}
