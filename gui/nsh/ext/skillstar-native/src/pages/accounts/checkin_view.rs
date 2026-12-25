//! 账号卡上的签到区（Kit 的 `view/card.rs` `checkin_section`）：状态脸 + 一句话 +
//! 「领取」与「自动」两个胶囊。动作落在 [`super::actions::AccountsPage::run_check_in`]
//! 与 [`super::actions::AccountsPage::run_set_auto_check_in`]。
//!
//! 和 Kit 的差别：Kit 给两个胶囊挂 `Role::Button` / `Role::Switch`，nsh 的
//! [`crate::i18n`] 文案照旧、可及性状态用 [`nsh_core::AccessibilityState`] 的
//! `selected` 近似 toggled；列表行里状态文字先留首个字素再截断余下（Kit 注释）。

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::check_in::{CheckInFace, check_in_face, check_in_line};
use super::filter::AccountViewMode;
use super::types::AccountView;
use super::view::{AccountsPage, PageCx};
use crate::i18n::t;
use crate::theme::{ThemeMode, Token};

/// 签到区。`supports_check_in != Some(true)` 时没有这一区。
pub(super) fn checkin_section(
    page: &AccountsPage,
    account: &AccountView,
    view_mode: AccountViewMode,
    mode: ThemeMode,
    cx: &PageCx,
) -> Option<AnyElement> {
    if account.supports_check_in != Some(true) {
        return None;
    }
    let id = account.id.clone();
    let face = check_in_face(account.check_in.as_ref(), chrono::Utc::now().timestamp());
    let list = view_mode == AccountViewMode::List;
    let compact = view_mode != AccountViewMode::Grid;
    let busy = page.state.row_busy(&id);
    let (dot, tone) = match &face {
        CheckInFace::Done { .. } => (Token::Ok, Token::Fg),
        CheckInFace::Failed { .. } => (Token::Danger, Token::DangerFg),
        CheckInFace::None => (Token::FgFaint, Token::FgFaint),
        CheckInFace::Pending => (Token::Warn, Token::FgMuted),
    };
    let line = check_in_line(page.locale, &face);
    // 列表行的窄列先留首个字素，其余的截断（Kit 注释：领取动作不让位）。
    let mut status = view()
        .test_id(format!("acct-checkin-text-{id}").as_str())
        .min_w(px(0.0))
        .flex_1()
        .text_size(px(if compact { 10.0 } else { 11.0 }))
        .line_height(px(if compact { 13.0 } else { 14.0 }))
        .font_weight(FontWeight::MEDIUM)
        .text_color(tone.color(mode))
        .label(line.clone());
    if list
        && let Some(first) = line.chars().next()
    {
        status = status
            .flex()
            .items_center()
            .child(text(first.to_string()).flex_shrink_0())
            .child(text(line[first.len_utf8()..].to_owned()).truncate().min_w(px(0.0)));
    } else {
        status = status.child(text(line.clone()).truncate().min_w(px(0.0)));
    }
    if let CheckInFace::Failed { message: Some(message) } = &face
        && !message.trim().is_empty()
    {
        status = status.tooltip(crate::chrome::tip(message.clone()));
    } else if list {
        status = status.tooltip(crate::chrome::tip(line));
    }
    let retry = matches!(face, CheckInFace::Pending | CheckInFace::Failed { .. });
    let pills = view()
        .flex()
        .items_center()
        .gap(px(4.0))
        .flex_shrink_0()
        .children(retry.then(|| {
            checkin_pill(page, account, None, busy, compact, list, mode, cx)
        }))
        .child(checkin_pill(
            page,
            account,
            Some(account.auto_check_in.unwrap_or(false)),
            busy,
            compact,
            list,
            mode,
            cx,
        ));
    let face_icon = if matches!(face, CheckInFace::Failed { .. }) {
        crate::icons::icon("x", 11.0, dot.color(mode)).into_element()
    } else {
        view()
            .size(px(6.0))
            .rounded_full()
            .flex_shrink_0()
            .bg(dot.color(mode))
            .into_element()
    };
    Some(
        view()
            .test_id(format!("acct-checkin-{id}").as_str())
            .flex()
            .items_center()
            .gap(px(6.0))
            .min_w(px(0.0))
            .child(face_icon)
            .child(status.into_element())
            .child(pills)
            .into_element(),
    )
}

/// 一枚胶囊：`auto` 是 `None` 时是「领取」（只有待领取 / 失败时出现），`Some(b)` 是
/// 「自动」开关（b 是当前状态）。test id 与 Kit 一致：`acct-checkin-press-{id}` /
/// `acct-checkin-auto-{id}`。
#[allow(clippy::too_many_arguments, reason = "胶囊七件套同源；拆开反而丢上下文")]
fn checkin_pill(
    page: &AccountsPage,
    account: &AccountView,
    auto: Option<bool>,
    busy: bool,
    compact: bool,
    list: bool,
    mode: ThemeMode,
    cx: &PageCx,
) -> AnyElement {
    let (key, slug) = if auto.is_some() {
        ("accountsPage.checkInAuto", "auto")
    } else {
        ("accountsPage.checkInAction", "press")
    };
    let id = account.id.clone();
    let label = t(page.locale, key);
    let pill = view()
        .test_id(format!("acct-checkin-{slug}-{id}").as_str())
        .label(label.to_owned())
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(3.0))
        .h(px(if compact { 18.0 } else { 20.0 }))
        .px(px(8.0))
        .rounded_full()
        .border_1()
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD);
    let pill = match auto {
        None => pill
            .bg(Token::Accent.color(mode))
            .border_color(Token::Accent.color(mode))
            .text_color(Token::OnAccent.color(mode)),
        Some(true) => pill
            .accessibility_state(AccessibilityState {
                selected: true,
                ..AccessibilityState::default()
            })
            .bg(Token::OkBg.color(mode))
            .border_color(Token::OkBorder.color(mode))
            .text_color(Token::Ok.color(mode))
            .child(crate::icons::icon("check", 10.0, Token::Ok.color(mode))),
        Some(false) => pill
            .accessibility_state(AccessibilityState {
                selected: false,
                ..AccessibilityState::default()
            })
            .bg(if list {
                Token::Well.color(mode)
            } else {
                rgba(0x0709108f).to_hsla()
            })
            .border_color(if list {
                Token::Border.color(mode)
            } else {
                rgba(0xffffff24).to_hsla()
            })
            .text_color(Token::FgMuted.color(mode)),
    };
    pill.child(text(label.to_owned()))
        .when(busy, |b| b.opacity(0.48))
        .when(!busy, |b| {
            b.cursor_pointer().on_press(cx.listener(move |page, cx, _: &PressEvent| {
                if auto.is_some() {
                    page.run_set_auto_check_in(&id, cx);
                } else {
                    page.run_check_in(&id, cx);
                }
            }))
        })
        .into_element()
}
