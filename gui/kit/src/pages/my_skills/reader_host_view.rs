//! my_skills 的 reader host（从 view.rs 拆出）。

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use std::collections::BTreeSet;

use super::reader_strings::rt;
use super::reader_style::{LineColor, reader_line_theme, standalone_heading};
use super::reader_style_menu::{STYLE_LIST_HEIGHT, STYLE_MENU_WIDTH, STYLE_SAMPLE_LINE_HEIGHT};
use crate::chrome::markdown::document;
use crate::pages::my_skills::skill_reader_state::{
    ReaderGateInput, TranslationToggle, prose_sources, reader_body_state, toggle_translation_plan,
    translate_gate, translate_tip_key,
};
use crate::pages::my_skills::view::MySkillsPage;
use crate::theme::{ThemeMode, Token};

pub fn reader_host(
    page: &MySkillsPage,
    viewport: Size<Pixels>,
    cx: &mut Context<MySkillsPage>,
) -> impl IntoElement {
    let mut root = div().id("skill-reader-host").flex().flex_col();
    let Some(name) = page.reader_open.clone() else {
        return root.test_support();
    };
    let mode = page.mode;
    root = root
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .size_full()
        .occlude()
        .items_center()
        .justify_center()
        .bg(mode.veil())
        .child(
            div()
                .id("skill-md-veil")
                .absolute()
                .inset_0()
                .occlude()
                .on_click(cx.listener(|page, _, _, cx| page.close_reader(cx)))
                .test_support(),
        );
    let state = reader_body_state(&page.reader_phase, page.reader_revealed);
    let prose_list = if state.ready {
        prose_sources(&crate::pages::my_skills::reader_blocks::split_markdown(
            page.reader_phase.markdown(),
        ))
    } else {
        Vec::new()
    };
    let cached: BTreeSet<String> = page.reader_lookup.keys().cloned().collect();
    let gate = translate_gate(&ReaderGateInput {
        prose: &prose_list,
        needs: &page.reader_needs,
        show_translation: page.reader_show_translation,
        blocked: page.reader_blocked,
        rejection: page.reader_rejection,
        cached: &cached,
        failed: &page.reader_failed,
    });
    use super::skill_reader_state::{DIALOG_CHROME, card_width, reader_shell_height};
    let mut card = div()
        .id("skill-md-card")
        .flex()
        .flex_col()
        .gap(px(12.0))
        .occlude()
        .w(px(card_width(viewport.width.into())))
        .max_w_full()
        .h(px(
            reader_shell_height(viewport.height.into()) + DIALOG_CHROME
        ))
        .max_h_full()
        .pt(px(8.))
        .px(px(16.))
        .pb(px(16.))
        .rounded(px(12.0))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode));
    let mut header = div()
        .mr(px(-8.))
        .flex()
        .gap(px(8.))
        .items_center()
        .flex_shrink_0()
        .child(
            div()
                .id("skill-md-title")
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(16.0))
                .line_height(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(name.clone())
                .test_support(),
        );
    if gate.visible {
        let control = |id: &'static str, tip: String| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .size(px(26.))
                .rounded(px(6.))
                .flex_shrink_0()
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .aria_label(tip.clone())
                .tooltip(crate::chrome::tip(tip))
        };
        let style = control(
            "skill-md-style",
            rt(page.locale, "settings.tranReaderTheme"),
        )
        .child(crate::icons::icon(
            "highlighter",
            14.,
            Token::FgMuted.color(mode),
        ))
        .on_click(cx.listener(|this, _, _, cx| {
            this.reader_style.toggle();
            cx.notify();
        }))
        .test_support();
        let menu = page.reader_style.open.then(|| style_menu(page, cx));
        header = header.child(crate::chrome::dropdown(style, menu, true, cx, |page| {
            page.reader_style.close()
        }));
        let tip = translate_tip_key(
            page.reader_blocked,
            page.reader_show_translation,
            gate.pending,
        );
        header = header.child(
            control("skill-md-translate", rt(page.locale, tip))
                .child(crate::icons::translation(
                    "skill-md-translate-sweep",
                    gate.pending,
                    if page.reader_blocked {
                        Token::FgFaint
                    } else {
                        Token::FgMuted
                    }
                    .color(mode),
                    Token::Accent.color(mode),
                    cx,
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    match toggle_translation_plan(this.reader_blocked, this.reader_show_translation)
                    {
                        TranslationToggle::Blocked => this.reader_config_error = true,
                        TranslationToggle::Set(next) => {
                            this.reader_show_translation = next;
                            this.reader_notice = None;
                            if next {
                                this.reader_rejection = false;
                                this.reader_failed.clear();
                                this.translate_reader(cx);
                            }
                        }
                    }
                    cx.notify();
                }))
                .test_support(),
        );
    }
    header = header.child(
        div()
            .id("skill-md-close")
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .size(px(26.0))
            .rounded(px(6.0))
            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
            .child(crate::icons::icon("x", 14.0, Token::FgMuted.color(mode)))
            .tooltip(crate::chrome::tip(crate::i18n::t(
                page.locale,
                "common.close",
            )))
            .on_click(cx.listener(|page, _, _, cx| page.close_reader(cx)))
            .test_support(),
    );
    card = card.child(header);
    if let Some(note) = &page.reader_notice {
        card = card.child(
            div()
                .id("skill-md-notice")
                .text_size(px(11.))
                .text_color(Token::Warn.color(mode))
                .child(note.clone())
                .test_support(),
        );
    }
    if page.reader_blocked {
        if page.reader_config_error {
            card = card.child(
                div()
                    .id("skill-md-config-error")
                    .p(px(8.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(Token::Danger.color(mode))
                    .text_size(px(11.0))
                    .text_color(Token::Danger.color(mode))
                    .child(
                        crate::pages::my_skills::reader_strings::rt(
                            page.locale,
                            "detailPanel.translationNeedsConfig",
                        )
                        .to_string(),
                    )
                    .test_support(),
            );
        } else if page.reader_show_translation {
            card = card.child(
                div()
                    .id("skill-md-config-notice")
                    .p(px(8.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(Token::Warn.color(mode))
                    .text_size(px(11.0))
                    .text_color(Token::Warn.color(mode))
                    .child(
                        crate::pages::my_skills::reader_strings::rt(
                            page.locale,
                            "detailPanel.translationNeedsConfig",
                        )
                        .to_string(),
                    )
                    .test_support(),
            );
        }
    }
    if state.body_ready {
        let mut reader = div()
            .id("skill-md-reader")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(12.))
            .text_size(px(16.))
            .text_color(Token::Fg.color(mode));
        if state.ready_empty {
            reader = reader.child(
                crate::pages::my_skills::reader_strings::rt(
                    page.locale,
                    "detailPanel.emptySkillMd",
                )
                .to_string(),
            );
        } else if page.reader_show_translation {
            let mut column = div()
                .id("skill-md-column")
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(12.));
            for (index, block) in
                crate::pages::my_skills::reader_blocks::split_markdown(page.reader_phase.markdown())
                    .iter()
                    .enumerate()
            {
                match block {
                    crate::pages::my_skills::reader_blocks::MdBlock::Code(text) => {
                        column = column.child(
                            div()
                                .id(format!("skill-md-code-{index}"))
                                .flex_shrink_0()
                                .child(document(format!("code-{index}"), text.clone()))
                                .test_support(),
                        );
                    }
                    crate::pages::my_skills::reader_blocks::MdBlock::Prose(source) => {
                        let lookup = page.reader_lookup.get(source.trim()).map(String::as_str);
                        let line =
                            crate::pages::my_skills::skill_reader_state::translation_line_state(
                                source,
                                lookup,
                                &page.reader_failed,
                                &page.reader_inflight,
                            );
                        let mut item = div()
                            .id(format!("skill-md-prose-{index}"))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .pb(px(super::reader_style::READER_PARAGRAPH_GAP))
                                    .when_some(standalone_heading(source), |el, heading| {
                                        el.pt(px(heading.margin_top)).pb(px(heading.margin_bottom))
                                    })
                                    .child(document(format!("prose-{index}"), source.clone())),
                            );
                        if line.has_translation {
                            item = item.child(
                                styled_line(&page.reader_style.current_theme, mode, false)
                                    .id("skill-md-translation")
                                    .when(standalone_heading(&line.translated).is_some(), |el| {
                                        el.min_h(px(24.)).pb(px(4.))
                                    })
                                    .child(crate::chrome::markdown::translated(
                                        format!("translation-{index}"),
                                        line.translated.clone(),
                                    ))
                                    .test_support(),
                            );
                        }
                        if line.pending {
                            let bar = div()
                                .id(format!("skill-md-pending-{index}"))
                                .h(px(14.))
                                .w(relative(0.58))
                                .rounded(px(4.))
                                .bg(Token::CardActive.color(mode))
                                .test_support();
                            item = item.child(if cx.reduce_motion() {
                                bar.into_any_element()
                            } else {
                                bar.with_animation(
                                    format!("translation-wait-{index}"),
                                    Animation::new(std::time::Duration::from_millis(1200))
                                        .repeat()
                                        .with_max_fps(20.),
                                    |el, t| {
                                        el.opacity(0.75 + 0.25 * (t * std::f32::consts::TAU).cos())
                                    },
                                )
                                .into_any_element()
                            });
                        }
                        if line.broken {
                            let retry = source.trim().to_string();
                            item = item.child(
                                div()
                                    .id("skill-md-paragraph-retry")
                                    .cursor_pointer()
                                    .text_size(px(12.))
                                    .text_color(Token::Accent.color(mode))
                                    .on_click(cx.listener(move |page, _, _, cx| {
                                        page.reader_failed.remove(&retry);
                                        page.reader_rejection = false;
                                        page.reader_notice = None;
                                        page.translate_reader(cx);
                                        cx.notify();
                                    }))
                                    .child(crate::i18n::t(page.locale, "common.retry").to_string())
                                    .test_support(),
                            );
                        }
                        column = column.child(item.test_support());
                    }
                }
            }
            reader = reader.child(column.test_support());
        } else {
            let markdown = page.reader_phase.markdown().to_string();
            let (front, rest) = super::reader_blocks::peel_frontmatter(&markdown);
            if let Some(front) = front {
                reader = reader.child(
                    div()
                        .id("skill-md-front")
                        .flex_shrink_0()
                        .child(document("reader-front", front))
                        .test_support(),
                );
            }
            reader = reader.child(
                div()
                    .id("skill-md-rest")
                    .flex_shrink_0()
                    .child(document("reader-rest", rest))
                    .test_support(),
            );
        }
        card = card.child(
            div()
                .id("skill-md-body")
                .p(px(12.))
                .rounded(px(8.))
                .border_1()
                .border_color(Token::Border.color(mode))
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .child(reader.test_support())
                .test_support(),
        );
    } else if state.failed_error.is_empty() {
        let mut loading = div().id("skill-md-loading").flex().flex_col().gap(px(8.0));
        for index in 0..4 {
            loading = loading.child(
                div()
                    .id(format!("skill-md-loading-bar-{index}"))
                    .w(if index == 3 { px(240.0) } else { px(480.0) })
                    .h(px(12.0))
                    .rounded(px(4.0))
                    .bg(Token::Card.color(mode))
                    .test_support(),
            );
        }
        card = card.child(loading.test_support());
    } else {
        card = card.child(
            div()
                .id("skill-md-failure")
                .p(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(Token::Danger.color(mode))
                .text_size(px(11.0))
                .text_color(Token::Danger.color(mode))
                .child(
                    crate::pages::my_skills::reader_strings::rt(
                        page.locale,
                        "detailPanel.readFailed",
                    )
                    .to_string(),
                )
                .child(state.failed_error)
                .child(
                    div()
                        .id("skill-md-retry")
                        .child(crate::i18n::t(page.locale, "common.retry").to_string())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.run_reader_retry(cx);
                        }))
                        .test_support(),
                )
                .test_support(),
        );
    }
    root = root.child(card.test_support());
    root.test_support()
}

fn style_menu(page: &MySkillsPage, cx: &mut Context<MySkillsPage>) -> AnyElement {
    let mode = page.mode;
    let mut list = div()
        .id("skill-md-style-list")
        .h(px(STYLE_LIST_HEIGHT))
        .p(px(4.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .overflow_y_scroll();
    for (key, _, _) in super::reader_strings::READER_STRINGS {
        let Some(suffix) = key.strip_prefix("settings.tranTheme") else {
            continue;
        };
        let id = suffix.to_ascii_lowercase();
        let selected = page.reader_style.is_selected(&id);
        list = list.child(
            div()
                .id(format!("skill-md-style-{id}"))
                .flex()
                .items_center()
                .gap(px(8.))
                .flex_shrink_0()
                .w_full()
                .min_w(px(0.))
                .px(px(8.))
                .py(px(4.))
                .rounded(px(6.))
                .cursor_pointer()
                .when(selected, |el| el.bg(Token::AccentSoft.color(mode)))
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .child(
                    div().flex_1().min_w(px(0.)).flex().overflow_hidden().child(
                        styled_line(&id, mode, true)
                            .id(format!("skill-md-sample-{id}"))
                            .line_height(px(STYLE_SAMPLE_LINE_HEIGHT))
                            .min_w(px(0.))
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(rt(page.locale, "settings.tranStyleSample"))
                            .test_support(),
                    ),
                )
                .child(
                    div()
                        .w(px(96.))
                        .line_height(px(STYLE_SAMPLE_LINE_HEIGHT))
                        .flex_shrink_0()
                        .text_size(px(12.))
                        .text_color(if selected { Token::Fg } else { Token::FgMuted }.color(mode))
                        .child(rt(page.locale, key)),
                )
                .child(div().size(px(14.)).flex_shrink_0().when(selected, |el| {
                    el.child(crate::icons::icon("check", 14., Token::Accent.color(mode)))
                }))
                .on_click(cx.listener(move |page, _, _, cx| {
                    if let Some(actions) = page.residual_actions.as_ref()
                        && let Err(error) = actions.save_reader_theme(&id)
                    {
                        page.reader_notice = Some(error);
                    } else {
                        page.reader_style.apply_theme(&id);
                    }
                    cx.notify();
                }))
                .test_support(),
        );
    }
    div()
        .id("skill-md-style-menu")
        .relative()
        .top(px(-6.))
        .w(px(STYLE_MENU_WIDTH))
        .rounded(px(12.))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .child(list.test_support())
        .test_support()
        .into_any_element()
}

fn styled_line(id: &str, mode: ThemeMode, preview: bool) -> Div {
    let style = reader_line_theme(id);
    let v = style.view;
    let t = style.text;
    let color = |c: LineColor| {
        c.token
            .parse::<Token>()
            .unwrap_or(Token::FgMuted)
            .color(mode)
            .opacity(c.alpha)
    };
    let mut el = div()
        .relative()
        .when(
            preview && (v.background.is_some() || v.border_width.is_some()),
            |el| el.flex_1(),
        )
        .text_size(px(14.))
        .line_height(px(20.))
        .text_color(t.color.map(color).unwrap_or(Token::FgMuted.color(mode)))
        .opacity(v.opacity.unwrap_or(1.))
        .rounded(px(v.border_radius.or(t.border_radius).unwrap_or_default()))
        .pl(px(v
            .padding_left
            .or(v.padding_horizontal)
            .unwrap_or_default()))
        .pr(px(v
            .padding_right
            .or(v.padding_horizontal)
            .unwrap_or_default()));
    if let Some(bg) = v.background.or(t.background) {
        el = if let Some(second) = v.gradient_second {
            el.bg(linear_gradient(
                45.,
                linear_color_stop(color(bg), 0.),
                linear_color_stop(color(second), 1.),
            ))
        } else {
            el.bg(color(bg))
        };
    }
    if let Some(width) = v.border_width {
        el = el
            .border(px(width))
            .border_dashed()
            .border_color(Token::Accent.color(mode));
    }
    if let Some(width) = v.border_left_width {
        el = el
            .border_l(px(width))
            .border_color(Token::Accent.color(mode));
    }
    if let Some(pattern) = t.text_decoration_style {
        let thickness = px(t.text_decoration_thickness.unwrap_or(1.));
        let style = UnderlineStyle {
            thickness,
            color: Some(Token::Accent.color(mode)),
            wavy: pattern == "wavy",
        };
        if !preview && matches!(pattern, "solid" | "wavy") {
            // The native underline follows text wrapping and reserves the full wave height.
            el.text_style().underline = Some(style);
            return el;
        }
        el = el.child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let height = if style.wavy {
                        thickness * 3.
                    } else {
                        thickness
                    };
                    let mut start = point(bounds.left(), bounds.bottom() - height);
                    let (length, gap) = match pattern {
                        "dotted" => (px(2.), px(2.)),
                        "dashed" => (px(6.), px(4.)),
                        _ => (bounds.size.width, px(0.)),
                    };
                    while start.x < bounds.right() {
                        window.paint_underline(start, length.min(bounds.right() - start.x), &style);
                        start.x += length + gap;
                    }
                },
            )
            .absolute()
            .inset_0(),
        );
    }
    el
}
