//! skill_cards 页的 词典。
//!
//! `skillCards.*` + 少数 `common.*` / `toolbar.*`（27 条）。查找序照 `dt`：
//! 当前语言 → 另一种语言 → 共享 `i18n::t` → 键本身。

use crate::i18n::{self, Locale};

/// (key, zh-CN, en) （按 key 的插入序）。
pub const DECK_STRINGS: [(&str, &str, &str); 27] = [
    ("common.import", "导入", "Import"),
    ("common.moreActions", "更多操作", "More actions"),
    ("common.moreCount", "还有 {{count}} 个", "+{{count}} more"),
    ("common.delete", "删除", "Delete"),
    ("toolbar.viewGrid", "网格", "Grid"),
    ("toolbar.viewList", "列表", "List"),
    (
        "skillCards.searchPlaceholder",
        "搜索卡组...",
        "Search decks...",
    ),
    ("skillCards.newGroup", "新建卡组…", "New deck…"),
    ("skillCards.duplicateDeck", "复制卡组", "Duplicate deck"),
    ("skillCards.deleteDeck", "删除卡组…", "Delete deck…"),
    ("skillCards.emptyTitle", "还没有卡组", "No decks yet"),
    (
        "skillCards.emptyDesc",
        "把技能收进卡组，方便一起部署或分享。",
        "Group cards into a deck to deploy or share them together.",
    ),
    (
        "skillCards.createFirst",
        "创建第一个卡组…",
        "Create your first deck…",
    ),
    ("skillCards.noDescription", "暂无描述", "No description"),
    ("skillCards.skillsCount", "{{count}}", "{{count}}"),
    (
        "skillCards.missingCount",
        "缺 {{count}} 个",
        "{{count}} missing",
    ),
    (
        "skillCards.linkAllTo",
        "将整组链接到 {{agent}}",
        "Link the whole deck to {{agent}}",
    ),
    (
        "skillCards.linkRemainingTo",
        "为未链接成员补齐 {{agent}}",
        "Link remaining members to {{agent}}",
    ),
    (
        "skillCards.unlinkAllFrom",
        "取消整组与 {{agent}} 的链接",
        "Unlink the whole deck from {{agent}}",
    ),
    ("skillCards.mixedLinked", "部分已链接", "Partially linked"),
    ("skillCards.shareDeck", "分享卡组", "Share Deck"),
    (
        "skillCards.deleteDeckTitle",
        "删除「{{name}}」？",
        "Delete \\\"{{name}}\\\"?",
    ),
    (
        "skillCards.deleteDeckHint",
        "删除这个卡组。Hub 里的技能会保留。",
        "Removes this deck bundle. Hub skills stay intact.",
    ),
    (
        "skillCards.noMatching",
        "没有匹配的卡组",
        "No matching decks",
    ),
    (
        "skillCards.tryDifferent",
        "请尝试其他搜索词。",
        "Try a different search term.",
    ),
    (
        "skillCards.batchTogglePartialFailed",
        "有 {{failed}}/{{total}} 个链接未能更新",
        "Couldn't update {{failed}}/{{total}} links",
    ),
    (
        "skillCards.batchTogglePartialSkipped",
        "已跳过 {{skipped}}/{{total}} 个链接：目标名称已被占用，未覆盖原目录",
        "Skipped {{skipped}}/{{total}} links — name already occupied on that Agent (left in place)",
    ),
];

/// `dt(key)`：本表先查（当前语言，空串退另一语言），再回落共享词典。
pub fn dt(locale: Locale, key: &str) -> String {
    if let Some((_, zh, en)) = DECK_STRINGS.iter().find(|(k, _, _)| *k == key) {
        let current = match locale {
            Locale::ZhCn => zh,
            Locale::En => en,
        };
        if !current.is_empty() {
            return (*current).to_string();
        }
    }
    i18n::t(locale, key).to_string()
}

/// `dtf(key, vars)`：把 `{{name}}` 换掉。
pub fn dtf(locale: Locale, key: &str, vars: &[(&str, &str)]) -> String {
    let mut text = dt(locale, key);
    for (name, value) in vars {
        text = text.replace(&format!("{{{{{name}}}}}"), value);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deck_strings_has_both_locales_for_every_key() {
        assert_eq!(DECK_STRINGS.len(), 27);
        for (key, zh, en) in DECK_STRINGS {
            assert!(!zh.is_empty(), "{key} zh");
            assert!(!en.is_empty(), "{key} en");
        }
        assert_eq!(
            dt(Locale::ZhCn, "skillCards.searchPlaceholder"),
            "搜索卡组..."
        );
        assert_eq!(
            dt(Locale::En, "skillCards.searchPlaceholder"),
            "Search decks..."
        );
    }

    #[test]
    fn dtf_replaces_placeholders_and_falls_back_to_the_shared_table() {
        assert_eq!(
            dtf(Locale::En, "skillCards.skillsCount", &[("count", "4")]),
            "4"
        );
        assert_eq!(
            dt(Locale::En, "sidebar.skills"),
            i18n::t(Locale::En, "sidebar.skills")
        );
    }
}
