//! accounts 卡片的 usage 区（从 view.rs 拆出）。

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Locale;
use crate::pages::accounts::display::reset_card_count;
use crate::pages::accounts::filter::AccountViewMode;
use crate::pages::accounts::logic::{
    RemainingTone, clamp_percent, format_credit_value, percent_text, remaining_tone, window_chip,
    window_label,
};
use crate::pages::accounts::money::{reading_label, reading_rows, reading_text, reading_value};
use crate::pages::accounts::reset_card::{reset_card_tip, usable_reset_cards};
use crate::pages::accounts::types::{AccountView, Credits, UsageWindow};
use crate::pages::accounts::view::AccountsPage;
use crate::pages::accounts::window_pace::{is_expiring, plate_text, time_line_percent};
use crate::theme::{ThemeMode, Token};

mod empty;

pub(super) fn reauth_bar(
    account: &AccountView,
    locale: Locale,
    mode: ThemeMode,
    tray: bool,
    busy: bool,
    on_press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    use crate::i18n::t;
    let keys = super::equality::reauth_copy_keys(account);
    let prefix = if tray { "quota" } else { "acct" };
    let label = t(locale, keys.action);
    div()
        .flex()
        .items_center()
        .gap(px(if tray { 6. } else { 8. }))
        .px(px(8.))
        .py(px(5.))
        .rounded(px(8.))
        .border_1()
        .border_color(Token::DangerBorder.color(mode))
        .bg(Token::DangerBg.color(mode))
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Token::DangerFg.color(mode))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .child(crate::icons::icon(
                    "alertTriangle",
                    if tray { 11. } else { 12. },
                    Token::Danger.color(mode),
                ))
                .child(div().min_w(px(0.)).truncate().child(t(locale, keys.needed))),
        )
        .child(
            div()
                .id(format!("{prefix}-reauth-{}", account.id))
                .role(Role::Button)
                .aria_label(label)
                .h(px(if tray { 20. } else { 22. }))
                .px(px(if tray { 7. } else { 8. }))
                .rounded(px(if tray { 5. } else { 6. }))
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .bg(Token::DangerBg.color(mode))
                .child(label)
                .when(busy, |el| el.opacity(0.5))
                .when(!busy, |el| {
                    el.cursor_pointer()
                        .hover(move |s| s.bg(Token::DangerHover.color(mode)))
                        .on_click(on_press)
                })
                .test_support(),
        )
}

pub(super) fn credit_label(locale: Locale, credits: &Credits) -> String {
    let label = credits.label.trim();
    if label.is_empty() || label.eq_ignore_ascii_case("credits") {
        crate::i18n::t(locale, "accountsPage.availableCredits").to_owned()
    } else {
        label.to_owned()
    }
}

pub(super) fn value_line(
    id: String,
    label: String,
    value: String,
    prominent: bool,
    divided: bool,
    mode: ThemeMode,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .justify_between()
        .w_full()
        .when(prominent, |el| el.py(px(2.)))
        .when(divided, |el| {
            el.pt(px(5.)).border_t_1().border_color(rgba(0xffffff21))
        })
        .child(
            div()
                .id(format!("{id}-label"))
                .min_w(px(0.))
                .truncate()
                .text_size(px(if prominent { 11. } else { 10. }))
                .font_weight(if prominent {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(Token::FgMuted.color(mode))
                .aria_label(label.clone())
                .child(label)
                .test_support(),
        )
        .child(
            div()
                .id(id)
                .flex_shrink_0()
                .text_size(px(if prominent { 14. } else { 10. }))
                .font_weight(FontWeight::BOLD)
                .text_color(Token::Fg.color(mode))
                .aria_label(value.clone())
                .child(value)
                .test_support(),
        )
}

pub fn usage_section(
    account: &AccountView,
    view: AccountViewMode,
    locale: Locale,
    mode: ThemeMode,
    reset_locked: bool,
    masked: bool,
    cx: &mut Context<AccountsPage>,
) -> impl IntoElement {
    let mut section = div()
        .id(format!("acct-usage-{}", account.id))
        .flex()
        .flex_col()
        .w_full()
        .text_size(px(11.))
        .text_color(Token::FgMuted.color(mode))
        .gap(px(5.0));
    if view == AccountViewMode::Grid {
        section = section.min_h(px(74.)).when(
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
            .border_color(gpui_kit::rgba(0xFFFFFF21))
            .bg(gpui_kit::rgba(0x08080D70))
            .relative()
            .overflow_hidden();
        section = section.child(
            crate::pages::accounts::usage_backdrop::quota_frosted_backdrop(
                &account.agent,
                if account.requires_reauth { 74. } else { 34. },
                12.,
            ),
        );
    }
    let empty = || empty::content(account, view == AccountViewMode::Grid, masked, locale, mode);
    let Some(usage) = account.usage.as_ref() else {
        return section.child(empty()).test_support();
    };
    let mut windows = super::logic::window_order(&usage.windows);
    if view == AccountViewMode::Compact {
        windows.retain(|window| !window.disabled);
    }
    let reset = reset_card_count(Some(usage)).map(|count| {
        let cards = usable_reset_cards(locale, Some(account));
        let tip = reset_card_tip(locale, Some(usage), chrono::Utc::now().timestamp())
            .map(|lines| lines.join("\n"));
        let can_use = count > 0 && !cards.is_empty();
        let account_id = account.id.clone();
        let chip = view != AccountViewMode::Grid && !windows.is_empty();
        let inline = view != AccountViewMode::Grid && !chip;
        let positive = count > 0;
        let tone = if positive { Token::Ok } else { Token::FgMuted }.color(mode);
        let count_text = crate::i18n::tf(
            locale,
            "accountsPage.resetCardsCount",
            &[("count", &count.to_string())],
        );
        div()
            .id("acct-reset-cards")
            .when(can_use, |pill| {
                pill.aria_label(format!(
                    "{}: {count_text}",
                    crate::i18n::t(locale, "accountsPage.resetCardUse")
                ))
            })
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .text_size(px(10.))
            .line_height(px(13.))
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
                s.gap(px(4.))
                    .rounded(px(6.))
                    .px(px(7.))
                    .py(px(3.))
                    .child(crate::icons::icon("rotateCcw", 10., tone))
            })
            .when(!chip && !inline, |s| s.h(px(16.)).px(px(6.)).rounded_full())
            .when(chip || inline, |s| {
                s.child(
                    div()
                        .font_weight(FontWeight::NORMAL)
                        .child(crate::i18n::t(locale, "accountsPage.resetCards")),
                )
            })
            .font_weight(FontWeight::BOLD)
            .child(count_text)
            .when_some(tip, |pill, text| pill.tooltip(crate::chrome::tip(text)))
            .when(can_use && reset_locked, |s| s.opacity(0.48))
            .when(can_use && !reset_locked, |pill| {
                pill.cursor_pointer()
                    .hover(move |s| s.border_color(Token::Ok.color(mode)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.request_reset(&account_id, cx);
                    }))
            })
            .test_support()
    });

    let rows = reading_rows(Some(usage));
    let has_windows = !windows.is_empty();
    if !has_windows && usage.credits.is_none() && rows.is_empty() && reset.is_none() {
        return section.child(empty()).test_support();
    }
    let now = chrono::Utc::now().timestamp();
    if view != AccountViewMode::Grid {
        let list = view == AccountViewMode::List;
        let mut line = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(if list { 10. } else { 6. }))
            .w_full()
            .text_size(px(10.));
        if has_windows {
            for window in &windows {
                if list {
                    line = line.child(
                        div()
                            .flex_1()
                            .flex_basis(px(180.))
                            .min_w(px(180.))
                            .max_w(px(260.))
                            .child(window_meter(window, locale, mode, now, MeterHost::List)),
                    );
                } else {
                    let color = meter_tone(window).color(mode);
                    line = line.child(
                        div()
                            .id(format!("acct-compact-{}", window.key))
                            .flex()
                            .items_center()
                            .min_w(px(0.))
                            .max_w_full()
                            .gap(px(5.))
                            .px(px(7.))
                            .py(px(3.))
                            .line_height(px(13.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(rgba(0xffffff21))
                            .bg(rgba(0x08080d8f))
                            .child(div().flex_shrink_0().size(px(6.)).rounded_full().bg(color))
                            .child(div().min_w(px(0.)).truncate().child(window_label(window)))
                            .child(
                                div()
                                    .id(format!("acct-pct-{}", window.key))
                                    .flex_shrink_0()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(color)
                                    .child(percent_text(window.remaining_percent))
                                    .test_support(),
                            )
                            .test_support(),
                    );
                }
            }
        } else {
            let sep = if list { " · " } else { " " };
            line = line.gap(px(2.));
            if let Some(c) = usage.credits.as_ref() {
                let value =
                    format_credit_value(c, crate::i18n::t(locale, "accountsPage.unlimited"));
                let end = if !rows.is_empty() || reset.is_some() {
                    sep
                } else {
                    ""
                };
                line = line.child(
                    div()
                        .id("acct-credits")
                        .child(format!("{}{sep}{value}{end}", c.label))
                        .test_support(),
                );
            }
            if !rows.is_empty() {
                let texts = rows.iter().map(|r| reading_text(locale, r));
                let mut readings = div().id("acct-readings").min_w(px(0.)).max_w_full();
                if list {
                    let end = if reset.is_some() { sep } else { "" };
                    readings =
                        readings.child(format!("{}{end}", texts.collect::<Vec<_>>().join(sep)));
                } else {
                    readings = readings
                        .flex()
                        .flex_wrap()
                        .gap_x(px(5.))
                        .gap_y(px(2.))
                        .children(texts.map(|text| div().min_w(px(0.)).max_w_full().child(text)));
                }
                line = line.child(readings.test_support());
            }
        }
        // 有窗口时重置卡的标签自己占一行，排在窗口读数下面；没有窗口时接在点数那一行里。
        let (inline, own_line) = match reset {
            Some(reset) if has_windows => (None, Some(reset)),
            other => (other, None),
        };
        line = line.children(inline);
        let stack = div()
            .flex()
            .flex_col()
            .gap(px(if list { 10. } else { 6. }))
            .w_full()
            .child(
                line.id(if list {
                    "acct-list-readings"
                } else {
                    "acct-compact-readings"
                })
                .test_support(),
            )
            .children(own_line.map(|reset| {
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .child(reset)
            }));
        return section.child(stack).test_support();
    }
    if has_windows {
        section = section.child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.))
                .w_full()
                .flex_grow(1.)
                .children(
                    windows
                        .iter()
                        .map(|window| window_meter(window, locale, mode, now, MeterHost::Card)),
                ),
        );
    }
    let mut combined = None;
    if let Some(credits) = usage.credits.as_ref() {
        let combine = has_windows && usage.reset_credits.is_some() && rows.is_empty();
        let line = value_line(
            "acct-credits".into(),
            format!("{}:", credit_label(locale, credits)),
            format_credit_value(credits, crate::i18n::t(locale, "accountsPage.unlimited")),
            !has_windows,
            has_windows && !combine,
            mode,
        );
        if combine {
            combined = Some(line.flex_1().min_w(px(0.)).mr(px(10.)));
        } else {
            section = section.child(line);
        }
    }
    if !rows.is_empty() {
        let mut readings = div().id("acct-readings").flex().flex_col().gap(px(5.));
        for (i, reading) in rows.iter().enumerate() {
            let divided = has_windows || usage.credits.is_some() || i > 0;
            readings = readings.child(
                div()
                    .id(format!("acct-reading-{i}"))
                    .child(value_line(
                        format!("acct-reading-{i}-value"),
                        format!("{}:", reading_label(locale, reading)),
                        reading_value(locale, reading),
                        !divided,
                        divided,
                        mode,
                    ))
                    .test_support(),
            );
        }
        section = section.child(readings.test_support());
    }
    if let Some(pill) = reset {
        let combine = combined.is_some();
        let row = div()
            .id("acct-reset-row")
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .when(
                has_windows || usage.credits.is_some() || !rows.is_empty(),
                |el| el.pt(px(5.)).border_t_1().border_color(rgba(0xffffff21)),
            )
            .when_some(combined, |el, line| el.child(line))
            .when(combine, |el| el.justify_start().gap(px(4.)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(10.0))
                    .line_height(px(13.0))
                    .text_color(Token::FgMuted.color(mode))
                    .child(crate::icons::icon(
                        "rotateCcw",
                        10.0,
                        Token::FgMuted.color(mode),
                    ))
                    .child(format!(
                        "{}:",
                        crate::i18n::t(locale, "accountsPage.resetCards")
                    )),
            )
            .child(pill);
        section = section.child(row.test_support());
    }
    section.test_support()
}

pub(super) fn meter_tone(window: &UsageWindow) -> Token {
    match remaining_tone(window.remaining_percent) {
        RemainingTone::Ok => Token::Ok,
        RemainingTone::Warn => Token::Warn,
        RemainingTone::Amber => Token::Amber,
        RemainingTone::Danger => Token::Danger,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MeterHost {
    Card,
    List,
    Popover,
}

static TABULAR_NUMBERS: std::sync::LazyLock<FontFeatures> =
    std::sync::LazyLock::new(|| FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])));

/// The tray has the list's type scale and the card's dark surface.
pub(super) fn window_meter(
    window: &UsageWindow,
    locale: Locale,
    mode: ThemeMode,
    now: i64,
    host: MeterHost,
) -> AnyElement {
    let compact = host != MeterHost::Card;
    let on_dark = host != MeterHost::List;
    let gap = px(if compact { 4. } else { 5. });
    let badge_height = px(if compact { 15. } else { 16. });
    let key = window.key.clone();
    if window.disabled {
        return div()
            .id(format!("acct-win-suspended-{key}"))
            .flex()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .size(px(5.))
                    .rounded_full()
                    .bg(Token::FgFaint.color(mode)),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(Token::FgMuted.color(mode))
                    .child(window_label(window))
                    .flex_1(),
            )
            .child(
                div()
                    .id(format!("acct-suspended-{key}"))
                    .text_size(px(11.0))
                    .text_color(Token::FgFaint.color(mode))
                    .child(crate::i18n::t(locale, "accountsPage.windowNotInForce"))
                    .test_support(),
            )
            .test_support()
            .into_any_element();
    }
    let chip = window_chip(window);
    let tone = meter_tone(window);
    let pct = clamp_percent(window.remaining_percent) as f32;
    let color = tone.color(mode);
    let mut label = div()
        .flex()
        .flex_1()
        .min_w(px(0.))
        .overflow_hidden()
        .items_center()
        .gap(gap)
        .child(div().flex_shrink_0().size(px(5.)).rounded_full().bg(color))
        .child(
            div()
                .id(format!("acct-win-label-{key}"))
                .text_size(px(if compact { 10. } else { 11. }))
                .line_height(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::Fg.color(mode))
                .when(chip.is_some(), |el| el.flex_shrink_0())
                .min_w(px(0.))
                .truncate()
                .child(window_label(window))
                .test_support(),
        );
    if let Some(chip) = chip {
        label = label.child(
            div()
                .id(format!("acct-chip-{key}"))
                .flex()
                .items_center()
                .min_w(px(0.))
                .overflow_hidden()
                .h(badge_height)
                .px(px(5.))
                .rounded_full()
                .border_1()
                .border_color(if on_dark {
                    rgba(0xffffff29).into()
                } else {
                    Token::BorderSoft.color(mode)
                })
                .bg(if on_dark {
                    rgba(0x090b12cc).into()
                } else {
                    Token::Well.color(mode)
                })
                .child(
                    div()
                        // Preserve a 44 pt reading with padding, clipping inside narrower columns.
                        .min_w(px(32.))
                        .text_size(px(10.))
                        .line_height(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .font_features(TABULAR_NUMBERS.clone())
                        .text_color(if on_dark {
                            rgb(0xe9eef7).into()
                        } else {
                            Token::FgMuted.color(mode)
                        })
                        .truncate()
                        .child(chip),
                )
                .test_support(),
        );
    }

    let mut readings = div().flex().items_center().flex_shrink_0().gap(gap);
    if let Some(plate) = plate_text(locale, window, now) {
        let (icon, suffix) = if is_expiring(window) {
            ("clock", "clock")
        } else {
            ("rotateCcw", "reset")
        };
        readings = readings.child(
            div()
                .id(format!("acct-plate-{key}"))
                .flex()
                .items_center()
                .gap(px(3.))
                .h(badge_height)
                .px(px(if compact { 5. } else { 5.5 }))
                .rounded_full()
                .border_1()
                .border_color(if on_dark {
                    rgba(0xffffff33).into()
                } else {
                    Token::Border.color(mode)
                })
                .bg(if on_dark {
                    rgba(0x090b12e0).into()
                } else {
                    Token::Well.color(mode)
                })
                .child(
                    div()
                        .id(format!("acct-plate-{suffix}-{key}"))
                        .flex()
                        .items_center()
                        .child(crate::icons::icon(
                            icon,
                            10.,
                            if on_dark {
                                rgba(0xffffffd6).into()
                            } else {
                                Token::FgMuted.color(mode)
                            },
                        ))
                        .test_support(),
                )
                .child(
                    div()
                        .id(format!("acct-countdown-{key}"))
                        .text_size(px(10.))
                        .line_height(px(12.))
                        .font_features(TABULAR_NUMBERS.clone())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if on_dark {
                            rgb(0xf8fafc).into()
                        } else {
                            Token::Fg.color(mode)
                        })
                        .child(plate)
                        .test_support(),
                )
                .test_support(),
        );
    }
    let top = div()
        .id(format!("acct-win-top-{key}"))
        .flex()
        .items_center()
        .gap(gap)
        .min_w(px(0.))
        .w_full()
        .child(label)
        .child(
            readings.child(
                div()
                    .id(format!("acct-pct-{key}"))
                    .text_size(px(if compact { 11. } else { 12. }))
                    .line_height(px(15.))
                    .font_features(TABULAR_NUMBERS.clone())
                    .font_weight(FontWeight::BOLD)
                    .text_color(color)
                    .child(percent_text(window.remaining_percent))
                    .test_support(),
            ),
        );

    let mut meter = div()
        .id(format!("acct-meter-{key}"))
        .relative()
        .w_full()
        .h(px(6.))
        .rounded_full()
        .bg(if on_dark {
            rgba(0x04060ead).into()
        } else {
            Token::BorderSoft.color(mode)
        })
        .when(on_dark, |el| {
            el.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded_full()
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(color.opacity(0.22), 0.),
                        linear_color_stop(color.opacity(0.10), 1.),
                    ))
                    .border_1()
                    .border_color(color.opacity(0.22)),
            )
        })
        .child(
            div()
                .id(format!("acct-meter-{key}-fill"))
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .h_full()
                .w(relative(pct / 100.))
                .rounded_full()
                .bg(color.opacity(if on_dark { 0.90 } else { 0.82 }))
                .test_support(),
        );
    if let Some(time) = time_line_percent(window, now) {
        let line_w = 2.0;
        let line_x = clamp_percent(time) as f32 / 100.0;
        meter = meter.child(
            div()
                .id(format!("acct-pace-{key}"))
                .absolute()
                .left(relative(line_x))
                .ml(px(-line_w / 2.))
                .top(px(-2.0))
                .w(px(line_w))
                .h(px(10.0))
                .rounded_full()
                .bg(if on_dark {
                    rgb(0xffffff).into()
                } else {
                    Token::Fg.color(mode)
                })
                .test_support(),
        );
    }

    div()
        .id(format!("acct-window-{key}"))
        .flex()
        .flex_col()
        .gap(px(3.0))
        .w_full()
        .child(top.test_support())
        .child(meter.test_support())
        .test_support()
        .into_any_element()
}

/// Repaint on wall-clock minute boundaries without fetching usage from the provider.
pub(super) fn minute_clock<T: 'static>(cx: &mut Context<T>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        loop {
            let delay = 60_000 - chrono::Utc::now().timestamp_millis().rem_euclid(60_000);
            cx.background_executor()
                .timer(std::time::Duration::from_millis(delay as u64))
                .await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        }
    })
}
