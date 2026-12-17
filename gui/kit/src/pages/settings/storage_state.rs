//! 设置「存储」分区的桥接形状。

use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IntakeItemDto {
    pub agent_id: String,
    pub skill: String,
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StorageOverviewDto {
    pub data_root_path: String,
    pub hub_root_path: String,
    pub is_hub_under_data: bool,
    pub config_bytes: f64,
    pub config_path: String,
    pub skills_data_path: String,
    pub hub_bytes: f64,
    pub hub_path: String,
    pub hub_count: f64,
    pub broken_count: f64,
    pub local_count: f64,
    pub local_bytes: f64,
    pub local_path: String,
    pub cache_bytes: f64,
    pub cache_path: String,
    pub cache_count: f64,
    pub cache_unused_count: f64,
    pub cache_unused_bytes: f64,
    pub health_issue_count: f64,
    pub health_repairable: f64,
    pub intake: Vec<IntakeItemDto>,
    pub history_count: f64,
    pub backups_count: f64,
    pub backups_bytes: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackupReason {
    #[default]
    Uninstall,
    UpdateOverwrite,
    CopyConflict,
}

impl BackupReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uninstall => "Uninstall",
            Self::UpdateOverwrite => "UpdateOverwrite",
            Self::CopyConflict => "CopyConflict",
        }
    }
}

/// `asBackupReason`：UpdateOverwrite / CopyConflict 的 snake 别名也收；其余归 Uninstall。
pub fn as_backup_reason(value: &str) -> BackupReason {
    match value {
        "UpdateOverwrite" | "update-overwrite" => BackupReason::UpdateOverwrite,
        "CopyConflict" | "copy-conflict" => BackupReason::CopyConflict,
        _ => BackupReason::Uninstall,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BackupEntryDto {
    pub id: String,
    pub skill_name: String,
    pub reason: BackupReason,
    pub created_at: String,
    pub source: Option<String>,
    pub source_url: Option<String>,
    pub called: Option<String>,
    pub size_bytes: f64,
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ForceDeleteReportDto {
    pub removed: Vec<String>,
    pub failed: Vec<String>,
    pub kept: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CacheCleanDto {
    pub repos_removed: usize,
    pub history_cleared: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepairPreviewDto {
    pub issues: usize,
    pub steps: Vec<String>,
    pub untouched: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepairApplyDto {
    pub applied: usize,
    pub failed: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IntakePreviewDto {
    pub steps: Vec<String>,
    pub reported: Vec<String>,
    pub would_apply: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClearBackupsReportDto {
    pub removed_count: usize,
    pub freed_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteTarget {
    Hub,
    Cache,
}

impl DeleteTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hub => "hub",
            Self::Cache => "cache",
        }
    }
}

fn num(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0)
}

fn str_of(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_string()
}

/// `asStorageOverview`：宽松 JSON → StorageOverviewDto。
pub fn as_storage_overview(value: &Value) -> StorageOverviewDto {
    let intake = value
        .get("intake")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|row| IntakeItemDto {
                    agent_id: str_of(row.get("agentId")),
                    skill: str_of(row.get("skill")),
                    kind: str_of(row.get("kind")),
                })
                .collect()
        })
        .unwrap_or_default();
    StorageOverviewDto {
        data_root_path: str_of(value.get("data_root_path")),
        hub_root_path: str_of(value.get("hub_root_path")),
        is_hub_under_data: value.get("is_hub_under_data").and_then(Value::as_bool).unwrap_or(false),
        config_bytes: num(value.get("config_bytes")),
        config_path: str_of(value.get("config_path")),
        skills_data_path: str_of(value.get("skills_data_path")),
        hub_bytes: num(value.get("hub_bytes")),
        hub_path: str_of(value.get("hub_path")),
        hub_count: num(value.get("hub_count")),
        broken_count: num(value.get("broken_count")),
        local_count: num(value.get("local_count")),
        local_bytes: num(value.get("local_bytes")),
        local_path: str_of(value.get("local_path")),
        cache_bytes: num(value.get("cache_bytes")),
        cache_path: str_of(value.get("cache_path")),
        cache_count: num(value.get("cache_count")),
        cache_unused_count: num(value.get("cache_unused_count")),
        cache_unused_bytes: num(value.get("cache_unused_bytes")),
        health_issue_count: num(value.get("health_issue_count")),
        health_repairable: num(value.get("health_repairable")),
        intake,
        history_count: num(value.get("history_count")),
        backups_count: num(value.get("backups_count")),
        backups_bytes: num(value.get("backups_bytes")),
    }
}

/// `confirmKeyOf`。
pub fn confirm_key_of(target: DeleteTarget) -> &'static str {
    match target {
        DeleteTarget::Hub => "settings.confirmForceDeleteHub",
        DeleteTarget::Cache => "settings.confirmForceDelete",
    }
}

/// `hubRelative`：Hub 相对 Data 的路径（大小写不敏感前缀；不对则 .agents）。
pub fn hub_relative(parent: &str, child: &str) -> String {
    let p = parent.replace('\\', "/").trim_end_matches('/').to_string();
    let c = child.replace('\\', "/").trim_end_matches('/').to_string();
    let prefix = format!("{p}/");
    if c.len() > prefix.len() && c[..prefix.len()].eq_ignore_ascii_case(&prefix) {
        c[prefix.len()..].to_string()
    } else {
        ".agents".to_string()
    }
}

/// `totalStorageBytes`：hub_bytes 已含 local_bytes（D-113），取较大者防漏计。
pub fn total_storage_bytes(overview: &StorageOverviewDto) -> f64 {
    let skills_bytes = overview.hub_bytes.max(overview.local_bytes);
    overview.config_bytes.max(0.0) + skills_bytes.max(0.0) + overview.cache_bytes.max(0.0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BreakdownByteCounts {
    pub hub: f64,
    pub cache: f64,
    pub local: f64,
    pub config: f64,
}

/// `breakdownByteCounts`：从 hub_bytes 扣已含的 local_bytes。
pub fn breakdown_byte_counts(overview: &StorageOverviewDto) -> BreakdownByteCounts {
    BreakdownByteCounts {
        hub: (overview.hub_bytes - overview.local_bytes).max(0.0),
        cache: overview.cache_bytes.max(0.0),
        local: overview.local_bytes.max(0.0),
        config: overview.config_bytes.max(0.0),
    }
}

/// `fmtBytes`（storageState 里的）：一位小数去 .0；B 级不带小数。
pub fn fmt_bytes(bytes: f64) -> String {
    if bytes <= 0.0 {
        return "0 B".to_string();
    }
    let units = ["B", "KB", "MB", "GB"];
    let exp = ((bytes.log(1024.0)).floor() as usize).min(units.len() - 1);
    let val = bytes / 1024f64.powi(exp as i32);
    if exp == 0 {
        format!("{val} {}", units[exp])
    } else {
        let text = format!("{val:.1}");
        let text = text.strip_suffix(".0").unwrap_or(&text);
        format!("{text} {}", units[exp])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn as_storage_overview_reads_numbers_strings_and_intake() {
        let value = json!({
            "data_root_path": "/data",
            "hub_bytes": 1000,
            "local_bytes": 20,
            "cache_bytes": 5,
            "config_bytes": 3,
            "is_hub_under_data": true,
            "intake": [{ "agentId": "claude", "skill": "s", "kind": "link" }],
            "hub_count": 7
        });
        let overview = as_storage_overview(&value);
        assert_eq!(overview.data_root_path, "/data");
        assert_eq!(overview.hub_bytes, 1000.0);
        assert!(overview.is_hub_under_data);
        assert_eq!(overview.hub_count, 7.0);
        assert_eq!(overview.intake[0].agent_id, "claude");
        assert_eq!(overview.backups_count, 0.0);
    }

    #[test]
    fn storage_byte_helpers_match_the_ts_math() {
        let overview = StorageOverviewDto { hub_bytes: 1000.0, local_bytes: 20.0, cache_bytes: 5.0, config_bytes: 3.0, ..Default::default() };
        assert_eq!(total_storage_bytes(&overview), 1008.0);
        let bc = breakdown_byte_counts(&overview);
        assert_eq!(bc.hub, 980.0);
        assert_eq!(bc.local, 20.0);
        assert_eq!(bc.cache, 5.0);
        assert_eq!(bc.config, 3.0);
        assert_eq!(fmt_bytes(0.0), "0 B");
        assert_eq!(fmt_bytes(512.0), "512 B");
        assert_eq!(fmt_bytes(1024.0), "1 KB");
        assert_eq!(fmt_bytes(1536.0), "1.5 KB");
    }

    #[test]
    fn hub_relative_and_reason_and_confirm_key_match_the_ts_helpers() {
        assert_eq!(hub_relative("/a/b", "/A/B/x/y"), "x/y");
        assert_eq!(hub_relative("/a/b/", "/a/b"), ".agents");
        assert_eq!(hub_relative("/a/b", "C:/other"), ".agents");
        assert_eq!(as_backup_reason("update-overwrite"), BackupReason::UpdateOverwrite);
        assert_eq!(as_backup_reason("copy-conflict"), BackupReason::CopyConflict);
        assert_eq!(as_backup_reason("weird"), BackupReason::Uninstall);
        assert_eq!(confirm_key_of(DeleteTarget::Hub), "settings.confirmForceDeleteHub");
        assert_eq!(confirm_key_of(DeleteTarget::Cache), "settings.confirmForceDelete");
    }
}
