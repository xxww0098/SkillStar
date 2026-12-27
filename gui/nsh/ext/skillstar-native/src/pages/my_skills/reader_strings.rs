//! SKILL.md 阅读器 page-local 文案表（31 条）。

use crate::i18n::Locale;

pub const READER_STRINGS: [(&str, &str, &str); 31] = [
    ("common.retry", "重试", "Retry"),
    ("mySkills.handleProjectCopies", "处理项目副本", "Manage project copies"),
    ("detailPanel.emptySkillMd", "这份 SKILL.md 是空的。", "This SKILL.md is empty."),
    ("detailPanel.readFailed", "读不到 SKILL.md。", "Couldn't read SKILL.md."),
    ("detailPanel.translate", "翻译", "Translate"),
    ("detailPanel.showOriginal", "原文", "Original"),
    ("detailPanel.replaceOriginal", "替代原文", "Replace original"),
    ("detailPanel.bilingual", "双语对照", "Bilingual"),
    ("detailPanel.translationNeedsConfig", "请先在「设置 → 翻译」填写接口地址、API Key 并选择模型。", "Configure the base URL, API key, and model in Settings → Translation first."),
    ("detailPanel.translationRejected", "「{{model}}」拒绝了翻译请求。换一个模型后再试。", "\"{{model}}\" rejected the translation. Pick another model and try again."),
    ("detailPanel.translationRejectedDetail", "「{{model}}」无法翻译：{{detail}}。换一个模型后再试。", "\"{{model}}\" can't translate this: {{detail}}. Pick another model and try again."),
    ("settings.tranReaderTheme", "译文样式", "Translation style"),
    ("settings.tranStyleSample", "你好，世界", "Hello, world"),
    ("settings.tranThemeNone", "无", "None"),
    ("settings.tranThemeLine", "下划直线", "Underline"),
    ("settings.tranThemeDot", "下划点状线", "Dotted Underline"),
    ("settings.tranThemeDash", "下划虚线", "Dashed Underline"),
    ("settings.tranThemeDbold", "下划虚线加粗", "Dashed Underline Bold"),
    ("settings.tranThemeWavy", "下划波浪线", "Wavy Underline"),
    ("settings.tranThemeWbold", "下划波浪线加粗", "Wavy Underline Bold"),
    ("settings.tranThemeBox", "虚线框", "Dashed Box"),
    ("settings.tranThemeXbold", "虚线框加粗", "Dashed Box Bold"),
    ("settings.tranThemeMark", "马克笔", "Marker"),
    ("settings.tranThemeGmark", "渐变马克笔", "Gradient Marker"),
    ("settings.tranThemeFuzzy", "模糊", "Fuzzy"),
    ("settings.tranThemeHi", "高亮", "Highlight"),
    ("settings.tranThemeQuote", "引用", "Quote"),
    ("settings.tranThemeGrad", "渐变", "Gradient"),
    ("settings.tranThemeBlink", "闪现", "Blink"),
    ("settings.tranThemeGlow", "发光", "Glow"),
    ("settings.tranThemeColor", "多彩", "Colorful"),
];

fn index_of(locale: Locale) -> usize {
    match locale {
        Locale::ZhCn => 0,
        Locale::En => 1,
    }
}

/// `rt`：当前目录 → 另一目录 → 键本身。
pub fn rt(locale: Locale, key: &str) -> String {
    let Some(entry) = READER_STRINGS.iter().find(|entry| entry.0 == key) else {
        return key.to_string();
    };
    let current = match index_of(locale) {
        0 => entry.1,
        _ => entry.2,
    };
    if current.is_empty() {
        return key.to_string();
    }
    current.to_string()
}

/// `rtf`：`{{name}}` 插值。
pub fn rtf(locale: Locale, key: &str, vars: &[(&str, &str)]) -> String {
    let mut text = rt(locale, key);
    for (name, value) in vars {
        let placeholder = ["{{", *name, "}}"].concat();
        text = text.split(&placeholder).collect::<Vec<_>>().join(value);
    }
    text
}

/// `translation.rs rejection_message` 对位。
pub fn reader_rejection_message(locale: Locale, model: &str, detail: &str) -> String {
    let trimmed_model = model.trim();
    let trimmed_detail = detail.trim().trim_end_matches(['.', '。']);
    if trimmed_detail.is_empty() {
        return rtf(locale, "detailPanel.translationRejected", &[("model", trimmed_model)]);
    }
    rtf(
        locale,
        "detailPanel.translationRejectedDetail",
        &[("model", trimmed_model), ("detail", trimmed_detail)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_covers_both_locales_and_rt_falls_back_to_key() {
        assert_eq!(READER_STRINGS.len(), 31);
        assert_eq!(rt(Locale::ZhCn, "common.retry"), "重试");
        assert_eq!(rt(Locale::En, "common.retry"), "Retry");
        assert_eq!(rt(Locale::ZhCn, "detailPanel.replaceOriginal"), "替代原文");
        assert_eq!(rt(Locale::En, "detailPanel.replaceOriginal"), "Replace original");
        assert_eq!(rt(Locale::ZhCn, "detailPanel.bilingual"), "双语对照");
        assert_eq!(rt(Locale::En, "detailPanel.bilingual"), "Bilingual");
        assert_eq!(rt(Locale::En, "not.a.key"), "not.a.key");
    }

    #[test]
    fn rtf_interpolates_and_rejection_message_trims_and_branches() {
        let text = rtf(Locale::En, "detailPanel.translationRejected", &[("model", "m")]);
        assert!(text.contains("\"m\""));
        let no_detail = reader_rejection_message(Locale::En, " m ", "  .。 " );
        assert!(!no_detail.contains("detail"));
        let with_detail = reader_rejection_message(Locale::En, "m", "oops.");
        assert!(with_detail.contains("oops"));
    }
}
