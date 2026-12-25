//! 空库 / 空搜索的判别与文案键。

use crate::i18n::{Locale, tf};

/// `EmptySearch`：query 为空（trim 后）→ `mySkills.noMatching`，否则 `skillCards.tryDifferent`。
pub fn empty_search_desc_key(query: &str) -> &'static str {
    if query.trim().is_empty() {
        "mySkills.noMatching"
    } else {
        "skillCards.tryDifferent"
    }
}

pub fn is_empty_library(total_skills: usize) -> bool {
    total_skills == 0
}

pub fn is_empty_search(total_skills: usize, visible: usize) -> bool {
    total_skills > 0 && visible == 0
}

/// `ErrorBanner`：`settings.connectionFailed` 的 {{error}} 替换。
pub fn connection_failed_text(locale: Locale, error: &str) -> String {
    tf(locale, "settings.connectionFailed", &[("error", error)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_search_desc_switches_on_trimmed_query() {
        assert_eq!(empty_search_desc_key(""), "mySkills.noMatching");
        assert_eq!(empty_search_desc_key("   "), "mySkills.noMatching");
        assert_eq!(empty_search_desc_key("abc"), "skillCards.tryDifferent");
        assert!(is_empty_library(0));
        assert!(!is_empty_library(2));
        assert!(is_empty_search(2, 0));
        assert!(!is_empty_search(0, 0));
        assert!(!is_empty_search(2, 1));
    }

    #[test]
    fn connection_failed_text_substitutes_error() {
        let text = connection_failed_text(Locale::En, "boom");
        assert!(text.contains("boom"), "got {text}");
    }
}
