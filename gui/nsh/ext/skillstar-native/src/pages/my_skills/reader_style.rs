//! 阅读器排版度量与 18 款译文行主题。

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineColor {
    pub token: &'static str,
    pub alpha: f32,
}

impl LineColor {
    pub const fn token(token: &'static str) -> Self {
        Self { token, alpha: 1.0 }
    }
    pub const fn alpha(token: &'static str, alpha: f32) -> Self {
        Self { token, alpha }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeadingStyle {
    pub font_size: f32,
    pub font_weight: u16,
    pub line_height: f32,
    pub margin_top: f32,
    pub margin_bottom: f32,
}

/// `headingStyle`：标题字号、行高、上下距的公式。
pub fn heading_style(scale: f32, line_height: f32, section_gap: f32) -> HeadingStyle {
    let size = 16.0 * scale;
    HeadingStyle {
        font_size: size,
        font_weight: 600,
        line_height: (size * line_height).round(),
        margin_top: (size * section_gap - 12.0).max(0.0),
        margin_bottom: size * 0.35,
    }
}

fn standalone_heading_prefix(source: &str) -> Option<&str> {
    let text = source.trim();
    if text.contains('\n') {
        return None;
    }
    let (prefix, _) = text.split_once([' ', '\t'])?;
    matches!(prefix, "#" | "##" | "###" | "####" | "#####" | "######").then_some(prefix)
}

/// Each bilingual block is a separate TextView. Its first and last headings lose
/// the margins that the renderer normally inserts between sections.
pub(super) fn standalone_heading(source: &str) -> Option<HeadingStyle> {
    let prefix = standalone_heading_prefix(source)?;
    let (scale, gap) = match prefix {
        "#" => (1.8, 1.1),
        "##" => (4. / 3., 1.6),
        "###" => (17. / 15., 1.4),
        "####" => (1., 1.4),
        "#####" => (14. / 15., 1.4),
        "######" => (13. / 15., 1.4),
        _ => return None,
    };
    Some(heading_style(
        scale,
        if prefix == "#" { 1.25 } else { 1.35 },
        gap,
    ))
}

/// Restore the source heading level when a translator strips or tightens the `#` prefix.
pub(super) fn replace_heading_markdown(source: &str, translated: &str) -> String {
    let Some(prefix) = standalone_heading_prefix(source) else {
        return translated.to_string();
    };
    let trimmed = translated.trim();
    if trimmed.is_empty() || trimmed.contains('\n') {
        return translated.to_string();
    }
    if standalone_heading_prefix(trimmed).is_some() {
        return trimmed.to_string();
    }
    let body = trimmed.trim_start_matches('#').trim_start();
    if body.is_empty() {
        return translated.to_string();
    }
    format!("{prefix} {body}")
}

/// 正文/段落/代码的固定刻度（readerTypography 的数值部分）。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub const READER_BODY_FONT_SIZE: f32 = 16.0;
pub const READER_PARAGRAPH_GAP: f32 = 12.0;
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/reader_style.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const READER_BODY_LINE_HEIGHT: f32 = 24.0;
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub const READER_CODE_FONT_SIZE: f32 = 13.0;
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/reader_style.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const READER_CODE_LINE_HEIGHT: f32 = 21.0;
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/reader_style.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const READER_INLINE_CODE_FONT_SIZE: f32 = 14.0;
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub const READER_TABLE_FONT_SIZE: f32 = 16.0 * 14.0 / 15.0;
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/reader_style.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const READER_BLOCKQUOTE_PADDING_LEFT: f32 = 16.0 * 0.9;
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub const READER_RULE_MARGIN: f32 = 16.0 * 0.6;

/// `translationBase`。
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub struct TranslationBase {
    pub font_size: f32,
    pub line_height: f32,
    pub color: &'static str,
}

#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn translation_base() -> TranslationBase {
    TranslationBase {
        font_size: 14.0,
        line_height: 20.0,
        color: "fg_muted",
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReaderLineViewStyle {
    pub border_width: Option<f32>,
    pub border_style: Option<&'static str>,
    pub border_color: Option<LineColor>,
    pub border_radius: Option<f32>,
    pub padding_horizontal: Option<f32>,
    pub padding_left: Option<f32>,
    pub padding_right: Option<f32>,
    pub border_left_width: Option<f32>,
    pub border_left_color: Option<LineColor>,
    pub background: Option<LineColor>,
    pub gradient_second: Option<LineColor>,
    pub opacity: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReaderLineTextStyle {
    pub text_decoration_line: Option<&'static str>,
    pub text_decoration_color: Option<LineColor>,
    pub text_decoration_style: Option<&'static str>,
    pub text_decoration_thickness: Option<f32>,
    pub background: Option<LineColor>,
    pub color: Option<LineColor>,
    pub border_radius: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReaderLineTheme {
    pub view: ReaderLineViewStyle,
    pub text: ReaderLineTextStyle,
}

fn underline(style: &'static str, thickness: f32) -> ReaderLineTheme {
    ReaderLineTheme {
        view: ReaderLineViewStyle::default(),
        text: ReaderLineTextStyle {
            text_decoration_line: Some("underline"),
            text_decoration_color: Some(LineColor::token("accent")),
            text_decoration_style: Some(style),
            text_decoration_thickness: Some(thickness),
            ..Default::default()
        },
    }
}

/// 贴着行底的那道点线 / 划线的节律：(一段多长, 隔多长)，单位 pt。Kit 用 canvas 的
/// `paint_underline` 循环画的（点 2 / 隔 2，划 6 / 隔 4），长度不随粗细变；实线、波浪线不走这里。
pub fn stroke_rhythm(style: &str) -> Option<(f32, f32)> {
    match style {
        "dotted" => Some((2.0, 2.0)),
        "dashed" => Some((6.0, 4.0)),
        _ => None,
    }
}

/// `paint()` 的 18 款（translation.rs :383-507）；id 未知 → 空主题。
pub fn reader_line_theme(id: &str) -> ReaderLineTheme {
    let accent = LineColor::token("accent");
    match id {
        "line" => underline("solid", 1.0),
        "dot" => underline("dotted", 1.0),
        "dash" => underline("dashed", 1.0),
        "dbold" => underline("dashed", 2.0),
        "wavy" => underline("wavy", 1.0),
        "wbold" => underline("wavy", 2.0),
        "box" => ReaderLineTheme {
            view: ReaderLineViewStyle {
                border_width: Some(1.0),
                border_style: Some("dashed"),
                border_color: Some(accent),
                border_radius: Some(6.0),
                padding_horizontal: Some(4.0),
                ..Default::default()
            },
            ..Default::default()
        },
        "xbold" => ReaderLineTheme {
            view: ReaderLineViewStyle {
                border_width: Some(2.0),
                border_style: Some("dashed"),
                border_color: Some(accent),
                border_radius: Some(6.0),
                padding_horizontal: Some(4.0),
                ..Default::default()
            },
            ..Default::default()
        },
        "mark" => ReaderLineTheme {
            text: ReaderLineTextStyle {
                background: Some(LineColor::alpha("accent", 0.45)),
                border_radius: Some(2.0),
                ..Default::default()
            },
            ..Default::default()
        },
        "gmark" => ReaderLineTheme {
            text: ReaderLineTextStyle {
                background: Some(LineColor::alpha("violet", 0.4)),
                border_radius: Some(2.0),
                ..Default::default()
            },
            ..Default::default()
        },
        "fuzzy" => ReaderLineTheme {
            view: ReaderLineViewStyle {
                opacity: Some(0.55),
                ..Default::default()
            },
            text: ReaderLineTextStyle {
                color: Some(LineColor::token("fg_faint")),
                ..Default::default()
            },
        },
        "hi" => ReaderLineTheme {
            view: ReaderLineViewStyle {
                background: Some(accent),
                border_radius: Some(2.0),
                padding_horizontal: Some(4.0),
                ..Default::default()
            },
            text: ReaderLineTextStyle {
                color: Some(LineColor::token("on_accent")),
                ..Default::default()
            },
        },
        "quote" => ReaderLineTheme {
            view: ReaderLineViewStyle {
                border_left_width: Some(4.0),
                border_left_color: Some(accent),
                background: Some(LineColor::token("accent_soft")),
                padding_left: Some(8.0),
                padding_right: Some(4.0),
                ..Default::default()
            },
            ..Default::default()
        },
        "grad" => ReaderLineTheme {
            text: ReaderLineTextStyle {
                color: Some(LineColor::token("violet")),
                ..Default::default()
            },
            ..Default::default()
        },
        "blink" => ReaderLineTheme {
            view: ReaderLineViewStyle {
                opacity: Some(0.35),
                ..Default::default()
            },
            ..Default::default()
        },
        "glow" => ReaderLineTheme {
            view: ReaderLineViewStyle {
                background: Some(LineColor::alpha("danger", 0.16)),
                border_radius: Some(6.0),
                padding_horizontal: Some(4.0),
                ..Default::default()
            },
            ..Default::default()
        },
        "color" => ReaderLineTheme {
            view: ReaderLineViewStyle {
                background: Some(LineColor::alpha("ok", 0.55)),
                gradient_second: Some(LineColor::alpha("accent", 0.55)),
                border_radius: Some(2.0),
                padding_horizontal: Some(4.0),
                ..Default::default()
            },
            ..Default::default()
        },
        _ => ReaderLineTheme::default(),
    }
}

/// `translationTypography` 的译文基础 block 数值。
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/reader_style.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const TRANSLATION_BODY_FONT_SIZE: f32 = 14.0;
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/reader_style.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const TRANSLATION_BODY_LINE_HEIGHT: f32 = 20.0;
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/reader_style.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const TRANSLATION_HEADING_MARGIN_BOTTOM: f32 = 4.0;
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/reader_style.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const TRANSLATION_CODE_FONT_SIZE: f32 = 13.0;
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/reader_style.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub const TRANSLATION_LIST_ITEM_MARGIN_BOTTOM: f32 = 2.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_headings_only_restore_outer_section_spacing() {
        assert_eq!(
            standalone_heading("## Review"),
            Some(heading_style(4. / 3., 1.35, 1.6))
        );
        for text in [
            "#tag",
            "### Title\ncontinuation",
            "####### seven",
            "note # Title",
        ] {
            assert_eq!(standalone_heading(text), None);
        }
    }

    #[test]
    fn replace_heading_markdown_preserves_source_heading_level() {
        assert_eq!(replace_heading_markdown("# Title", "# 标题"), "# 标题");
        assert_eq!(replace_heading_markdown("# Title", "#标题"), "# 标题");
        assert_eq!(replace_heading_markdown("## Hard rules", "硬性规则"), "## 硬性规则");
        assert_eq!(
            replace_heading_markdown("Regular prose", "普通段落"),
            "普通段落"
        );
    }

    #[test]
    fn heading_style_matches_the_ts_formula() {
        let h1 = heading_style(1.8, 1.25, 1.1);
        assert!((h1.font_size - 28.8).abs() < 0.01);
        assert_eq!(h1.font_weight, 600);
        assert!((h1.line_height - 36.0).abs() < 0.01);
        assert!((h1.margin_top - 19.68).abs() < 0.1);
        assert!((h1.margin_bottom - 10.08).abs() < 0.1);
        let h2 = heading_style(4.0 / 3.0, 1.35, 1.6);
        assert!((h2.font_size - 21.33).abs() < 0.1);
        assert!((h2.line_height - 29.0).abs() < 0.1);
    }

    #[test]
    fn reader_line_theme_covers_underline_box_mark_and_defaults() {
        let line = reader_line_theme("line");
        assert_eq!(line.text.text_decoration_style, Some("solid"));
        assert_eq!(line.text.text_decoration_thickness, Some(1.0));
        let dot = reader_line_theme("dot");
        assert_eq!(dot.text.text_decoration_style, Some("dotted"));
        let box_theme = reader_line_theme("box");
        assert_eq!(box_theme.view.border_width, Some(1.0));
        assert_eq!(box_theme.view.border_style, Some("dashed"));
        let mark = reader_line_theme("mark");
        assert_eq!(mark.text.background.unwrap().alpha, 0.45);
        let none = reader_line_theme("unknown");
        assert_eq!(none, ReaderLineTheme::default());
    }

    #[test]
    fn stroke_rhythm_is_the_kit_canvas_rhythm() {
        // Kit `reader_host_view.rs` 的循环：点 (2, 2)、划 (6, 4)；节律不随粗细变，所以只认样式。
        assert_eq!(stroke_rhythm("dotted"), Some((2.0, 2.0)));
        assert_eq!(stroke_rhythm("dashed"), Some((6.0, 4.0)));
        assert_eq!(stroke_rhythm("solid"), None);
        assert_eq!(stroke_rhythm("wavy"), None);
        // 加粗的划线和细的是同一种线，只差粗细（点线没有加粗那一档）。
        let dash = reader_line_theme("dash");
        let dbold = reader_line_theme("dbold");
        assert_eq!(dash.text.text_decoration_style, dbold.text.text_decoration_style);
        assert_eq!(dash.text.text_decoration_thickness, Some(1.0));
        assert_eq!(dbold.text.text_decoration_thickness, Some(2.0));
    }

    #[test]
    fn translation_helpers_and_constants() {
        assert_eq!(translation_base().font_size, 14.0);
        assert_eq!(READER_BODY_FONT_SIZE, 16.0);
        assert_eq!(READER_CODE_FONT_SIZE, 13.0);
        assert_eq!(READER_TABLE_FONT_SIZE, 14.933333);
        assert_eq!(READER_RULE_MARGIN, 9.6);
    }
}
