//! The workbench and the native quota popover use the same plan palette.
use super::{
    display::{PlanKind, plan_kind, plan_label, plan_of},
    types::AccountView,
};
use crate::theme::{ThemeMode, Token};
use gpui_kit::{prelude::FluentBuilder as _, *};

pub(super) fn badge(
    account: &AccountView,
    mode: ThemeMode,
    small: bool,
    on_dark: bool,
    id: String,
) -> Option<AnyElement> {
    let plan = plan_of(account);
    if plan.is_empty() {
        return None;
    }
    use Token::*;
    let color = |t: Token| t.color(mode);
    let tokens = |fg, bg, border| (color(fg), color(bg), Some(color(border)));
    let (fg, bg, border) = match plan_kind(Some(&plan)) {
        PlanKind::Ultra => tokens(AmberFg, AmberBg, AmberBorder),
        PlanKind::UltraLite => tokens(Info, InfoBg, InfoBorder),
        PlanKind::Pro => (color(OnAccent), color(Accent), None),
        PlanKind::ProLite => tokens(AccentFg, AccentSoft, AccentSoftEdge),
        PlanKind::Plus => tokens(Ok, OkBg, OkBorder),
        PlanKind::Lite => tokens(Cyan, CyanBg, CyanBorder),
        PlanKind::Team => (
            color(VioletFg),
            color(Violet).opacity(0.14),
            Some(color(Violet).opacity(0.28)),
        ),
        PlanKind::Enterprise => tokens(Warn, WarnBg, WarnBorder),
        PlanKind::Free | PlanKind::None if on_dark => (
            color(FgMuted),
            rgba(0xffffff1a).into(),
            Some(rgba(0xffffff29).into()),
        ),
        PlanKind::Free | PlanKind::None => tokens(FgMuted, Well, Border),
    };
    let label = plan_label(account).to_uppercase();
    Some(
        div()
            .id(id)
            .flex()
            .items_center()
            .flex_shrink_0()
            .h(px(if small { 17. } else { 18. }))
            .px(px(if small { 5. } else { 6. }))
            .rounded_full()
            .when_some(border, |s, bd| s.border_1().border_color(bd))
            .bg(bg)
            .text_size(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(fg)
            .aria_label(label.clone())
            .child(label)
            .test_support()
            .into_any_element(),
    )
}
