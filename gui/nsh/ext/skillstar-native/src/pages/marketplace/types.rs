//! 市场页共享类型与纯工具。
//!
//! Tab 枚举、快照行的宽容解析（未知形状降级成默认值）、装机量格式化、卡面 blurb。

use serde_json::Value;

/// 四个 tab：all / trending / hot 走 leaderboard，official 换成发布者列表。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarketTabId {
    #[default]
    All,
    Trending,
    Hot,
    Official,
}

impl MarketTabId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Trending => "trending",
            Self::Hot => "hot",
            Self::Official => "official",
        }
    }

    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub fn parse(value: &str) -> Self {
        match value {
            "trending" => Self::Trending,
            "hot" => Self::Hot,
            "official" => Self::Official,
            _ => Self::All,
        }
    }
}

/// Tab 的 leaderboard 类目（official 恒 "all"）。
pub fn leaderboard_category(tab: MarketTabId) -> &'static str {
    match tab {
        MarketTabId::Trending => "trending",
        MarketTabId::Hot => "hot",
        _ => "all",
    }
}

/// 快照状态 tag（桥侧字符串，含未初始化 unknown）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SnapshotStatusTag {
    #[default]
    Unknown,
    Fresh,
    Stale,
    Seeding,
    Miss,
    ErrorFallback,
    RemoteError,
}

impl SnapshotStatusTag {
    #[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Fresh => "fresh",
            Self::Stale => "stale",
            Self::Seeding => "seeding",
            Self::Miss => "miss",
            Self::ErrorFallback => "error_fallback",
            Self::RemoteError => "remote_error",
        }
    }

    pub fn parse(value: &Value) -> Self {
        match value.as_str() {
            Some("fresh") => Self::Fresh,
            Some("stale") => Self::Stale,
            Some("seeding") => Self::Seeding,
            Some("miss") => Self::Miss,
            Some("error_fallback") => Self::ErrorFallback,
            Some("remote_error") => Self::RemoteError,
            _ => Self::Unknown,
        }
    }
}

/// 结构化快照错误（{ kind, scope, detail }）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SnapshotErrorInfo {
    pub kind: SnapshotStatusTag,
    pub scope: String,
    pub detail: String,
}

/// 本地优先读结果（LocalFirst<T> 的桥形状）。
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub struct LocalFirst<T> {
    pub data: T,
    pub snapshot_status: SnapshotStatusTag,
    pub snapshot_updated_at: Option<String>,
    pub error: Option<SnapshotErrorInfo>,
}

/// 市场技能行的来源类型。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SkillType {
    #[default]
    Hub,
    Local,
}

/// 市场技能行（宽容解析后的视图记录）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarketSkill {
    pub name: String,
    pub description: String,
    pub localized_description: Option<String>,
    pub skill_type: SkillType,
    pub stars: f64,
    pub installed: bool,
    pub update_available: bool,
    pub last_updated: String,
    pub git_url: String,
    pub category: String,
    pub author: Option<String>,
    pub rank: Option<f64>,
    pub source: Option<String>,
    pub called: Option<String>,
    pub upstream_removed: bool,
}

/// 官方发布者行。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PublisherRecord {
    pub name: String,
    pub repo: String,
    pub repo_count: f64,
    pub skill_count: f64,
    pub url: String,
}

#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
fn str_field(record: &Value, key: &str, fallback: &str) -> String {
    record
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or(fallback)
        .to_string()
}

#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
fn opt_str_field(record: &Value, key: &str) -> Option<String> {
    record
        .get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
fn num_field(record: &Value, key: &str) -> f64 {
    record.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
fn opt_num_field(record: &Value, key: &str) -> Option<f64> {
    record.get(key).and_then(Value::as_f64)
}

/// 桥的一行 → 视图记录（未知形状全部降级）。
#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn parse_skill(row: &Value) -> MarketSkill {
    MarketSkill {
        name: str_field(row, "name", ""),
        description: str_field(row, "description", ""),
        localized_description: opt_str_field(row, "localizedDescription"),
        skill_type: if row.get("skillType").and_then(Value::as_str) == Some("local") {
            SkillType::Local
        } else {
            SkillType::Hub
        },
        stars: num_field(row, "stars"),
        installed: row.get("installed").and_then(Value::as_bool) == Some(true),
        update_available: row.get("updateAvailable").and_then(Value::as_bool) == Some(true),
        last_updated: str_field(row, "lastUpdated", ""),
        git_url: str_field(row, "gitUrl", ""),
        category: str_field(row, "category", "none"),
        author: opt_str_field(row, "author"),
        rank: opt_num_field(row, "rank"),
        source: opt_str_field(row, "source"),
        called: opt_str_field(row, "called"),
        upstream_removed: row.get("upstreamRemoved").and_then(Value::as_bool) == Some(true),
    }
}

#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn parse_publisher(row: &Value) -> PublisherRecord {
    PublisherRecord {
        name: str_field(row, "name", ""),
        repo: str_field(row, "repo", ""),
        repo_count: num_field(row, "repoCount"),
        skill_count: num_field(row, "skillCount"),
        url: str_field(row, "url", ""),
    }
}

/// 结构化错误值或纯字符串的宽容解析。
#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn parse_snapshot_error(
    value: &Value,
    fallback_kind: SnapshotStatusTag,
    fallback_scope: &str,
) -> Option<SnapshotErrorInfo> {
    if let Some(text) = value.as_str() {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        return Some(SnapshotErrorInfo {
            kind: fallback_kind,
            scope: fallback_scope.to_string(),
            detail: trimmed.to_string(),
        });
    }
    if value.is_object() {
        let detail = str_field(value, "detail", "").trim().to_string();
        let scope_text = str_field(value, "scope", "").trim().to_string();
        let scope = if scope_text.is_empty() { fallback_scope.to_string() } else { scope_text };
        let parsed = SnapshotStatusTag::parse(value.get("kind").unwrap_or(&Value::Null));
        let kind = if parsed == SnapshotStatusTag::Unknown { fallback_kind } else { parsed };
        if !detail.is_empty() {
            return Some(SnapshotErrorInfo { kind, scope, detail });
        }
    }
    None
}

/// 整个 LocalFirst 载荷解析；data 行逐个降级。
#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn parse_skills_payload(payload: &Value) -> LocalFirst<Vec<MarketSkill>> {
    let rows = payload.get("data").and_then(Value::as_array);
    let data = rows
        .map(|rows| rows.iter().map(parse_skill).collect())
        .unwrap_or_default();
    let status = SnapshotStatusTag::parse(payload.get("snapshotStatus").unwrap_or(&Value::Null));
    let error_value = payload.get("error").cloned().unwrap_or(Value::Null);
    LocalFirst {
        data,
        snapshot_status: status,
        snapshot_updated_at: opt_str_field(payload, "snapshotUpdatedAt"),
        error: parse_snapshot_error(&error_value, status, ""),
    }
}

#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn parse_publishers_payload(payload: &Value) -> LocalFirst<Vec<PublisherRecord>> {
    let rows = payload.get("data").and_then(Value::as_array);
    let data = rows
        .map(|rows| rows.iter().map(parse_publisher).collect())
        .unwrap_or_default();
    let status = SnapshotStatusTag::parse(payload.get("snapshotStatus").unwrap_or(&Value::Null));
    let error_value = payload.get("error").cloned().unwrap_or(Value::Null);
    LocalFirst {
        data,
        snapshot_status: status,
        snapshot_updated_at: opt_str_field(payload, "snapshotUpdatedAt"),
        error: parse_snapshot_error(&error_value, status, ""),
    }
}

/// 装机量/星标格式化。
pub fn format_installs(count: f64) -> String {
    if count >= 1_000_000.0 {
        format!("{:.1}M", count / 1_000_000.0)
    } else if count >= 1_000.0 {
        format!("{:.1}k", count / 1_000.0)
    } else {
        format!("{count}")
    }
}

/// 卡面 blurb：本地化描述优先，空描述返回 None（翻译缓存后续接）。
pub fn skill_blurb(skill: &MarketSkill) -> Option<String> {
    if let Some(localized) = skill.localized_description.as_deref() {
        let trimmed = localized.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    let plain = skill.description.trim();
    if plain.is_empty() { None } else { Some(plain.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_skill_fills_the_fields_and_degrades_unknown_shapes() {
        let row = json!({
            "name": "s", "description": "d", "localizedDescription": "ld",
            "skillType": "local", "stars": 12.0, "installed": true,
            "updateAvailable": true, "lastUpdated": "2026", "gitUrl": "u",
            "category": "c", "author": "me", "rank": 3.0, "source": "src",
            "called": "alias", "upstreamRemoved": true
        });
        let skill = parse_skill(&row);
        assert_eq!(skill.name, "s");
        assert_eq!(skill.skill_type, SkillType::Local);
        assert_eq!(skill.stars, 12.0);
        assert!(skill.installed);
        assert_eq!(skill.called.as_deref(), Some("alias"));
        assert!(skill.upstream_removed);

        let empty = parse_skill(&json!("nope"));
        assert_eq!(empty.name, "");
        assert_eq!(empty.category, "none");
        assert_eq!(empty.skill_type, SkillType::Hub);
    }

    #[test]
    fn parse_status_and_error_cover_strings_and_objects() {
        assert_eq!(SnapshotStatusTag::parse(&json!("fresh")), SnapshotStatusTag::Fresh);
        assert_eq!(SnapshotStatusTag::parse(&json!("what")), SnapshotStatusTag::Unknown);
        assert_eq!(SnapshotStatusTag::parse(&json!(null)), SnapshotStatusTag::Unknown);

        let from_str = parse_snapshot_error(&json!(" boom "), SnapshotStatusTag::RemoteError, "s");
        assert_eq!(from_str.unwrap().detail, "boom");
        assert!(parse_snapshot_error(&json!("  "), SnapshotStatusTag::RemoteError, "").is_none());

        let obj = json!({"kind": "stale", "scope": "hub", "detail": "d"});
        let info = parse_snapshot_error(&obj, SnapshotStatusTag::RemoteError, "").unwrap();
        assert_eq!(info.kind, SnapshotStatusTag::Stale);
        assert_eq!(info.scope, "hub");
        assert_eq!(info.detail, "d");

        let unknown = json!({"kind": "wat", "detail": "x"});
        assert_eq!(
            parse_snapshot_error(&unknown, SnapshotStatusTag::RemoteError, "z").unwrap().kind,
            SnapshotStatusTag::RemoteError
        );
    }

    #[test]
    fn parse_payload_reads_data_and_status() {
        let payload = json!({"data": [{"name": "a"}], "snapshotStatus": "miss", "snapshotUpdatedAt": "t"});
        let parsed = parse_skills_payload(&payload);
        assert_eq!(parsed.data.len(), 1);
        assert_eq!(parsed.snapshot_status, SnapshotStatusTag::Miss);
        assert_eq!(parsed.snapshot_updated_at.as_deref(), Some("t"));

        let publishers = parse_publishers_payload(&json!({"data": [{"name": "p", "repoCount": 2.0}]}));
        assert_eq!(publishers.data[0].repo_count, 2.0);
    }

    #[test]
    fn formatting_and_blurb_follow_the_ts_helpers() {
        assert_eq!(format_installs(999.0), "999");
        assert_eq!(format_installs(1_500.0), "1.5k");
        assert_eq!(format_installs(2_000_000.0), "2.0M");
        assert_eq!(leaderboard_category(MarketTabId::Trending), "trending");
        assert_eq!(leaderboard_category(MarketTabId::Official), "all");

        let mut skill = MarketSkill::default();
        assert!(skill_blurb(&skill).is_none());
        skill.localized_description = Some("  ld ".into());
        assert_eq!(skill_blurb(&skill).as_deref(), Some("ld"));
        skill.localized_description = None;
        skill.description = "dd".into();
        assert_eq!(skill_blurb(&skill).as_deref(), Some("dd"));
    }
}
