//! 统一额度窗口（AGENTS.md 红线）：一个额度窗口 = 递减进度条（填充 = 剩余率）+
//! 叠在条上的匀速进度线（上下各探出条 2px，位置 = 剩余时间 ÷ 窗口时长）+ 倒计时牌
//! （重置类读倒计时，到期类读上游给的到期日）。Kit 的实现在
//! `pages/accounts/usage_section_view` 的 `window_meter`，账号卡、额度列表与托盘速览窗
//! 共用这一个控件；页面里不另画进度条，不加落法变体。
//!
//! 读数（积分胶囊、倒计时牌、百分比）用等宽数字（`tabular_nums`，对应 Kit 的 `tnum`）：
//! 倒计时一位一位变的时候数字不左右晃。停用的窗口整行 0.45 不透明度，nsh 用元素自己的
//! opacity（见每个使用方）。

use nsh_core::prelude::*;

use crate::{
    i18n::Locale,
    theme::{ThemeMode, Token},
};

/// 用这根条的宿主：卡片上（深色、大字）还是列表与托盘速览窗里（紧凑、浅色）。
/// 托盘有列表的字号、卡片的深色底（Kit 的注释）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum MeterHost {
    Card,
    List,
    Popover,
}

impl MeterHost {
    fn compact(self) -> bool {
        self != Self::Card
    }

    fn on_dark(self) -> bool {
        self != Self::List
    }
}

/// 匀速进度线探出条上下的距离（px）：红线是「上下各探出 2px」。
pub(crate) const PACE_LINE_OVERHANG: f32 = 2.0;
/// 匀速进度线的宽（px）。
pub(crate) const PACE_LINE_WIDTH: f32 = 2.0;
/// 条的行高（px）：线总高 = 条高 + 上下探出。
pub(crate) const METER_HEIGHT: f32 = 6.0;
/// 牌（倒计时牌 / 到期牌）的行高：紧凑 15，卡片 16。
pub(crate) fn badge_height(host: MeterHost) -> f32 {
    if host.compact() {
        15.0
    } else {
        16.0
    }
}

/// 一个额度窗口的完整画法：上排（点、标签、档位胶囊、倒计时牌、百分比）+ 下排
/// （条 → 线）。元素上的 id 和 Kit 一致（`acct-meter-{key}` / `acct-meter-{key}-fill` /
/// `acct-pace-{key}` / `acct-plate-{key}` / `acct-countdown-{key}` / `acct-pct-{key}`），
/// 无头测试照它量。
///
/// `now_secs` 是这一轮重画的时间（秒）：牌上的倒计时和匀速线的位置都按它算。
pub(crate) fn window_meter(
    window: &crate::pages::accounts::types::UsageWindow,
    locale: Locale,
    mode: ThemeMode,
    now_secs: i64,
    host: MeterHost,
) -> AnyElement {
    use crate::pages::accounts::{
        logic::{clamp_percent, percent_text, window_chip, window_label},
        window_pace::{is_expiring, plate_text, time_line_percent},
    };
    let compact = host.compact();
    let on_dark = host.on_dark();
    let gap = px(if compact { 4.0 } else { 5.0 });
    let badge_h = px(badge_height(host));
    let key = window.key.clone();
    let chip = window_chip(window);
    let tone = meter_tone(window);
    let color = tone.color(mode);

    let mut label = view()
        .flex()
        .flex_1()
        .min_w(px(0.0))
        .overflow_hidden()
        .items_center()
        .gap(gap)
        .child(
            view()
                .flex_shrink_0()
                .size(px(5.0))
                .rounded_full()
                .bg(color),
        )
        .child(
            view()
                .test_id(format!("acct-win-label-{key}").as_str())
                .text_size(px(if compact { 10.0 } else { 11.0 }))
                .line_height(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::Fg.color(mode))
                // GPUI 的视图默认可收缩（1），nsh 默认不收缩（0）：名字照 GPUI 的默认取 1，
                // 带读数胶囊时不让（Kit 的 crowded）——窄列里先在胶囊里面裁。
                .flex_shrink(1.0)
                .when(chip.is_some(), |el| el.flex_shrink_0())
                .min_w(px(0.0))
                .child(text(window_label(window)).truncate()),
        );
    if let Some(chip) = chip {
        label = label.child(
            view()
                .test_id(format!("acct-chip-{key}").as_str())
                // 同上：胶囊在 GPUI 里默认可收缩，窄列里让它先让。
                .flex_shrink(1.0)
                .flex()
                .items_center()
                .min_w(px(0.0))
                .overflow_hidden()
                .h(badge_h)
                .px(px(5.0))
                .rounded_full()
                .border_1()
                .border_color(if on_dark {
                    rgba(0xffffff29).to_hsla()
                } else {
                    Token::BorderSoft.color(mode)
                })
                .bg(if on_dark {
                    rgba(0x090b12cc).to_hsla()
                } else {
                    Token::Well.color(mode)
                })
                .child(
                    // 44 pt 的读数要保得住：窄列里先在里面裁。
                    view()
                        .min_w(px(32.0))
                        .text_size(px(10.0))
                        .line_height(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .tabular_nums()
                        .text_color(if on_dark {
                            rgb(0xe9eef7).to_hsla()
                        } else {
                            Token::FgMuted.color(mode)
                        })
                        .child(text(chip).truncate()),
                ),
        );
    }

    let mut readings = view().flex().items_center().flex_shrink_0().gap(gap);
    if let Some(plate) = plate_text(locale, window, now_secs) {
        let (icon, suffix) = if is_expiring(window) {
            ("clock", "clock")
        } else {
            ("rotateCcw", "reset")
        };
        readings = readings.child(
            view()
                .test_id(format!("acct-plate-{key}").as_str())
                .flex()
                .items_center()
                .gap(px(3.0))
                .h(badge_h)
                .px(px(if compact { 5.0 } else { 5.5 }))
                .rounded_full()
                .border_1()
                .border_color(if on_dark {
                    rgba(0xffffff33).to_hsla()
                } else {
                    Token::Border.color(mode)
                })
                .bg(if on_dark {
                    rgba(0x090b12e0).to_hsla()
                } else {
                    Token::Well.color(mode)
                })
                .child(
                    view()
                        .test_id(format!("acct-plate-{suffix}-{key}").as_str())
                        .flex()
                        .items_center()
                        .child(crate::icons::icon(
                            icon,
                            10.0,
                            if on_dark {
                                rgba(0xffffffd6).to_hsla()
                            } else {
                                Token::FgMuted.color(mode)
                            },
                        )),
                )
                .child(
                    view()
                        .test_id(format!("acct-countdown-{key}").as_str())
                        .text_size(px(10.0))
                        .line_height(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .tabular_nums()
                        .text_color(if on_dark {
                            rgb(0xf8fafc).to_hsla()
                        } else {
                            Token::Fg.color(mode)
                        })
                        .child(plate),
                ),
        );
    }
    let top = view()
        .test_id(format!("acct-win-top-{key}").as_str())
        .flex()
        .items_center()
        .gap(gap)
        .min_w(px(0.0))
        .w_full()
        .child(label)
        .child(
            readings.child(
                view()
                    .test_id(format!("acct-pct-{key}").as_str())
                    .text_size(px(if compact { 11.0 } else { 12.0 }))
                    .line_height(px(15.0))
                    .font_weight(FontWeight::BOLD)
                    .tabular_nums()
                    .text_color(color)
                    .child(percent_text(window.remaining_percent)),
            ),
        );

    // 条在最底层；深色宿主上叠一层品牌色的光。填充 = 剩余率。
    let mut meter = view()
        .test_id(format!("acct-meter-{key}").as_str())
        .relative()
        .w_full()
        .h(px(METER_HEIGHT))
        .rounded_full()
        .bg(if on_dark {
            rgba(0x04060ead).to_hsla()
        } else {
            Token::BorderSoft.color(mode)
        });
    if on_dark {
        meter = meter.child(
            view()
                .absolute()
                .inset_0()
                .rounded_full()
                .border_1()
                .border_color(color.opacity(0.22))
                .bg_linear(deg(90.0))
                .gradient_from(color.opacity(0.22))
                .gradient_to(color.opacity(0.10)),
        );
    }
    let pct = clamp_percent(window.remaining_percent) as f32;
    meter = meter.child(
        view()
            .test_id(format!("acct-meter-{key}-fill").as_str())
            .absolute()
            .left(px(0.0))
            .top(px(0.0))
            .h_full()
            .w(relative(pct / 100.0))
            .rounded_full()
            .bg(color.opacity(if on_dark { 0.90 } else { 0.82 })),
    );
    // 匀速进度线：叠在条上，上下各探出 2px，不切条；位置 = 剩余时间 ÷ 窗口时长。
    if let Some(time) = time_line_percent(window, now_secs) {
        let line_x = clamp_percent(time) as f32 / 100.0;
        meter = meter.child(
            view()
                .test_id(format!("acct-pace-{key}").as_str())
                .absolute()
                .left(relative(line_x))
                .ml(px(-PACE_LINE_WIDTH / 2.0))
                .top(px(-PACE_LINE_OVERHANG))
                .w(px(PACE_LINE_WIDTH))
                .h(px(METER_HEIGHT + PACE_LINE_OVERHANG * 2.0))
                .rounded_full()
                .bg(if on_dark {
                    rgb(0xffffff).to_hsla()
                } else {
                    Token::Fg.color(mode)
                }),
        );
    }

    view()
        .test_id(format!("acct-window-{key}").as_str())
        .flex()
        .flex_col()
        .gap(px(3.0))
        .w_full()
        .child(top)
        .child(meter)
        .when(window.disabled, |el| el.opacity(0.45))
        .into_element()
}

/// 条的色：按剩余率从健康到告急（Kit 的 `meter_tone`）。
pub(crate) fn meter_tone(window: &crate::pages::accounts::types::UsageWindow) -> Token {
    use crate::pages::accounts::logic::{RemainingTone, remaining_tone};
    match remaining_tone(window.remaining_percent) {
        RemainingTone::Ok => Token::Ok,
        RemainingTone::Warn => Token::Warn,
        RemainingTone::Amber => Token::Amber,
        RemainingTone::Danger => Token::Danger,
    }
}

/// 到点就整页重画的分钟时钟：牌上的倒计时按墙钟分界走，不用真的去取一次额度。
/// 任务挂在页面的生命周期下（在页面里 spawn），页面没了任务也没了。
pub(crate) fn minute_clock<P: 'static>(cx: &crate::page::Cx<P>) -> Spawned<()> {
    cx.spawn_with(|_cx| async move {
        loop {
            let now_ms = chrono::Utc::now().timestamp_millis();
            let delay = 60_000 - now_ms.rem_euclid(60_000);
            timer(std::time::Duration::from_millis(delay as u64)).await;
            _cx.notify();
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::accounts::types::UsageWindow;

    /// `resets_at` 在 `now`，窗口 key 是 5 小时周期词。
    fn window(remaining_percent: f64, resets_at: i64) -> UsageWindow {
        UsageWindow {
            key: "5h".into(),
            label: String::new(),
            remaining_percent,
            used: None,
            total: None,
            unit: crate::pages::accounts::types::UsageUnit::Percent,
            resets_at: Some(resets_at),
            starts_at: None,
            expiring: false,
            disabled: false,
        }
    }

    /// 匀速线随剩余时间左移：满窗在右端（位置 1.0），走过一半到中点。
    #[test]
    fn the_pace_line_travels_left_as_time_passes() {
        use crate::pages::accounts::window_pace::time_line_percent;
        let resets = 2_000_000;
        let span = 5 * 3600;
        let w = window(80.0, resets);
        let fresh = time_line_percent(&w, resets - span).expect("a pace line");
        let half = time_line_percent(&w, resets - span / 2).expect("a pace line");
        // 位置 0..=100，100 是右端：满窗剩余在右端，走过一半到中点。
        assert!((fresh - 100.0).abs() < 1e-6, "fresh window starts at the right");
        assert!((half - 50.0).abs() < 1e-6, "half the window is the middle");
    }

    /// 窗口重置后回到右端重新走：`now` 越过上一轮的 `resets_at`，线按下一轮算。
    #[test]
    fn a_reset_window_walks_again_from_the_right() {
        use crate::pages::accounts::window_pace::time_line_percent;
        let resets = 2_000_000;
        let span = 5 * 3600;
        let w = window(80.0, resets);
        // 重置那一刻（now == resets_at）就已经按下一轮算：线回到右端重新走。
        let at_reset = time_line_percent(&w, resets).expect("a pace line");
        assert!(
            (at_reset - 100.0).abs() < 1e-6,
            "reset walks again from the right, got {at_reset}"
        );
        // 重置前一瞬：上一轮的尾端，线已走到最左。
        let before = time_line_percent(&w, resets - 1).expect("a pace line");
        assert!(before < 0.01, "expired cycle reads the far left, got {before}");
        let _ = span;
    }

    /// 没带 `resets_at` 的窗口没有匀速线（只有一条光杆进度条）。
    #[test]
    fn a_window_without_a_reset_has_no_pace_line() {
        use crate::pages::accounts::window_pace::time_line_percent;
        let mut w = window(50.0, 2_000_000);
        w.resets_at = None;
        assert!(time_line_percent(&w, 2_000_000).is_none());
    }

    /// 到期作废的窗口牌上是到期日（时钟图标），过期后写「已过期」。
    #[test]
    fn an_expiring_window_reads_the_expiry_stamp() {
        use crate::i18n::Locale;
        use crate::pages::accounts::window_pace::{is_expiring, plate_text};
        let mut w = window(50.0, 2_000_000);
        w.expiring = true;
        assert!(is_expiring(&w));
        assert!(plate_text(Locale::ZhCn, &w, 2_000_000 - 60).is_some());
        // 到了时刻：牌写「已过期」，且匀速线不再走（窗口不再重来）。
        assert!(plate_text(Locale::ZhCn, &w, 2_000_000 + 1).is_some());
        use crate::pages::accounts::window_pace::time_line_percent;
        assert!(time_line_percent(&w, 2_000_000 + 1).is_none());
    }

    /// 条的色按剩余率从健康到告急。
    #[test]
    fn tone_follows_the_remaining_percent() {
        assert_eq!(meter_tone(&window(90.0, 0)), Token::Ok);
        assert_eq!(meter_tone(&window(50.0, 0)), Token::Warn);
        assert_eq!(meter_tone(&window(20.0, 0)), Token::Amber);
        assert_eq!(meter_tone(&window(5.0, 0)), Token::Danger);
    }
}
