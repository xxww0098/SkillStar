//! 模态标题、种类与技能 id 清洗（Kit 的 `channels_modals.rs`）。

use crate::i18n::Locale;
use crate::pages::my_skills::channels_strings::{ct, ctf};
use crate::pages::my_skills::channels_types::ActiveModal;

/// `channels-review-skill-{id}`：非 [A-Za-z0-9_-] 字符换连字符。
pub fn sanitize_skill_id(id: &str) -> String {
    id.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                ch
            } else {
                '-'
            }
        })
        .collect()
}

pub(crate) fn modal_kind(modal: &ActiveModal) -> &'static str {
    match modal {
        ActiveModal::Create => "create",
        ActiveModal::Register => "register",
        ActiveModal::Review { .. } => "review",
        ActiveModal::Publish { .. } => "publish",
        ActiveModal::Members { .. } => "members",
        ActiveModal::Rollback { .. } => "rollback",
        ActiveModal::ConvertLocal { .. } => "convert",
        ActiveModal::ExportMarketplace { .. } => "export",
    }
}

pub(crate) fn modal_title(locale: Locale, modal: &ActiveModal) -> String {
    match modal {
        ActiveModal::Create => ct(locale, "ch.createModalTitle"),
        ActiveModal::Register => ct(locale, "ch.registerModalTitle"),
        ActiveModal::Review { .. } => ct(locale, "ch.reviewModalTitle"),
        ActiveModal::Publish { .. } => ct(locale, "ch.publishModalTitle"),
        ActiveModal::Members { .. } => ct(locale, "ch.membersModalTitle"),
        ActiveModal::Rollback { skill_id, .. } => {
            ctf(locale, "ch.rollbackModalTitle", &[("skill", skill_id)])
        }
        ActiveModal::ConvertLocal { .. } => ct(locale, "ch.convertModalTitle"),
        ActiveModal::ExportMarketplace { .. } => ct(locale, "ch.exportModalTitle"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_skill_id_replaces_unsafe_chars() {
        assert_eq!(sanitize_skill_id("a/b c"), "a-b-c");
        assert_eq!(sanitize_skill_id("ok_id-1"), "ok_id-1");
        assert_eq!(sanitize_skill_id("a.b"), "a-b");
    }

    #[test]
    fn modal_kind_and_title_cover_all_variants() {
        assert_eq!(modal_kind(&ActiveModal::Create), "create");
        assert_eq!(modal_kind(&ActiveModal::Review { repository_id: 1 }), "review");
        assert_eq!(
            modal_title(Locale::En, &ActiveModal::Rollback { repository_id: 1, skill_id: "s".into() }),
            ctf(Locale::En, "ch.rollbackModalTitle", &[("skill", "s")])
        );
        assert_eq!(modal_title(Locale::En, &ActiveModal::Create), ct(Locale::En, "ch.createModalTitle"));
        assert_eq!(
            modal_kind(&ActiveModal::ExportMarketplace { repository_id: 1 }),
            "export"
        );
    }
}
