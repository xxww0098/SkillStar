//! 市场卡的纯状态与身份辅助。
//!
//! distinctSource / sanitizeGithubOwner / githubOwnerForSkill（repoAvatar）、
//! ExceptionChip 选哪一枚、rank / stars / install 按钮的可见与文案键。

use crate::pages::marketplace::types::{MarketSkill, SkillType, format_installs};

pub use crate::chrome::source::distinct_source;
/// `githubOwnerForSkill`：local 无；source 的 owner → gitUrl → author。
/// 判定收在 [`crate::repo_avatar::github_owner_for_skill`]（skill_cards 波次的共享实现）。
pub fn github_owner_for_skill(skill: &MarketSkill) -> Option<String> {
    crate::repo_avatar::github_owner_for_skill(&crate::repo_avatar::GithubOwnerInput {
        skill_type: Some(match skill.skill_type {
            SkillType::Local => "local",
            SkillType::Hub => "hub",
        }),
        source: skill.source.as_deref(),
        author: skill.author.as_deref(),
        git_url: Some(skill.git_url.as_str()),
    })
}

/// 异常徽章按优先级显示（upstreamRemoved 优先，其次 updateAvailable）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardException {
    Removed,
    Update,
}

impl CardException {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Removed => "marketplace.removed",
            Self::Update => "common.update",
        }
    }

    #[allow(dead_code, reason = "Kit 同形契约（Kit 里同样无人调；TS 桥时代的契约，原样搬来保持与 Kit 一致）")]
    pub fn tone(self) -> &'static str {
        match self {
            Self::Removed => "danger",
            Self::Update => "warn",
        }
    }
}

pub fn card_exception(skill: &MarketSkill) -> Option<CardException> {
    if skill.upstream_removed {
        Some(CardException::Removed)
    } else if skill.update_available {
        Some(CardException::Update)
    } else {
        None
    }
}

/// `rank !== null && rank <= 100` 才画 RankBadge。
pub fn rank_badge_visible(skill: &MarketSkill) -> bool {
    skill.rank.is_some_and(|rank| rank <= 100.0)
}

/// `stars > 0` 才画星标行。
pub fn stars_visible(skill: &MarketSkill) -> bool {
    skill.stars > 0.0
}

/// 星标行的文字：`★ {formatInstalls(stars)}`。
pub fn stars_label(skill: &MarketSkill) -> String {
    format!("★ {}", format_installs(skill.stars))
}

/// InstallAction 的文案键：installed → uninstall，否则 install。
pub fn install_label_key(installed: bool) -> &'static str {
    if installed {
        "common.uninstall"
    } else {
        "common.install"
    }
}

/// `phaseLine` 的触发：busy 且尚未安装（安装中才会挂阶段句）。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn install_phase_visible(busy: bool, installed: bool) -> bool {
    busy && !installed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo_avatar::{owner_from_git_url, sanitize_github_owner};

    #[test]
    fn distinct_source_and_owner_helpers_follow_the_ts_helpers() {
        assert_eq!(
            distinct_source(Some(" src "), "name").as_deref(),
            Some("src")
        );
        assert_eq!(distinct_source(Some(" name "), "name"), None);
        assert_eq!(distinct_source(None, "name"), None);

        assert_eq!(
            sanitize_github_owner(Some(" @alice ")).as_deref(),
            Some("alice")
        );
        assert_eq!(sanitize_github_owner(Some("bad name")), None);
        assert_eq!(sanitize_github_owner(Some("-bad")), None);
        assert_eq!(
            owner_from_git_url(Some("https://github.com/alice/repo.git")).as_deref(),
            Some("alice")
        );
        assert_eq!(
            owner_from_git_url(Some("https://gitlab.com/alice/repo")),
            None
        );
    }

    #[test]
    fn github_owner_for_skill_prefers_source_then_url_then_author() {
        let mut skill = MarketSkill {
            name: "n".into(),
            ..Default::default()
        };
        skill.source = Some("alice/repo".into());
        assert_eq!(github_owner_for_skill(&skill).as_deref(), Some("alice"));
        skill.source = None;
        skill.git_url = "https://github.com/bob/repo".into();
        assert_eq!(github_owner_for_skill(&skill).as_deref(), Some("bob"));
        skill.git_url = String::new();
        skill.author = Some("carol".into());
        assert_eq!(github_owner_for_skill(&skill).as_deref(), Some("carol"));
        skill.skill_type = SkillType::Local;
        assert_eq!(github_owner_for_skill(&skill), None);
    }

    #[test]
    fn card_exception_rank_stars_and_install_helpers() {
        let mut skill = MarketSkill::default();
        assert_eq!(card_exception(&skill), None);
        skill.update_available = true;
        assert_eq!(card_exception(&skill), Some(CardException::Update));
        skill.upstream_removed = true;
        assert_eq!(card_exception(&skill), Some(CardException::Removed));
        assert_eq!(CardException::Removed.label_key(), "marketplace.removed");

        assert!(!rank_badge_visible(&skill));
        skill.rank = Some(100.0);
        assert!(rank_badge_visible(&skill));
        skill.rank = Some(101.0);
        assert!(!rank_badge_visible(&skill));

        assert!(!stars_visible(&skill));
        skill.stars = 1500.0;
        assert!(stars_visible(&skill));
        assert_eq!(stars_label(&skill), "★ 1.5k");
        assert_eq!(install_label_key(false), "common.install");
        assert_eq!(install_label_key(true), "common.uninstall");
        assert!(install_phase_visible(true, false));
        assert!(!install_phase_visible(true, true));
    }
}
