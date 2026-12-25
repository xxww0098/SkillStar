//! 发布者详情页首次真实数据装载：ss-marketplace 的本地优先 publisher_repos 快照 → PublisherState。

use ss_marketplace::snapshot::{SnapshotStatus, get_publisher_repos_local};

use crate::pages::marketplace::publisher::read_side::{PublisherRepoRow, PublisherState};
use crate::pages::marketplace::types::{SnapshotErrorInfo, SnapshotStatusTag};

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

fn map_repo(row: &ss_marketplace::PublisherRepo) -> PublisherRepoRow {
    PublisherRepoRow {
        repo: row.repo.clone(),
        source: row.source.clone(),
        skill_count: row.skill_count as f64,
        installs_label: row.installs_label.clone(),
        installs: row.installs as f64,
    }
}

/// 发布者详情页首读：`publisher_repos:<name>` 本地优先快照。
pub fn load_publisher_state(publisher_name: &str) -> PublisherState {
    let mut state = PublisherState {
        started: true,
        ..Default::default()
    };
    state.open(Some(publisher_name));
    state.loading_repos = true;
    let scope = format!("publisher_repos:{}", publisher_name.to_lowercase());
    if let Err(error) = ss_app::bootstrap::init_marketplace_snapshot() {
        state.loading_repos = false;
        state.snapshot_error = Some(format!("{error:#}"));
        return state;
    }
    match futures::executor::block_on(get_publisher_repos_local(publisher_name)) {
        Ok(result) => {
            state.repos = result.data.iter().map(map_repo).collect();
            state.snapshot_status = map_status(result.snapshot_status);
            state.snapshot_error = result.error.clone();
            state.snapshot_error_info = result.error.map(|detail| SnapshotErrorInfo {
                kind: state.snapshot_status,
                scope: scope.clone(),
                detail,
            });
            state.loading_repos = false;
        }
        Err(error) => {
            state.loading_repos = false;
            state.snapshot_error = Some(format!("{error:#}"));
        }
    }
    state
}

/// 仓库下钻一屏。给这一页的桥调（[`super::super::bridge`] 的真桥），页面自己不直接调：
/// 测试挂的是假桥。
pub(in crate::pages::marketplace) fn load_repo(source: &str) -> PublisherState {
    let mut state = PublisherState::default();
    match futures::executor::block_on(ss_marketplace::snapshot::get_repo_skills_local(source)) {
        Ok(result) => {
            state.skills = result
                .data
                .iter()
                .map(super::super::real_data::map_skill)
                .collect();
            state.snapshot_status = map_status(result.snapshot_status);
            state.snapshot_error = result.error;
        }
        Err(error) => state.snapshot_error = Some(format!("{error:#}")),
    }
    state
}
