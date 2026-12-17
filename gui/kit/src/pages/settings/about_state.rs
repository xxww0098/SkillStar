//! 设置「关于」分区的桥接形状。

use serde_json::Value;

pub const RELEASES_PAGE_URL: &str = "https://github.com/xxww0098/SkillStar/releases/latest";
pub const GH_INSTALL_PAGE_URL: &str = "https://cli.github.com/";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstallInstruction {
    pub label: String,
    pub command: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitStatus {
    Installed { version: String },
    NotInstalled {
        os: String,
        install_instructions: Vec<InstallInstruction>,
        download_url: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReleaseOutcome {
    UpToDate,
    NoPublishedRelease,
    Available {
        tag: String,
        url: String,
        name: String,
        notes: String,
        published_at: String,
        asset_name: String,
        asset_url: String,
        /// GitHub 给这个安装包的大小（字节）；没给是 0。
        asset_size: u64,
        /// GitHub 给这个安装包的摘要 `sha256:<hex>`；没给是空串。
        asset_sha256: String,
    },
    Failed { reason: String },
}

/// 安装包的后台下载与安装进展（`ss_core::infra::release_update::UpdateState`
/// 的页面形状）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UpdateState {
    /// 没有在途的更新：没有更新的版本，或者这份 SkillStar 不能自己替换自己。
    #[default]
    Idle,
    /// 正在后台下载：`received` / `total` 字节，总长未知时 `total` 为空。
    Downloading {
        tag: String,
        received: u64,
        total: Option<u64>,
    },
    /// 校验过的安装包已在本机，等用户重启安装。
    Ready {
        tag: String,
        version: String,
        asset_name: String,
    },
    /// 上一次下载失败；到点会自己重试，也可以手动重试。
    Failed { tag: String, reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseRecord {
    pub last_checked_unix: i64,
    pub current_version: String,
    pub outcome: ReleaseOutcome,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AboutSnapshot {
    pub version: String,
    pub data_root: String,
    pub gh_installed: bool,
    pub gh_install_command: Option<String>,
    pub git_status: Option<GitStatus>,
    pub release_check: Option<ReleaseRecord>,
    pub update: UpdateState,
    /// 这份 SkillStar 能否自己替换自己（在应用包 / 安装目录里运行）；不能时
    /// 升级卡只给发布页链接。
    pub update_supported: bool,
}

fn str_of(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_string()
}

fn parse_git_status(raw: &Value) -> Option<GitStatus> {
    match raw.get("status").and_then(Value::as_str) {
        Some("Installed") => Some(GitStatus::Installed { version: str_of(raw.get("version")) }),
        Some("NotInstalled") => {
            let instructions = raw
                .get("install_instructions")
                .and_then(Value::as_array)
                .map(|rows| {
                    rows.iter()
                        .map(|row| InstallInstruction {
                            label: str_of(row.get("label")),
                            command: str_of(row.get("command")),
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(GitStatus::NotInstalled {
                os: str_of(raw.get("os")),
                install_instructions: instructions,
                download_url: str_of(raw.get("download_url")),
            })
        }
        _ => None,
    }
}

fn parse_outcome(raw: &Value) -> Option<ReleaseOutcome> {
    match raw.get("kind").and_then(Value::as_str) {
        Some("available") => Some(ReleaseOutcome::Available {
            tag: str_of(raw.get("tag")),
            url: str_of(raw.get("url")),
            name: str_of(raw.get("name")),
            notes: str_of(raw.get("notes")),
            published_at: str_of(raw.get("published_at")),
            asset_name: str_of(raw.get("asset_name")),
            asset_url: str_of(raw.get("asset_url")),
            asset_size: raw.get("asset_size").and_then(Value::as_u64).unwrap_or(0),
            asset_sha256: str_of(raw.get("asset_sha256")),
        }),
        Some("failed") => Some(ReleaseOutcome::Failed { reason: str_of(raw.get("reason")) }),
        Some("up_to_date") => Some(ReleaseOutcome::UpToDate),
        Some("no_published_release") => Some(ReleaseOutcome::NoPublishedRelease),
        _ => None,
    }
}

/// `asSnapshot(value)`：宽松 JSON → AboutSnapshot。
pub fn as_snapshot(value: &Value) -> AboutSnapshot {
    let git_status = value.get("git_status").and_then(parse_git_status);
    let release_check = value.get("release_check").and_then(|record| {
        let outcome = record.get("outcome").and_then(parse_outcome)?;
        Some(ReleaseRecord {
            last_checked_unix: record
                .get("last_checked_unix")
                .and_then(Value::as_i64)
                .unwrap_or(0),
            current_version: str_of(record.get("current_version")),
            outcome,
        })
    });
    AboutSnapshot {
        version: str_of(value.get("version")),
        data_root: str_of(value.get("data_root")),
        gh_installed: value.get("gh_installed").and_then(Value::as_bool).unwrap_or(false),
        gh_install_command: value.get("gh_install_command").and_then(Value::as_str).map(str::to_string),
        git_status,
        release_check,
        update: UpdateState::Idle,
        update_supported: false,
    }
}

/// `displayHome`：$HOME 前缀折算成 ~。
pub fn display_home(path: &str, home: &str) -> String {
    if !home.is_empty() && path.starts_with(home) {
        format!("~{}", &path[home.len()..])
    } else {
        path.to_string()
    }
}

pub fn platform_key(platform: &str) -> &'static str {
    match platform {
        "macos" => "macos",
        "windows" => "windows",
        "linux" => "linux",
        _ => "unknown",
    }
}

pub fn platform_label(platform: &str) -> &'static str {
    match platform {
        "macos" => "macOS",
        "windows" => "Windows",
        _ => "Linux",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn display_home_and_platform_helpers_match_the_ts_helpers() {
        assert_eq!(display_home("/Users/x/proj", "/Users/x"), "~/proj");
        assert_eq!(display_home("/opt/a", ""), "/opt/a");
        assert_eq!(platform_key("windows"), "windows");
        assert_eq!(platform_key("plan9"), "unknown");
        assert_eq!(platform_label("macos"), "macOS");
        assert_eq!(platform_label("whatever"), "Linux");
        assert_eq!(RELEASES_PAGE_URL, "https://github.com/xxww0098/SkillStar/releases/latest");
    }

    #[test]
    fn as_snapshot_parses_git_installed_and_available_release() {
        let value = json!({
            "version": "1.2.3",
            "data_root": "/tmp/data",
            "gh_installed": true,
            "gh_install_command": "brew install gh",
            "git_status": { "status": "Installed", "version": "2.44.0" },
            "release_check": {
                "last_checked_unix": 1700000000,
                "current_version": "1.2.3",
                "outcome": { "kind": "available", "tag": "v1.2.4", "url": "https://x", "name": "n", "notes": "notes", "published_at": "2024", "asset_name": "a", "asset_url": "u" }
            }
        });
        let snap = as_snapshot(&value);
        assert_eq!(snap.version, "1.2.3");
        assert_eq!(snap.gh_install_command.as_deref(), Some("brew install gh"));
        assert_eq!(snap.git_status, Some(GitStatus::Installed { version: "2.44.0".into() }));
        let record = snap.release_check.expect("record");
        assert_eq!(record.last_checked_unix, 1700000000);
        assert!(matches!(record.outcome, ReleaseOutcome::Available { ref tag, .. } if tag == "v1.2.4"));
    }

    #[test]
    fn as_snapshot_parses_not_installed_git_and_failed_outcome() {
        let value = json!({
            "git_status": { "status": "NotInstalled", "os": "linux", "install_instructions": [{ "label": "apt", "command": "apt install git" }], "download_url": "https://git-scm.com" },
            "release_check": { "outcome": { "kind": "failed", "reason": "boom" } }
        });
        let snap = as_snapshot(&value);
        match snap.git_status {
            Some(GitStatus::NotInstalled { os, install_instructions, download_url }) => {
                assert_eq!(os, "linux");
                assert_eq!(install_instructions[0].command, "apt install git");
                assert_eq!(download_url, "https://git-scm.com");
            }
            _ => panic!("expected NotInstalled"),
        }
        assert!(matches!(snap.release_check.unwrap().outcome, ReleaseOutcome::Failed { reason } if reason == "boom"));
    }
}
