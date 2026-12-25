//! 监控读数卡片：统计四格、时间序列柱图、工具明细行、失败历史行；以及监控页签的
//! 20 秒刷新循环（nsh 用代数门，nsh 的任务不随句柄 drop 取消）。

use nsh_core::prelude::*;

use super::super::{
    mcp_strings::ms,
    state_filters::McpTab,
    types::{McpActivity, McpFailure, McpServerActivity},
    view::{McpPage, PageCx},
};
use crate::{
    chrome,
    pages::mcp::{
        actions,
        calls_format::{
            CALLS_REFRESH_MS, SERIES_H, bucket_label, delta_text, rate_text, relative_label,
        },
    },
    theme::{MONO_FONT, Token},
};

impl McpPage {
    /// 监控页签在不在前台：不在就停刷新循环，在就把缺的读数补上（Kit 的
    /// `ensure_monitor` / `refresh_monitor`）。
    pub(in crate::pages::mcp) fn ensure_monitor(&mut self, cx: &PageCx) {
        let jobs = self.state.calls.ensure_jobs();
        if self.state.tab == McpTab::Calls && jobs.refresh_calls {
            actions::refresh_calls(self, cx);
        }
        if jobs.refresh_router {
            self.refresh_router_status(cx);
        }
        cx.notify();
    }

    /// 页面在前台且停在监控页签时跑一条 20 秒一轮的刷新循环；离开就升代数把旧循环
    /// 过期掉（Kit 的 `calls_timer`）。
    pub(in crate::pages::mcp) fn sync_calls_timer(&mut self, cx: &PageCx) {
        let needed = self.page_active && self.state.tab == McpTab::Calls;
        if !needed {
            self.calls_timer_epoch = self.calls_timer_epoch.wrapping_add(1);
            self.calls_timer_running = false;
            return;
        }
        if self.calls_timer_running {
            return;
        }
        self.calls_timer_running = true;
        let epoch = self.calls_timer_epoch;
        cx.spawn_with(move |cx| async move {
            loop {
                timer(std::time::Duration::from_millis(CALLS_REFRESH_MS)).await;
                let stale = cx.update(|page| {
                    page.calls_timer_epoch != epoch || !page.calls_timer_running
                });
                if stale {
                    return;
                }
                cx.with(McpPage::refresh_monitor);
                cx.notify();
            }
        });
    }

    fn refresh_monitor(&mut self, cx: &PageCx) {
        if !self.state.calls.activity_loading {
            actions::refresh_calls(self, cx);
        }
        self.refresh_router_status(cx);
        cx.notify();
    }
}

/// 统计四格：调用数、失败数（带比率与增量）、p50、p95。
pub(super) fn stats(page: &McpPage, a: &McpActivity) -> AnyElement {
    let loc = page.locale;
    let mode = crate::theme::mode().get();
    let items = [
        (
            "calls",
            "callsStatCalls",
            a.calls.to_string(),
            format!(
                "{} {}",
                ms(loc, "callsDeltaPrefix"),
                delta_text(loc, a.calls, a.prev_calls)
            ),
        ),
        (
            "failed",
            "callsStatFailed",
            a.failed.to_string(),
            format!(
                "{} {} · {}",
                ms(loc, "callsRateSuffix"),
                rate_text(a.failed, a.calls),
                delta_text(loc, a.failed, a.prev_failed)
            ),
        ),
        (
            "p50",
            "callsStatP50",
            format!("{}ms", a.p50_ms),
            ms(loc, "callsP50Hint"),
        ),
        (
            "p95",
            "callsStatP95",
            format!("{}ms", a.p95_ms),
            ms(loc, "callsP95Hint"),
        ),
    ];
    view()
        .flex()
        .gap(px(10.))
        .children(items.into_iter().map(|(id, label, value, sub)| {
            let danger = id == "failed" && a.failed > 0.;
            let tone = if danger { Token::DangerFg } else { Token::Fg };
            view()
                .test_id(&format!("mcp-calls-stat-{id}"))
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .p(px(14.))
                .rounded(px(14.))
                .border_1()
                .border_color(Token::Border.color(mode))
                .bg(Token::Card.color(mode))
                .text_color(Token::FgMuted.color(mode))
                .text_size(px(10.))
                .line_height(px(12.))
                .child(view().font_weight(FontWeight::MEDIUM).child(text(ms(loc, label))))
                .child(
                    view()
                        .font_family(MONO_FONT)
                        .text_size(px(21.))
                        .line_height(px(25.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tone.color(mode))
                        .child(text(value).truncate()),
                )
                .child(
                    view()
                        .text_size(px(10.))
                        .text_color(if danger { tone } else { Token::FgFaint }.color(mode))
                        .child(text(sub).truncate()),
                )
                .into_element()
        }))
        .into_element()
}

/// 展开的服务行下面的工具明细。
pub(super) fn tool_rows(page: &McpPage, server: &McpServerActivity) -> AnyElement {
    let mode = crate::theme::mode().get();
    let mut root = view()
        .flex()
        .flex_col()
        .pl(px(28.))
        .gap(px(5.))
        .text_size(px(10.))
        .text_color(Token::FgMuted.color(mode));
    if server.tools.is_empty() {
        root = root.child(text(ms(page.locale, "callsToolsEmpty")));
    }
    for tool in &server.tools {
        let row = view()
            .test_id(&format!("mcp-calls-tool-{}-{}", server.name, tool.name))
            .flex()
            .items_center()
            .h(px(26.))
            .px(px(6.))
            .gap(px(8.))
            .child(
                view()
                    .min_w(px(0.))
                    .text_color(Token::Fg.color(mode))
                    .child(text(tool.name.clone()).truncate()),
            )
            .child(text(format!(
                "{} {}",
                tool.calls,
                ms(page.locale, "callsCallsSuffix")
            )))
            .children((tool.failed > 0.).then(|| {
                view()
                    .text_color(Token::Danger.color(mode))
                    .child(text(format!(
                        "{} {}",
                        tool.failed,
                        ms(page.locale, "callsFailedSuffix")
                    )))
                    .into_element()
            }))
            .child(view().flex_1())
            .children(tool.last_error.clone().filter(|error| !error.is_empty()).map(
                |error| {
                    view()
                        .test_id(&format!(
                            "mcp-calls-tool-error-{}-{}",
                            server.name, tool.name
                        ))
                        .min_w(px(0.))
                        .text_color(Token::DangerFg.color(mode))
                        .tooltip(chrome::tip(error.clone()))
                        .child(text(error).truncate())
                        .into_element()
                },
            ))
            .child(text(format!("P95 {:.0}ms", tool.p95_ms)));
        root = root.child(row);
    }
    root.into_element()
}

/// 失败分组展开后的最近调用历史。
pub(super) fn failure_rows(
    page: &McpPage,
    index: usize,
    failure: &McpFailure,
    now: f64,
) -> AnyElement {
    let mode = crate::theme::mode().get();
    view()
        .test_id(&format!("mcp-calls-history-{index}"))
        .flex()
        .flex_col()
        .gap(px(2.))
        .pl(px(24.))
        .pb(px(6.))
        .text_size(px(10.))
        .line_height(px(13.))
        .text_color(Token::FgFaint.color(mode))
        .child(view().py(px(2.)).child(text(ms(page.locale, "callsRecentCalls"))))
        .children(failure.calls.iter().map(|point| {
            view()
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(22.))
                .px(px(6.))
                .text_color(Token::FgMuted.color(mode))
                .child(text(relative_label(page.locale, point.at_ms, now)))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.))
                        .child(text(if point.agent.is_empty() {
                            "—".to_owned()
                        } else {
                            point.agent.clone()
                        })
                        .truncate()),
                )
                .child(text(format!("{:.0}ms", point.duration_ms)))
        }))
        .into_element()
}

/// 时间序列柱图（成功叠失败）。
pub(super) fn series_chart(page: &McpPage, activity: &McpActivity) -> AnyElement {
    let (m, l) = (crate::theme::mode().get(), page.locale);
    let stamp = |time: Option<&f64>| {
        bucket_label(time.copied().unwrap_or_default(), &activity.bucket)
    };
    let legend = |tone: Token, key: &str| {
        view()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(view().size(px(6.)).rounded_full().bg(tone.color(m)))
            .child(text(ms(l, key)))
    };
    let mut header = view()
        .flex()
        .items_center()
        .gap(px(10.))
        .line_height(px(14.))
        .child(crate::icons::icon("activity", 14., Token::Accent.color(m)))
        .child(
            view()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::Fg.color(m))
                .child(text(ms(l, "callsSeriesTitle"))),
        )
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(legend(Token::Accent, "callsLegendOk"))
                .child(legend(Token::Danger, "callsLegendFailed")),
        )
        .child(view().flex_1());
    if !activity.starts_ms.is_empty() {
        header = header.child(
            view()
                .text_color(Token::FgFaint.color(m))
                .font_family(MONO_FONT)
                .child(text(format!(
                    "{} → {}",
                    stamp(activity.starts_ms.first()),
                    stamp(activity.starts_ms.last())
                ))),
        );
    }
    let panel = view()
        .test_id("mcp-calls-series")
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(14.))
        .rounded(px(14.))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
        .text_size(px(10.))
        .text_color(Token::FgMuted.color(m))
        .child(header);
    if activity.series.is_empty() {
        return panel.child(text(ms(l, "callsSeriesEmpty"))).into_element();
    }
    let peak = activity.series.iter().copied().fold(1_f64, f64::max);
    let height = |n: f64, min: f32| {
        if n > 0. {
            ((n / peak) as f32 * SERIES_H).round().max(min)
        } else {
            0.
        }
    };
    let chart = view().flex().gap(px(3.)).h(px(SERIES_H)).w_full().children(
        activity
            .series
            .iter()
            .enumerate()
            .map(|(index, &count)| {
                let failed = activity
                    .failed_series
                    .get(index)
                    .copied()
                    .unwrap_or_default()
                    .clamp(0., count.max(0.));
                let mut tip = format!(
                    "{} · {count} {}",
                    stamp(activity.starts_ms.get(index)),
                    ms(l, "callsCallsSuffix")
                );
                if failed > 0. {
                    tip.push_str(&format!(" ({failed} {})", ms(l, "callsFailedSuffix")));
                }
                view()
                    .test_id(&format!("mcp-calls-bucket-{index}"))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.))
                    .h_full()
                    .justify_end()
                    .tooltip(chrome::tip(tip))
                    .child(
                        view()
                            .test_id(&format!("mcp-calls-bar-{index}"))
                            .flex()
                            .flex_col()
                            .justify_end()
                            .h(px(height(count, 4.)))
                            .rounded(px(3.))
                            .overflow_hidden()
                            .bg(Token::Accent.color(m))
                            .child(
                                view()
                                    .test_id(&format!("mcp-calls-failed-{index}"))
                                    .h(px(height(failed, 2.)))
                                    .bg(Token::Danger.color(m)),
                            ),
                    )
                    .into_element()
            }),
    );
    panel
        .child(chart)
        .child(view().h(px(1.)).bg(Token::BorderSoft.color(m)))
        .into_element()
    }
