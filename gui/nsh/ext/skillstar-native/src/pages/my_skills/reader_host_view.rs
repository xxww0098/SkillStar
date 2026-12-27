//! my_skills 的 reader host（Kit 的 `reader_host_view.rs`）。
//!
//! Kit 把阅读器画成页面自己的绝对定位浮层（点遮罩关）；nsh 的弹窗一律是页面自己的
//! [`crate::chrome::modal`] 层（遮罩按压 / Esc 都走 `on_close`），由
//! `dialog_view::layer_mut` 挂上。
//!
//! 译文行的主题外观（[`styled_line`]）照 Kit 画全：渐变底走 `bg_linear`，实线 / 波浪线是
//! 文字自己的下划线，点线 / 划线是贴着行底横贯整行的一道细线——Kit 用 canvas 画，这里按
//! [`stroke_rhythm`] 的节律铺一排小段（缘由见那儿）。「翻译中」的骨架条呼吸是
//! [`crate::motion::pulse`]，开了「减少动态效果」就静止。

use nsh_core::prelude::*;
use nsh_core::{AccessibilityRole, AccessibilityState, Checked};
use ss_core::translation::ReaderDisplayMode;

use std::collections::BTreeSet;

use super::reader_strings::{READER_STRINGS, rt};
use super::reader_style::{
    LineColor, READER_PARAGRAPH_GAP, reader_line_theme, replace_heading_markdown,
    standalone_heading, stroke_rhythm,
};
use super::reader_style_menu::{STYLE_LIST_HEIGHT, STYLE_MENU_WIDTH, STYLE_SAMPLE_LINE_HEIGHT};
use super::{MySkillsPage, view::PageCx};
use crate::chrome::markdown::{document, translated};
use crate::i18n::t;
use crate::pages::my_skills::skill_reader_state::{
    CARD_MAX_WIDTH, DIALOG_CHROME, ReaderGateInput, ReplaceToggle, TranslationToggle, card_width,
    prose_sources, reader_body_state, reader_shell_height, replace_tip_key, toggle_replace_plan,
    toggle_translation_plan, translate_gate, translate_tip_key, translation_line_state,
};
use crate::theme::{ThemeMode, Token};

/// 阅读器开着时的整窗层：遮罩 + 居中的阅读卡（[`crate::chrome::modal`]）。没开着就空。
pub(super) fn reader_host(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let Some(name) = page.reader_open.clone() else {
        return view().into_element();
    };
    let closer = cx.clone();
    crate::chrome::modal(
        reader_card(page, cx, name),
        move || closer.with(|page, cx| page.close_reader(cx)),
    )
}

/// 上游禁译时的配置横幅：按过翻译报错，没按只提示；不该出时是 `None`。
fn reader_config_banner(page: &MySkillsPage, mode: crate::theme::ThemeMode) -> Option<View> {
    if !page.reader_blocked {
        return None;
    }
    let (id, color) = if page.reader_config_error {
        ("skill-md-config-error", Token::Danger)
    } else if page.reader_show_translation {
        ("skill-md-config-notice", Token::Warn)
    } else {
        return None;
    };
    Some(
        view()
            .test_id(id)
            .p(px(8.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(color.color(mode))
            .text_size(px(11.))
            .text_color(color.color(mode))
            .child(text(rt(
                page.locale,
                "detailPanel.translationNeedsConfig",
            ))),
    )
}

fn reader_card(page: &MySkillsPage, cx: &PageCx, name: String) -> nsh_core::element::View {
    let mode = crate::theme::mode().get();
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
    // 卡片按窗口算宽高（Kit 的 cardWidth / readerShellHeight）；`modal_fit` 再给窗口
    // 的 95% × 94% 上限兜底（Kit 用的是 max_w/max_h_full——弹窗卡片不写
    // `relative(..)`，nsh 的百分比对着外面的包装算）。
    let mut card = crate::chrome::modal_fit(
        view()
            .test_id("skill-md-card")
            .flex()
            .flex_col()
            .gap(px(12.0))
            .w(move || px(card_width(window().width.0)))
            .h(move || px(reader_shell_height(window().height.0) + DIALOG_CHROME))
            .pt(px(8.))
            .px(px(16.))
            .pb(px(16.))
            .rounded(px(12.0))
            .map(|el| crate::material::Surface::Modal.style(el, mode)),
    );
    let mut header = view()
        .flex()
        .gap(px(8.))
        .items_center()
        .flex_shrink_0()
        .child(
            view()
                .test_id("skill-md-title")
                .flex_1()
                .min_w(px(0.))
                .text_size(px(16.0))
                .line_height(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(name.clone()).truncate()),
        );
    let replace_active = page.reader_show_translation
        && page.reader_display_mode == ReaderDisplayMode::Replace;
    if gate.visible {
        let control = |id: &'static str, tip: String| {
            view()
                .test_id(id)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .size(px(26.))
                .rounded(px(6.))
                .flex_shrink_0()
                .label(tip.clone())
                .tooltip(crate::chrome::tip(tip))
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
        };
        if !replace_active {
            let style = control("skill-md-style", rt(page.locale, "settings.tranReaderTheme"))
                .child(crate::icons::icon(
                    "highlighter",
                    14.,
                    Token::FgMuted.color(mode),
                ))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.reader_style.toggle();
                    cx.notify();
                }));
            let menu = page.reader_style.open.then(|| style_menu(page, cx));
            header = header.child(crate::chrome::dropdown(style, menu, true, cx, |page| {
                page.reader_style.close()
            }));
        }
        let replace_tip = replace_tip_key(
            page.reader_blocked,
            page.reader_show_translation,
            page.reader_display_mode,
        );
        let replace_ink = if page.reader_blocked {
            Token::FgFaint
        } else if replace_active {
            Token::Accent
        } else {
            Token::FgMuted
        }
        .color(mode);
        let mut replace = control("skill-md-replace", rt(page.locale, replace_tip))
            .role(AccessibilityRole::Button)
            .accessibility_state(AccessibilityState {
                checked: Some(if replace_active {
                    Checked::True
                } else {
                    Checked::False
                }),
                ..AccessibilityState::default()
            });
        if replace_active {
            replace = replace
                .bg(Token::AccentSoft.color(mode))
                .border_1()
                .border_color(Token::AccentSoftEdge.color(mode));
        }
        header = header.child(
            replace
                .child(crate::icons::icon("replaceText", 14., replace_ink))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    match toggle_replace_plan(
                        page.reader_blocked,
                        page.reader_show_translation,
                        page.reader_display_mode,
                    ) {
                        ReplaceToggle::Blocked => page.reader_config_error = true,
                        ReplaceToggle::Apply {
                            show_translation,
                            display_mode,
                            trigger_translate,
                        } => {
                            if display_mode != page.reader_display_mode
                                && let Some(actions) = page.residual_actions.as_ref()
                                && let Err(error) = actions.save_reader_display_mode(display_mode)
                            {
                                page.reader_notice = Some(error);
                                cx.notify();
                                return;
                            }
                            page.reader_display_mode = display_mode;
                            page.reader_show_translation = show_translation;
                            page.reader_notice = None;
                            if display_mode == ReaderDisplayMode::Replace {
                                page.reader_style.close();
                            }
                            if trigger_translate {
                                page.reader_rejection = false;
                                page.reader_failed.clear();
                                page.translate_reader(cx);
                            }
                        }
                    }
                    cx.notify();
                })),
        );
        let tip = translate_tip_key(
            page.reader_blocked,
            page.reader_show_translation,
            gate.pending,
        );
        header = header.child(
            control("skill-md-translate", rt(page.locale, tip))
                .child({
                    // 在等时图标压暗、带一道每秒扫一次的光带（`icons::translation`）；禁译时
                    // 压暗一档。扫光的框自己不带测试锚点：在等时包一层挂上。
                    let ink = if page.reader_blocked {
                        Token::FgFaint.color(mode)
                    } else {
                        Token::FgMuted.color(mode)
                    };
                    let icon = crate::icons::translation(
                        &page.translation_sweep,
                        gate.pending,
                        ink,
                        Token::Accent.color(mode),
                    );
                    if gate.pending {
                        view().test_id("skill-md-translate-sweep").child(icon).into_element()
                    } else {
                        icon
                    }
                })
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    match toggle_translation_plan(page.reader_blocked, page.reader_show_translation)
                    {
                        TranslationToggle::Blocked => page.reader_config_error = true,
                        TranslationToggle::Set(next) => {
                            page.reader_show_translation = next;
                            page.reader_notice = None;
                            if next {
                                page.reader_rejection = false;
                                page.reader_failed.clear();
                                page.translate_reader(cx);
                            }
                        }
                    }
                    cx.notify();
                })),
        );
    }
    header = header.child(
        view()
            .test_id("skill-md-close")
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .size(px(26.0))
            .rounded(px(6.0))
            .label(t(page.locale, "common.close").to_string())
            .tooltip(crate::chrome::tip(t(page.locale, "common.close")))
            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
            .child(crate::icons::icon("x", 14.0, Token::FgMuted.color(mode)))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| page.close_reader(cx))),
    );
    card = card.child(header);
    // 提示条和配置横幅会来去，各包成自己的区域：它们排在正文前面，直接做兄弟的话一出现
    // 就把正文顶得重建、阅读位置回顶（`a_banner_above_the_body_does_not_send_the_reader_back_
    // to_the_top`）。
    card = card.child(cx.transient(move |page, _cx| {
        page.reader_notice.as_ref().map(|note| {
            view()
                .test_id("skill-md-notice")
                .text_size(px(11.))
                .text_color(Token::Warn.color(mode))
                .child(text(note.clone()))
        })
    }));
    card = card.child(cx.transient(move |page, _cx| reader_config_banner(page, mode)));
    if state.body_ready {
        let mut reader = crate::chrome::scroller()
            .test_id("skill-md-reader")
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .text_size(px(16.))
            .text_color(Token::Fg.color(mode));
        if state.ready_empty {
            reader = reader.child(text(rt(
                page.locale,
                "detailPanel.emptySkillMd",
            )));
        } else if page.reader_show_translation {
            let mut column = view()
                .test_id("skill-md-column")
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
                    crate::pages::my_skills::reader_blocks::MdBlock::Code(text_value) => {
                        column = column.child(
                            view()
                                .test_id(&format!("skill-md-code-{index}"))
                                .flex_shrink_0()
                                .child(document(text_value.clone())),
                        );
                    }
                    crate::pages::my_skills::reader_blocks::MdBlock::Prose(source) => {
                        let lookup = page.reader_lookup.get(source.trim()).map(String::as_str);
                        let line = translation_line_state(
                            source,
                            lookup,
                            &page.reader_failed,
                            &page.reader_inflight,
                        );
                        let replace_block = replace_active && line.has_translation;
                        let mut item = view()
                            .test_id(&format!("skill-md-prose-{index}"))
                            .flex()
                            .flex_col()
                            .gap(px(4.0));
                        if replace_block {
                            let replaced_md = replace_heading_markdown(source, &line.translated);
                            let mut replaced = view()
                                .test_id("skill-md-translation")
                                .pb(px(READER_PARAGRAPH_GAP))
                                .child(document(replaced_md.clone()));
                            if let Some(heading) = standalone_heading(&replaced_md) {
                                replaced = replaced
                                    .pt(px(heading.margin_top))
                                    .pb(px(heading.margin_bottom));
                            }
                            item = item.child(replaced);
                        } else {
                            let mut prose = view()
                                .test_id("skill-md-original")
                                .pb(px(READER_PARAGRAPH_GAP))
                                .child(document(source.clone()));
                            if let Some(heading) = standalone_heading(source) {
                                prose =
                                    prose.pt(px(heading.margin_top)).pb(px(heading.margin_bottom));
                            }
                            if replace_active && line.pending {
                                prose = prose.opacity(0.65);
                            }
                            item = item.child(prose);
                            if !replace_active && line.has_translation {
                                let mut styled =
                                    styled_line(&page.reader_style.current_theme, mode, false)
                                        .test_id("skill-md-translation");
                                if standalone_heading(&line.translated).is_some() {
                                    styled = styled.min_h(px(24.)).pb(px(4.));
                                }
                                item = item.child(styled.child(translated(line.translated.clone())));
                            }
                        }
                        if line.pending {
                            // 骨架条呼吸（Kit 的 `with_animation`：1.2 秒一轮、20 fps）；系统开了
                            // 「减少动态效果」就静止。
                            let bar = view()
                                .test_id(&format!("skill-md-pending-{index}"))
                                .h(px(14.))
                                .w(relative(0.58))
                                .rounded(px(4.))
                                .bg(Token::CardActive.color(mode));
                            item = item.child(if crate::motion::motion_enabled() {
                                bar.animation(crate::motion::pulse(1200.0))
                            } else {
                                bar
                            });
                        }
                        if line.broken {
                            let retry = source.trim().to_string();
                            item = item.child(
                                view()
                                    .test_id("skill-md-paragraph-retry")
                                    .cursor_pointer()
                                    .text_size(px(12.))
                                    .text_color(Token::Accent.color(mode))
                                    .child(text(t(page.locale, "common.retry")))
                                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                                        page.reader_failed.remove(&retry);
                                        page.reader_rejection = false;
                                        page.reader_notice = None;
                                        page.translate_reader(cx);
                                        cx.notify();
                                    })),
                            );
                        }
                        column = column.child(item);
                    }
                }
            }
            reader = reader.child(column);
        } else {
            let markdown = page.reader_phase.markdown().to_string();
            let (front, rest) = crate::pages::my_skills::reader_blocks::peel_frontmatter(&markdown);
            if let Some(front) = front {
                reader = reader.child(
                    view()
                        .test_id("skill-md-front")
                        .flex_shrink_0()
                        .child(document(front)),
                );
            }
            reader = reader.child(
                view()
                    .test_id("skill-md-rest")
                    .flex_shrink_0()
                    .child(document(rest)),
            );
        }
        card = card.child(
            view()
                .test_id("skill-md-body")
                .p(px(12.))
                .rounded(px(8.))
                .border_1()
                .border_color(Token::Border.color(mode))
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .child(reader),
        );
    } else if state.failed_error.is_empty() {
        let mut loading = view().test_id("skill-md-loading").flex().flex_col().gap(px(8.0));
        for index in 0..4 {
            loading = loading.child(
                view()
                    .test_id(&format!("skill-md-loading-bar-{index}"))
                    .w(px(if index == 3 { 240.0 } else { 480.0 }))
                    .h(px(12.0))
                    .rounded(px(4.0))
                    .bg(Token::Card.color(mode)),
            );
        }
        card = card.child(loading);
    } else {
        card = card.child(
            view()
                .test_id("skill-md-failure")
                .p(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(Token::Danger.color(mode))
                .text_size(px(11.0))
                .text_color(Token::Danger.color(mode))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(text(rt(page.locale, "detailPanel.readFailed")))
                .child(text(state.failed_error))
                .child(
                    view()
                        .test_id("skill-md-retry")
                        .cursor_pointer()
                        .child(text(t(page.locale, "common.retry")))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.run_reader_retry(cx);
                        })),
                ),
        );
    }
    card
}

fn style_menu(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let mode = crate::theme::mode().get();
    let mut list = crate::chrome::scroller()
        .test_id("skill-md-style-list")
        .h(px(STYLE_LIST_HEIGHT))
        .p(px(4.))
        .flex()
        .flex_col()
        .gap(px(4.));
    for (key, _, _) in READER_STRINGS {
        let Some(suffix) = key.strip_prefix("settings.tranTheme") else {
            continue;
        };
        let id = suffix.to_ascii_lowercase();
        let selected = page.reader_style.is_selected(&id);
        list = list.child(
            view()
                .test_id(&format!("skill-md-style-{id}"))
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
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                // 样本外层是 flex_1 的弹性容器，样本行本身只有在带底色或边框时才
                // flex_1 占满（styled_line 内部决定）；没有底的主题按文案宽度收缩
                // （Kit 同款：line/mark 行比 box 行窄）。
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .overflow_hidden()
                        .child({
                            let mut item = styled_line(&id, mode, true)
                                .test_id(&format!("skill-md-sample-{id}"))
                                .min_w(px(0.))
                                .line_height(px(STYLE_SAMPLE_LINE_HEIGHT))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(text(rt(page.locale, "settings.tranStyleSample")).truncate());
                            if selected {
                                item = item.bg(Token::AccentSoft.color(mode));
                            }
                            item
                        }),
                )
                .child(
                    view()
                        .w(px(96.))
                        .line_height(px(STYLE_SAMPLE_LINE_HEIGHT))
                        .flex_shrink_0()
                        .text_size(px(12.))
                        .text_color(if selected { Token::Fg } else { Token::FgMuted }.color(mode))
                        .child(text(rt(page.locale, key))),
                )
                .child({
                    let mut mark = view().size(px(14.)).flex_shrink_0();
                    if selected {
                        mark = mark.child(crate::icons::icon("check", 14., Token::Accent.color(mode)));
                    }
                    mark
                })
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    if let Some(actions) = page.residual_actions.as_ref()
                        && let Err(error) = actions.save_reader_theme(&id)
                    {
                        page.reader_notice = Some(error);
                    } else {
                        page.reader_style.apply_theme(&id);
                    }
                    cx.notify();
                })),
        );
    }
    view()
        .test_id("skill-md-style-menu")
        .relative()
        .top(px(-6.))
        .w(px(STYLE_MENU_WIDTH))
        .rounded(px(12.))
        .map(|el| crate::material::Surface::Floating.style(el, mode))
        .child(list)
        .into_element()
}

/// 译文行的主题外观：底色、边框、下划线（Kit 的 `styled_line`）。`preview` 是样式菜单里
/// 的那一条样本。
fn styled_line(id: &str, mode: ThemeMode, preview: bool) -> nsh_core::element::View {
    let style = reader_line_theme(id);
    let v = &style.view;
    let text_style = &style.text;
    let color = |c: &LineColor| {
        c.token
            .parse::<Token>()
            .unwrap_or(Token::FgMuted)
            .color(mode)
            .alpha(c.alpha)
    };
    let mut el = nsh_core::element::view()
        .text_size(px(14.))
        .line_height(px(20.))
        .text_color(
            text_style
                .color
                .as_ref()
                .map(color)
                .unwrap_or(Token::FgMuted.color(mode)),
        )
        .opacity(v.opacity.unwrap_or(1.))
        .rounded(px(v.border_radius.or(text_style.border_radius).unwrap_or_default()))
        .pl(px(v
            .padding_left
            .or(v.padding_horizontal)
            .unwrap_or_default()))
        .pr(px(v
            .padding_right
            .or(v.padding_horizontal)
            .unwrap_or_default()));
    if preview && (v.background.is_some() || v.border_width.is_some()) {
        el = el.flex_1();
    }
    if let Some(bg) = v.background.as_ref().or(text_style.background.as_ref()) {
        // 带第二色的是渐变底：45°，第一色到第二色（和 Kit、CSS 的角度同一个约定：0 朝上，顺时针）。
        el = match v.gradient_second.as_ref() {
            Some(second) => el
                .bg_linear(deg(45.0))
                .gradient_from(color(bg))
                .gradient_to(color(second)),
            None => el.bg(color(bg)),
        };
    }
    if let Some(width) = v.border_width {
        el = el.border(px(width));
        if v.border_style.is_some_and(|style| style == "dashed") {
            el = el.border_dashed();
        }
        el = el.border_color(
            v.border_color
                .as_ref()
                .map(color)
                .unwrap_or(Token::Accent.color(mode)),
        );
    }
    if let Some(width) = v.border_left_width {
        el = el.border_l(px(width)).border_color(
            v.border_left_color
                .as_ref()
                .map(color)
                .unwrap_or(Token::Accent.color(mode)),
        );
    }
    if let Some(pattern) = text_style.text_decoration_style {
        let thickness = px(text_style.text_decoration_thickness.unwrap_or(1.0));
        let accent = Token::Accent.color(mode);
        // 实线与波浪线是文字自己的下划线：跟着折行走，波浪线给足波高（Kit 的原生下划线；
        // 样本里的波浪线也一样，短样本划不出一道整行的波）。
        if matches!(pattern, "solid" | "wavy") && (!preview || pattern == "wavy") {
            // 下划线一律强调色（Kit 同款；主题数据里的 `text_decoration_color` 两边都没有人读）。
            el = el
                .underline()
                .text_decoration_color(accent)
                .text_decoration_thickness(thickness);
            return if pattern == "wavy" {
                el.text_decoration_wavy()
            } else {
                el.text_decoration_solid()
            };
        }
        // 点线、划线（样本里的实线也是）：贴着行的底边横贯整行的一道细线，不占排版——绝对
        // 定位的小条。Kit 用 canvas 按点 / 划的节律画（[`stroke_rhythm`]）。这里铺一排小段：
        // 虚线边框的节律是引擎按粗细定死的（1 pt 粗时量得点 0.5 / 隔 1.5、划 3 / 隔 3，和
        // Kit 的 2 / 2、6 / 4 都不一样，1 倍屏上点还会糊）；nsh 的画布（`canvas`，星空那一套）
        // 闭包里只读得到信号、量不到自己的宽，宽度要 `.on_layout` 写进信号，信号又得归页面
        // 模型（[`crate::page`]），为每条译文行各备一个不划算。行有多宽要到排版才知道：段数
        // 按它可能的最宽取（阅读卡 [`CARD_MAX_WIDTH`]；样本按菜单宽），多出来的裁掉。
        let line_max = if preview {
            STYLE_MENU_WIDTH
        } else {
            CARD_MAX_WIDTH
        };
        let mut stroke = nsh_core::element::view()
            .test_id(if preview { "skill-md-sample-stroke" } else { "skill-md-translation-stroke" })
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(thickness)
            .pointer_events(PointerEvents::None)
            .overflow_hidden()
            .flex();
        match stroke_rhythm(pattern) {
            Some((length, gap)) => {
                // 铺满 `line_max` 要几段（最后一段多半被裁掉一半）。
                let segments = ((line_max + gap) / (length + gap)).ceil() as usize + 1;
                stroke = stroke.gap(px(gap));
                for _ in 0..segments {
                    stroke = stroke.child(
                        nsh_core::element::view()
                            .test_id(if preview {
                                "skill-md-sample-segment"
                            } else {
                                "skill-md-translation-segment"
                            })
                            .pointer_events(PointerEvents::None)
                            .flex_shrink_0()
                            .w(px(length))
                            .h_full()
                            .bg(accent),
                    );
                }
            }
            // 样本里的实线：一整条。
            None => {
                stroke = stroke.child(
                    nsh_core::element::view()
                        .pointer_events(PointerEvents::None)
                        .flex_1()
                        .min_w(px(0.))
                        .h_full()
                        .bg(accent),
                );
            }
        }
        el = el.relative().child(stroke);
    }
    el
}
