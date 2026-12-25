//! GitHub 加速源按生效顺序展示。点击设为首选，测速不改变顺序；拖动手柄
//! （[`crate::chrome::reorder`] 的 `List::Mirrors`）落位后按新顺序保存。

use nsh_core::prelude::*;

use crate::pages::settings::gh_mirror_state::{self as mirror, mirror_entries, mirror_order};
use crate::pages::settings::parts::{MONO_FONT, StatusTone};
use crate::pages::settings::settings_strings::st;
use crate::pages::settings::view::{PageCx, SettingsPage, controls};
use crate::theme::Token;

use super::actions;
use super::preferences::{network_toggle, on_edit};

fn mode() -> crate::theme::ThemeMode {
    crate::theme::mode().get()
}

/// 加速源那一列行的行容器（[`crate::chrome::reorder::drag_rows`] 的标识）：行声明自己所在的
/// 行容器（拖动的可视范围按它算）时写的是它。
const MIRROR_ROWS: &str = "gh-mirror-rows";
/// 行与行的缝（和外面那一块 `body` 的缝一样）。
const MIRROR_ROW_GAP: f32 = 8.0;

pub(super) fn mirror_body(page: &mut SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let mut root = network_toggle(page, true, cx).test_id("gh-mirror-section");
    if page.state.mirror_expanded {
        let config = &page.state.mirror_config;
        let order = mirror_order(config, &page.state.mirror_presets);
        let selected = mirror::selected_id(&order);
        let entries = mirror_entries(page.locale, config, &page.state.mirror_presets, &order);
        let mut body = view()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .px(px(18.0))
            .pt(px(14.0))
            .pb(px(16.0))
            .rounded_bl(px(15.0))
            .rounded_br(px(15.0))
            .border_t_1()
            .border_color(Token::BorderSoft.color(m))
            .bg(Token::Well.color(m))
            .child(
                view()
                    .test_id("gh-notice")
                    .mb(px(2.0))
                    .flex()
                    .gap(px(8.0))
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(Token::InfoBorder.color(m))
                    .bg(Token::InfoBg.color(m))
                    .child(
                        view()
                            .pt(px(2.0))
                            .child(crate::icons::icon("info", 14.0, Token::Info.color(m))),
                    )
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(11.0))
                            .line_height(px(18.0))
                            .child(text(st(page.locale, "settings.githubMirrorNotice"))),
                    ),
            );
        if !config.enabled {
            body = body.opacity(0.8);
        }
        let rows = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| mirror_row(page, entry, index, entry.id == selected, cx))
            .collect::<Vec<_>>();
        // 行放进自己的行容器（拖动的行框、落点线以它为参照）；没有行就不多留一道缝。
        if !rows.is_empty() {
            body = body.child(
                crate::chrome::reorder::drag_rows(None, rows, MIRROR_ROWS, MIRROR_ROW_GAP)
                    .test_id(MIRROR_ROWS),
            );
        }
        if let Some(status) = page.state.mirror_status.as_deref() {
            body = body.child(controls::network_status(page, "mirror-readout", status, m));
        }
        root = root.child(body);
    }
    root.into_element()
}

fn mirror_row(
    page: &mut SettingsPage,
    entry: &mirror::GhMirrorEntry,
    index: usize,
    primary: bool,
    cx: &PageCx,
) -> AnyElement {
    let m = mode();
    let id = entry.id.clone();
    let custom_url = page.state.mirror_custom_url.clone();
    let mut head = view()
        .flex()
        .items_center()
        .gap(px(8.0))
        .min_w(px(0.0))
        .font_weight(FontWeight::MEDIUM)
        .line_height(px(15.0))
        .child(
            view()
                .min_w(px(0.0))
                .flex_1()
                .child(text(entry.name.clone()).truncate()),
        );
    if primary {
        head = head.child(
            view()
                .test_id("gh-primary")
                .flex()
                .items_center()
                .h(px(22.0))
                .px(px(8.0))
                .rounded_full()
                .border_1()
                .border_color(Token::AccentSoftEdge.color(m))
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(Token::AccentFg.color(m))
                .bg(Token::AccentSoft.color(m))
                .flex_shrink_0()
                .child(text(st(page.locale, "settings.mirrorPriorityPrimary"))),
        );
    }
    let mut content = view()
        .flex()
        .flex_col()
        .min_w(px(0.0))
        .flex_1()
        .gap(px(3.0))
        .child(head);
    if entry.custom && primary {
        content = content.child(
            view()
                .test_id("gh-custom-url")
                .mt(px(3.0))
                .h(px(36.0))
                .font_family(MONO_FONT)
                .flex()
                .items_center()
                .px(px(10.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(Token::Border.color(m))
                .bg(Token::Input.color(m))
                .child(
                    controls::editor(
                        page,
                        cx,
                        "gh-custom-url",
                        &custom_url,
                        "https://",
                        |page, text, _cx| on_edit(page, "gh-custom-url", text),
                    )
                    .code_size(12.0),
                ),
        );
    } else if !entry.url.is_empty() {
        content = content.child(
            view()
                .test_id(&format!("gh-url-{id}"))
                .label(entry.url.clone())
                .min_w(px(0.0))
                .font_family(MONO_FONT)
                .text_size(px(11.0))
                .line_height(px(13.0))
                .text_color(Token::FgMuted.color(m))
                .child(text(entry.url.clone()).truncate()),
        );
    }
    // 生效顺序的单选点。
    let mut radio = view()
        .size(px(14.0))
        .flex_shrink_0()
        .rounded_full()
        .border_1()
        .border_color(Token::FgMuted.color(m))
        .flex()
        .items_center()
        .justify_center();
    if primary {
        radio = radio
            .bg(Token::Accent.color(m))
            .border_color(Token::Accent.color(m))
            .child(view().size(px(6.0)).rounded_full().bg(Token::OnAccent.color(m)));
    }
    // 生效位次（#1、#2 …）。
    let slot = view()
        .test_id(&format!("gh-slot-{id}"))
        .min_w(px(28.0))
        .justify_center()
        .flex()
        .items_center()
        .h(px(22.0))
        .px(px(6.0))
        .rounded(px(6.0))
        .border_1()
        .font_family(MONO_FONT)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(10.0))
        .flex_shrink_0()
        .border_color(
            if primary {
                Token::AccentSoftEdge
            } else {
                Token::BorderSoft
            }
            .color(m),
        )
        .bg(if primary { Token::AccentSoft } else { Token::Well }.color(m))
        .text_color(if primary { Token::AccentFg } else { Token::FgMuted }.color(m))
        .child(text(format!("#{}", index + 1)));
    let mut row = crate::toolbar::keyboard_target(view().test_id(&format!("gh-entry-{id}")), m)
        .role(AccessibilityRole::Radio)
        .label(entry.name.clone())
        .accessibility_description(st(page.locale, "settings.mirrorReorderHint"))
        .accessibility_state(AccessibilityState {
            selected: primary,
            ..AccessibilityState::default()
        })
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(14.0))
        .py(px(10.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(
            if primary {
                Token::AccentSoftEdge
            } else {
                Token::BorderSoft
            }
            .color(m),
        )
        .bg(if primary { Token::CardActive } else { Token::Card }.color(m))
        .child(radio)
        .child(slot)
        .child(content);
    if !entry.custom || primary {
        row = row.child(mirror_test(page, entry, cx));
    }
    if !primary {
        row = row.hover(move |s| s.bg(Token::PanelHover.color(m)));
    }
    let selected_id = id.clone();
    let row = row.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
        actions::select_mirror_entry(page, &selected_id);
        cx.notify();
    }));
    crate::chrome::reorder::draggable(
        row,
        crate::chrome::reorder::DragRow {
            list: crate::chrome::reorder::List::Mirrors,
            rows: MIRROR_ROWS,
            grip: &format!("gh-grip-{id}"),
            id: &id,
            title: entry.name.clone(),
        },
        m,
        cx,
        |page, from, to, _cx| {
            let order = mirror_order(&page.state.mirror_config, &page.state.mirror_presets);
            if let (Some(a), Some(b)) = (
                order.iter().position(|v| v == from),
                order.iter().position(|v| v == to),
            ) && let Some(next) = mirror::reorder_order(&order, a, b)
            {
                page.state.mirror_config.order = Some(next);
                actions::save_mirror_config(page);
            }
        },
    )
}

/// gh-test-*：测速胶囊。忙时转圈；结果（毫秒或失败）停在原位。
fn mirror_test(page: &SettingsPage, entry: &mirror::GhMirrorEntry, cx: &PageCx) -> AnyElement {
    let m = mode();
    let id = entry.id.clone();
    let url = entry.url.clone();
    let custom = entry.custom;
    let result = page.state.mirror_test_results.get(&id);
    let testing = page.state.mirror_testing_id.as_ref() == Some(&id);
    let address = if custom && page.state.edit_field.as_deref() == Some("gh-custom-url") {
        page.state.edit_draft.clone()
    } else {
        url.clone()
    };
    let available = page.state.mirror_testing_id.is_none() && !address.trim().is_empty();
    let (tone, status, icon) = match result {
        _ if testing => (StatusTone::Neutral, "…".to_owned(), Some("loader")),
        Some(Ok(latency)) => (StatusTone::Ok, format!("{latency}ms"), Some("wifi")),
        Some(Err(_)) => (
            StatusTone::Danger,
            st(page.locale, "settings.mirrorTestFail"),
            Some("wifiOff"),
        ),
        None => (
            StatusTone::Neutral,
            st(page.locale, "settings.mirrorTest"),
            None,
        ),
    };
    let (ink, bg, border) = controls::tone_colors(tone);
    let bg = if icon.is_none() { Token::Card } else { bg };
    let label = if matches!(tone, StatusTone::Danger) {
        Token::DangerFg
    } else {
        ink
    };
    let mut pill = view()
        .test_id(&format!("gh-test-{id}"))
        .role(AccessibilityRole::Button)
        .label(format!(
            "{} · {} · {}",
            st(page.locale, "settings.mirrorTest"),
            entry.name,
            status
        ))
        .flex()
        .items_center()
        .gap(px(5.0))
        .h(px(26.0))
        .px(px(10.0))
        .rounded_full()
        .flex_shrink_0()
        .border_1()
        .border_color(border.color(m))
        .bg(bg.color(m))
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(label.color(m))
        .child(text(status));
    if testing {
        pill = pill
            .font_family(MONO_FONT)
            .child(crate::icons::spin(
                format!("gh-probe-{id}"),
                icon.unwrap_or("loader"),
                12.0,
                ink.color(m),
            ));
    } else if let Some(name) = icon {
        pill = pill
            .font_family(MONO_FONT)
            .child(crate::icons::icon(name, 12.0, ink.color(m)));
    }
    // Kit 的忙碌态是真禁用（不接按压、不占键盘停靠点），不只是淡化。
    if !available {
        pill = pill.opacity(0.6).disabled(true);
        pill.into_element()
    } else {
        pill.cursor_pointer()
            .hover(move |s| s.bg(Token::PanelHover.color(m)))
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                if custom && page.state.edit_field.as_deref() == Some("gh-custom-url") {
                    actions::commit_text_edit(page);
                }
                let address = if custom {
                    page.state.mirror_custom_url.clone()
                } else {
                    url.clone()
                };
                actions::test_mirror(page, &id, &address, cx);
                cx.notify();
            }))
            .into_element()
    }
}
