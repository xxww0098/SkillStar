//! 市场板面的纯判定与文案辅助。
//!
//! showSkeleton / showOfficial / showEmptySkills / showSkills 的判定表、
//! fallbackW 的宽度算式、SnapshotBanner 的标题与详情串。

use crate::i18n::Locale;
use crate::layout::{CARD_ROW_W, DETAIL_COLUMN_W};
use crate::pages::marketplace::market_strings::{mt, mtf};
use crate::pages::marketplace::read_side::DirectSourceMatch;
use crate::pages::marketplace::types::{MarketTabId, SnapshotErrorInfo, SnapshotStatusTag};

/// LIST_GAP。
#[allow(dead_code, reason = "Kit 同形契约（Kit 里同样无人调；TS 桥时代的契约，原样搬来保持与 Kit 一致）")]
pub const LIST_GAP: f32 = 8.0;
/// PUBLISHER_ROW_H。
#[allow(dead_code, reason = "Kit 同形契约（Kit 里同样无人调；TS 桥时代的契约，原样搬来保持与 Kit 一致）")]
pub const PUBLISHER_ROW_H: f32 = 76.0;

/// `isEmptyData`：技能与发布者都空。
pub fn is_empty_data(skills_len: usize, publishers_len: usize) -> bool {
    skills_len == 0 && publishers_len == 0
}

/// `isSeedingEmpty`：seeding 且无数据时保持骨架不闪空态。
pub fn is_seeding_empty(
    status: SnapshotStatusTag,
    skills_len: usize,
    publishers_len: usize,
) -> bool {
    status == SnapshotStatusTag::Seeding && is_empty_data(skills_len, publishers_len)
}

/// `showSkeleton`：seeding 空态恒骨架；否则要 delayed flag 就绪 + loading + 空。
pub fn show_skeleton(
    status: SnapshotStatusTag,
    loading: bool,
    skills_len: usize,
    publishers_len: usize,
    skeleton_ready: bool,
) -> bool {
    is_seeding_empty(status, skills_len, publishers_len)
        || (skeleton_ready && loading && is_empty_data(skills_len, publishers_len))
}

/// `showOfficial`：official tab 且有发布者，或加载完且非 seeding。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn show_official(
    tab: MarketTabId,
    loading: bool,
    status: SnapshotStatusTag,
    publishers_len: usize,
) -> bool {
    tab == MarketTabId::Official
        && (publishers_len > 0 || (!loading && status != SnapshotStatusTag::Seeding))
}

/// `showEmptySkills`：加载完、非 seeding、非 official、无技能。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn show_empty_skills(
    tab: MarketTabId,
    loading: bool,
    status: SnapshotStatusTag,
    skills_len: usize,
) -> bool {
    !loading
        && status != SnapshotStatusTag::Seeding
        && tab != MarketTabId::Official
        && skills_len == 0
}

/// `showSkills`：非 official 且有技能。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn show_skills(tab: MarketTabId, skills_len: usize) -> bool {
    tab != MarketTabId::Official && skills_len > 0
}

/// `fallbackW`：选中详情列时给卡片轨道让出一列。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn fallback_w(selected: bool) -> f32 {
    if selected { CARD_ROW_W - DETAIL_COLUMN_W } else { CARD_ROW_W }
}

/// `SnapshotBanner.isWarn`：error_fallback 是警示调，其余是 danger 调。
pub fn snapshot_banner_is_warn(kind: SnapshotStatusTag) -> bool {
    kind == SnapshotStatusTag::ErrorFallback
}

/// `SnapshotBanner.headline`。
pub fn snapshot_banner_headline(locale: Locale, error: &SnapshotErrorInfo) -> String {
    if snapshot_banner_is_warn(error.kind) {
        mt(locale, "marketplace.snapshotErrorFallback")
    } else {
        mtf(locale, "marketplace.snapshotWarning", &[("err", error.detail.as_str())])
    }
}

/// `DirectSourceBanner` 的标题：命令行用 command key，其它用 repo key。
pub fn direct_source_headline(locale: Locale, direct: &DirectSourceMatch) -> String {
    let key = if direct.was_command {
        "marketplace.directSourceCommand"
    } else {
        "marketplace.directSourceRepo"
    };
    mtf(locale, key, &[("source", direct.source.as_str())])
}

/// `SnapshotBanner` 的详情行：有 scope 时前缀 `[scope] `。
pub fn snapshot_banner_detail(error: &SnapshotErrorInfo) -> String {
    if error.scope.is_empty() {
        error.detail.clone()
    } else {
        format!("[{}] {}", error.scope, error.detail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_visibility_decisions_follow_the_ts_predicates() {
        assert!(is_empty_data(0, 0));
        assert!(!is_empty_data(1, 0));
        assert!(is_seeding_empty(SnapshotStatusTag::Seeding, 0, 0));
        assert!(!is_seeding_empty(SnapshotStatusTag::Fresh, 0, 0));

        assert!(show_skeleton(SnapshotStatusTag::Seeding, true, 0, 0, false));
        assert!(show_skeleton(SnapshotStatusTag::Fresh, true, 0, 0, true));
        assert!(!show_skeleton(SnapshotStatusTag::Fresh, true, 0, 0, false));

        assert!(show_official(MarketTabId::Official, true, SnapshotStatusTag::Fresh, 2));
        assert!(show_official(MarketTabId::Official, false, SnapshotStatusTag::Fresh, 0));
        assert!(!show_official(MarketTabId::All, false, SnapshotStatusTag::Fresh, 2));
        assert!(!show_official(MarketTabId::Official, true, SnapshotStatusTag::Fresh, 0));

        assert!(show_empty_skills(MarketTabId::All, false, SnapshotStatusTag::Fresh, 0));
        assert!(!show_empty_skills(MarketTabId::All, true, SnapshotStatusTag::Fresh, 0));
        assert!(!show_empty_skills(MarketTabId::Official, false, SnapshotStatusTag::Fresh, 0));
        assert!(show_skills(MarketTabId::All, 1));
        assert!(!show_skills(MarketTabId::Official, 1));
    }

    #[test]
    fn direct_source_headline_picks_command_or_repo_key() {
        let mut direct = DirectSourceMatch {
            source: "owner/repo".into(),
            raw: "owner/repo".into(),
            skills: vec![],
            was_command: false,
        };
        assert!(direct_source_headline(Locale::En, &direct).contains("owner/repo"));
        direct.was_command = true;
        assert!(direct_source_headline(Locale::En, &direct).contains("owner/repo"));
        assert_ne!(
            direct_source_headline(Locale::En, &direct),
            mtf(Locale::En, "marketplace.directSourceRepo", &[("source", "owner/repo")])
        );
    }

    #[test]
    fn fallback_width_and_snapshot_banner_text_follow_the_ts_helpers() {
        assert_eq!(fallback_w(false), CARD_ROW_W);
        assert_eq!(fallback_w(true), CARD_ROW_W - DETAIL_COLUMN_W);

        let warn = SnapshotErrorInfo {
            kind: SnapshotStatusTag::ErrorFallback,
            scope: "s".into(),
            detail: "d".into(),
        };
        assert!(snapshot_banner_is_warn(warn.kind));
        assert_eq!(
            snapshot_banner_headline(Locale::En, &warn),
            mt(Locale::En, "marketplace.snapshotErrorFallback")
        );
        assert_eq!(snapshot_banner_detail(&warn), "[s] d");
        let plain = SnapshotErrorInfo {
            kind: SnapshotStatusTag::RemoteError,
            scope: String::new(),
            detail: "boom".into(),
        };
        assert!(!snapshot_banner_is_warn(plain.kind));
        assert_eq!(snapshot_banner_detail(&plain), "boom");
        assert_eq!(
            snapshot_banner_headline(Locale::En, &plain),
            mtf(Locale::En, "marketplace.snapshotWarning", &[("err", "boom")])
        );
    }
}
