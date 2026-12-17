//! Dialog 的卸载标题与 prompt veil 常量。

use crate::i18n::{Locale, tf};

pub const VEIL_BLUR_PX: f32 = 20.0;
pub const VEIL_MASK: &str = "linear-gradient(#000000, #000000)";

/// `卸载 N 个技能？`（dialog.rs:228）。
pub fn uninstall_title_count(locale: Locale, count: usize) -> String {
    let key = if count == 1 {
        "uninstallDialog.title_one"
    } else {
        "uninstallDialog.title_other"
    };
    let count_text = count.to_string();
    tf(locale, key, &[("count", count_text.as_str())])
}

/// `卸载「name」？`（dialog.rs:240）。
pub fn uninstall_title_named(locale: Locale, name: &str) -> String {
    tf(locale, "uninstallDialog.titleNamed", &[("name", name)])
}

/// prompt veil 的底色（theme.rs prompt_veil：深色 0.28 / 浅色 0.18）。
pub fn prompt_veil_wash(is_light: bool) -> &'static str {
    if is_light {
        "rgba(0,0,0,0.18)"
    } else {
        "rgba(0,0,0,0.28)"
    }
}

use crate::i18n::t;
use crate::theme::{ThemeMode, Token};
use gpui_kit::component::{WindowExt, dialog::DialogEntrance};
use gpui_kit::{
    App, Context, Div, FontWeight, InteractiveElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

pub(crate) struct Confirm {
    pub title: String,
    pub body: String,
    pub ok: String,
}

impl Confirm {
    pub(crate) const WIDTH: f32 = 420.;

    pub(crate) fn title_label(&self, id: &'static str, mode: ThemeMode) -> Stateful<Div> {
        div()
            .id(id)
            .aria_label(self.title.clone())
            .text_size(px(15.))
            .font_weight(FontWeight::NORMAL)
            .text_color(Token::Fg.color(mode))
            .line_height(px(18.))
            .child(self.title.clone())
    }

    pub(crate) fn body_label(&self, id: &'static str, mode: ThemeMode) -> Stateful<Div> {
        div()
            .id(id)
            .aria_label(self.body.clone())
            .text_size(px(11.))
            .line_height(px(18.))
            .text_color(Token::FgMuted.color(mode))
            .child(self.body.clone())
    }

    fn button(id: &'static str) -> Stateful<Div> {
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .h(px(28.))
            .min_w(px(88.))
            .px(px(16.))
            .rounded(px(8.))
            .border_1()
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
    }

    pub(crate) fn cancel_button(
        id: &'static str,
        locale: Locale,
        mode: ThemeMode,
    ) -> Stateful<Div> {
        let label = t(locale, "common.cancel");
        Self::button(id)
            .aria_label(label)
            .text_color(Token::Fg.color(mode))
            .border_color(Token::Border.color(mode))
            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
            .child(label)
    }

    pub(crate) fn ok_button(&self, id: &'static str, mode: ThemeMode) -> Stateful<Div> {
        Self::button(id)
            .aria_label(self.ok.clone())
            .border_color(Token::DangerBorder.color(mode))
            .bg(Token::DangerBg.color(mode))
            .text_color(Token::DangerFg.color(mode))
            .hover(move |s| s.bg(Token::DangerHover.color(mode)))
            .child(self.ok.clone())
    }

    pub(crate) fn uninstall(locale: Locale, title: String) -> Self {
        Self {
            title,
            body: t(locale, "uninstallDialog.description").into(),
            ok: t(locale, "uninstallDialog.confirmUninstall").into(),
        }
    }

    pub(crate) fn open<V: 'static>(
        self,
        locale: Locale,
        mode: ThemeMode,
        window: &mut Window,
        cx: &mut Context<V>,
        commit: impl FnOnce(&mut V, &mut Context<V>) + 'static,
    ) {
        if !window.has_active_dialog(cx) {
            self.show(locale, mode, window, cx, commit);
        }
    }

    pub(crate) fn show<V: 'static>(
        self,
        locale: Locale,
        mode: ThemeMode,
        window: &mut Window,
        cx: &mut Context<V>,
        commit: impl FnOnce(&mut V, &mut Context<V>) + 'static,
    ) -> gpui_kit::component::dialog::DialogId {
        let view = cx.weak_entity();
        let pending = std::rc::Rc::new(std::cell::RefCell::new(Some(commit)));
        window.refresh();
        window.open_dialog(cx, move |dialog, _, _| {
            let owner = view.clone();
            let action = pending.clone();
            dialog
                .centered()
                .width(px(Self::WIDTH))
                .p(px(20.))
                .rounded(px(16.))
                .border_color(Token::Border.color(mode))
                .bg(Token::Card.color(mode))
                .on_close(|_, window, _| window.refresh())
                .close_button(false)
                .entrance(DialogEntrance::None)
                .title(self.title_label("confirm-title", mode).test_support())
                .child(
                    self.body_label("confirm-body", mode)
                        .max_h(px(200.))
                        .overflow_y_scroll()
                        .pt(px(8.))
                        .test_support(),
                )
                .footer(
                    div()
                        .flex()
                        .gap(px(8.))
                        .justify_center()
                        .w_full()
                        .child(
                            Self::cancel_button("confirm-cancel", locale, mode)
                                .role(gpui_kit::Role::Button)
                                .focusable()
                                .tab_stop(true)
                                .focus_visible(move |s| s.border_color(Token::Accent.color(mode)))
                                .cursor_pointer()
                                .on_click(|_, window, cx| {
                                    cx.stop_propagation();
                                    window.close_dialog(cx);
                                    window.refresh();
                                })
                                .test_support(),
                        )
                        .child(
                            crate::toolbar::focus_ring(self.ok_button("confirm-ok", mode), mode)
                                .role(gpui_kit::Role::Button)
                                .on_click(move |_, window, cx: &mut App| {
                                    cx.stop_propagation();
                                    window.close_dialog(cx);
                                    window.refresh();
                                    if let Some(commit) = action.borrow_mut().take()
                                        && let Some(view) = owner.upgrade()
                                    {
                                        view.update(cx, |this, cx| {
                                            commit(this, cx);
                                            cx.notify();
                                        });
                                    }
                                })
                                .test_support(),
                        ),
                )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uninstall_titles_replace_count_and_name() {
        assert!(uninstall_title_count(Locale::ZhCn, 1).contains('1'));
        assert!(uninstall_title_count(Locale::ZhCn, 3).contains('3'));
        assert!(uninstall_title_count(Locale::En, 2).contains("2"));
        assert!(uninstall_title_named(Locale::ZhCn, "alpha").contains("alpha"));
        assert!(uninstall_title_named(Locale::En, "alpha").contains("alpha"));
    }

    #[test]
    fn veil_wash_is_theme_dependent() {
        assert_eq!(prompt_veil_wash(true), "rgba(0,0,0,0.18)");
        assert_eq!(prompt_veil_wash(false), "rgba(0,0,0,0.28)");
        assert_eq!(ThemeMode::Paper.veil(), gpui_kit::black().opacity(0.18));
        assert_eq!(ThemeMode::Current.veil(), gpui_kit::black().opacity(0.28));
        assert_eq!(VEIL_BLUR_PX, 20.0);
    }
}
