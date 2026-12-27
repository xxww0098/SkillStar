//! 账号卡上的额度区（`usage_section`）和它的两个行式读数（`credit_line` / `value_line`）、
//! 重授权条（`reauth_bar`）。条 → 线 → 牌的统一额度窗口在 [`crate::chrome::usage_meter`]，
//! 这里只按宿主的落法调它（卡片 `MeterHost::Card`、列表 `MeterHost::List`、托盘速览窗
//! `MeterHost::Popover`）。

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::display::reset_card_count;
use super::logic::format_credit_value;
use super::money::reading_rows;
use super::filter::AccountViewMode;
use super::logic::{percent_text, window_label, window_order};
use super::money::{reading_label, reading_text, reading_value};
use super::reset_card::{reset_card_tip, usable_reset_cards};
use super::types::{AccountView, Credits};
use super::view::{AccountsPage, PageCx};
use crate::chrome::usage_meter::{MeterHost, meter_tone, window_meter};
use crate::i18n::{Locale, t, tf};
use crate::theme::{ThemeMode, Token};

/// 重授权条（列表行 / 卡片 / 托盘速览窗共用）：说明 + 「重新授权」按钮。
/// `prefix` 是 Kit 的按钮 id 前缀（acct / quota），无头测试照它找。
pub(super) fn reauth_bar(
    account: &AccountView,
    locale: Locale,
    mode: ThemeMode,
    tray: bool,
    busy: bool,
    on_press: impl Fn(&mut AccountsPage, &PageCx) + 'static,
    cx: &PageCx,
) -> AnyElement {
    let keys = super::equality::reauth_copy_keys(account);
    let prefix = if tray { "quota" } else { "acct" };
    let label = t(locale, keys.action);
    let _account_id = account.id.clone();
    view()
        .flex()
        .items_center()
        .gap(px(if tray { 6.0 } else { 8.0 }))
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(Token::DangerBorder.color(mode))
        .bg(Token::DangerBg.color(mode))
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Token::DangerFg.color(mode))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(5.0))
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .child(crate::icons::icon(
                    "alertTriangle",
                    if tray { 11.0 } else { 12.0 },
                    Token::Danger.color(mode),
                ))
                .child(
                    view().min_w(px(0.0)).child(text(t(locale, keys.needed)).truncate()),
                ),
        )
        .child(
            view()
                .test_id(format!("{prefix}-reauth-{}", account.id).as_str())
                .role(nsh_core::element::AccessibilityRole::Button)
                .label(label)
                .h(px(if tray { 20.0 } else { 22.0 }))
                .px(px(if tray { 7.0 } else { 8.0 }))
                .rounded(px(if tray { 5.0 } else { 6.0 }))
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .bg(Token::DangerBg.color(mode))
                .when(busy, |el| el.opacity(0.5))
                .when(!busy, |el| {
                    el.cursor_pointer()
                        .hover(move |s| s.bg(Token::DangerHover.color(mode)))
                        .on_press(cx.listener(move |page, cx, _: &PressEvent| on_press(page, cx)))
                })
                .child(label),
        )
        .into_element()
}

/// 一行「标签：数值」。`divided` 在行顶画细线把它和上一行分开。
pub(super) fn value_line(
    id: String,
    label: String,
    value: String,
    prominent: bool,
    divided: bool,
    mode: ThemeMode,
) -> AnyElement {
    value_line_view(id, label, value, prominent, divided, mode).into_element()
}

fn value_line_view(
    id: String,
    label: String,
    value: String,
    prominent: bool,
    divided: bool,
    mode: ThemeMode,
) -> View {
    view()
        .flex()
        .items_center()
        .gap(px(8.0))
        .justify_between()
        .w_full()
        .when(prominent, |el| el.py(px(2.0)))
        .when(divided, |el| {
            el.pt(px(5.0)).border_t_1().border_color(rgba(0xffffff21).to_hsla())
        })
        .child(
            view()
                .test_id(format!("{id}-label").as_str())
                .min_w(px(0.0))
                .text_size(px(if prominent { 11.0 } else { 10.0 }))
                .font_weight(if prominent {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(Token::FgMuted.color(mode))
                .child(text(label).truncate()),
        )
        .child(
            view()
                .test_id(id.as_str())
                .flex_shrink_0()
                .text_size(px(if prominent { 14.0 } else { 10.0 }))
                .font_weight(FontWeight::BOLD)
                .text_color(Token::Fg.color(mode))
                .child(value),
        )
}

/// 可用积分这一行：数值紧跟标签的冒号，靠左排成一句。标签与数值隔着半行会被读成
/// 两个互不相干的读数，和重置卡胶囊同排时数值还会被顶到行中间（Kit 的注释）。
pub(super) fn credit_line(
    id: String,
    label: String,
    value: String,
    prominent: bool,
    divided: bool,
    mode: ThemeMode,
) -> AnyElement {
    value_line_view(id, label, value, prominent, divided, mode)
        .gap(px(5.0))
        .justify_start()
        .into_element()
}

fn credit_label(locale: Locale, credits: &Credits) -> String {
    let label = credits.label.trim();
    if label.is_empty() || label.eq_ignore_ascii_case("credits") {
        t(locale, "accountsPage.availableCredits").to_owned()
    } else {
        label.to_owned()
    }
}

/// 账号卡的额度区：网格（带毛玻璃背景的深色井）、列表、紧凑三种视图都从这一处出。
/// 签到脸、订阅到期、额度窗口、点数与金额读数、重置卡胶囊都在这里。
pub fn usage_section(
    account: &AccountView,
    view_mode: AccountViewMode,
    locale: Locale,
    mode: ThemeMode,
    reset_locked: bool,
    masked: bool,
    cx: &PageCx,
) -> AnyElement {
    let mut section = view()
        .test_id(format!("acct-usage-{}", account.id).as_str())
        .flex()
        .flex_col()
        .w_full()
        .text_size(px(11.0))
        .text_color(Token::FgMuted.color(mode))
        .gap(px(5.0));
    if view_mode == AccountViewMode::Grid {
        section = section.min_h(px(74.0)).when(
            account.usage.as_ref().is_none_or(|u| u.windows.is_empty()),
            |el| el.justify_center(),
        );
        section = section
            .flex_1()
            .pt(px(6.0))
            .pb(px(7.0))
            .px(px(9.0))
            .rounded(px(9.0))
            .border_1()
            .border_color(rgba(0xFFFFFF21).to_hsla())
            .bg(rgba(0x08080D70).to_hsla())
            .relative()
            .overflow_hidden();
        section = section.child(super::usage_backdrop::quota_frosted_backdrop(
            &account.agent,
            &account.id,
            if account.requires_reauth { 74.0 } else { 34.0 },
            12.0,
        ));
    }
    let empty = || super::empty::content(account, view_mode == AccountViewMode::Grid, masked, locale, mode, cx);
    let Some(usage) = account.usage.as_ref() else {
        return section.child(empty()).into_element();
    };
    let mut windows = window_order(&usage.windows);
    if view_mode == AccountViewMode::Compact {
        windows.retain(|window| !window.disabled);
    }
    let reset = reset_card_count(Some(usage)).map(|count| {
        let cards = usable_reset_cards(locale, Some(account));
        let tip = reset_card_tip(locale, Some(usage), chrono::Utc::now().timestamp())
            .map(|lines| lines.join("\n"));
        let can_use = count > 0 && !cards.is_empty();
        let account_id = account.id.clone();
        let chip = view_mode != AccountViewMode::Grid && !windows.is_empty();
        let inline = view_mode != AccountViewMode::Grid && !chip;
        let positive = count > 0;
        let tone = if positive { Token::Ok } else { Token::FgMuted }.color(mode);
        let count_text = tf(
            locale,
            "accountsPage.resetCardsCount",
            &[("count", &count.to_string())],
        );
        view()
            .test_id("acct-reset-cards")
            .when(can_use, |pill| {
                pill.label(format!(
                    "{}: {count_text}",
                    t(locale, "accountsPage.resetCardUse")
                ))
            })
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .text_size(px(10.0))
            .line_height(px(13.0))
            .text_color(tone)
            .when(!inline, |s| {
                s.border_1()
                    .border_color(
                        if positive {
                            Token::OkBorder
                        } else if chip {
                            Token::BorderSoft
                        } else {
                            Token::Border
                        }
                        .color(mode),
                    )
                    .bg(if positive {
                        Token::OkBg
                    } else if chip {
                        Token::Well
                    } else {
                        Token::Card
                    }
                    .color(mode))
            })
            .when(chip, |s| {
                s.gap(px(4.0))
                    .rounded(px(6.0))
                    .px(px(7.0))
                    .py(px(3.0))
                    .child(crate::icons::icon("rotateCcw", 10.0, tone))
            })
            .when(!chip && !inline, |s| s.h(px(16.0)).px(px(6.0)).rounded_full())
            .when(chip || inline, |s| {
                s.child(text(t(locale, "accountsPage.resetCards")).font_weight(FontWeight::NORMAL))
            })
            .font_weight(FontWeight::BOLD)
            .child(count_text)
            .when_some(tip, |pill, text_val| pill.tooltip(crate::chrome::tip(text_val)))
            .when(can_use && reset_locked, |s| s.opacity(0.48))
            .when(can_use && !reset_locked, |pill| {
                pill.cursor_pointer()
                    .on_press(cx.listener(move |page, cx, _: &PressEvent| {
                        page.request_reset(&account_id, cx);
                    }))
            })
            .into_element()
    });

    let rows = reading_rows(Some(usage));
    let has_windows = !windows.is_empty();
    if !has_windows && usage.credits.is_none() && rows.is_empty() && reset.is_none() {
        return section.child(empty()).into_element();
    }
    let now = chrono::Utc::now().timestamp();
    if view_mode != AccountViewMode::Grid {
        let list = view_mode == AccountViewMode::List;
        let mut line = view()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(if list { 10.0 } else { 6.0 }))
            .w_full()
            .text_size(px(10.0));
        if has_windows {
            for window in &windows {
                if list {
                    line = line.child(
                        view()
                            .flex_1()
                            .min_w(px(180.0))
                            .max_w(px(260.0))
                            .child(window_meter(window, locale, mode, now, MeterHost::List)),
                    );
                } else {
                    let color = meter_tone(window).color(mode);
                    line = line.child(
                        view()
                            .test_id(format!("acct-compact-{}", window.key).as_str())
                            .flex()
                            .items_center()
                            .min_w(px(0.0))
                            .max_w(relative(1.0))
                            .gap(px(5.0))
                            .px(px(7.0))
                            .py(px(3.0))
                            .line_height(px(13.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(rgba(0xffffff21).to_hsla())
                            .bg(rgba(0x08080d8f).to_hsla())
                            .child(
                                view().flex_shrink_0().size(px(6.0)).rounded_full().bg(color),
                            )
                            .child(
                                view()
                                    .min_w(px(0.0))
                                    .flex_1()
                                    .child(text(window_label(window)).truncate()),
                            )
                            .child(
                                view()
                                    .test_id(format!("acct-pct-{}", window.key).as_str())
                                    .flex_shrink_0()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(color)
                                    .child(percent_text(window.remaining_percent)),
                            ),
                    );
                }
            }
        } else {
            let sep = if list { " · " } else { " " };
            line = line.gap(px(2.0));
            if let Some(c) = usage.credits.as_ref() {
                let value = format_credit_value(c, t(locale, "accountsPage.unlimited"));
                let end = if !rows.is_empty() || reset.is_some() {
                    sep
                } else {
                    ""
                };
                line = line.child(
                    view()
                        .test_id("acct-credits")
                        .child(format!("{}{sep}{value}{end}", c.label)),
                );
            }
            if !rows.is_empty() {
                let texts: Vec<String> = rows.iter().map(|r| reading_text(locale, r)).collect();
                let mut readings = view().test_id("acct-readings").min_w(px(0.0)).max_w(relative(1.0));
                if list {
                    let end = if reset.is_some() { sep } else { "" };
                    readings = readings.child(format!("{}{end}", texts.join(sep)));
                } else {
                    readings = readings
                        .flex()
                        .flex_wrap()
                        .gap_x(px(5.0))
                        .gap_y(px(2.0))
                        .children(texts.into_iter().map(|text_val| {
                            view().min_w(px(0.0)).max_w(relative(1.0)).child(text_val)
                        }));
                }
                line = line.child(readings);
            }
        }
        // 有窗口时重置卡的标签自己占一行，排在窗口读数下面；没有窗口时接在点数那一行里。
        let (own_line, inline) = if has_windows { (reset, None) } else { (None, reset) };
        line = line.children(inline);
        let stack = view()
            .flex()
            .flex_col()
            .gap(px(if list { 10.0 } else { 6.0 }))
            .w_full()
            .child(
                line.test_id(if list {
                    "acct-list-readings"
                } else {
                    "acct-compact-readings"
                }),
            )
            .children(own_line.map(|reset| {
                view().flex().items_center().w_full().child(reset)
            }));
        return section.child(stack).into_element();
    }
    if has_windows {
        section = section.child(
            view()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .w_full()
                .flex_grow(1.0)
                .children(
                    windows
                        .iter()
                        .map(|window| window_meter(window, locale, mode, now, MeterHost::Card)),
                ),
        );
    }
    let mut combined: Option<AnyElement> = None;
    if let Some(credits) = usage.credits.as_ref() {
        let combine = has_windows && usage.reset_credits.is_some() && rows.is_empty();
        let line = credit_line(
            "acct-credits".into(),
            format!("{}:", credit_label(locale, credits)),
            format_credit_value(credits, t(locale, "accountsPage.unlimited")),
            !has_windows,
            has_windows && !combine,
            mode,
        );
        if combine {
            combined = Some(
                view().flex_1().min_w(px(0.0)).mr(px(10.0)).child(line).into_element(),
            );
        } else {
            section = section.child(line);
        }
    }
    if !rows.is_empty() {
        let mut readings = view().test_id("acct-readings").flex().flex_col().gap(px(5.0));
        for (i, reading) in rows.iter().enumerate() {
            let divided = has_windows || usage.credits.is_some() || i > 0;
            readings = readings.child(
                view()
                    .test_id(format!("acct-reading-{i}").as_str())
                    .child(value_line(
                        format!("acct-reading-{i}-value"),
                        format!("{}:", reading_label(locale, reading)),
                        reading_value(locale, reading),
                        !divided,
                        divided,
                        mode,
                    )),
            );
        }
        section = section.child(readings);
    }
    if let Some(pill) = reset {
        let combine = combined.is_some();
        let row = view()
            .test_id("acct-reset-row")
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .when(
                has_windows || usage.credits.is_some() || !rows.is_empty(),
                |el| el.pt(px(5.0)).border_t_1().border_color(rgba(0xffffff21).to_hsla()),
            )
            .children(combined)
            .when(combine, |el| el.justify_start().gap(px(4.0)))
            .child(
                view()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(10.0))
                    .line_height(px(13.0))
                    .text_color(Token::FgMuted.color(mode))
                    .child(crate::icons::icon("rotateCcw", 10.0, Token::FgMuted.color(mode)))
                    .child(format!(
                        "{}:",
                        t(locale, "accountsPage.resetCards")
                    )),
            )
            .child(pill);
        section = section.child(row);
    }
    section.into_element()
}
