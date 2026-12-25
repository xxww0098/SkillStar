//! 网络分区的诊断入口、等待状态与逐项报告。

use nsh_core::prelude::*;

use crate::pages::settings::network_doctor_state::{
    HostCheckDto, check_tone, recommendation_key, summary_badge,
};
use crate::pages::settings::parts::MONO_FONT;
use crate::pages::settings::settings_strings::st;
use crate::pages::settings::view::{PageCx, SettingsPage, controls};
use crate::theme::Token;

use super::actions;

fn mode() -> crate::theme::ThemeMode {
    crate::theme::mode().get()
}

pub(super) fn doctor_action(page: &SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let anchor = page.anchor_for("settings.networkDoctor");
    let busy = page.state.doctor_diagnosing;
    let mut run = view()
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(11.0))
        .h(px(30.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(Token::AccentSoftEdge.color(m))
        .bg(Token::AccentSoft.color(m))
        .text_color(Token::AccentFg.color(m))
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(crate::icons::icon("activity", 13.0, Token::AccentFg.color(m)))
        .child(text(st(page.locale, "settings.networkDoctorRun")));
    if busy {
        run = run.opacity(0.6);
    }
    run = run
        .test_id("doctor-run")
        .role(AccessibilityRole::Button)
        .label(st(page.locale, "settings.networkDoctorRun").to_owned())
        .accessibility_state(AccessibilityState {
            disabled: busy,
            ..AccessibilityState::default()
        });
    if !busy {
        run = run
            .cursor_pointer()
            .hover(move |s| s.border_color(Token::Accent.color(m)))
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                actions::run_doctor(page, cx);
                cx.notify();
            }));
    }
    let run = run.children(anchor.into_iter().collect::<Vec<_>>());
    view()
        .flex()
        .justify_end()
        .child(run)
        .into_element()
}

fn doctor_check(check: &HostCheckDto, index: usize) -> AnyElement {
    let m = mode();
    let (icon, tone) = match check.status.as_str() {
        "ok" => ("checkCircle", Token::Ok),
        "fail" => ("xCircle", Token::Danger),
        _ => ("circleAlert", Token::FgMuted),
    };
    let badge = check_tone(check);
    let mut label = view()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.0))
        .gap(px(2.0))
        .text_size(px(12.0))
        .line_height(px(15.0))
        .font_weight(FontWeight::MEDIUM)
        .child(text(check.label.clone()));
    let detail = check.detail.as_ref().filter(|s| !s.is_empty());
    if !check.url.is_empty() || detail.is_some() {
        let mut line = view()
            .flex()
            .items_center()
            .gap(px(8.0))
            .min_w(px(0.0))
            .text_size(px(11.0))
            .line_height(px(13.0))
            .font_weight(FontWeight::NORMAL)
            .text_color(Token::FgMuted.color(m))
            .font_family(MONO_FONT);
        for (key, value) in [("url", Some(&check.url)), ("detail", detail)] {
            if let Some(value) = value.filter(|v| !v.is_empty()) {
                let mut cell = view()
                    .test_id(&format!("doctor-{key}-{index}"))
                    .min_w(px(0.0))
                    .label(value.clone())
                    .tooltip(crate::chrome::tip(value.clone()))
                    .child(text(value.clone()).truncate());
                if key == "detail" && check.status == "fail" {
                    cell = cell.text_color(Token::DangerFg.color(m));
                }
                line = line.child(cell);
            }
        }
        label = label.child(line);
    }
    let mut row = view()
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(18.0))
        .py(px(11.0))
        .child(crate::icons::icon(icon, 15.0, tone.color(m)))
        .child(label)
        .child(controls::status_pill(m, badge.tone, badge.label, None, true));
    if index > 0 {
        row = row
            .border_t_1()
            .border_color(Token::BorderSoft.color(m));
    }
    row.test_id(&format!("doctor-check-{index}")).into_element()
}

pub(super) fn doctor_panel(page: &SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let l = page.locale;
    let report = page.state.doctor_diagnosis.as_ref();
    let error = page.state.doctor_error.as_deref();
    let mut header = view()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(18.0))
        .py(px(11.0))
        .rounded_tl(px(15.0))
        .rounded_tr(px(15.0))
        .border_b_1()
        .border_color(Token::BorderSoft.color(m))
        .bg(Token::Well.color(m))
        .text_size(px(12.0))
        .line_height(px(15.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(crate::icons::icon("activity", 14.0, Token::Accent.color(m)))
        .child(text(st(l, "settings.networkDoctor")));
    if !page.state.doctor_diagnosing {
        let summary = summary_badge(
            l,
            error,
            report.map(|r| r.checks.as_slice()).unwrap_or_default(),
        );
        header = header
            .child(
                controls::status_pill(m, summary.tone, summary.text, Some(summary.icon), summary.mono)
                    .test_id("doctor-summary"),
            )
            .child(view().flex_1())
            .child(
                crate::toolbar::keyboard_target(view().test_id("doctor-dismiss"), m)
                    .role(AccessibilityRole::Button)
                    .label(st(l, "common.close").to_owned())
                    .size(px(24.0))
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(move |s| s.bg(Token::PanelHover.color(m)))
                    .tooltip(crate::chrome::tip(st(l, "common.close")))
                    .child(crate::icons::icon("x", 13.0, Token::FgMuted.color(m)))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        actions::dismiss_doctor(page);
                        cx.notify();
                    })),
            );
    }
    let mut root = view()
        .test_id("doctor-report")
        .flex()
        .flex_col()
        .flex_shrink_0()
        .rounded(px(16.0))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
        .overflow_hidden()
        .text_size(px(11.0))
        .line_height(px(18.0))
        .child(header);
    if page.state.doctor_diagnosing && report.is_none() && error.is_none() {
        let mut wait = view()
            .flex()
            .gap(px(10.0))
            .px(px(18.0))
            .py(px(14.0))
            .child(crate::icons::spin(
                "doctor-loading".into(),
                "loader",
                14.0,
                Token::Accent.color(m),
            ))
            .child(
                view()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(px(4.0))
                    .text_color(Token::FgMuted.color(m))
                    .child(text(st(l, "settings.networkDoctorHint"))),
            );
        if page.state.doctor_slow {
            wait = wait.child(
                view()
                    .test_id("doctor-slow")
                    .child(text(st(l, "wait.takingLonger"))),
            );
        }
        root = root.child(wait.test_id("doctor-wait"));
    }
    if let Some(message) = error {
        root = root.child(
            view()
                .test_id("doctor-error")
                .label(message.to_owned())
                .mx(px(18.0))
                .my(px(12.0))
                .px(px(12.0))
                .py(px(9.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(Token::DangerBorder.color(m))
                .bg(Token::DangerBg.color(m))
                .text_color(Token::DangerFg.color(m))
                .child(crate::icons::icon("xCircle", 14.0, Token::Danger.color(m)))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(text(message.to_owned())),
                ),
        );
    }
    if let Some(report) = report {
        root = root.child(
            view()
                .flex()
                .flex_col()
                .children(
                    report
                        .checks
                        .iter()
                        .enumerate()
                        .map(|(i, c)| doctor_check(c, i)),
                )
                .test_id("doctor-calls"),
        );
        if !report.recommendations.is_empty() {
            root = root.child(
                view()
                    .test_id("doctor-suggestions")
                    .mx(px(18.0))
                    .mb(px(14.0))
                    .mt(px(if report.checks.is_empty() { 12.0 } else { 6.0 }))
                    .px(px(12.0))
                    .py(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(Token::WarnBorder.color(m))
                    .bg(Token::WarnBg.color(m))
                    .text_color(Token::FgMuted.color(m))
                    .child(
                        view()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .line_height(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Token::Warn.color(m))
                            .child(crate::icons::icon("alertTriangle", 13.0, Token::Warn.color(m)))
                            .child(text(st(l, "settings.networkDoctorRecommendations"))),
                    )
                    .children(report.recommendations.iter().map(|rec| {
                        view().child(text(format!("• {}", st(l, &recommendation_key(rec)))))
                    })),
            );
        }
    }
    root.into_element()
}
