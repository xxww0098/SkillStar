//! 市场页真实动作桥：安装/卸载、详情读取、域同步和描述翻译，落到 ss-* 域 API。
//!
//! 安装和卸载回调：
//! 安装走 `GitSkillFacade::install_skill(url, name)`，卸载经
//! `installed_folder_for(source, name)` 解析已安装目录后 `uninstall_skill`。
//! 详情读侧对位 `MarketplaceDrawer.skillDetail`（`get_skill_detail_local`），
//! 同步对位 `Marketplace.syncScope`（`sync_marketplace_scope`），翻译对位
//! `MarketplaceTranslation`（`ss_core::translation`）。

use std::rc::Rc;

use ss_marketplace::MarketplaceSkillDetails;
use ss_marketplace::snapshot::{
    LocalFirstResult, SnapshotStatus, get_skill_detail_local, sync_marketplace_scope,
};

use crate::page::Cx;
use crate::pages::marketplace::detail_state::{
    SecurityAudit as DetailSecurityAudit, SkillDetailPayload, SkillDetails,
};
use crate::pages::marketplace::detail_translate::ModelRejection;

/// `MarketplaceTranslation.fillDescriptions` 的桥回包：完成项 + 模型拒绝。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TranslationFillReport {
    pub done: Vec<(String, String)>,
    pub rejection: Option<ModelRejection>,
}

use super::publisher::read_side::PublisherState;
use super::read_side::{PageCacheEntry, ReadSideState};
use super::types::MarketTabId;

pub trait MarketplaceBridge {
    fn repo_description_state(&self, _source: &str) -> (u64, bool) {
        (0, false)
    }
    fn reread_repo_skills(&self, _source: &str) -> Result<Vec<super::types::MarketSkill>, String> {
        Ok(Vec::new())
    }

    fn load_page(&self, _tab: MarketTabId, _query: &str) -> Result<PageCacheEntry, String> {
        Err("marketplace page loader is not wired".into())
    }
    fn maybe_seed_search(&self, _query: &str) -> Result<bool, String> {
        Ok(false)
    }

    /// 发布者详情页首读：`publisher_repos:<name>` 本地优先快照。默认未接线（只答市场页的
    /// 假桥仍是合法实现）。
    fn publisher_state(&self, _publisher_name: &str) -> Result<PublisherState, String> {
        let _ = _publisher_name;
        Err("publisher bridge is not wired".to_string())
    }

    /// 发布者详情页下钻一个仓库：`repo_skills:<source>` 本地优先快照。
    fn repo_state(&self, _source: &str) -> Result<PublisherState, String> {
        let _ = _source;
        Err("publisher repo bridge is not wired".to_string())
    }

    fn worker(&self) -> Option<Box<dyn MarketplaceBridge + Send>> {
        None
    }
    /// `Marketplace.installSkill(url, name)` → 返回安装后的 Skill 名。
    fn install_skill(&self, url: &str, name: &str) -> Result<String, String>;

    /// `Marketplace.uninstallSkill(source, name)` → 返回被删除的目录名。
    fn uninstall_skill(&self, source: &str, name: &str) -> Result<String, String>;

    /// `MarketplaceDrawer.skillDetail(source, name)` → `get_skill_detail_local`。
    /// 默认未接线（旧测试里只实现 install 的假桥仍是合法实现）。
    fn skill_detail(&self, source: &str, name: &str) -> Result<SkillDetailPayload, String> {
        let _ = (source, name);
        Err("skill detail bridge is not wired".to_string())
    }

    /// `Marketplace.syncScope(scope)` → `sync_marketplace_scope`；
    /// `publisher_repos:<name>` / `repo_skills:<source>` 也走这一支。
    fn sync_scope(&self, scope: &str) -> Result<(), String> {
        let _ = scope;
        Err("marketplace sync bridge is not wired".to_string())
    }

    /// `MarketplaceTranslation.descriptionsEnabled`。
    fn descriptions_enabled(&self) -> bool {
        false
    }

    /// `MarketplaceTranslation.descriptionChoice(name)`。
    fn description_choice(&self, name: &str) -> Option<bool> {
        let _ = name;
        None
    }

    /// `MarketplaceTranslation.needsTranslation(text)`。
    fn needs_translation(&self, text: &str) -> bool {
        let _ = text;
        false
    }

    /// `MarketplaceTranslation.lookup(source)`：活动目标的磁盘缓存译文。
    fn translation_lookup(&self, source: &str) -> Option<String> {
        let _ = source;
        None
    }

    /// `MarketplaceTranslation.descriptionsBlocked`：LLM 引擎选好但跑不起来。
    fn descriptions_blocked(&self) -> bool {
        false
    }

    /// `MarketplaceTranslation.setDescriptionChoice(name, translated)`。
    fn set_description_choice(&self, name: &str, translated: bool) -> Result<(), String> {
        let _ = (name, translated);
        Err("translation bridge is not wired".to_string())
    }

    /// `MarketplaceTranslation.fillDescriptions(sources)` → `ss_core::translation::fill`。
    fn fill_descriptions(&self, sources: &[String]) -> Result<TranslationFillReport, String> {
        let _ = sources;
        Err("translation bridge is not wired".to_string())
    }
}

/// 真实桥：直接调 ss-skills / ss-marketplace / ss-core 的域 API。
pub struct RealMarketplaceBridge;

impl MarketplaceBridge for RealMarketplaceBridge {
    fn repo_description_state(&self, source: &str) -> (u64, bool) {
        use ss_marketplace::snapshot::{repo_description_progress, repo_description_running};
        (
            repo_description_progress(source),
            repo_description_running(source),
        )
    }

    fn reread_repo_skills(&self, source: &str) -> Result<Vec<super::types::MarketSkill>, String> {
        futures::executor::block_on(ss_marketplace::snapshot::reread_repo_skills_local(source))
            .map(|result| {
                result
                    .data
                    .iter()
                    .map(super::real_data::map_skill)
                    .collect()
            })
            .map_err(|error| format!("{error:#}"))
    }

    fn load_page(&self, tab: MarketTabId, query: &str) -> Result<PageCacheEntry, String> {
        let mut state = ReadSideState {
            tab,
            query: query.to_owned(),
            ..Default::default()
        };
        super::real_data::reload_marketplace_state(&mut state);
        Ok(PageCacheEntry {
            kind: if tab == MarketTabId::Official && query.is_empty() {
                "publishers"
            } else {
                "skills"
            }
            .into(),
            skills: state.loaded_skills,
            publishers: state.publishers,
            snapshot_status: state.snapshot_status,
            snapshot_updated_at: state.snapshot_updated_at,
            snapshot_error: state.snapshot_error,
        })
    }

    fn maybe_seed_search(&self, query: &str) -> Result<bool, String> {
        futures::executor::block_on(ss_marketplace::snapshot::maybe_seed_sparse_search(query))
            .map_err(|error| format!("{error:#}"))
    }

    fn publisher_state(&self, publisher_name: &str) -> Result<PublisherState, String> {
        Ok(super::publisher::real_data::load_publisher_state(publisher_name))
    }

    fn repo_state(&self, source: &str) -> Result<PublisherState, String> {
        Ok(super::publisher::real_data::load_repo(source))
    }

    fn worker(&self) -> Option<Box<dyn MarketplaceBridge + Send>> {
        Some(Box::new(Self))
    }
    fn install_skill(&self, url: &str, name: &str) -> Result<String, String> {
        ss_skills::git_skill::GitSkillFacade::from_file_store()
            .install_skill(url.to_string(), Some(name.to_string()))
            .map(|skill| skill.name)
            .map_err(|err| format!("{err:#}"))
    }

    fn uninstall_skill(&self, source: &str, name: &str) -> Result<String, String> {
        let folder = futures::executor::block_on(ss_marketplace::snapshot::installed_folder_for(
            source, name,
        ))
        .unwrap_or_else(|| name.to_string());
        ss_skills::skill_install::uninstall_skill(&folder)
            .map(|_| folder)
            .map_err(|err| format!("{err:#}"))
    }

    fn skill_detail(&self, source: &str, name: &str) -> Result<SkillDetailPayload, String> {
        let result = futures::executor::block_on(get_skill_detail_local(source, name))
            .map_err(|error| format!("{error:#}"))?;
        Ok(detail_payload(result))
    }

    fn sync_scope(&self, scope: &str) -> Result<(), String> {
        futures::executor::block_on(sync_marketplace_scope(scope))
            .map_err(|error| format!("{error:#}"))
    }

    fn descriptions_enabled(&self) -> bool {
        ss_core::translation::descriptions_enabled()
    }

    fn description_choice(&self, name: &str) -> Option<bool> {
        ss_core::translation::description_choice(name)
    }

    fn needs_translation(&self, text: &str) -> bool {
        ss_core::translation::needs_translation(text, ss_core::translation::active_target())
    }

    fn translation_lookup(&self, source: &str) -> Option<String> {
        ss_core::translation::lookup(source, ss_core::translation::active_target())
    }

    fn descriptions_blocked(&self) -> bool {
        ss_core::translation::descriptions_blocked()
    }

    fn set_description_choice(&self, name: &str, translated: bool) -> Result<(), String> {
        ss_core::translation::set_description_choice(name, translated)
            .map_err(|error| format!("{error:#}"))
    }

    fn fill_descriptions(&self, sources: &[String]) -> Result<TranslationFillReport, String> {
        let config = ss_core::translation::load_config().map_err(|error| format!("{error:#}"))?;
        let target = ss_core::translation::active_target().to_owned();
        let auth = ss_core::translation::LlmAuth {
            base_url: config.llm_base(),
            api_key: ss_core::translation::load_api_key(),
        };
        let report = futures::executor::block_on(ss_core::translation::fill(
            sources.to_vec(),
            &target,
            auth,
        ));
        Ok(TranslationFillReport {
            done: report
                .done
                .into_iter()
                .map(|item| (item.source, item.text))
                .collect(),
            rejection: report.rejection.map(|rejection| ModelRejection {
                model: rejection.model,
                detail: rejection.detail,
            }),
        })
    }
}

pub fn real_bridge() -> Rc<dyn MarketplaceBridge> {
    Rc::new(RealMarketplaceBridge)
}

fn snapshot_status_str(status: SnapshotStatus) -> &'static str {
    match status {
        SnapshotStatus::Fresh => "fresh",
        SnapshotStatus::Stale => "stale",
        SnapshotStatus::Seeding => "seeding",
        SnapshotStatus::Miss => "miss",
        SnapshotStatus::ErrorFallback => "error_fallback",
        SnapshotStatus::RemoteError => "remote_error",
    }
}

/// `LocalFirstResult<MarketplaceSkillDetails>` → 详情列的桥载荷（detail_state）。
pub fn detail_payload(result: LocalFirstResult<MarketplaceSkillDetails>) -> SkillDetailPayload {
    SkillDetailPayload {
        data: SkillDetails {
            summary: result.data.summary,
            readme: result.data.readme,
            weekly_installs: result.data.weekly_installs,
            github_stars: result.data.github_stars.map(f64::from),
            first_seen: result.data.first_seen,
            security_audits: result
                .data
                .security_audits
                .into_iter()
                .map(|audit| DetailSecurityAudit {
                    name: audit.name,
                    result: audit.result,
                })
                .collect(),
        },
        snapshot_status: snapshot_status_str(result.snapshot_status).to_string(),
        snapshot_updated_at: result.snapshot_updated_at,
        error: result.error,
    }
}

/// 域调用派发：真桥有 worker 时走 [`crate::domain_task::run`]（阻塞线程），
/// 同步桥（测试）当场跑。与 Kit 的 `dispatch` 同形。
pub(super) fn dispatch<P: 'static, T: Send + 'static>(
    page: &mut P,
    bridge: &dyn MarketplaceBridge,
    cx: &Cx<P>,
    work: impl FnOnce(&dyn MarketplaceBridge) -> Result<T, String> + Send + 'static,
    apply: impl FnOnce(&mut P, Result<T, String>, &Cx<P>) + 'static,
) {
    if let Some(worker) = bridge.worker() {
        crate::domain_task::run(cx, move || work(worker.as_ref()), apply);
    } else {
        apply(page, work(bridge), cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_marketplace::SecurityAudit as MarketSecurityAudit;

    fn details() -> MarketplaceSkillDetails {
        MarketplaceSkillDetails {
            summary: Some("sum".into()),
            readme: Some("readme".into()),
            weekly_installs: Some("1.2k".into()),
            github_stars: Some(42),
            first_seen: Some("2025-01-01".into()),
            security_audits: vec![MarketSecurityAudit {
                name: "audit".into(),
                result: "pass".into(),
            }],
        }
    }

    #[test]
    fn detail_payload_carries_every_detail_field_and_snapshot_status() {
        let payload = detail_payload(LocalFirstResult {
            data: details(),
            snapshot_status: SnapshotStatus::Stale,
            snapshot_updated_at: Some("t".into()),
            error: Some("e".into()),
        });
        assert_eq!(payload.data.summary.as_deref(), Some("sum"));
        assert_eq!(payload.data.readme.as_deref(), Some("readme"));
        assert_eq!(payload.data.weekly_installs.as_deref(), Some("1.2k"));
        assert_eq!(payload.data.github_stars, Some(42.0));
        assert_eq!(payload.data.first_seen.as_deref(), Some("2025-01-01"));
        assert_eq!(payload.data.security_audits[0].name, "audit");
        assert_eq!(payload.snapshot_status, "stale");
        assert_eq!(payload.snapshot_updated_at.as_deref(), Some("t"));
        assert_eq!(payload.error.as_deref(), Some("e"));
    }

    #[test]
    fn snapshot_status_strings_match_the_ts_contract() {
        assert_eq!(snapshot_status_str(SnapshotStatus::Fresh), "fresh");
        assert_eq!(
            snapshot_status_str(SnapshotStatus::ErrorFallback),
            "error_fallback"
        );
        assert_eq!(
            snapshot_status_str(SnapshotStatus::RemoteError),
            "remote_error"
        );
    }
}
