//! 设置页通过 [`SettingsBridge`] 加载和保存配置。
//! [`RealSettingsBridge`] 在各域的读写接口和页面类型之间转换。
//! 更新 `gui_prefs.json` 时保留 accounts_* 等其他模块维护的字段。

use std::path::PathBuf;
use std::rc::Rc;

use serde_json::{Map, Value};

use crate::pages::settings::about_state::{
    AboutSnapshot, GitStatus as AboutGitStatus, InstallInstruction, ReleaseOutcome, ReleaseRecord,
    UpdateState,
};
mod agents;
use crate::pages::settings::gh_mirror_state::{MirrorConfigDto, MirrorPresetDto};
use crate::pages::settings::network_doctor_state::{DiagnosisDto, as_diagnosis};
use crate::pages::settings::settings_state::{PrefsDto, ProxyDto, ProxyScheme};
use crate::pages::settings::skill_updates_state::SkillUpdatesDto;
use crate::pages::settings::storage_state::{
    BackupEntryDto, CacheCleanDto, ClearBackupsReportDto, ForceDeleteReportDto, IntakePreviewDto,
    RepairApplyDto, RepairPreviewDto, StorageOverviewDto, as_storage_overview,
};
use crate::pages::settings::translation_state::{TranslationConfigDto, TranslationEngine};
use crate::pages::settings::view::SettingsPage;
pub use agents::{LinkCommand, LinkResult, ModeChange};
use ss_skills::deployment::ReconcileModeReport;

/// 同步等一个可能用到 `tokio::task::spawn_blocking` 的异步域 API。
/// gui/kit 没有 tokio 运行时；用一个进程级 current-thread runtime 跑完就返回。
fn block_on_tokio<F: std::future::Future>(future: F) -> F::Output {
    static RUNTIME: std::sync::OnceLock<Result<tokio::runtime::Runtime, String>> =
        std::sync::OnceLock::new();
    let runtime = RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())
    });
    match runtime {
        Ok(runtime) => runtime.block_on(future),
        Err(_) => futures::executor::block_on(future),
    }
}

/// 设置页的保存桥。错误是给页面提示的文本（`Result<_, String>` 与其它页桥一致）。
pub trait SettingsBridge {
    fn worker(&self) -> Option<Box<dyn SettingsBridge + Send>> {
        None
    }
    /// `gui_prefs.json` 的四个基础字段（language / background_style / background_run / dock_icon）。
    fn save_prefs(&self, prefs: &PrefsDto) -> Result<(), String>;
    /// `gui_prefs.json` 的 `tray_quota_enabled`（不动基础字段）。
    fn save_tray_quota_enabled(&self, enabled: bool) -> Result<(), String>;
    /// `proxy.json` 整份写。
    fn save_proxy(&self, proxy: &ProxyDto) -> Result<(), String>;
    /// `skill_updates.json` 两字段写。
    fn save_skill_updates(&self, updates: &SkillUpdatesDto) -> Result<(), String>;
    /// `translation.json` 全量写（保留盘上的 description_choices / reader_theme）。
    fn save_translation(&self, config: &TranslationConfigDto) -> Result<(), String>;
    /// `ss_skills::agents::toggle_profile`：启用开关，返回新状态。
    fn toggle_profile(&self, agent_id: &str) -> Result<bool, String>;
    fn deploy(&self, change: &ModeChange) -> Result<ReconcileModeReport, String>;
    fn links(&self, id: &str, global: bool, command: LinkCommand) -> Result<LinkResult, String>;
    /// `github_mirror.json` 整份写。
    fn save_mirror_config(&self, config: &MirrorConfigDto) -> Result<(), String>;

    // ---- 存储 / 技能修复 / 关于 / 网络诊断 / 翻译 LLM / 镜像测速 ----
    /// `ss_app::storage_maintenance::get_storage_overview`。
    fn storage_overview(&self) -> Result<StorageOverviewDto, String>;
    /// `clear_all_caches`：清全部缓存。
    fn clear_all_caches(&self) -> Result<CacheCleanDto, String>;
    /// `preview_skill_repair`：只读修复预览。
    fn preview_skill_repair(&self) -> Result<RepairPreviewDto, String>;
    /// `apply_skill_repair`：执行技能修复。
    fn apply_skill_repair(&self) -> Result<RepairApplyDto, String>;
    /// `preview_agent_intake`：纳管预览。
    fn preview_agent_intake(&self) -> Result<IntakePreviewDto, String>;
    /// `apply_agent_intake`：纳管 Agent 已装技能。
    fn apply_agent_intake(&self) -> Result<RepairApplyDto, String>;
    /// `preview_force_delete_installed_skills`：强删 Hub 的预选名单。
    fn preview_force_delete_installed_skills(&self) -> Result<Vec<String>, String>;
    /// 仅卸载用户确认的名单。名单变化时返回 None。
    fn uninstall_previewed_skills(
        &self,
        confirmed: Vec<String>,
    ) -> Result<Option<ForceDeleteReportDto>, String>;
    /// `force_delete_repo_caches`：强删全部仓库缓存，返回删除数。
    fn force_delete_repo_caches(&self) -> Result<usize, String>;
    /// `ss_skills::backup::list_backups`。
    fn list_backups(&self) -> Result<Vec<BackupEntryDto>, String>;
    /// `ss_skills::backup::restore_backup`。
    fn restore_backup(&self, id: &str) -> Result<String, String>;
    /// `ss_skills::backup::clear_all_backups`。
    fn clear_all_backups(&self) -> Result<ClearBackupsReportDto, String>;
    /// 关于抽屉的环境快照。
    fn about_snapshot(&self) -> Result<AboutSnapshot, String>;
    /// `ss_core::infra::release_check::run_check`：手动检查更新（真网）。
    /// 查到有更新的版本就直接开始后台下载。
    fn run_release_check(&self) -> Result<ReleaseRecord, String>;
    /// `ss_core::infra::release_check::last_record_for`：后台的版本检查刚写下的
    /// 记录，只认这份运行中的版本自己的。
    fn release_record(&self) -> Result<Option<ReleaseRecord>, String>;
    /// `ss_core::infra::release_update::spawn_download_now`：现在就开始（或
    /// 接着）后台下载，不等它完成；进展经 `release_update::subscribe` 回来。
    /// 没注入时什么都不做。
    fn start_update_download(&self, _current: &str) {}
    /// `ss_core::infra::release_update::prepare_restart`：再校验一遍暂存的
    /// 安装包、暂存新版本、启动换包脚本。返回 `Ok` 后调用方立刻退出，脚本
    /// 等这个进程退了再换。`Err` 是给用户看的原因。
    fn prepare_update_restart(&self, _current: &str) -> Result<(), String> {
        Err("this copy of SkillStar cannot update itself".to_string())
    }
    /// `ss_core::config::network_doctor::diagnose_network`。
    fn diagnose_network(&self) -> Result<DiagnosisDto, String>;
    /// `ss_core::translation::save_api_key`（空串即清除）。
    fn save_llm_key(&self, key: &str) -> Result<(), String>;
    /// `ss_core::translation::list_models`（用已存的密钥）。
    fn pull_llm_models(&self, base_url: &str) -> Result<Vec<String>, String>;
    /// `ss_core::config::github_mirror::test_mirror`（返回毫秒）。
    fn test_mirror(&self, url: &str) -> Result<u64, String>;
}

/// 真桥：直接调 ss-core / ss-skills 的保存 API。
pub struct RealSettingsBridge;

impl SettingsBridge for RealSettingsBridge {
    fn worker(&self) -> Option<Box<dyn SettingsBridge + Send>> {
        Some(Box::new(Self))
    }
    fn save_prefs(&self, prefs: &PrefsDto) -> Result<(), String> {
        let mut map = read_gui_prefs_map();
        map.insert(
            "language".to_string(),
            Value::String(prefs.language.clone()),
        );
        map.insert(
            "background_style".to_string(),
            Value::String(prefs.background_style.clone()),
        );
        map.insert(
            "background_run".to_string(),
            Value::Bool(prefs.background_run),
        );
        map.insert("dock_icon".to_string(), Value::Bool(prefs.dock_icon));
        write_gui_prefs_map(&map)
    }

    fn save_tray_quota_enabled(&self, enabled: bool) -> Result<(), String> {
        let mut map = read_gui_prefs_map();
        map.insert("tray_quota_enabled".to_string(), Value::Bool(enabled));
        map.remove("tray_show_percent");
        write_gui_prefs_map(&map)
    }

    fn save_proxy(&self, proxy: &ProxyDto) -> Result<(), String> {
        let config = ss_core::config::proxy::ProxyConfig {
            enabled: proxy.enabled,
            proxy_type: proxy_type_of(proxy.proxy_type),
            host: proxy.host.clone(),
            port: proxy.port,
            username: proxy.username.clone(),
            password: proxy.password.clone(),
            bypass: proxy.bypass.clone(),
        };
        ss_core::config::proxy::save_config(&config).map_err(|error| format!("{error:#}"))
    }

    fn save_skill_updates(&self, updates: &SkillUpdatesDto) -> Result<(), String> {
        let minutes = if updates.interval_minutes.is_finite() && updates.interval_minutes > 0.0 {
            updates.interval_minutes.round() as u64
        } else {
            ss_core::config::skill_updates::DEFAULT_INTERVAL_MINUTES
        };
        let config = ss_core::config::skill_updates::SkillUpdateConfig {
            auto_update: updates.auto_update,
            interval_minutes: ss_core::config::skill_updates::resolve_interval_minutes(minutes),
        };
        ss_core::config::skill_updates::save_config(&config).map_err(|error| format!("{error:#}"))
    }

    fn save_translation(&self, config: &TranslationConfigDto) -> Result<(), String> {
        let mut parsed = translation_config_of(config);
        if let Ok(disk) = ss_core::translation::load_config() {
            parsed.description_choices = disk.description_choices;
            parsed.reader_theme = disk.reader_theme;
        }
        ss_core::translation::save_config(&parsed).map_err(|error| format!("{error:#}"))
    }

    fn toggle_profile(&self, agent_id: &str) -> Result<bool, String> {
        ss_skills::agents::toggle_profile(agent_id).map_err(|error| format!("{error:#}"))
    }

    fn deploy(&self, change: &ModeChange) -> Result<ReconcileModeReport, String> {
        agents::deploy(change).map_err(|err| format!("{err:#}"))
    }

    fn links(&self, id: &str, global: bool, command: LinkCommand) -> Result<LinkResult, String> {
        agents::links(id, global, command).map_err(|err| format!("{err:#}"))
    }

    fn save_mirror_config(&self, config: &MirrorConfigDto) -> Result<(), String> {
        let config = ss_core::config::github_mirror::GitHubMirrorConfig {
            enabled: config.enabled,
            preset_id: config.preset_id.clone(),
            custom_url: config.custom_url.clone(),
            order: config.order.clone(),
        };
        ss_core::config::github_mirror::save_config(&config).map_err(|error| format!("{error:#}"))
    }

    fn storage_overview(&self) -> Result<StorageOverviewDto, String> {
        let overview = block_on_tokio(ss_app::storage_maintenance::get_storage_overview())
            .map_err(|error| format!("{error:#}"))?;
        let value = serde_json::to_value(&overview).map_err(|error| error.to_string())?;
        Ok(as_storage_overview(&value))
    }

    fn clear_all_caches(&self) -> Result<CacheCleanDto, String> {
        let result = block_on_tokio(ss_app::storage_maintenance::clear_all_caches())
            .map_err(|error| format!("{error:#}"))?;
        Ok(CacheCleanDto {
            repos_removed: result.repos_removed,
            history_cleared: result.history_cleared,
        })
    }

    fn preview_skill_repair(&self) -> Result<RepairPreviewDto, String> {
        let preview = block_on_tokio(ss_app::storage_maintenance::preview_skill_repair())
            .map_err(|error| format!("{error:#}"))?;
        Ok(RepairPreviewDto {
            issues: preview.issues,
            steps: preview.steps,
            untouched: preview.untouched,
        })
    }

    fn apply_skill_repair(&self) -> Result<RepairApplyDto, String> {
        let report = block_on_tokio(ss_app::storage_maintenance::apply_skill_repair())
            .map_err(|error| format!("{error:#}"))?;
        Ok(RepairApplyDto {
            applied: report.applied,
            failed: report.failed,
        })
    }

    fn preview_agent_intake(&self) -> Result<IntakePreviewDto, String> {
        let preview = block_on_tokio(ss_app::storage_maintenance::preview_agent_intake())
            .map_err(|error| format!("{error:#}"))?;
        Ok(IntakePreviewDto {
            steps: preview.steps,
            reported: preview.reported,
            would_apply: preview.would_apply,
        })
    }

    fn apply_agent_intake(&self) -> Result<RepairApplyDto, String> {
        let report = block_on_tokio(ss_app::storage_maintenance::apply_agent_intake())
            .map_err(|error| format!("{error:#}"))?;
        Ok(RepairApplyDto {
            applied: report.applied,
            failed: report.failed,
        })
    }

    fn preview_force_delete_installed_skills(&self) -> Result<Vec<String>, String> {
        block_on_tokio(ss_app::storage_maintenance::preview_force_delete_installed_skills())
            .map_err(|error| format!("{error:#}"))
    }

    fn uninstall_previewed_skills(
        &self,
        confirmed: Vec<String>,
    ) -> Result<Option<ForceDeleteReportDto>, String> {
        let report = block_on_tokio(ss_app::storage_maintenance::uninstall_previewed_skills(
            confirmed,
        ))
        .map_err(|error| format!("{error:#}"))?;
        Ok(report.map(|report| ForceDeleteReportDto {
            removed: report.removed,
            failed: report.failed,
            kept: report.kept,
        }))
    }

    fn force_delete_repo_caches(&self) -> Result<usize, String> {
        block_on_tokio(ss_app::storage_maintenance::force_delete_repo_caches())
            .map_err(|error| format!("{error:#}"))
    }

    fn list_backups(&self) -> Result<Vec<BackupEntryDto>, String> {
        let entries = ss_skills::backup::list_backups().map_err(|error| format!("{error:#}"))?;
        Ok(entries.iter().map(backup_dto_of).collect())
    }

    fn restore_backup(&self, id: &str) -> Result<String, String> {
        ss_skills::backup::restore_backup(id).map_err(|error| format!("{error:#}"))
    }

    fn clear_all_backups(&self) -> Result<ClearBackupsReportDto, String> {
        let (removed_count, freed_bytes) =
            ss_skills::backup::clear_all_backups().map_err(|error| format!("{error:#}"))?;
        Ok(ClearBackupsReportDto {
            removed_count,
            freed_bytes,
        })
    }

    fn about_snapshot(&self) -> Result<AboutSnapshot, String> {
        let git_status = ss_skills::git::gh_manager::check_git_status();
        let version = product_version();
        Ok(AboutSnapshot {
            data_root: ss_core::infra::paths::data_root()
                .to_string_lossy()
                .to_string(),
            gh_installed: ss_skills::git::gh_manager::is_gh_installed(),
            gh_install_command: gh_install_command(),
            git_status: Some(about_git_status_of(&git_status)),
            // 只认这份运行中的版本自己的检查结果：升级刚装完时旧版本的记录
            // 还写着「可以升级」。
            release_check: self.release_record()?,
            update: update_state_of(&ss_core::infra::release_update::state(&version)),
            update_supported: ss_core::infra::release_update::in_app_update_supported(),
            version,
        })
    }

    fn release_record(&self) -> Result<Option<ReleaseRecord>, String> {
        let version = product_version();
        Ok(ss_core::infra::release_check::last_record_for(&version)
            .as_ref()
            .map(release_record_of))
    }

    fn run_release_check(&self) -> Result<ReleaseRecord, String> {
        let current = product_version();
        let outcome = block_on_tokio(ss_core::infra::release_check::run_check(&current));
        let record = ss_core::infra::release_check::ReleaseCheckRecord {
            last_checked_unix: ss_core::infra::github_api_cooldown::now_unix(),
            current_version: current.clone(),
            outcome,
        };
        // 检查到更新的版本就悄悄下载：升级卡跟着显示进度，不用再点。
        if matches!(
            record.outcome,
            ss_core::infra::release_check::ReleaseCheckOutcome::Available { .. }
        ) {
            ss_core::infra::release_update::spawn_ensure(&current);
        }
        Ok(release_record_of(&record))
    }

    fn start_update_download(&self, current: &str) {
        ss_core::infra::release_update::spawn_download_now(current);
    }

    fn prepare_update_restart(&self, current: &str) -> Result<(), String> {
        // `{:#}` 带上整条链：是哪一步、系统说了什么。
        ss_core::infra::release_update::prepare_restart(current).map_err(|error| format!("{error:#}"))
    }

    fn diagnose_network(&self) -> Result<DiagnosisDto, String> {
        let diagnosis = block_on_tokio(ss_core::config::network_doctor::diagnose_network())
            .map_err(|error| format!("{error:#}"))?;
        let value = serde_json::to_value(&diagnosis).map_err(|error| error.to_string())?;
        Ok(as_diagnosis(&value))
    }

    fn save_llm_key(&self, key: &str) -> Result<(), String> {
        ss_core::translation::save_api_key(key).map_err(|error| format!("{error:#}"))
    }

    fn pull_llm_models(&self, base_url: &str) -> Result<Vec<String>, String> {
        let key = ss_core::translation::load_api_key();
        block_on_tokio(ss_core::translation::list_models(base_url, &key))
            .map_err(|error| error.to_string())
    }

    fn test_mirror(&self, url: &str) -> Result<u64, String> {
        block_on_tokio(ss_core::config::github_mirror::test_mirror(url))
            .map_err(|error| format!("{error:#}"))
    }
}

/// 把 ss-skills 的备份条目转成页面 DTO。
fn backup_dto_of(entry: &ss_skills::backup::BackupEntry) -> BackupEntryDto {
    use crate::pages::settings::storage_state::BackupReason as DtoReason;
    let reason = match entry.reason {
        ss_skills::backup::BackupReason::UpdateOverwrite => DtoReason::UpdateOverwrite,
        ss_skills::backup::BackupReason::CopyConflict => DtoReason::CopyConflict,
        ss_skills::backup::BackupReason::Uninstall => DtoReason::Uninstall,
    };
    BackupEntryDto {
        id: entry.id.clone(),
        skill_name: entry.skill_name.clone(),
        reason,
        created_at: entry.created_at.clone(),
        source: entry.source.clone(),
        source_url: entry.source_url.clone(),
        called: entry.called.clone(),
        size_bytes: entry.size_bytes as f64,
        path: entry.path.to_string_lossy().to_string(),
    }
}

fn about_git_status_of(status: &ss_skills::git::gh_manager::GitStatus) -> AboutGitStatus {
    match status {
        ss_skills::git::gh_manager::GitStatus::Installed { version } => AboutGitStatus::Installed {
            version: version.clone(),
        },
        ss_skills::git::gh_manager::GitStatus::NotInstalled {
            os,
            install_instructions,
            download_url,
        } => AboutGitStatus::NotInstalled {
            os: os.clone(),
            install_instructions: install_instructions
                .iter()
                .map(|item| InstallInstruction {
                    label: item.label.clone(),
                    command: item.command.clone(),
                })
                .collect(),
            download_url: download_url.clone(),
        },
    }
}

fn release_record_of(record: &ss_core::infra::release_check::ReleaseCheckRecord) -> ReleaseRecord {
    let outcome = match &record.outcome {
        ss_core::infra::release_check::ReleaseCheckOutcome::UpToDate => ReleaseOutcome::UpToDate,
        ss_core::infra::release_check::ReleaseCheckOutcome::NoPublishedRelease => {
            ReleaseOutcome::NoPublishedRelease
        }
        ss_core::infra::release_check::ReleaseCheckOutcome::Available {
            tag,
            url,
            name,
            notes,
            published_at,
            asset_name,
            asset_url,
            asset_size,
            asset_sha256,
        } => ReleaseOutcome::Available {
            tag: tag.clone(),
            url: url.clone(),
            name: name.clone(),
            notes: notes.clone(),
            published_at: published_at.clone(),
            asset_name: asset_name.clone(),
            asset_url: asset_url.clone(),
            asset_size: *asset_size,
            asset_sha256: asset_sha256.clone(),
        },
        ss_core::infra::release_check::ReleaseCheckOutcome::RateLimited { resets_at_unix } => {
            ReleaseOutcome::RateLimited {
                resets_at_unix: i64::try_from(*resets_at_unix).unwrap_or(i64::MAX),
            }
        }
        ss_core::infra::release_check::ReleaseCheckOutcome::Failed { reason } => {
            ReleaseOutcome::Failed {
                reason: reason.clone(),
            }
        }
    };
    ReleaseRecord {
        last_checked_unix: record.last_checked_unix as i64,
        current_version: record.current_version.clone(),
        outcome,
    }
}

pub(crate) fn update_state_of(state: &ss_core::infra::release_update::UpdateState) -> UpdateState {
    use ss_core::infra::release_update::UpdateState as Domain;
    match state {
        Domain::Idle => UpdateState::Idle,
        Domain::Downloading { tag, received, total } => UpdateState::Downloading {
            tag: tag.clone(),
            received: *received,
            total: *total,
        },
        Domain::Ready {
            tag,
            version,
            asset_name,
        } => UpdateState::Ready {
            tag: tag.clone(),
            version: version.clone(),
            asset_name: asset_name.clone(),
        },
        Domain::Failed { tag, reason } => UpdateState::Failed {
            tag: tag.clone(),
            reason: reason.clone(),
        },
    }
}

/// 根 [package].version：ss-gui-kit 自己的 0.1.0 不是产品版本。
pub fn product_version() -> String {
    const MANIFEST: &str = include_str!("../../../../../Cargo.toml");
    let mut in_package = false;
    for line in MANIFEST.lines() {
        let line = line.trim();
        if line == "[package]" {
            in_package = true;
            continue;
        }
        if in_package {
            if line.starts_with('[') {
                break;
            }
            if let Some(value) = line.strip_prefix("version") {
                let value = value.trim_start().trim_start_matches('=').trim();
                return value.trim_matches('"').to_string();
            }
        }
    }
    env!("CARGO_PKG_VERSION").to_string()
}

fn gh_install_command() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        Some("brew install gh".to_string())
    }
    #[cfg(target_os = "windows")]
    {
        Some("winget install --id GitHub.cli".to_string())
    }
    #[cfg(target_os = "linux")]
    {
        Some("sudo apt install gh".to_string())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        None
    }
}

/// 真桥构造（与其它页 `bridge::real_bridge()` 同款）。
pub fn real_bridge() -> Rc<dyn SettingsBridge> {
    Rc::new(RealSettingsBridge)
}

/// `ShellView::new_bootstrapped` 的注入点：在 settings 块把
/// `real_data::load_settings_state()` 的结果赋给 `page.state` 之后调一次
/// `attach_settings_bridge(page)`（或 `page.set_bridge(real_bridge())`）。
///
/// 本任务不改 shell.rs；接线时在 shell.rs 的 settings 块 `cx.notify()` 前补：
///
/// ```ignore
/// crate::pages::settings::bridge::attach_settings_bridge(page);
/// ```
pub fn attach_settings_bridge(page: &mut SettingsPage) {
    page.set_bridge(real_bridge());
    page.agent_loads.live = true;
}

// ---- 读盘：load_settings_state() 的首屏初值（读失败一律回落默认） ----

fn gui_prefs_path() -> PathBuf {
    ss_core::infra::paths::config_dir().join("gui_prefs.json")
}

fn read_gui_prefs_map() -> Map<String, Value> {
    let parsed = std::fs::read_to_string(gui_prefs_path())
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    match parsed {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

fn write_gui_prefs_map(map: &Map<String, Value>) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(map).map_err(|error| error.to_string())?;
    text.push('\n');
    ss_core::infra::fs_ops::atomic_write(&gui_prefs_path(), text.as_bytes())
        .map_err(|error| error.to_string())
}

/// `gui_prefs.json` 的界面四字段 + tray_quota_enabled。
pub fn load_gui_prefs() -> PrefsDto {
    let map = read_gui_prefs_map();
    PrefsDto {
        language: map
            .get("language")
            .and_then(Value::as_str)
            .unwrap_or("zh-CN")
            .to_string(),
        background_style: map
            .get("background_style")
            .and_then(Value::as_str)
            .unwrap_or("current")
            .to_string(),
        background_run: map
            .get("background_run")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        tray_quota_enabled: crate::tray_quota_prefs::parse_tray_quota_prefs(
            map.get("tray_quota_enabled").and_then(Value::as_bool),
        )
        .enabled,
        // 缺键或类型不对都按「显示 Dock 图标」读，升级上来的用户看到的和从前一样。
        dock_icon: map
            .get("dock_icon")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    }
}

/// `proxy.json` → 页面 DTO（缺文件是 ProxyConfig::default，带默认 bypass）。
pub fn load_proxy() -> ProxyDto {
    let config = ss_core::config::proxy::load_config().unwrap_or_default();
    ProxyDto {
        enabled: config.enabled,
        proxy_type: ProxyScheme::parse(config.proxy_type.as_scheme()),
        host: config.host,
        port: config.port,
        username: config.username,
        password: config.password,
        bypass: config.bypass,
    }
}

/// `translation.json` → 页面 DTO。
pub fn load_translation() -> TranslationConfigDto {
    let config = ss_core::translation::load_config().unwrap_or_default();
    translation_dto_of(&config)
}

/// 翻译 API key 是否已存（`llm_key_saved` 只给标记，不回显内容）。
pub fn load_llm_key_saved() -> bool {
    !ss_core::translation::load_api_key().trim().is_empty()
}

/// `skill_updates.json` → 页面 DTO。
pub fn load_skill_updates() -> SkillUpdatesDto {
    let config = ss_core::config::skill_updates::load_config().unwrap_or_default();
    SkillUpdatesDto {
        auto_update: config.auto_update,
        interval_minutes: config.interval_minutes as f64,
    }
}

/// `github_mirror.json` → 页面 DTO（load_config 已 normalized）。
pub fn load_mirror_config() -> MirrorConfigDto {
    let config = ss_core::config::github_mirror::load_config().unwrap_or_default();
    MirrorConfigDto {
        enabled: config.enabled,
        preset_id: config.preset_id,
        custom_url: config.custom_url,
        order: config.order,
    }
}

/// `github_mirror::builtin_presets()` → 页面 DTO。
pub fn load_mirror_presets() -> Vec<MirrorPresetDto> {
    ss_core::config::github_mirror::builtin_presets()
        .into_iter()
        .map(|preset| MirrorPresetDto {
            id: preset.id,
            name: preset.name,
            url: preset.url,
            supports_clone: preset.supports_clone,
        })
        .collect()
}

fn proxy_type_of(scheme: ProxyScheme) -> ss_core::config::proxy::ProxyType {
    match scheme {
        ProxyScheme::Http => ss_core::config::proxy::ProxyType::Http,
        ProxyScheme::Https => ss_core::config::proxy::ProxyType::Https,
        ProxyScheme::Socks5 => ss_core::config::proxy::ProxyType::Socks5,
        ProxyScheme::Socks5h => ss_core::config::proxy::ProxyType::Socks5h,
    }
}

fn translation_dto_of(config: &ss_core::translation::TranslationConfig) -> TranslationConfigDto {
    TranslationConfigDto {
        engine: match config.engine {
            ss_core::translation::Engine::Machine => TranslationEngine::Machine,
            ss_core::translation::Engine::Llm => TranslationEngine::Llm,
        },
        translate_descriptions: config.translate_descriptions,
        translate_skill_md: config.translate_skill_md,
        description_choices: config
            .description_choices
            .iter()
            .map(|(name, choice)| (name.clone(), *choice))
            .collect(),
        reader_theme: config.reader_theme.clone(),
        target_lang: config.target_lang.clone(),
        llm_base_url: config.llm_base_url.clone(),
        llm_model: config.llm_model.clone(),
        llm_model_pinned: config.llm_model_pinned,
    }
}

fn translation_config_of(dto: &TranslationConfigDto) -> ss_core::translation::TranslationConfig {
    ss_core::translation::TranslationConfig {
        engine: match dto.engine {
            TranslationEngine::Machine => ss_core::translation::Engine::Machine,
            TranslationEngine::Llm => ss_core::translation::Engine::Llm,
        },
        translate_descriptions: dto.translate_descriptions,
        translate_skill_md: dto.translate_skill_md,
        description_choices: dto
            .description_choices
            .iter()
            .map(|(name, choice)| (name.clone(), *choice))
            .collect(),
        reader_theme: dto.reader_theme.clone(),
        target_lang: dto.target_lang.clone(),
        llm_base_url: dto.llm_base_url.clone(),
        llm_model: dto.llm_model.clone(),
        llm_model_pinned: dto.llm_model_pinned,
    }
}
