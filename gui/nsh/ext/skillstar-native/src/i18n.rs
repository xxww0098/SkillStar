//! 按语言查找词条，依次尝试当前语言、另一种语言和键本身。
//! `tf` 将 `{{name}}` 替换为传入的值。词表见 [crate::i18n_data]。

use crate::i18n_data::MESSAGES;

/// 界面语言。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Locale {
    /// 简体中文（产品默认）。
    #[default]
    ZhCn,
    /// English。
    En,
}

impl Locale {
    /// 词典 / 设置里的语言标签。
    pub const fn tag(self) -> &'static str {
        match self {
            Locale::ZhCn => "zh-CN",
            Locale::En => "en",
        }
    }
}

/// `normalizeLocale` 的同款：`en` 或 `en-*` 是英文，其它一律落回 zh-CN。
pub fn normalize_locale(code: &str) -> Locale {
    let lower = code.trim().to_ascii_lowercase();
    if lower == "en" || lower.starts_with("en-") {
        Locale::En
    } else {
        Locale::ZhCn
    }
}

fn find(key: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    MESSAGES
        .binary_search_by(|probe| probe.0.cmp(key))
        .ok()
        .map(|index| &MESSAGES[index])
}

fn catalog(locale: Locale, row: &'static (&'static str, &'static str, &'static str)) -> &'static str {
    match locale {
        Locale::ZhCn => row.1,
        Locale::En => row.2,
    }
}

/// 当前语言 → 另一种语言 → 键本身。
pub fn t(locale: Locale, key: &str) -> &str {
    let Some(row) = find(key) else {
        return key;
    };
    let primary = catalog(locale, row);
    if !primary.is_empty() {
        return primary;
    }
    let other = match locale {
        Locale::ZhCn => Locale::En,
        Locale::En => Locale::ZhCn,
    };
    let fallback = catalog(other, row);
    if !fallback.is_empty() {
        return fallback;
    }
    key
}

/// `{{name}}` 占位符替换。
pub fn tf(locale: Locale, key: &str, vars: &[(&str, &str)]) -> String {
    let mut text = t(locale, key).to_owned();
    for (name, value) in vars {
        text = text.replace(&format!("{{{{{name}}}}}"), value);
    }
    text
}

/// 键是否存在（拼写检查 / 测试用）。
pub fn has(key: &str) -> bool {
    find(key).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;

    #[test]
    fn catalog_is_sorted_and_agrees() {
        assert_eq!(MESSAGES.len(), 766);
        for pair in MESSAGES.windows(2) {
            assert_eq!(pair[0].0.cmp(pair[1].0), Ordering::Less, "sorted by key");
        }
        assert!(MESSAGES.iter().all(|(_, zh, en)| !zh.is_empty() && !en.is_empty()));
    }

    #[test]
    fn looks_up_both_catalogs_with_key_fallback() {
        assert_eq!(t(Locale::ZhCn, "sidebar.skills"), "技能");
        assert_eq!(t(Locale::En, "sidebar.skills"), "Cards");
        assert_eq!(t(Locale::En, "no.such.key"), "no.such.key");
        assert!(has("sidebar.skills"));
        assert!(!has("no.such.key"));
    }

    #[test]
    fn tf_replaces_every_placeholder() {
        let text = tf(
            Locale::En,
            "settings.repairPreviewBody",
            &[("issues", "3"), ("steps", "2"), ("untouched", "1"), ("details", "d")],
        );
        assert!(text.contains('3') && text.contains('2') && text.contains('1'));
        assert!(!text.contains("{{"));
        assert!(text.contains('d'));
    }

    #[test]
    fn normalize_locale_follows_the_ts_rule() {
        assert_eq!(normalize_locale("en"), Locale::En);
        assert_eq!(normalize_locale("en-US"), Locale::En);
        assert_eq!(normalize_locale(" EN-gb "), Locale::En);
        assert_eq!(normalize_locale("zh-CN"), Locale::ZhCn);
        assert_eq!(normalize_locale(""), Locale::ZhCn);
        assert_eq!(normalize_locale("fr"), Locale::ZhCn);
        assert_eq!(Locale::default(), Locale::ZhCn);
        assert_eq!(Locale::En.tag(), "en");
    }
}

/// 词条键守卫（扫源码，见该文件头）：查词的调用里写死的键都得在册。
#[cfg(test)]
#[path = "i18n_keys_test.rs"]
mod keys_test;
