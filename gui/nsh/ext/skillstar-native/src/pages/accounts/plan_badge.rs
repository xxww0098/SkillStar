//! 套餐徽章：工作台账号卡和托盘速览窗用同一副配色（Kit 的 `plan_badge.rs`）。

use nsh_core::prelude::*;

use super::display::{PlanKind, plan_kind, plan_label, plan_of};
use super::types::AccountView;
use crate::theme::{ThemeMode, Token};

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
    let (fg, bg, border) = match plan_kind(Some(&plan)) {
        PlanKind::Ultra => (
            Token::AmberFg.color(mode),
            Token::AmberBg.color(mode),
            Some(Token::AmberBorder.color(mode)),
        ),
        PlanKind::UltraLite => (
            Token::Info.color(mode),
            Token::InfoBg.color(mode),
            Some(Token::InfoBorder.color(mode)),
        ),
        PlanKind::Pro => (Token::OnAccent.color(mode), Token::Accent.color(mode), None),
        PlanKind::ProLite => (
            Token::AccentFg.color(mode),
            Token::AccentSoft.color(mode),
            Some(Token::AccentSoftEdge.color(mode)),
        ),
        PlanKind::Plus => (
            Token::Ok.color(mode),
            Token::OkBg.color(mode),
            Some(Token::OkBorder.color(mode)),
        ),
        PlanKind::Lite => (
            Token::Cyan.color(mode),
            Token::CyanBg.color(mode),
            Some(Token::CyanBorder.color(mode)),
        ),
        PlanKind::Team => (
            Token::VioletFg.color(mode),
            Token::Violet.color(mode).opacity(0.14),
            Some(Token::Violet.color(mode).opacity(0.28)),
        ),
        PlanKind::Enterprise => (
            Token::Warn.color(mode),
            Token::WarnBg.color(mode),
            Some(Token::WarnBorder.color(mode)),
        ),
        PlanKind::Free | PlanKind::None if on_dark => (
            Token::FgMuted.color(mode),
            rgba(0xffffff1a).to_hsla(),
            Some(rgba(0xffffff29).to_hsla()),
        ),
        PlanKind::Free | PlanKind::None => (
            Token::FgMuted.color(mode),
            Token::Well.color(mode),
            Some(Token::Border.color(mode)),
        ),
    };
    let label = plan_label(account).to_uppercase();
    Some(
        view()
            .test_id(id.as_str())
            .flex()
            .items_center()
            .flex_shrink_0()
            .h(px(if small { 17.0 } else { 18.0 }))
            .px(px(if small { 5.0 } else { 6.0 }))
            .rounded_full()
            .when_some(border, |s, bd| s.border_1().border_color(bd))
            .bg(bg)
            .text_size(px(10.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(fg)
            .child(label)
            .into_element(),
    )
}
