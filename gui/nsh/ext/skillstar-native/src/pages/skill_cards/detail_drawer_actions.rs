//! Deck detail drawer 的纯逻辑半边。
//!
//! `deckGlyph`（首字素簇）、`isAgentLinked`、`missingCount`、`agentLinkNotice`（notify.rs
//! `agent_link_notice` 同款）与 `notifyDeckListChanged`（GroupsChanged 频道）。

use std::collections::HashSet;

use crate::i18n::Locale;
use crate::pages::skill_cards::deck_query::{
    AgentRailProfile, DeckRecord, LinkReport, link_report_notice,
};

/// Drawer 读到的 deck 就是 snapshot 的 DeckRecord（字段同 detail_drawer.rs 用到的）。
pub type DrawerDeck = DeckRecord;
/// 可链接的 agent：`SkillCards.snapshot` 的 `{id, displayName}`。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub type DrawerAgent = AgentRailProfile;

fn is_regional_indicator(cp: u32) -> bool {
    (0x1f1e6..=0x1f1ff).contains(&cp)
}

fn is_grapheme_extend(cp: u32) -> bool {
    (0xfe00..=0xfe0f).contains(&cp)
        || (0xe0100..=0xe01ef).contains(&cp)
        || (0x1f3fb..=0x1f3ff).contains(&cp)
        || (0x0300..=0x036f).contains(&cp)
        || (0x20d0..=0x20ff).contains(&cp)
        || cp == 0x20e3
}

/// 取首个用户感知字素簇（不拆 UTF-16 代理对 / 区域指示符对 / VS-16 / 肤色修饰 / ZWJ 尾）。
fn first_grapheme(input: &str) -> Option<String> {
    let cps: Vec<char> = input.chars().collect();
    if cps.is_empty() {
        return None;
    }
    let mut end = 1usize;
    let first_cp = cps[0] as u32;
    if end < cps.len() && is_regional_indicator(first_cp) && is_regional_indicator(cps[1] as u32) {
        end = 2;
    }
    while end < cps.len() {
        let cp = cps[end] as u32;
        if is_grapheme_extend(cp) {
            end += 1;
            continue;
        }
        if cp == 0x200d && end + 1 < cps.len() {
            end += 2;
            continue;
        }
        break;
    }
    Some(cps[..end].iter().collect())
}

/// `detail_drawer.rs deck_glyph`：icon 的首字素，空则 name，再空则盒子 emoji；去掉 U+FFFD。
pub fn deck_glyph(deck: &DrawerDeck) -> String {
    let clean_icon = deck.icon.replace('\u{FFFD}', "");
    let clean_name = deck.name.replace('\u{FFFD}', "");
    let source = if !clean_icon.trim().is_empty() {
        clean_icon.trim()
    } else {
        clean_name.trim()
    };
    first_grapheme(source).unwrap_or_else(|| "\u{1f4e6}".to_string())
}

/// `chrome/detail.rs profile_is_linked`：按 id 或 displayName 精确匹配（老卡组记的是名字）。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn is_agent_linked(agent: &DrawerAgent, links: &[String]) -> bool {
    links
        .iter()
        .any(|link| link == &agent.id || link == &agent.display_name)
}

/// 未安装成员数（按名字精确匹配，使用 HashSet 判定）。
pub fn missing_count(deck: &DrawerDeck, installed: &HashSet<String>) -> usize {
    deck.skills
        .iter()
        .filter(|skill| !installed.contains(*skill))
        .count()
}

/// `agentLinkNotice` 同款（notify.rs agent_link_notice parity）。
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/skill_cards/detail_drawer_actions.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub fn agent_link_notice(report: &LinkReport, locale: Locale) -> Option<String> {
    link_report_notice(report, locale)
}

/// 作业完成后让 deck 页 reload（GroupsChanged 频道；页面之间不互相 import）。
pub fn notify_deck_list_changed() {
    crate::events::publish_groups_changed(());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn deck(icon: &str, name: &str) -> DrawerDeck {
        DrawerDeck {
            icon: icon.into(),
            name: name.into(),
            ..Default::default()
        }
    }

    #[test]
    fn deck_glyph_takes_the_first_grapheme_and_falls_back_to_the_box() {
        assert_eq!(deck_glyph(&deck("🎨", "Art")), "🎨");
        assert_eq!(deck_glyph(&deck("", "🎨 Art")), "🎨");
        assert_eq!(deck_glyph(&deck("", "")), "📦");
        assert_eq!(deck_glyph(&deck("�  ", "Name")), "N");
        assert_eq!(deck_glyph(&deck("", "🇺🇸 Flags")), "🇺🇸");
        assert_eq!(deck_glyph(&deck("", "👍🏽 ok")), "👍🏽");
        assert_eq!(deck_glyph(&deck("", "👨‍👩‍👧 fam")), "👨‍👩‍👧");
    }

    #[test]
    fn agent_linked_matches_id_or_display_name_exactly() {
        let agent = DrawerAgent {
            id: "codex".into(),
            display_name: "Codex".into(),
            icon: None,
        };
        assert!(is_agent_linked(&agent, &["codex".into()]));
        assert!(is_agent_linked(&agent, &["Codex".into()]));
        assert!(!is_agent_linked(&agent, &["codex ".into()]));
    }

    #[test]
    fn missing_count_counts_skills_not_installed() {
        let d = DrawerDeck {
            skills: vec!["a".into(), "b".into(), "c".into()],
            ..Default::default()
        };
        let installed: HashSet<String> = ["a".to_string(), "c".to_string()].into_iter().collect();
        assert_eq!(missing_count(&d, &installed), 1);
    }

    #[test]
    fn notify_deck_list_changed_publishes_groups_changed() {
        let seen = Rc::new(RefCell::new(0usize));
        let seen_clone = seen.clone();
        let id = crate::events::subscribe_groups_changed(Rc::new(move |_| {
            *seen_clone.borrow_mut() += 1;
        }));
        notify_deck_list_changed();
        crate::events::unsubscribe_groups_changed(id);
        assert_eq!(*seen.borrow(), 1);
    }
}
