//! 设置分区共享的控件：开关行、选项按钮、状态胶囊、分组卡片、文字滑块和
//! 受控编辑框的页面包装。样式与 Kit 一致；滑块没有动画胶囊（整页重画直接落位）。

use nsh_core::prelude::*;

use crate::chrome;
use crate::i18n;
use crate::pages::settings::parts::{MONO_FONT, StatusTone};
use crate::pages::settings::settings_strings::st;
use crate::pages::settings::view::{PageCx, SettingsPage};
use crate::segmented::{self, TEXT_SLOT};
use crate::theme::{ThemeMode, Token};
use crate::toolbar;

/// 受控编辑框（[`chrome::field::field`]）：设置页的编辑落定路径是统一的
/// `edit_field` / `edit_draft`（提交在 `actions::commit_text_edit`）。
pub(crate) fn editor(
    page: &mut SettingsPage,
    cx: &PageCx,
    id: &'static str,
    value: &str,
    hint: &str,
    change: impl Fn(&mut SettingsPage, String, &PageCx) + 'static,
) -> chrome::field::Field<SettingsPage> {
    let text = if page.state.edit_field.as_deref() == Some(id) {
        &page.state.edit_draft
    } else {
        value
    };
    let field = chrome::field::field(
        cx,
        format!("{id}-editor"),
        text,
        hint.to_string(),
        move |page, text, cx| {
            change(page, text, cx);
        },
    );
    let field = if matches!(id, "proxy-pass" | "tran-llm-key") {
        field.secret()
    } else {
        field
    };
    // 回车提交草稿（Kit 的 onSubmit）：检索框在调用方换成自己的提交路。
    field.on_submit(|page, _cx| crate::pages::settings::actions::commit_text_edit(page))
}

/// 开关（Kit 的 `setting_switch`）：轨道出自 [`crate::slide_switch`]，调用方接 `on_press`。
pub(crate) fn setting_switch(
    page: &SettingsPage,
    id: &'static str,
    title: &str,
    checked: bool,
    mode: ThemeMode,
) -> View {
    toolbar::focus_ring(
        crate::slide_switch::track(id, checked, false, mode),
        mode,
    )
    .role(AccessibilityRole::Switch)
    .label(st(page.locale, title))
    .accessibility_state(AccessibilityState {
        selected: checked,
        ..AccessibilityState::default()
    })
}

/// 选项按钮（Kit 的 `option_button`）：频率胶囊、菜单的「完成」这类。
pub(crate) fn option_button(
    id: &str,
    label: &str,
    selected: bool,
    mode: ThemeMode,
) -> View {
    toolbar::keyboard_target(view().test_id(id), mode)
        .role(AccessibilityRole::Button)
        .label(label.to_owned())
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .h(px(28.0))
        .px(px(9.0))
        .rounded(px(7.0))
        .text_size(px(11.0))
        .bg(if selected {
            Token::CardActive
        } else {
            Token::Well
        }
        .color(mode))
        .border_1()
        .border_color(
            if selected {
                Token::Accent
            } else {
                Token::Border
            }
            .color(mode),
        )
        .hover(move |style| style.bg(Token::CardHover.color(mode)))
        .child(text(label.to_owned()))
}

/// 状态色的三件套（前景、底色、描边）。
pub(crate) fn tone_colors(tone: StatusTone) -> (Token, Token, Token) {
    match tone {
        StatusTone::Amber => (Token::Amber, Token::AmberBg, Token::AmberBorder),
        StatusTone::Cyan => (Token::Cyan, Token::CyanBg, Token::CyanBorder),
        StatusTone::Info => (Token::Info, Token::InfoBg, Token::InfoBorder),
        StatusTone::Accent => (Token::Accent, Token::AccentSoft, Token::AccentSoftEdge),
        StatusTone::Ok => (Token::Ok, Token::OkBg, Token::OkBorder),
        StatusTone::Warn => (Token::Warn, Token::WarnBg, Token::WarnBorder),
        StatusTone::Danger => (Token::Danger, Token::DangerBg, Token::DangerBorder),
        StatusTone::Neutral => (Token::FgMuted, Token::Well, Token::Border),
    }
}

/// 工具图标：诊断入口、目录行左侧的那一块。
pub(crate) fn tool_icon(name: &str, tone: StatusTone, mode: ThemeMode) -> View {
    let (fg, bg, border) = tone_colors(tone);
    view()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .size(px(36.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(border.color(mode))
        .bg(bg.color(mode))
        .child(crate::icons::icon(name, 16.0, fg.color(mode)))
}

/// 状态胶囊（`status_pill`）。
pub(crate) fn status_pill(
    mode: ThemeMode,
    tone: StatusTone,
    body: String,
    icon: Option<&str>,
    mono: bool,
) -> View {
    let (fg, bg, border) = tone_colors(tone);
    let mut pill = view()
        .flex()
        .items_center()
        .flex_shrink_0()
        .gap(px(4.0))
        .h(px(22.0))
        .px(px(8.0))
        .rounded_full()
        .border_1()
        .border_color(border.color(mode))
        .bg(bg.color(mode))
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg.color(mode))
        .label(body.clone());
    if mono {
        pill = pill.font_family(MONO_FONT);
    }
    if let Some(name) = icon {
        pill = pill.child(crate::icons::icon(name, 11.0, fg.color(mode)));
    }
    pill.child(text(body))
}

/// 分组卡片（Kit 的 `preference_group`）：标题条 + 内容由调用方接上。
pub(crate) fn preference_group(page: &SettingsPage, key: &str, mode: ThemeMode) -> View {
    let anchor = page.anchor_for(key);
    view()
        .children(anchor.into_iter().collect::<Vec<_>>())
        .flex()
        .flex_col()
        .w_full()
        .flex_shrink_0()
        .overflow_hidden()
        .rounded(px(16.0))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .child(
            view()
                .flex()
                .items_center()
                .h(px(38.0))
                .flex_shrink_0()
                .px(px(18.0))
                .rounded_tl(px(15.0))
                .rounded_tr(px(15.0))
                .border_b_1()
                .border_color(Token::BorderSoft.color(mode))
                .bg(Token::Well.color(mode))
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(12.0))
                .child(text(st(page.locale, key))),
        )
}

/// 偏好行（Kit 的 `preference_row`）：图标、标题、提示；右侧内容由调用方接上。
pub(crate) fn preference_row(
    page: &SettingsPage,
    title: &str,
    hint: &str,
    glyph: &str,
    tone: StatusTone,
    divider: bool,
    mode: ThemeMode,
) -> View {
    preference_row_with_meta(page, title, hint, glyph, tone, divider, None, mode)
}

/// [`preference_row`] 带标题旁的一小块（网络行的端点胶囊）。
#[allow(clippy::too_many_arguments, reason = "Kit 同形状的行构造器：标题、提示、图标、色、分隔线加一小块")]
pub(crate) fn preference_row_with_meta(
    page: &SettingsPage,
    title: &str,
    hint: &str,
    glyph: &str,
    tone: StatusTone,
    divider: bool,
    meta: Option<AnyElement>,
    mode: ThemeMode,
) -> View {
    let anchor = page.anchor_for(title);
    let (fg, bg, edge) = tone_colors(tone);
    let mut row = view()
        .children(anchor.into_iter().collect::<Vec<_>>())
        .flex()
        .items_center()
        .gap(px(16.0))
        .w_full()
        .flex_shrink_0()
        .px(px(18.0))
        .py(px(15.0));
    if divider {
        row = row
            .border_t_1()
            .border_color(Token::BorderSoft.color(mode));
    }
    row
        .child(
            view()
                .flex()
                .flex_1()
                .min_w(px(0.0))
                .items_center()
                .gap(px(12.0))
                .child(
                    view()
                        .size(px(32.0))
                        .rounded(px(9.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .border_1()
                        .border_color(edge.color(mode))
                        .bg(bg.color(mode))
                        .child(crate::icons::icon(glyph, 15.0, fg.color(mode))),
                )
                .child(
                    view()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(2.0))
                        .child(
                            view()
                                .flex()
                                .items_center()
                                .min_w(px(0.0))
                                .gap(px(8.0))
                                .child(
                                    view()
                                        .flex_shrink_0()
                                        .text_size(px(13.0))
                                        .line_height(px(15.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(text(st(page.locale, title))),
                                )
                                .children(meta.into_iter().collect::<Vec<_>>()),
                        )
                        .child(
                            view()
                                .text_size(px(11.0))
                                .line_height(px(17.0))
                                .text_color(Token::FgMuted.color(mode))
                                .child(text(st(page.locale, hint))),
                        ),
                ),
        )
}

/// 文字滑块（Kit 的 `text_slider`）：胶囊滑到选中的槽位（Kit 的 `Glide`：200 ms、ease-in-out），
/// 位移交给过渡去滑，系统开了「减少动态效果」时引擎不过渡、直接到位；`choose`
/// 在按下一个槽位时把选择落进页面。
pub(crate) fn text_slider(
    cx: &PageCx,
    id: &str,
    selected: usize,
    options: &[(String, String)],
    choose: impl Fn(&mut SettingsPage, usize, &PageCx) + Clone + 'static,
    mode: ThemeMode,
) -> View {
    let count = options.len();
    let geo = TEXT_SLOT;
    let capsule = view()
        .test_id(id)
        .absolute()
        .w(px(geo.slot_w))
        .h(px(geo.slot_h))
        .rounded(px(segmented::capsule_radius(&geo)))
        .bg(Token::SegmentSelected.color(mode))
        .border_1()
        .border_color(Token::Border.color(mode))
        .left(px(geo.pad))
        .top(px(geo.pad))
        .translate_x(px(selected as f32 * segmented::stride(&geo, false)))
        .transition_transform()
        .duration(crate::motion::DURATION_SM as f32)
        .ease_in_out();
    let mut track = view()
        .relative()
        .flex()
        .items_center()
        .flex_shrink_0()
        .w(px(segmented::track_w(&geo, count, false)))
        .h(px(segmented::track_h(&geo, count, false)))
        .rounded(px(segmented::track_radius(&geo, count, false)))
        .gap(px(segmented::GAP))
        .p(px(geo.pad))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Well.color(mode))
        .child(capsule);
    for (i, (key, label)) in options.iter().enumerate() {
        let is_selected = i == selected;
        let choose = choose.clone();
        let mut slot = view()
            .test_id(key)
            .role(AccessibilityRole::Radio)
            .accessibility_state(AccessibilityState {
                selected: is_selected,
                ..AccessibilityState::default()
            })
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .cursor_pointer()
            .w(px(geo.slot_w))
            .h(px(geo.slot_h))
            .rounded_full()
            .text_size(px(11.0))
            .text_color(if is_selected {
                Token::Fg.color(mode)
            } else {
                Token::FgMuted.color(mode)
            })
            .label(label.clone())
            .child(text(label.clone()))
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                choose(page, i, cx);
                cx.notify();
            }));
        if is_selected {
            slot = slot.font_weight(FontWeight::SEMIBOLD);
        } else {
            slot = slot.hover(move |style| style.bg(Token::PanelHover.color(mode)));
        }
        track = track.child(slot);
    }
    track
}

/// 存储行的状态读数（Kit 的 `network_status`）：保存与失败共用一种排法。
pub(crate) fn network_status(
    page: &SettingsPage,
    id: &'static str,
    status: &str,
    mode: ThemeMode,
) -> AnyElement {
    let saved = status == i18n::t(page.locale, "common.saved");
    let ink = if saved { Token::Ok } else { Token::Danger }.color(mode);
    view()
        .test_id(id)
        .role(AccessibilityRole::Alert)
        .label(status.to_owned())
        .w_full()
        .justify_end()
        .min_h(px(18.0))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .gap(px(5.0))
        .text_size(px(11.0))
        .line_height(px(15.0))
        .text_color(ink)
        .child(crate::icons::icon(
            if saved { "checkCircle" } else { "xCircle" },
            13.0,
            ink,
        ))
        .child(
            view()
                .min_w(px(0.0))
                .child(text(status.to_owned())),
        )
        .into_element()
}

#[cfg(test)]
mod tests {

    /// `stf` 的再出口不改占位语义。
    #[test]
    fn stf_forward_keeps_placeholders() {
        let text = stf_text(crate::i18n::Locale::En, "settings.backupsCleared", &[("count", "2"), ("size", "3 MB")]);
        assert!(text.contains("2") && text.contains("3 MB"));
    }

    fn stf_text(locale: crate::i18n::Locale, key: &str, args: &[(&str, &str)]) -> String {
        crate::pages::settings::settings_strings::stf(locale, key, args)
    }
}
