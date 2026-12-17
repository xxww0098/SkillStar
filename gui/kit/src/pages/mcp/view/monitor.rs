use super::*;
use crate::pages::mcp::{
    actions,
    calls_format::{CALLS_REFRESH_MS, delta_text, rate_text, relative_label},
    types::{McpActivity, McpFailure, McpServerActivity},
};

impl McpPage {
    pub(crate) fn set_page_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.page_active = active;
        self.sync_calls_timer(cx);
        if active {
            self.ensure_monitor(cx);
        }
    }

    pub(in crate::pages::mcp) fn ensure_monitor(&mut self, cx: &mut Context<Self>) {
        let jobs = self.state.calls.ensure_jobs();
        if self.state.tab == McpTab::Calls && jobs.refresh_calls {
            actions::refresh_calls(self, cx);
        }
        if jobs.refresh_router {
            self.refresh_router_status(cx);
        }
        cx.notify();
    }

    pub(in crate::pages::mcp) fn sync_calls_timer(&mut self, cx: &mut Context<Self>) {
        if !self.page_active || self.state.tab != McpTab::Calls {
            self.calls_timer = None;
        } else if self.calls_timer.is_none() {
            self.calls_timer = Some(cx.spawn(async move |page, cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(CALLS_REFRESH_MS))
                        .await;
                    if page
                        .update(cx, |page, cx| page.refresh_monitor(cx))
                        .is_err()
                    {
                        break;
                    }
                }
            }));
        }
    }

    fn refresh_monitor(&mut self, cx: &mut Context<Self>) {
        if !self.state.calls.activity_loading {
            actions::refresh_calls(self, cx);
        }
        self.refresh_router_status(cx);
        cx.notify();
    }

    pub(in crate::pages::mcp) fn schedule_router_settle(&mut self, cx: &mut Context<Self>) {
        self.router_settle = self.state.calls.take_router_settle().map(|delay| {
            cx.spawn(async move |page, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(delay))
                    .await;
                // 页面关闭后跳过延时复查。
                page.update(cx, |page, cx| {
                    page.refresh_router_status(cx);
                    cx.notify();
                })
                .ok();
            })
        });
    }

    pub(super) fn stats(&self, a: &McpActivity, cx: &App) -> AnyElement {
        let loc = self.locale;
        let mode = self.mode;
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
        div()
            .flex()
            .gap(px(10.))
            .children(items.into_iter().map(|(id, label, value, sub)| {
                let tone = if id == "failed" && a.failed > 0. {
                    Token::DangerFg
                } else {
                    Token::Fg
                };
                div()
                    .id(format!("mcp-calls-stat-{id}"))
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
                    .child(div().font_weight(FontWeight::MEDIUM).child(ms(loc, label)))
                    .child(
                        div()
                            .font_family(
                                gpui_kit::component::Theme::global(cx)
                                    .mono_font_family
                                    .clone(),
                            )
                            .text_size(px(21.))
                            .truncate()
                            .line_height(px(25.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tone.color(mode))
                            .child(value),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(10.))
                            .text_color(
                                if tone == Token::DangerFg {
                                    tone
                                } else {
                                    Token::FgFaint
                                }
                                .color(mode),
                            )
                            .child(sub),
                    )
                    .test_support()
            }))
            .into_any_element()
    }

    pub(super) fn tool_rows(&self, server: &McpServerActivity) -> AnyElement {
        let mut root = div()
            .flex()
            .flex_col()
            .pl(px(28.))
            .gap(px(5.))
            .text_size(px(10.))
            .text_color(Token::FgMuted.color(self.mode));
        if server.tools.is_empty() {
            root = root.child(ms(self.locale, "callsToolsEmpty"));
        }
        for tool in &server.tools {
            root =
                root.child(
                    div()
                        .id(format!("mcp-calls-tool-{}-{}", server.name, tool.name))
                        .flex()
                        .items_center()
                        .h(px(26.))
                        .px(px(6.))
                        .gap(px(8.))
                        .child(
                            div()
                                .min_w(px(0.))
                                .truncate()
                                .text_color(Token::Fg.color(self.mode))
                                .child(tool.name.clone()),
                        )
                        .child(format!(
                            "{} {}",
                            tool.calls,
                            ms(self.locale, "callsCallsSuffix")
                        ))
                        .when(tool.failed > 0., |row| {
                            row.child(div().text_color(Token::Danger.color(self.mode)).child(
                                format!("{} {}", tool.failed, ms(self.locale, "callsFailedSuffix")),
                            ))
                        })
                        .child(div().flex_1())
                        .when_some(
                            tool.last_error.clone().filter(|error| !error.is_empty()),
                            |row, error| {
                                row.child(
                                    div()
                                        .id(format!(
                                            "mcp-calls-tool-error-{}-{}",
                                            server.name, tool.name
                                        ))
                                        .min_w(px(0.))
                                        .truncate()
                                        .text_color(Token::DangerFg.color(self.mode))
                                        .tooltip(crate::chrome::tip(error.clone()))
                                        .child(error)
                                        .test_support(),
                                )
                            },
                        )
                        .child(format!("P95 {:.0}ms", tool.p95_ms))
                        .test_support(),
                );
        }
        root.into_any_element()
    }

    pub(super) fn failure_rows(&self, index: usize, failure: &McpFailure, now: f64) -> AnyElement {
        div()
            .id(format!("mcp-calls-history-{index}"))
            .flex()
            .flex_col()
            .gap(px(2.))
            .pl(px(24.))
            .pb(px(6.))
            .text_size(px(10.))
            .line_height(px(13.))
            .text_color(Token::FgFaint.color(self.mode))
            .child(div().py(px(2.)).child(ms(self.locale, "callsRecentCalls")))
            .children(failure.calls.iter().map(|point| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(22.))
                    .px(px(6.))
                    .text_color(Token::FgMuted.color(self.mode))
                    .child(relative_label(self.locale, point.at_ms, now))
                    .child(div().flex_1().min_w(px(0.)).truncate().child(
                        if point.agent.is_empty() {
                            "—".to_owned()
                        } else {
                            point.agent.clone()
                        },
                    ))
                    .child(format!("{:.0}ms", point.duration_ms))
            }))
            .test_support()
            .into_any_element()
    }
}

impl McpPage {
    pub(super) fn series_chart(&self, activity: &McpActivity, cx: &App) -> AnyElement {
        use crate::pages::mcp::calls_format::{SERIES_H, bucket_label};
        let (m, l) = (self.mode, self.locale);
        let stamp =
            |time: Option<&f64>| bucket_label(time.copied().unwrap_or_default(), &activity.bucket);
        let legend = |tone: Token, key: &str| {
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(div().size(px(6.)).rounded_full().bg(tone.color(m)))
                .child(ms(l, key))
        };
        let panel = div()
            .id("mcp-calls-series")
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
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .line_height(px(14.))
                    .child(crate::icons::icon("activity", 14., Token::Accent.color(m)))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Token::Fg.color(m))
                            .child(ms(l, "callsSeriesTitle")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(legend(Token::Accent, "callsLegendOk"))
                            .child(legend(Token::Danger, "callsLegendFailed")),
                    )
                    .child(div().flex_1())
                    .when(!activity.starts_ms.is_empty(), |row| {
                        row.child(
                            div()
                                .text_color(Token::FgFaint.color(m))
                                .font_family(
                                    gpui_kit::component::Theme::global(cx)
                                        .mono_font_family
                                        .clone(),
                                )
                                .child(format!(
                                    "{} → {}",
                                    stamp(activity.starts_ms.first()),
                                    stamp(activity.starts_ms.last())
                                )),
                        )
                    }),
            );
        if activity.series.is_empty() {
            return panel
                .child(ms(l, "callsSeriesEmpty"))
                .test_support()
                .into_any_element();
        }
        let peak = activity.series.iter().copied().fold(1_f64, f64::max);
        let height = |n: f64, min: f32| {
            if n > 0. {
                ((n / peak) as f32 * SERIES_H).round().max(min)
            } else {
                0.
            }
        };
        let chart = div().flex().gap(px(3.)).h(px(SERIES_H)).w_full().children(
            activity.series.iter().enumerate().map(|(index, &count)| {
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
                div()
                    .id(format!("mcp-calls-bucket-{index}"))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.))
                    .h_full()
                    .justify_end()
                    .tooltip(crate::chrome::tip(tip))
                    .child(
                        div()
                            .id(format!("mcp-calls-bar-{index}"))
                            .flex()
                            .flex_col()
                            .justify_end()
                            .h(px(height(count, 4.)))
                            .rounded(px(3.))
                            .overflow_hidden()
                            .bg(Token::Accent.color(m))
                            .child(
                                div()
                                    .id(format!("mcp-calls-failed-{index}"))
                                    .h(px(height(failed, 2.)))
                                    .bg(Token::Danger.color(m))
                                    .test_support(),
                            )
                            .test_support(),
                    )
                    .test_support()
            }),
        );
        panel
            .child(chart)
            .child(div().h(px(1.)).bg(Token::BorderSoft.color(m)))
            .test_support()
            .into_any_element()
    }
}
