use super::*;
impl SettingsPage {
    pub(super) fn setting_switch(
        &self,
        id: &'static str,
        title: &str,
        checked: bool,
    ) -> Stateful<Div> {
        crate::toolbar::focus_ring(
            crate::slide_switch::track(id.into(), checked, false, self.mode),
            self.mode,
        )
        .role(Role::Switch)
        .aria_label(st(self.locale, title))
        .aria_toggled(checked.into())
    }

    pub(super) fn option_button(
        &self,
        id: SharedString,
        label: &str,
        selected: bool,
    ) -> Stateful<Div> {
        let mode = self.mode;
        crate::toolbar::keyboard_target(div().id(id), mode)
            .role(Role::Button)
            .aria_label(label.to_owned())
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .h(px(28.))
            .px(px(9.))
            .rounded(px(7.))
            .text_size(px(11.))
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
            .hover(move |s| s.bg(Token::CardHover.color(mode)))
            .child(label.to_owned())
    }
}

use crate::pages::settings::parts::StatusTone;
use crate::segmented::{self, TEXT_SLOT};
impl SettingsPage {
    pub(super) fn tool_icon(&self, name: &str, tone: StatusTone) -> Div {
        let m = self.mode;
        let (fg, bg, border) = Self::tone_colors(tone);
        div()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(36.))
            .rounded(px(10.))
            .border_1()
            .border_color(border.color(m))
            .bg(bg.color(m))
            .child(crate::icons::icon(name, 16., fg.color(m)))
    }

    pub(super) fn status_pill(
        &self,
        tone: StatusTone,
        text: String,
        icon: Option<&str>,
        mono: bool,
        cx: &App,
    ) -> Div {
        let (fg, bg, border) = Self::tone_colors(tone);
        let m = self.mode;
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(4.))
            .h(px(22.))
            .px(px(8.))
            .rounded_full()
            .border_1()
            .border_color(border.color(m))
            .bg(bg.color(m))
            .text_size(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(fg.color(m))
            .when(mono, |el| {
                el.font_family(
                    gpui_kit::component::Theme::global(cx)
                        .mono_font_family
                        .clone(),
                )
            })
            .when_some(icon, |el, name| {
                el.child(crate::icons::icon(name, 11., fg.color(m)))
            })
            .child(text)
    }

    pub(super) fn preference_group(&self, key: &str) -> Div {
        let m = self.mode;
        div()
            .children(self.setting_anchor(key))
            .flex()
            .flex_col()
            .w_full()
            .flex_shrink_0()
            .overflow_hidden()
            .rounded(px(16.))
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Card.color(m))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(38.))
                    .flex_shrink_0()
                    .px(px(18.))
                    .rounded_tl(px(15.))
                    .rounded_tr(px(15.))
                    .border_b_1()
                    .border_color(Token::BorderSoft.color(m))
                    .bg(Token::Well.color(m))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(12.))
                    .child(st(self.locale, key)),
            )
    }

    pub(super) fn tone_colors(tone: StatusTone) -> (Token, Token, Token) {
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

    pub(super) fn preference_row(
        &self,
        title: &str,
        hint: &str,
        glyph: &str,
        tone: StatusTone,
        divider: bool,
    ) -> Div {
        self.preference_row_with_meta(title, hint, glyph, tone, divider, None)
    }

    pub(super) fn preference_row_with_meta(
        &self,
        title: &str,
        hint: &str,
        glyph: &str,
        tone: StatusTone,
        divider: bool,
        meta: Option<AnyElement>,
    ) -> Div {
        let m = self.mode;
        let (fg, bg, edge) = Self::tone_colors(tone);
        div()
            .children(self.setting_anchor(title))
            .flex()
            .items_center()
            .gap(px(16.))
            .w_full()
            .flex_shrink_0()
            .px(px(18.))
            .py(px(15.))
            .when(divider, |el| {
                el.border_t_1().border_color(Token::BorderSoft.color(m))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(0.))
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .size(px(32.))
                            .rounded(px(9.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .border_1()
                            .border_color(edge.color(m))
                            .bg(bg.color(m))
                            .child(crate::icons::icon(glyph, 15., fg.color(m))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .min_w(px(0.))
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(13.))
                                            .line_height(px(15.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(st(self.locale, title)),
                                    )
                                    .children(meta),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .line_height(px(17.))
                                    .text_color(Token::FgMuted.color(m))
                                    .child(st(self.locale, hint)),
                            ),
                    ),
            )
    }

    pub(super) fn text_slider(
        &self,
        id: &'static str,
        selected: usize,
        options: impl ExactSizeIterator<Item = (SharedString, SharedString)>,
        choose: impl Fn(&mut Self, usize, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> Div {
        let m = self.mode;
        let count = options.len();
        let geo = TEXT_SLOT;
        let capsule = self.sliders.borrow_mut().entry(id).or_default().position(
            div()
                .id(id)
                .absolute()
                .w(px(geo.slot_w))
                .h(px(geo.slot_h))
                .rounded(px(segmented::capsule_radius(&geo)))
                .bg(Token::SegmentSelected.color(m))
                .border_1()
                .border_color(Token::Border.color(m)),
            id,
            selected,
            cx.reduce_motion(),
            move |el, slot| {
                el.left(px(geo.pad + slot * segmented::stride(&geo, false)))
                    .top(px(geo.pad))
            },
        );
        let choose = Rc::new(choose);
        div()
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
            .border_color(Token::Border.color(m))
            .bg(Token::Well.color(m))
            .child(capsule)
            .children(options.enumerate().map(|(i, (key, label))| {
                let choose = choose.clone();
                div()
                    .id(key)
                    .role(Role::RadioButton)
                    .aria_toggled((i == selected).into())
                    .aria_selected(i == selected)
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(move |s| s.border_2().border_color(Token::Accent.color(m)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .w(px(geo.slot_w))
                    .h(px(geo.slot_h))
                    .rounded_full()
                    .text_size(px(11.))
                    .text_color(Token::FgMuted.color(m))
                    .when(i == selected, |s| {
                        s.text_color(Token::Fg.color(m))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .aria_label(label.clone())
                    .child(label)
                    .on_click(cx.listener(move |page, _, _, cx| {
                        choose(page, i, cx);
                        cx.notify();
                    }))
                    .test_support()
            }))
    }
}

/// 键盘进入一行时只滚动被遮住的距离。焦点不变时允许鼠标自由滚动。
#[derive(IntoElement)]
pub(super) struct Reveal {
    pub row: Stateful<Div>,
    pub scroll: ScrollHandle,
    pub tab_stop: bool,
}

impl SettingsPage {
    pub(super) fn reveal_group(&self, row: Stateful<Div>) -> Reveal {
        Reveal {
            row,
            scroll: self.scroll.clone(),
            tab_stop: false,
        }
    }
}

impl RenderOnce for Reveal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = self.scroll;
        let tab_stop = self.tab_stop;
        let Some(id) = Element::id(&self.row) else {
            return self.row.test_support().into_any_element();
        };
        let state = window.use_keyed_state(id, cx, move |_, cx| {
            (
                cx.focus_handle().tab_stop(tab_stop),
                Rc::new(std::cell::Cell::new(None)),
            )
        });
        let (focus, previous_bounds) = state.read(cx).clone();
        let target = focus.clone();
        self.row
            .relative()
            .child(
                canvas(
                    move |bounds, window, cx| {
                        // 使用内容坐标区分重排和手动滚动，条目换位后仍要跟随焦点。
                        let current = (target.contains_focused(window, cx)
                            && window.last_input_was_keyboard())
                        .then(|| {
                            (
                                bounds.top() - scroll.offset().y - scroll.bounds().top(),
                                bounds.size.height,
                            )
                        });
                        if previous_bounds.replace(current) == current || current.is_none() {
                            return;
                        }
                        let view = scroll.bounds();
                        let padding =
                            px(4.).min(((view.size.height - bounds.size.height) * 0.5).max(px(0.)));
                        let dy = if bounds.top() < view.top() + padding {
                            view.top() + padding - bounds.top()
                        } else if bounds.bottom() > view.bottom() - padding {
                            view.bottom() - padding - bounds.bottom()
                        } else {
                            return;
                        };
                        let offset = scroll.offset();
                        scroll.set_offset(point(offset.x, offset.y + dy));
                        window.request_animation_frame();
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .test_support()
            .track_focus(&focus)
            .into_any_element()
    }
}
