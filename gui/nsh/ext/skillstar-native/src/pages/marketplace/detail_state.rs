//! 市场详情列的读侧状态机。
//!
//! DetailPhase / SkillDetails / parseDetailPayload / detailBodyEmpty / skillDetailScope /
//! extractGithubSource / resolveIdentity / shownDescription / shownReadme 与
//! DetailReaderState 的 epoch 代际机。

use serde_json::Value;

use crate::pages::marketplace::types::MarketSkill;

/// 详情体（MarketplaceSkillDetails 的桥形状，宽容解析后）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkillDetails {
    pub summary: Option<String>,
    pub readme: Option<String>,
    pub weekly_installs: Option<String>,
    pub github_stars: Option<f64>,
    pub first_seen: Option<String>,
    pub security_audits: Vec<SecurityAudit>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SecurityAudit {
    pub name: String,
    pub result: String,
}

/// 一次详情读取的桥载荷（LocalFirstResult<SkillDetails>）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkillDetailPayload {
    pub data: SkillDetails,
    pub snapshot_status: String,
    pub snapshot_updated_at: Option<String>,
    pub error: Option<String>,
}

/// 列的相位（mod.rs DetailPhase）。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum DetailPhase {
    #[default]
    Idle,
    Loading,
    Ready(SkillDetails),
    Failed(String),
}

impl DetailPhase {
    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready(_))
    }
}

/// 当前选中的身份。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DetailIdentity {
    pub source: Option<String>,
    pub name: String,
}

/// 一次 apply 的结果：true 表示需要再 fetch 一次（refresh 路径）。
#[derive(Clone, Debug, PartialEq)]
pub enum DetailApplyOutcome {
    Ok(SkillDetailPayload),
    Failed(String),
}

fn non_empty(text: Option<&str>) -> Option<String> {
    let value = text?;
    let trimmed = value.trim();
    if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
}

/// `skill_detail_scope`：`skill_detail:<source>/<name>`。
pub fn skill_detail_scope(source: &str, name: &str) -> String {
    format!("skill_detail:{source}/{name}")
}

/// `detail_body_empty`：摘要与正文都空才算空。
pub fn detail_body_empty(details: &SkillDetails) -> bool {
    non_empty(details.summary.as_deref()).is_none() && non_empty(details.readme.as_deref()).is_none()
}

/// 桥载荷宽容解析（缺字段降级不抛）。
#[allow(dead_code, reason = "只有单测在用（Kit 的桥同样走域类型，这套 JSON 解析只有各自的单元测试在钉）；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn parse_detail_payload(payload: &Value) -> SkillDetailPayload {
    let data = payload.get("data").unwrap_or(&Value::Null);
    let audits = data.get("securityAudits").and_then(Value::as_array);
    let stars = data.get("githubStars").and_then(Value::as_f64);
    let summary = data.get("summary").and_then(Value::as_str);
    let readme = data.get("readme").and_then(Value::as_str);
    SkillDetailPayload {
        data: SkillDetails {
            summary: non_empty(summary),
            readme: non_empty(readme),
            weekly_installs: data
                .get("weeklyInstalls")
                .and_then(Value::as_str)
                .map(str::to_string),
            github_stars: stars.filter(|value| *value > 0.0),
            first_seen: data
                .get("firstSeen")
                .and_then(Value::as_str)
                .map(str::to_string),
            security_audits: audits
                .map(|rows| {
                    rows.iter()
                        .map(|row| SecurityAudit {
                            name: row.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                            result: row
                                .get("result")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        },
        snapshot_status: payload
            .get("snapshotStatus")
            .and_then(Value::as_str)
            .unwrap_or("fresh")
            .to_string(),
        snapshot_updated_at: payload
            .get("snapshotUpdatedAt")
            .and_then(Value::as_str)
            .map(str::to_string),
        error: payload
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_string),
    }
}

/// `extract_github_source_from_url`：只认 https://github.com/<owner>/<repo>。
pub fn extract_github_source(url: &str) -> Option<String> {
    let lower = url.to_lowercase();
    let prefix = "https://github.com/";
    if !lower.starts_with(prefix) {
        return None;
    }
    let mut clean = &url[prefix.len()..];
    if clean.ends_with(".git") {
        clean = &clean[..clean.len() - 4];
    }
    if clean.ends_with('/') {
        clean = &clean[..clean.len() - 1];
    }
    if clean.contains('/') { Some(clean.to_string()) } else { None }
}

/// `resolveIdentity`：skill.source 优先，fallback.source，再 git URL 回退。
pub fn resolve_identity(skill: &MarketSkill, fallback: &DetailIdentity) -> DetailIdentity {
    if let Some(trimmed) = skill
        .source
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return DetailIdentity { source: Some(trimmed.to_string()), name: skill.name.clone() };
    }
    if let Some(source) = fallback.source.as_deref().filter(|value| !value.trim().is_empty()) {
        return DetailIdentity { source: Some(source.to_string()), name: skill.name.clone() };
    }
    DetailIdentity { source: extract_github_source(&skill.git_url), name: skill.name.clone() }
}

/// `shown_description`：快照摘要优先，其次原文描述，最后本地化描述。
pub fn shown_description(skill: &MarketSkill, phase: &DetailPhase) -> Option<String> {
    if let DetailPhase::Ready(details) = phase
        && let Some(summary) = non_empty(details.summary.as_deref())
    {
        return Some(summary);
    }
    non_empty(Some(skill.description.as_str()))
        .or_else(|| non_empty(skill.localized_description.as_deref()))
}

/// `shown_readme`：正文与描述不同才给按钮。
pub fn shown_readme(phase: &DetailPhase, description: Option<&str>) -> Option<String> {
    let DetailPhase::Ready(details) = phase else {
        return None;
    };
    let readme = non_empty(details.readme.as_deref())?;
    if let Some(description) = description
        && description.trim() == readme
    {
        return None;
    }
    Some(readme)
}

/// 详情列的读侧状态机（epoch 代际门 + 一次性 refresh 标记）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DetailReaderState {
    pub phase: DetailPhase,
    pub current: Option<DetailIdentity>,
    pub epoch: u64,
    pub refreshed: bool,
}

fn same_identity(a: &DetailIdentity, b: &DetailIdentity) -> bool {
    a.name == b.name && a.source == b.source
}

impl DetailReaderState {
    /// `open`：返回 Some(epoch) 表示该按此调用 fetch；None 表示无变化 / 不需要请求。
    pub fn open(&mut self, identity: Option<DetailIdentity>) -> Option<u64> {
        let Some(identity) = identity else {
            self.current.as_ref()?;
            self.current = None;
            self.epoch += 1;
            self.phase = DetailPhase::Idle;
            return None;
        };
        if let Some(open) = &self.current
            && same_identity(open, &identity)
        {
            return None;
        }
        self.current = Some(identity.clone());
        self.epoch += 1;
        self.refreshed = false;
        self.phase = if identity.source.is_none() {
            DetailPhase::Idle
        } else {
            DetailPhase::Loading
        };
        Some(self.epoch)
    }

    /// `retry`：强制 refresh 一次；没有 source 时 None。
    pub fn retry(&mut self) -> Option<u64> {
        let open = self.current.clone()?;
        open.source.as_ref()?;
        self.epoch += 1;
        self.refreshed = true;
        self.phase = DetailPhase::Loading;
        Some(self.epoch)
    }

    /// `apply`：迟到丢弃（epoch/身份），一次性回填刷新，空体降级。
    /// 返回 true 表示调用方要再 fetch 一次 refresh 路径。
    pub fn apply(
        &mut self,
        at_epoch: u64,
        identity: &DetailIdentity,
        was_refresh: bool,
        outcome: DetailApplyOutcome,
    ) -> bool {
        if at_epoch != self.epoch {
            return false;
        }
        let Some(open) = &self.current else {
            return false;
        };
        if !same_identity(open, identity) {
            return false;
        }
        match outcome {
            DetailApplyOutcome::Failed(error) => {
                if !self.phase.is_ready() {
                    self.phase = DetailPhase::Failed(error);
                }
                false
            }
            DetailApplyOutcome::Ok(payload) => {
                let details = payload.data;
                let empty = detail_body_empty(&details);
                let refreshable =
                    payload.snapshot_status == "stale" || payload.snapshot_status == "miss";
                if refreshable && !self.refreshed && !was_refresh {
                    self.refreshed = true;
                    if !empty {
                        self.phase = DetailPhase::Ready(details);
                    }
                    return true;
                }
                let errored = payload.snapshot_status == "remote_error"
                    || payload.snapshot_status == "error_fallback";
                if errored && empty && !self.phase.is_ready() {
                    self.phase = DetailPhase::Failed(payload.error.unwrap_or_default());
                    return false;
                }
                self.phase = DetailPhase::Ready(details);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_detail_payload_degrades_unknown_shapes() {
        let parsed = parse_detail_payload(&json!({
            "data": {"summary": " s ", "readme": " r ", "githubStars": 0.0,
                      "securityAudits": [{"name": "audit", "result": "ok"}]},
            "snapshotStatus": "stale", "snapshotUpdatedAt": "t", "error": "e"
        }));
        assert_eq!(parsed.data.summary.as_deref(), Some("s"));
        assert_eq!(parsed.data.github_stars, None);
        assert_eq!(parsed.data.security_audits[0].name, "audit");
        assert_eq!(parsed.snapshot_status, "stale");
        let d = parse_detail_payload(&json!(null));
        assert_eq!(d.snapshot_status, "fresh");
        assert!(detail_body_empty(&d.data));
    }

    #[test]
    fn identity_helpers_follow_the_ts_helpers() {
        assert_eq!(skill_detail_scope("src", "n").as_str(), "skill_detail:src/n");
        assert_eq!(extract_github_source("https://github.com/a/b.git").as_deref(), Some("a/b"));
        assert_eq!(extract_github_source("https://github.com/a/b.git/").as_deref(), Some("a/b.git"));
        assert_eq!(extract_github_source("https://github.com/a"), None);

        let mut skill = MarketSkill { name: "n".into(), ..Default::default() };
        skill.source = Some(" src ".into());
        let id = resolve_identity(&skill, &DetailIdentity::default());
        assert_eq!(id.source.as_deref(), Some("src"));
        skill.source = None;
        skill.git_url = "https://github.com/a/b".into();
        assert_eq!(resolve_identity(&skill, &DetailIdentity::default()).source.as_deref(), Some("a/b"));
    }

    #[test]
    fn shown_helpers_prefer_summary_then_description_then_localized() {
        let skill = MarketSkill {
            description: "desc".into(),
            localized_description: Some("ld".into()),
            ..Default::default()
        };
        assert_eq!(shown_description(&skill, &DetailPhase::Idle).as_deref(), Some("desc"));
        let ready = DetailPhase::Ready(SkillDetails { summary: Some("sum".into()), ..Default::default() });
        assert_eq!(shown_description(&skill, &ready).as_deref(), Some("sum"));
        assert!(shown_readme(&ready, Some("desc")).is_none());
        let ready2 = DetailPhase::Ready(SkillDetails { readme: Some("r".into()), ..Default::default() });
        assert_eq!(shown_readme(&ready2, Some("x")).as_deref(), Some("r"));
        assert!(shown_readme(&ready2, Some("r")).is_none());
    }

    #[test]
    fn open_and_retry_bump_epoch_and_apply_drops_stale_answers() {
        let mut state = DetailReaderState::default();
        let id = DetailIdentity { source: Some("src".into()), name: "n".into() };
        let epoch = state.open(Some(id.clone())).unwrap();
        assert_eq!(state.phase, DetailPhase::Loading);
        assert_eq!(state.open(Some(id.clone())), None);
        state.open(None);
        assert_eq!(state.phase, DetailPhase::Idle);

        let epoch2 = state.open(Some(id.clone())).unwrap();
        assert_ne!(epoch, epoch2);
        assert!(!state.apply(epoch, &id, false, DetailApplyOutcome::Failed("x".into())));
        assert_eq!(state.phase, DetailPhase::Loading);
        let mut payload = SkillDetailPayload { snapshot_status: "fresh".into(), ..Default::default() };
        payload.data.summary = Some("sum".into());
        assert!(!state.apply(epoch2, &id, false, DetailApplyOutcome::Ok(payload)));
        assert!(state.phase.is_ready());
        assert_eq!(state.retry(), Some(epoch2 + 1));
        assert_eq!(state.phase, DetailPhase::Loading);
    }

    #[test]
    fn stale_payload_triggers_one_refresh_then_settles() {
        let mut state = DetailReaderState::default();
        let id = DetailIdentity { source: Some("src".into()), name: "n".into() };
        let epoch = state.open(Some(id.clone())).unwrap();
        let payload = SkillDetailPayload { snapshot_status: "stale".into(), ..Default::default() };
        assert!(state.apply(epoch, &id, false, DetailApplyOutcome::Ok(payload)));
        assert!(state.refreshed);
        let payload2 = SkillDetailPayload { snapshot_status: "stale".into(), ..Default::default() };
        assert!(!state.apply(epoch, &id, true, DetailApplyOutcome::Ok(payload2)));
        assert!(state.phase.is_ready());
    }
}
