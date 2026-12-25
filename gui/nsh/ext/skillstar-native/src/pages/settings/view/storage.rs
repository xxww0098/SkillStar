//! 存储分区：占用总览与构成、路径结构、目录卡（卸载/删除/打开）、健康修复、
//! 纳管与备份列表（`storage/maintenance`）。占位条是延时出现的静态条
//! （nsh 的整页重画不做脉冲动画）。

use nsh_core::prelude::*;

use crate::pages::settings::parts::{MONO_FONT, StatusTone};
use crate::pages::settings::settings_strings::{st, stf};
use crate::pages::settings::storage_state::{breakdown_byte_counts, fmt_bytes, hub_relative, total_storage_bytes, };
use crate::pages::settings::view::{PageCx, SettingsPage, controls};
use crate::theme::{ThemeMode, Token};

use super::actions::storage::Operation;

mod maintenance;

fn mode() -> ThemeMode {
    crate::theme::mode().get()
}

fn row() -> nsh_core::element::View {
    view().flex().items_center().gap(px(8.0)).w_full().flex_shrink_0()
}
fn column() -> nsh_core::element::View {
    view().flex().flex_col().min_w(px(0.0)).gap(px(5.0))
}
fn note(m: ThemeMode) -> nsh_core::element::View {
    view()
        .text_color(Token::FgMuted.color(m))
        .text_size(px(11.0))
        .line_height(px(16.0))
}

fn card(m: ThemeMode) -> nsh_core::element::View {
    column()
        .gap(px(0.0))
        .w_full()
        .flex_shrink_0()
        .overflow_hidden()
        .rounded(px(16.0))
        .border_1()
        .border_color(Token::Border.color(m))
        .bg(Token::Card.color(m))
}

fn drawer(m: ThemeMode) -> nsh_core::element::View {
    column()
        .gap(px(10.0))
        .w_full()
        .flex_shrink_0()
        .border_t_1()
        .border_color(Token::BorderSoft.color(m))
        .bg(Token::Well.color(m))
        .px(px(18.0))
        .py(px(14.0))
}

/// 存储分区的占位条：加载连续达 APPEAR_MS 才亮。同一轮加载只排一次任务
/// （`storage_delay_live`）；新一轮加载把代数加一，旧任务醒来对不上就丢。
pub(super) fn sync_storage_skeleton(page: &mut SettingsPage, visible: bool, cx: &PageCx) {
    if !visible || !page.state.storage_loading || page.state.storage.is_some() {
        page.storage_epoch = page.storage_epoch.wrapping_add(1);
        page.storage_delay_live = false;
        page.storage_skeleton = false;
        return;
    }
    if page.storage_delay_live {
        return;
    }
    page.storage_delay_live = true;
    page.storage_epoch = page.storage_epoch.wrapping_add(1);
    let epoch = page.storage_epoch;
    cx.spawn_with(|cx| async move {
        timer(std::time::Duration::from_millis(crate::delayed_flag::APPEAR_MS)).await;
        cx.update(|page| {
            // 只有当前代数还在等（没有被新的一轮重置）才亮。
            if page.storage_epoch == epoch
                && page.state.storage_loading
                && page.state.storage.is_none()
            {
                page.storage_skeleton = true;
            }
        });
        cx.notify();
    });
}

fn storage_path_toggle(page: &SettingsPage, cx: &PageCx) -> AnyElement {
    let m = mode();
    let l = page.locale;
    let open = page.state.storage_path_structure_open;
    let ink = if open { Token::AccentFg } else { Token::FgMuted };
    crate::toolbar::keyboard_target(view().test_id("storage-path-toggle"), m)
        .role(AccessibilityRole::Button)
        .label(st(l, "settings.viewPathStructure").to_owned())
        .accessibility_state(AccessibilityState {
            expanded: Some(open),
            ..AccessibilityState::default()
        })
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(30.0))
        .px(px(11.0))
        .rounded(px(9.0))
        .border_1()
        .border_color(if open { Token::AccentSoftEdge } else { Token::Border }.color(m))
        .bg(if open { Token::CardActive } else { Token::Card }.color(m))
        .cursor_pointer()
        .hover(move |s| s.bg(Token::PanelHover.color(m)))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink.color(m))
        .child(text(st(
            l,
            if open {
                "common.hide"
            } else {
                "settings.viewPathStructure"
            },
        )))
        .child(crate::icons::icon(
            if open { "chevronDown" } else { "chevronRight" },
            14.0,
            ink.color(m),
        ))
        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.state.storage_path_structure_open = !page.state.storage_path_structure_open;
            cx.notify();
        }))
        .into_element()
}

pub(super) fn storage_body(page: &mut SettingsPage, cx: &PageCx) -> AnyElement {
    let mut root = column()
        .test_id("settings-storage-section")
        .gap(px(16.0))
        .w_full()
        .flex_shrink_0()
        .text_size(px(12.0))
        .child(storage_path_toggle(page, cx));
    let (l, m) = (page.locale, mode());
    let total = page.state.storage.as_ref().map(total_storage_bytes);
    let anchor = page.anchor_for("settings.storageTotal");
    let mut overview = card(m)
        .children(anchor.into_iter().collect::<Vec<_>>())
        .child(
            row()
                .px(px(18.0))
                .pt(px(16.0))
                .pb(px(14.0))
                .gap(px(12.0))
                .child(
                    column()
                        .flex_1()
                        .gap(px(4.0))
                        .child(
                            view()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(13.0))
                                .line_height(px(16.0))
                                .child(text(st(l, "settings.storageTotal"))),
                        )
                        .children(total.map(|bytes| {
                            let value = fmt_bytes(bytes);
                            view()
                                .test_id("storage-total")
                                .label(value.clone())
                                .font_family(MONO_FONT)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(19.0))
                                .line_height(px(23.0))
                                .child(text(value))
                        }))
                        .children((total.is_none() && !page.state.storage_loading).then(|| {
                            note(m).child(text(st(l, "settings.storageNoData")))
                        })),
                )
                .child(operation_button(
                    page,
                    cx,
                    "storage-clean",
                    "settings.cleanAllCaches",
                    Operation::Clean,
                )),
        )
        .test_id("storage-overview");
    if page.storage_skeleton {
        let mut bars = column().gap(px(8.0)).w_full();
        for (part, width, height, radius) in [
            ("total", 0.36, 14.0, 6.0),
            ("bar", 1.0, 8.0, 999.0),
            ("meta", 0.62, 10.0, 5.0),
        ] {
            let mut bar = view()
                .test_id(&format!("storage-skel-{part}"))
                .w(relative(width))
                .h(px(height))
                .rounded(px(radius))
                .bg(Token::Well.color(m));
            if part != "total" {
                bar = bar.opacity(0.5);
            }
            bars = bars.child(bar);
        }
        // 占位条明暗脉动照 Kit（2 秒一轮、每秒 20 帧）；系统开了「减少动态效果」就静止。
        let bars = if crate::motion::motion_enabled() {
            bars.animation(crate::motion::pulse(2000.0))
        } else {
            bars
        };
        overview = overview.child(
            view()
                .test_id("storage-skeleton")
                .w_full()
                .px(px(18.0))
                .py(px(14.0))
                .border_t_1()
                .border_color(Token::BorderSoft.color(m))
                .child(bars),
        );
    }

    let Some(data) = page.state.storage.clone() else {
        if !page.state.storage_loading {
            let error = page.state.storage_status.as_deref().unwrap_or_default().to_owned();
            overview = overview.child(
                row()
                    .test_id("storage-overview-error")
                    .role(AccessibilityRole::Alert)
                    .label(error.clone())
                    .px(px(18.0))
                    .pb(px(14.0))
                    .child(note(m).flex_1().min_w(px(0.0)).text_color(Token::DangerFg.color(m)).child(text(error)))
                    .child(operation_button(page, cx, "storage-retry", "common.retry", Operation::Load)),
            );
        }
        return root.child(overview).into_element();
    };
    let bytes = breakdown_byte_counts(&data);
    let total = total_storage_bytes(&data);
    let mut bar = row()
        .h(px(8.0))
        .rounded_full()
        .gap(px(2.0))
        .overflow_hidden()
        .bg(Token::Well.color(m))
        .test_id("storage-breakdown");
    let mut legend = row().flex_wrap().gap(px(14.0));
    for (id, key, color, value) in [
        ("hub", "settings.storageHub", Token::Accent, bytes.hub),
        ("cache", "settings.repoCache", Token::Amber, bytes.cache),
        ("local", "settings.storageLocal", Token::Cyan, bytes.local),
        ("config", "settings.storageConfig", Token::Info, bytes.config),
    ] {
        if total > 0.0 && value > 0.0 {
            bar = bar.child(
                view()
                    .test_id(&format!("storage-part-{id}"))
                    .h_full()
                    .flex_grow((100.0 * value / total) as f32)
                    .min_w(px(3.0))
                    .rounded(px(2.0))
                    .bg(color.color(m)),
            );
        }
        legend = legend.child(
            view()
                .flex()
                .gap(px(6.0))
                .flex_shrink_0()
                .items_center()
                .child(view().size(px(8.0)).rounded_full().bg(color.color(m)))
                .child(note(m).line_height(px(14.0)).child(text(st(l, key))))
                .child(
                    view()
                        .font_family(MONO_FONT)
                        .text_size(px(11.0))
                        .line_height(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .child(text(fmt_bytes(value))),
                ),
        );
    }
    overview = overview.child(
        column()
            .w_full()
            .px(px(18.0))
            .pb(px(16.0))
            .gap(px(10.0))
            .child(bar)
            .child(legend),
    );
    if page.state.storage_path_structure_open {
        let mut roots = row().items_stretch().gap(px(10.0));
        for (name, tag, path, includes) in [
            (
                "storageRootData",
                "storageSourceData",
                &data.data_root_path,
                vec!["storageConfig", "storageHistory"],
            ),
            (
                "storageRootHub",
                "storageSourceHub",
                &data.hub_root_path,
                vec!["storageHub", "storageLocal", "repoCache"],
            ),
        ] {
            let caption = includes
                .into_iter()
                .map(|s| st(l, &format!("settings.{s}")))
                .collect::<Vec<_>>()
                .join(" · ");
            roots = roots.child(
                column()
                    .flex_1()
                    .rounded(px(10.0))
                    .gap(px(4.0))
                    .border_1()
                    .border_color(Token::Border.color(m))
                    .bg(Token::Well.color(m))
                    .p(px(12.0))
                    .child(
                        row()
                            .child(
                                view()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(text(st(l, &format!("settings.{name}")))),
                            )
                            .child(controls::status_pill(
                                m,
                                StatusTone::Neutral,
                                st(l, &format!("settings.{tag}")),
                                None,
                                false,
                            )),
                    )
                    .child(
                        view()
                            .test_id(&format!("storage-path-{tag}"))
                            .label(path.clone())
                            .font_family(MONO_FONT)
                            .text_size(px(11.0))
                            .line_height(px(14.0))
                            .tooltip(crate::chrome::tip(path.clone()))
                            .child(text(path.clone()).truncate()),
                    )
                    .child(note(m).line_height(px(14.0)).child(text(format!(
                        "{}: {caption}",
                        st(l, "settings.storagePathContains")
                    )))),
            );
        }
        let relation = if data.is_hub_under_data {
            stf(
                l,
                "settings.storagePathRelationNested",
                &[("relative", &hub_relative(&data.data_root_path, &data.hub_root_path))],
            )
        } else {
            st(l, "settings.storagePathRelationIndependent")
        };
        let mut paths_drawer = drawer(m)
            .child(note(m).line_height(px(18.0)).child(text(st(l, "settings.storagePathModelHint"))))
            .child(roots)
            .child(note(m).line_height(px(14.0)).child(text(relation)));
        if page.state.storage_status.is_none() {
            paths_drawer = paths_drawer
                .rounded_bl(px(15.0))
                .rounded_br(px(15.0));
        }
        overview = overview.child(paths_drawer.test_id("storage-path-structure"));
    }
    if let Some(message) = &page.state.storage_status {
        overview = overview.child(
            note(m)
                .test_id("storage-status")
                .role(AccessibilityRole::Alert)
                .label(message.clone())
                .rounded_bl(px(15.0))
                .rounded_br(px(15.0))
                .border_t_1()
                .border_color(Token::BorderSoft.color(m))
                .bg(Token::Well.color(m))
                .px(px(18.0))
                .py(px(11.0))
                .max_h(px(180.0))
                .child(text(message.clone())),
        );
    }
    root = root.child(overview);
    if data.broken_count > 0.0 || data.health_issue_count > 0.0 || !data.intake.is_empty() {
        root = root.child(maintenance::storage_health(page, &data, cx));
    }
    root.child(maintenance::directories(page, &data, cx))
        .child(maintenance::backups(page, cx))
        .into_element()
}

/// 带在飞转圈的操作按钮：忙时按不出。
pub(super) fn operation_button(
    page: &SettingsPage,
    cx: &PageCx,
    id: &'static str,
    key: &str,
    op: Operation,
) -> AnyElement {
    let (tone, glyph) = match op {
        Operation::Repair | Operation::Intake => (StatusTone::Warn, Some("wrench")),
        Operation::Clean => (StatusTone::Neutral, Some("eraser")),
        _ => (StatusTone::Neutral, None),
    };
    let disabled = page.state.storage_busy.is_some()
        || (page.state.storage.is_none() && !matches!(op, Operation::Load));
    let mut button = storage_button(page, cx, id, key, tone, glyph, disabled);
    if !disabled {
        button = button.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
            page.request_storage(op.clone(), cx)
        }));
    }
    button.into_element()
}

/// 存储分区的小按钮（含忙态转圈与禁用态）。`disabled` 只压外观；接不接
/// `on_press` 由调用方定（重试按钮在错误条里也会传 busy）。
pub(super) fn storage_button(
    page: &SettingsPage,
    cx: &PageCx,
    id: &str,
    key: &str,
    tone: StatusTone,
    glyph: Option<&str>,
    disabled: bool,
) -> nsh_core::element::View {
    let m = mode();
    let l = page.locale;
    let active = page.state.storage_busy.as_deref() == Some(id);
    let (ink, bg, edge) = match tone {
        StatusTone::Neutral => (Token::Fg, Token::Card, Token::Border),
        StatusTone::Danger => (Token::DangerFg, Token::DangerBg, Token::DangerBorder),
        other => controls::tone_colors(other),
    };
    let mut button = view()
        .test_id(id)
        .role(AccessibilityRole::Button)
        .label(st(l, key).to_owned())
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(30.0))
        .px(px(11.0))
        .gap(px(6.0))
        .rounded(px(9.0))
        .border_1()
        .border_color(edge.color(m))
        .bg(bg.color(m))
        .text_size(px(11.0))
        .text_color(ink.color(m))
        .font_weight(FontWeight::MEDIUM)
        .child(text(st(l, key)));
    if !disabled {
        button = button
            .cursor_pointer()
            .hover(move |s| s.bg(Token::PanelHover.color(m)));
    }
    if active {
        button = button.child(crate::icons::spin(
            format!("spin-{id}"),
            "loader",
            13.0,
            ink.color(m),
        ));
    } else if let Some(name) = glyph {
        button = button.child(crate::icons::icon(name, 13.0, ink.color(m)));
    }
    if disabled {
        button = button.opacity(0.6);
    }
    let _ = cx;
    button
}
