//! 网络分区的诊断入口、等待状态与逐项报告。
use super::*;
use crate::pages::settings::{
    actions,
    network_doctor_state::{HostCheckDto, check_tone, recommendation_key, summary_badge},
};

impl SettingsPage {
    pub(super) fn doctor_action(&self, cx: &Context<Self>) -> Div {
        let m = self.mode;
        div()
            .children(self.setting_anchor("settings.networkDoctor"))
            .flex()
            .justify_end()
            .mb(px(-4.))
            .child(
                div()
                    .id("doctor-run")
                    .role(Role::Button)
                    .aria_label(st(self.locale, "settings.networkDoctorRun"))
                    .when(!self.state.doctor_diagnosing, |s| {
                        crate::toolbar::keyboard_target(s, m)
                    })
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(11.))
                    .h(px(30.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(Token::AccentSoftEdge.color(m))
                    .bg(Token::AccentSoft.color(m))
                    .text_color(Token::AccentFg.color(m))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(crate::icons::icon(
                        "activity",
                        13.,
                        Token::AccentFg.color(m),
                    ))
                    .child(st(self.locale, "settings.networkDoctorRun"))
                    .when(self.state.doctor_diagnosing, |el| el.opacity(0.6))
                    .when(!self.state.doctor_diagnosing, |el| {
                        el.cursor_pointer()
                            .hover(move |s| s.border_color(Token::Accent.color(m)))
                            .on_click(cx.listener(|page, _, _, cx| {
                                actions::run_doctor(page, cx);
                                cx.notify();
                            }))
                    })
                    .test_support()
                    .a11y_disabled(self.state.doctor_diagnosing),
            )
    }

    fn doctor_check(&self, check: &HostCheckDto, index: usize, cx: &App) -> AnyElement {
        let m = self.mode;
        let (icon, tone) = match check.status.as_str() {
            "ok" => ("checkCircle", Token::Ok),
            "fail" => ("xCircle", Token::Danger),
            _ => ("circleAlert", Token::FgMuted),
        };
        let badge = check_tone(check);
        let mut label = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .gap(px(2.))
            .text_size(px(12.))
            .line_height(px(15.))
            .font_weight(FontWeight::MEDIUM)
            .child(check.label.clone());
        let detail = check.detail.as_ref().filter(|s| !s.is_empty());
        if !check.url.is_empty() || detail.is_some() {
            let mut line = div()
                .flex()
                .items_center()
                .gap(px(8.))
                .min_w(px(0.))
                .text_size(px(11.))
                .line_height(px(13.))
                .font_weight(FontWeight::NORMAL)
                .text_color(Token::FgMuted.color(m))
                .font_family(
                    gpui_kit::component::Theme::global(cx)
                        .mono_font_family
                        .clone(),
                );
            for (key, text) in [("url", Some(&check.url)), ("detail", detail)] {
                if let Some(value) = text.filter(|v| !v.is_empty()) {
                    line = line.child(
                        div()
                            .id(format!("doctor-{key}-{index}"))
                            .min_w(px(0.))
                            .truncate()
                            .when(key == "detail" && check.status == "fail", |s| {
                                s.text_color(Token::DangerFg.color(m))
                            })
                            .tooltip(crate::chrome::tip(value.clone()))
                            .child(value.clone())
                            .test_support(),
                    );
                }
            }
            label = label.child(line);
        }
        div()
            .id(format!("doctor-check-{index}"))
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(18.))
            .py(px(11.))
            .when(index > 0, |s| {
                s.border_t_1().border_color(Token::BorderSoft.color(m))
            })
            .child(crate::icons::icon(icon, 15., tone.color(m)))
            .child(label)
            .child(self.status_pill(badge.tone, badge.label, None, true, cx))
            .test_support()
            .into_any_element()
    }

    pub(super) fn doctor_panel(&self, cx: &Context<Self>) -> AnyElement {
        let (m, l) = (self.mode, self.locale);
        let report = self.state.doctor_diagnosis.as_ref();
        let error = self.state.doctor_error.as_deref();
        let mut header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(18.))
            .py(px(11.))
            .rounded_tl(px(15.))
            .rounded_tr(px(15.))
            .border_b_1()
            .border_color(Token::BorderSoft.color(m))
            .bg(Token::Well.color(m))
            .text_size(px(12.))
            .line_height(px(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(crate::icons::icon("activity", 14., Token::Accent.color(m)))
            .child(st(l, "settings.networkDoctor"));
        if !self.state.doctor_diagnosing {
            let summary = summary_badge(
                l,
                error,
                report.map(|r| r.checks.as_slice()).unwrap_or_default(),
            );
            header = header
                .child(
                    self.status_pill(
                        summary.tone,
                        summary.text,
                        Some(summary.icon),
                        summary.mono,
                        cx,
                    )
                    .id("doctor-summary")
                    .test_support(),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .id("doctor-dismiss")
                        .role(Role::Button)
                        .aria_label(st(l, "common.close"))
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(move |s| s.bg(Token::AccentSoft.color(m)))
                        .size(px(24.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(move |s| s.bg(Token::PanelHover.color(m)))
                        .tooltip(crate::chrome::tip(st(l, "common.close")))
                        .child(crate::icons::icon("x", 13., Token::FgMuted.color(m)))
                        .on_click(cx.listener(|page, _, _, cx| {
                            actions::dismiss_doctor(page);
                            cx.notify();
                        }))
                        .test_support(),
                );
        }
        let mut root = div()
            .id("doctor-report")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .rounded(px(16.))
            .border_1()
            .border_color(Token::Border.color(m))
            .bg(Token::Card.color(m))
            .overflow_hidden()
            .text_size(px(11.))
            .line_height(px(18.))
            .child(header);
        if self.state.doctor_diagnosing && report.is_none() && error.is_none() {
            root = root.child(
                div()
                    .id("doctor-wait")
                    .flex()
                    .gap(px(10.))
                    .px(px(18.))
                    .py(px(14.))
                    .child(crate::icons::spin(
                        "doctor-loading".into(),
                        "loader",
                        14.,
                        Token::Accent.color(m),
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap(px(4.))
                            .text_color(Token::FgMuted.color(m))
                            .child(st(l, "settings.networkDoctorHint"))
                            .when(self.state.doctor_slow, |s| {
                                s.child(
                                    div()
                                        .id("doctor-slow")
                                        .child(st(l, "wait.takingLonger"))
                                        .test_support(),
                                )
                            }),
                    )
                    .test_support(),
            );
        }
        if let Some(message) = error {
            root = root.child(
                div()
                    .id("doctor-error")
                    .mx(px(18.))
                    .my(px(12.))
                    .px(px(12.))
                    .py(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(Token::DangerBorder.color(m))
                    .bg(Token::DangerBg.color(m))
                    .text_color(Token::DangerFg.color(m))
                    .child(crate::icons::icon("xCircle", 14., Token::Danger.color(m)))
                    .child(div().flex_1().min_w(px(0.)).child(message.to_owned()))
                    .test_support(),
            );
        }
        if let Some(report) = report {
            root = root.child(
                div()
                    .id("doctor-calls")
                    .flex()
                    .flex_col()
                    .children(
                        report
                            .checks
                            .iter()
                            .enumerate()
                            .map(|(i, c)| self.doctor_check(c, i, cx)),
                    )
                    .test_support(),
            );
            if !report.recommendations.is_empty() {
                root = root.child(
                    div()
                        .id("doctor-suggestions")
                        .mx(px(18.))
                        .mb(px(14.))
                        .mt(px(if report.checks.is_empty() { 12. } else { 6. }))
                        .px(px(12.))
                        .py(px(10.))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(Token::WarnBorder.color(m))
                        .bg(Token::WarnBg.color(m))
                        .text_color(Token::FgMuted.color(m))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .line_height(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(Token::Warn.color(m))
                                .child(crate::icons::icon(
                                    "alertTriangle",
                                    13.,
                                    Token::Warn.color(m),
                                ))
                                .child(st(l, "settings.networkDoctorRecommendations")),
                        )
                        .children(report.recommendations.iter().map(|rec| {
                            div().child(format!("• {}", st(l, &recommendation_key(rec))))
                        }))
                        .test_support(),
                );
            }
        }
        root.test_support().into_any_element()
    }
}
