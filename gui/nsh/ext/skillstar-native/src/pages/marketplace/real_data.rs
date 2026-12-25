//! 市场页首次真实数据装载：ss-marketplace 的本地优先 leaderboard 快照 → ReadSideState。

use ss_core::types::{Skill, SkillCategory, SkillType as CoreSkillType, UpstreamChange};
use ss_marketplace::snapshot::{
    LocalFirstResult, SnapshotStatus, get_leaderboard_local, get_publishers_local, search_local,
};

use crate::pages::marketplace::read_side::ReadSideState;
use crate::pages::marketplace::types::{
    MarketSkill, MarketTabId, PublisherRecord, SkillType as MarketSkillType, SnapshotErrorInfo,
    SnapshotStatusTag, leaderboard_category,
};

fn map_status(status: SnapshotStatus) -> SnapshotStatusTag {
    match status {
        SnapshotStatus::Fresh => SnapshotStatusTag::Fresh,
        SnapshotStatus::Stale => SnapshotStatusTag::Stale,
        SnapshotStatus::Seeding => SnapshotStatusTag::Seeding,
        SnapshotStatus::Miss => SnapshotStatusTag::Miss,
        SnapshotStatus::ErrorFallback => SnapshotStatusTag::ErrorFallback,
        SnapshotStatus::RemoteError => SnapshotStatusTag::RemoteError,
    }
}

fn map_category(category: &SkillCategory) -> String {
    match category {
        SkillCategory::Hot => "hot",
        SkillCategory::Popular => "popular",
        SkillCategory::Rising => "rising",
        SkillCategory::New => "new",
        SkillCategory::None => "none",
    }
    .to_string()
}

pub(super) fn map_skill(skill: &Skill) -> MarketSkill {
    MarketSkill {
        name: skill.name.clone(),
        description: skill.description.clone(),
        localized_description: skill.localized_description.clone(),
        skill_type: if matches!(skill.skill_type, CoreSkillType::Local) {
            MarketSkillType::Local
        } else {
            MarketSkillType::Hub
        },
        stars: skill.stars as f64,
        installed: skill.installed,
        update_available: skill.update_available,
        last_updated: skill.last_updated.clone(),
        git_url: skill.git_url.clone(),
        category: map_category(&skill.category),
        author: skill.author.clone(),
        rank: skill.rank.map(|rank| rank as f64),
        source: skill.source.clone(),
        called: skill.called.clone(),
        upstream_removed: matches!(skill.upstream_change, Some(UpstreamChange::Removed { .. })),
    }
}

/// The marketplace page's first read: leaderboard `all` from the local-first snapshot.
#[allow(dead_code, reason = "Kit 同形契约（Kit 里同样无人调：重读走 reload_marketplace_state、首读走 load_page）；原样搬来保持契约完整")]
pub fn load_marketplace_state() -> ReadSideState {
    let mut state = ReadSideState::default();
    if let Err(error) = ss_app::bootstrap::init_marketplace_snapshot() {
        state.loading = false;
        state.snapshot_error = Some(SnapshotErrorInfo {
            kind: SnapshotStatusTag::Unknown,
            scope: "leaderboard_all".to_string(),
            detail: format!("{error:#}"),
        });
        return state;
    }
    match futures::executor::block_on(get_leaderboard_local("all")) {
        Ok(result) => {
            state.loaded_skills = result.data.iter().map(map_skill).collect();
            state.snapshot_status = map_status(result.snapshot_status);
            state.snapshot_updated_at = result.snapshot_updated_at;
            state.snapshot_error = result.error.map(|detail| SnapshotErrorInfo {
                kind: state.snapshot_status,
                scope: "leaderboard_all".to_string(),
                detail,
            });
            state.apply_sort();
            if let Ok(publishers) = futures::executor::block_on(get_publishers_local()) {
                state.publishers = publishers
                    .data
                    .iter()
                    .map(|publisher| PublisherRecord {
                        name: publisher.name.clone(),
                        repo: publisher.repo.clone(),
                        repo_count: publisher.repo_count as f64,
                        skill_count: publisher.skill_count as f64,
                        url: publisher.url.clone(),
                    })
                    .collect();
            }
            state.loading = false;
            state.started = true;
        }
        Err(error) => {
            state.loading = false;
            state.snapshot_error = Some(SnapshotErrorInfo {
                kind: SnapshotStatusTag::Unknown,
                scope: "leaderboard_all".to_string(),
                detail: format!("{error:#}"),
            });
        }
    }
    state
}

fn apply_skill_result(state: &mut ReadSideState, result: LocalFirstResult<Vec<Skill>>) {
    state.loaded_skills = result.data.iter().map(map_skill).collect();
    state.snapshot_status = map_status(result.snapshot_status);
    state.snapshot_updated_at = result.snapshot_updated_at;
    state.snapshot_error = result.error.map(|detail| SnapshotErrorInfo {
        kind: state.snapshot_status,
        scope: String::new(),
        detail,
    });
    state.apply_sort();
}

/// 切 tab / 改 query / 重试后，按 `scope_for` 重新读本地快照。
/// 把 `ReadSideState` 的 `loaded_skills` 更新为当前 tab 的榜或搜索结果。
pub fn reload_marketplace_state(state: &mut ReadSideState) {
    let scope = crate::pages::marketplace::read_side::scope_for(state.tab, &state.query);
    if let Err(error) = ss_app::bootstrap::init_marketplace_snapshot() {
        state.loading = false;
        state.refreshing = false;
        state.snapshot_status = SnapshotStatusTag::Unknown;
        state.snapshot_error = Some(SnapshotErrorInfo {
            kind: SnapshotStatusTag::Unknown,
            scope,
            detail: format!("{error:#}"),
        });
        return;
    }
    if !state.query.trim().is_empty() {
        match futures::executor::block_on(search_local(&state.query, Some(50))) {
            Ok(result) => apply_skill_result(state, result),
            Err(error) => {
                state.loading = false;
                state.refreshing = false;
                state.snapshot_error = Some(SnapshotErrorInfo {
                    kind: state.snapshot_status,
                    scope,
                    detail: format!("{error:#}"),
                });
            }
        }
    } else if state.tab == MarketTabId::Official {
        match futures::executor::block_on(get_publishers_local()) {
            Ok(result) => {
                state.loaded_skills.clear();
                state.skills.clear();
                state.publishers = result
                    .data
                    .iter()
                    .map(|publisher| PublisherRecord {
                        name: publisher.name.clone(),
                        repo: publisher.repo.clone(),
                        repo_count: publisher.repo_count as f64,
                        skill_count: publisher.skill_count as f64,
                        url: publisher.url.clone(),
                    })
                    .collect();
                state.snapshot_status = map_status(result.snapshot_status);
                state.snapshot_updated_at = result.snapshot_updated_at;
                state.snapshot_error = result.error.map(|detail| SnapshotErrorInfo {
                    kind: state.snapshot_status,
                    scope: scope.clone(),
                    detail,
                });
            }
            Err(error) => {
                state.snapshot_error = Some(SnapshotErrorInfo {
                    kind: state.snapshot_status,
                    scope,
                    detail: format!("{error:#}"),
                });
            }
        }
    } else {
        match futures::executor::block_on(get_leaderboard_local(leaderboard_category(state.tab))) {
            Ok(result) => apply_skill_result(state, result),
            Err(error) => {
                state.snapshot_error = Some(SnapshotErrorInfo {
                    kind: state.snapshot_status,
                    scope,
                    detail: format!("{error:#}"),
                });
            }
        }
    }
    state.loading = false;
    state.refreshing = false;
}
