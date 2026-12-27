//! 账号页工具栏：左组（检索、视图切换、筛选、排序、排序方向）、右组（添加、自动刷新、
//! 刷新全部、删除选中、隐私、额度速览入口）——照 Kit 的 `view/toolbar.rs`，菜单触发钮、
//! 菜单行、菜单面板也是 Kit 的形状；下拉怎么挂走 [`crate::chrome::menu_at`]。

use nsh_core::prelude::*;

use super::auto_refresh::AUTO_REFRESH_OPTIONS;
use super::filter::{AccountFilter, AccountSortBy, AccountViewMode, SortDirection, filter_counts};
use super::view::{
    AccountsPage, PageCx, account_filter_label, account_sort_label, account_view_mode_icon,
    account_view_mode_key,
};
use crate::chrome::field::field;
use crate::chrome::{Anchor, menu_at, menu_gap};
use crate::chrome_tokens::{BAR_MENU_GLYPH, BAR_MENU_W};
use crate::i18n::{Locale, t, tf};
use crate::theme::{ThemeMode, Token};
use crate::toolbar::{
    BAR_CHEVRON, BAR_FONT, BAR_GAP, BAR_H, BAR_ICON, BAR_MENU_ROW_H, BAR_PAD_X, BAR_RADIUS,
    BAR_SLOT_GAP, BAR_SLOT_PAD, BAR_SLOT_RADIUS, BarButtonTone, BarIconButtonProps, focus_ring,
    icon_action, view_slot,
};
use nsh_core::PressEvent;

/// 自动刷新菜单的通用画法（页面工具栏与托盘面板共用 Kit 的 `refresh_menu` 形状）：
/// 选项 id 是 `{id}-opt-{ms|off}`，预览在 `{id}-preview`。
pub(crate) fn refresh_menu<P: 'static>(
    (id, max_height): (&'static str, f32),
    mode: ThemeMode,
    locale: Locale,
    interval: Option<i64>,
    count: usize,
    cx: &crate::page::Cx<P>,
    select: fn(&mut P, Option<i64>, &crate::page::Cx<P>),
) -> AnyElement {
    let mut list = view()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .max_h(px(max_height));
    for option in AUTO_REFRESH_OPTIONS {
        let key = option.map_or_else(|| "off".to_string(), |ms| ms.to_string());
        let selected = interval == option;
        list = list.child(
            menu_row(
                format!("{id}-opt-{key}").as_str(),
                super::auto_refresh::format_auto_refresh_option(locale, option),
                selected,
                mode,
            )
            .on_press(cx.listener(move |page, cx, _: &PressEvent| select(page, option, cx))),
        );
    }
    if interval.is_some() {
        let preview = super::auto_refresh::auto_refresh_preview_text(locale, interval, count);
        list = list.child(
            view()
                .test_id(format!("{id}-preview").as_str())
                .px(px(10.0))
                .pt(px(6.0))
                .pb(px(4.0))
                .border_t_1()
                .border_color(Token::BorderSoft.color(mode))
                .text_color(Token::FgMuted.color(mode))
                .text_size(px(10.0))
                .line_height(px(12.0))
                .label(preview.clone())
                .child(preview),
        );
    }
    menu_panel(format!("{id}-panel").as_str(), mode)
        .child(list)
        .into_element()
}

/// 菜单面板（Kit 的 `menu_panel`）：定宽、内边距 6、圆角 12、浮层材质。
fn menu_panel(id: &str, mode: ThemeMode) -> View {
    view()
        .test_id(id)
        .w(px(BAR_MENU_W))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .p(px(6.0))
        .rounded(px(12.0))
        .map(|el| crate::material::Surface::Floating.style(el, mode))
}

/// 菜单行（Kit 的 `menu_row`）：左边一列勾，中间标签；右端可以再挂数量。选中的行是
/// 强调色底、加粗。面板自己有底色，所以只挂焦点环，不铺 `keyboard_target` 的底。
fn menu_row(id: &str, label: String, active: bool, mode: ThemeMode) -> View {
    let color = if active && mode.is_light() {
        Token::Accent
    } else {
        Token::Fg
    }
    .color(mode);
    focus_ring(view().test_id(id), mode)
        .role(nsh_core::element::AccessibilityRole::Menuitem)
        .accessibility_state(nsh_core::element::AccessibilityState {
            selected: active,
            ..Default::default()
        })
        .label(label.clone())
        .flex()
        .items_center()
        .flex_shrink_0()
        .h(px(BAR_MENU_ROW_H))
        .px(px(8.0))
        .gap(px(BAR_GAP))
        .rounded(px(BAR_SLOT_RADIUS))
        .when(active, |el| el.bg(Token::AccentSoft.color(mode)))
        .hover(move |s| s.bg(Token::PanelHover.color(mode)))
        .child(
            view()
                .flex_shrink_0()
                .w(px(BAR_ICON))
                .flex()
                .items_center()
                .justify_center()
                .when(active, |el| {
                    el.child(crate::icons::icon("check", BAR_MENU_GLYPH, color))
                }),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(BAR_FONT))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(color)
                .child(label),
        )
}

/// 下拉的触发钮（Kit 的 `menu_trigger`）：32 高、带边框的按钮，图标 + 文字 + 小箭头。
/// `active`（选着非默认项）时换成强调色底和描边。
fn menu_trigger(
    id: &'static str,
    icon: &'static str,
    label: String,
    active: bool,
    mode: ThemeMode,
) -> View {
    let text = if active && mode.is_light() {
        Token::Accent
    } else {
        Token::Fg
    }
    .color(mode);
    let glyph = if active {
        text
    } else {
        Token::FgMuted.color(mode)
    };
    let mut trigger = focus_ring(view().test_id(id), mode)
        .role(nsh_core::element::AccessibilityRole::Button)
        .label(label.clone())
        .flex()
        .items_center()
        .flex_shrink_0()
        .gap(px(BAR_GAP))
        .h(px(BAR_H))
        .px(px(BAR_PAD_X))
        .rounded(px(BAR_RADIUS))
        .border_1()
        .text_size(px(BAR_FONT))
        .font_weight(FontWeight::MEDIUM)
        .text_color(text);
    trigger = if active {
        trigger
            .border_color(Token::AccentSoftEdge.color(mode))
            .bg(Token::AccentSoft.color(mode))
    } else {
        trigger
            .border_color(Token::Border.color(mode))
            .bg(Token::Input.color(mode))
            .hover(move |s| s.bg(Token::PanelHover.color(mode)))
    };
    trigger
        .child(crate::icons::icon(icon, BAR_ICON, glyph))
        .child(label)
        .child(crate::icons::icon("chevronDown", BAR_CHEVRON, glyph))
}

/// 账号页工具栏：照 Kit 的分法——左组（检索、视图切换、筛选、排序、排序方向）和右组
/// （添加、自动刷新、刷新全部、删除选中、隐私、额度速览）。窄了先在组里折，整条也折；
/// 顶栏多高由页面根量（`acct-top-drag` 的 `on_layout`），壳的通知带照它让位。
pub(super) fn toolbar(page: &AccountsPage, theme: ThemeMode, cx: &PageCx) -> AnyElement {
    let locale = page.locale;
    let rows = page.agent_rows();
    let total = rows.len();
    let filter_label = account_filter_label(locale, page.state.filter, total);
    // 手动拖过顺序、又停在默认排序上：排序钮写「自定义排序」（Kit 同款）。
    let custom_order = page
        .state
        .selected
        .as_ref()
        .and_then(|agent| page.state.account_order.get(agent))
        .map(Vec::as_slice);
    let sort_label = if page.state.sort_by == AccountSortBy::Default
        && crate::pages::accounts::order::has_active_account_order(&rows, custom_order)
    {
        t(locale, "accountsPage.sortCustom").to_string()
    } else {
        account_sort_label(locale, page.state.sort_by)
    };

    let mut left = view()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .min_w(px(0.0))
        .child(
            field(
                cx,
                "acct-search",
                &page.state.search_query,
                t(locale, "accountsPage.searchPlaceholder"),
                |page, value, cx| {
                    page.state.search_query = value;
                    cx.notify();
                },
            )
            .toolbar_search("acct-search", theme, locale),
        );

    // 视图切换（紧凑 / 列表 / 网格）：三格分段，一按就换（Kit 同款）。
    let mut view_switch = view()
        .test_id("acct-view-switch")
        .flex()
        .flex_row()
        .items_center()
        .flex_shrink_0()
        .h(px(BAR_H))
        .rounded(px(BAR_RADIUS))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Well.color(theme))
        .p(px(BAR_SLOT_PAD))
        .gap(px(BAR_SLOT_GAP));
    for view_mode in [
        AccountViewMode::Compact,
        AccountViewMode::List,
        AccountViewMode::Grid,
    ] {
        let selected = page.state.view_mode == view_mode;
        view_switch = view_switch.child(
            view_slot(
                &format!("acct-view-{}", view_mode.as_str()),
                account_view_mode_icon(view_mode),
                t(locale, account_view_mode_key(view_mode)).to_string(),
                selected,
                theme,
            )
            .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.state.view_mode = view_mode;
                cx.notify();
            })),
        );
    }
    left = left.child(view_switch);

    // 筛选：全部带数量，下面按套餐（有账号的套餐才出），最后需重新授权、额度异常。
    let filter_panel = page.filter_open.then(|| {
        let mut panel = menu_panel("acct-filter-panel", theme);
        for (option, count) in filter_counts(&rows) {
            let label = if option == AccountFilter::All {
                tf(
                    locale,
                    "accountsPage.allCount",
                    &[("count", &count.to_string())],
                )
            } else {
                account_filter_label(locale, option, rows.len())
            };
            let mut row = menu_row(
                format!("acct-filter-opt-{}", option.as_str()).as_str(),
                label,
                page.state.filter == option,
                theme,
            )
            .on_press(cx.listener(move |page, cx, _: &PressEvent| {
                page.state.filter = option;
                page.filter_open = false;
                cx.notify();
            }));
            if option != AccountFilter::All {
                row = row.child(
                    view()
                        .test_id(format!("acct-filter-count-{}", option.as_str()).as_str())
                        .text_size(px(BAR_FONT))
                        .text_color(Token::FgFaint.color(theme))
                        .label(count.to_string())
                        .child(count.to_string()),
                );
            }
            panel = panel.child(row);
        }
        panel
    });
    left = left.child(menu_at(
        menu_trigger(
            "acct-filter-trigger",
            "listFilter",
            filter_label,
            page.state.filter != AccountFilter::All,
            theme,
        )
        .on_press(cx.listener(|page, cx, _: &PressEvent| {
            page.filter_open = !page.filter_open;
            page.sort_open = false;
            page.auto_refresh_open = false;
            cx.notify();
        })),
        filter_panel,
        Anchor::BottomLeft,
        menu_gap(Anchor::BottomLeft, BAR_H),
        cx,
        |page: &mut AccountsPage| page.filter_open = false,
    ));

    // 排序。
    let sort_panel = page.sort_open.then(|| {
        let mut panel = menu_panel("acct-sort-panel", theme);
        for sort_by in [
            AccountSortBy::Default,
            AccountSortBy::Quota,
            AccountSortBy::LastUsed,
            AccountSortBy::CreatedAt,
        ] {
            panel = panel.child(
                menu_row(
                    format!("acct-sort-opt-{}", sort_by.as_str()).as_str(),
                    account_sort_label(locale, sort_by),
                    page.state.sort_by == sort_by,
                    theme,
                )
                .on_press(cx.listener(move |page, cx, _: &PressEvent| {
                    page.state.sort_by = sort_by;
                    page.sort_open = false;
                    cx.notify();
                })),
            );
        }
        panel
    });
    left = left.child(menu_at(
        menu_trigger(
            "acct-sort-trigger",
            "arrowUpDown",
            sort_label,
            page.state.sort_by != AccountSortBy::Default,
            theme,
        )
        .on_press(cx.listener(|page, cx, _: &PressEvent| {
            page.sort_open = !page.sort_open;
            page.filter_open = false;
            page.auto_refresh_open = false;
            cx.notify();
        })),
        sort_panel,
        Anchor::BottomLeft,
        menu_gap(Anchor::BottomLeft, BAR_H),
        cx,
        |page: &mut AccountsPage| page.sort_open = false,
    ));
    // 排序方向（Kit 的 `acct-sort-dir`）：升 / 降一按一翻。
    let descending = page.state.sort_dir == SortDirection::Desc;
    left = left.child(icon_action(
        BarIconButtonProps {
            test_id: Some("acct-sort-dir".into()),
            label: Some(
                t(
                    locale,
                    if descending {
                        "accountsPage.sortDesc"
                    } else {
                        "accountsPage.sortAsc"
                    },
                )
                .to_owned(),
            ),
            ..Default::default()
        },
        theme,
        |ink| {
            crate::icons::icon(
                if descending { "arrowDown" } else { "arrowUp" },
                BAR_ICON,
                ink,
            )
        },
        cx.listener(|page, cx, _event: &PressEvent| {
            page.state.toggle_sort_dir();
            cx.notify();
        }),
    ));

    let mut right = view()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0));
    // 添加：主色的图标按钮。
    right = right.child(icon_action(
        BarIconButtonProps {
            test_id: Some("acct-toolbar-add".into()),
            label: Some(t(locale, "accountsPage.addAccount").to_owned()),
            tone: BarButtonTone::Primary,
            ..Default::default()
        },
        theme,
        |ink| crate::icons::icon("plus", BAR_ICON, ink),
        cx.listener(|page, cx, _event: &PressEvent| {
            let target = page
                .state
                .selected
                .clone()
                .or_else(|| page.state.agents.first().map(|r| r.id.clone()));
            page.open_add(target.as_deref());
            cx.notify();
        }),
    ));

    // 自动刷新。
    let interval = page.state.auto_refresh_interval;
    let count = super::auto_refresh::eligible_count(
        &page.state.accounts,
        &page.auto_refresh_scheduler.slots,
        chrono::Utc::now().timestamp_millis(),
    );
    let auto_menu = page.auto_refresh_open.then(|| {
        refresh_menu(
            ("acct-auto-refresh", 248.0),
            theme,
            locale,
            interval,
            count,
            cx,
            AccountsPage::set_auto_refresh_interval,
        )
    });
    right = right.child(menu_at(
        menu_trigger(
            "acct-auto-refresh-trigger",
            "clock",
            super::auto_refresh::auto_refresh_trigger_label(locale, interval),
            interval.is_some(),
            theme,
        )
        .on_press(cx.listener(|page, cx, _: &PressEvent| {
            page.auto_refresh_open = !page.auto_refresh_open;
            page.filter_open = false;
            page.sort_open = false;
            cx.notify();
        })),
        auto_menu,
        Anchor::BottomLeft,
        menu_gap(Anchor::BottomLeft, BAR_H),
        cx,
        |page: &mut AccountsPage| page.auto_refresh_open = false,
    ));

    // 刷新全部：没有账号、别的动作在跑、或者这一轮还在刷的时候按不动。
    let refreshing = page.state.batch_refreshing;
    right = right.child(icon_action(
        BarIconButtonProps {
            test_id: Some("acct-toolbar-refresh-all".into()),
            label: Some(
                t(
                    locale,
                    if refreshing {
                        "accountsPage.refreshingAll"
                    } else {
                        "accountsPage.refreshAll"
                    },
                )
                .to_owned(),
            ),
            loading: refreshing,
            disabled: total == 0 || page.action_locked() || refreshing,
            ..Default::default()
        },
        theme,
        |ink| {
            if refreshing {
                crate::icons::spin("acct-all-spin".to_owned(), "refresh", BAR_ICON, ink)
            } else {
                crate::icons::icon("refresh", BAR_ICON, ink)
            }
        },
        cx.listener(|page, cx, _event: &PressEvent| page.run_refresh_all(cx)),
    ));

    // 勾了账号才出「删除选中」，紧跟刷新。别的动作在跑时按不动（Kit 同款：变淡、不接按压）。
    if !page.state.selected_ids.is_empty() && !page.selected_visible_ids().is_empty() {
        let blocked = page.action_locked();
        let deleting = page.state.batch_busy.is_some();
        let ink = Token::DangerFg.color(theme);
        let label = t(locale, "accountsPage.batchDelete").to_string();
        let glyph = if deleting {
            crate::icons::spin("acct-batch-delete-spin".to_owned(), "trash", BAR_ICON, ink)
        } else {
            crate::icons::icon("trash", BAR_ICON, ink)
        };
        let button = view()
            .test_id("acct-batch-delete")
            .role(nsh_core::element::AccessibilityRole::Button)
            .label(label.clone())
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(BAR_GAP))
            .h(px(BAR_H))
            .px(px(BAR_PAD_X))
            .rounded(px(BAR_RADIUS))
            .border_1()
            .border_color(Token::DangerBorder.color(theme))
            .bg(Token::DangerBg.color(theme))
            .text_size(px(BAR_FONT))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(ink)
            .child(glyph)
            .child(label);
        let button = if blocked {
            button.disabled(true).opacity(0.45)
        } else {
            focus_ring(button, theme)
                .hover(move |s| {
                    s.bg(Token::DangerHover.color(theme))
                        .border_color(Token::Danger.color(theme))
                })
                .on_press(cx.listener(|page, cx, _: &PressEvent| {
                    page.request_batch_delete(cx)
                }))
        };
        right = right.child(button);
    }

    // 隐私模式：开着时是强调色底。
    let privacy = page.state.privacy_mode;
    right = right.child(icon_action(
        BarIconButtonProps {
            test_id: Some("acct-toolbar-privacy".into()),
            label: Some(
                t(
                    locale,
                    if privacy {
                        "accountsPage.privacyShow"
                    } else {
                        "accountsPage.privacyHide"
                    },
                )
                .to_owned(),
            ),
            active: privacy,
            ..Default::default()
        },
        theme,
        |ink| {
            crate::icons::icon(
                if privacy { "eyeOff" } else { "eye" },
                BAR_ICON,
                ink,
            )
        },
        cx.listener(|page, cx, _event: &PressEvent| {
            page.state.toggle_privacy();
            cx.notify();
        }),
    ));

    // 额度速览入口：只在没有壳的独立视图里给（Kit 的 `bus.is_none()`）。壳里走托盘图标和
    // ⌘⇧U，开的是独立的一扇窗。
    let quota_open = page.quota_popover_open;
    let quota_tip = t(locale, "quotaPopover.triggerTip").to_owned();
    right = if page.in_shell {
        right
    } else {
        right.child(
            focus_ring(
                view()
                    .test_id("acct-quota-popover-trigger")
                    .role(nsh_core::element::AccessibilityRole::Button)
                    .label(quota_tip.clone())
                    .tooltip(crate::chrome::tip(quota_tip))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(BAR_H))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(if quota_open {
                        Token::Accent.color(theme)
                    } else {
                        Token::Border.color(theme)
                    })
                    .bg(Token::Input.color(theme))
                    .child(crate::icons::icon(
                        "gauge",
                        BAR_ICON,
                        Token::FgMuted.color(theme),
                    ))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.toggle_quota_popover(cx)
                    })),
                theme,
            ),
        )
    };

    view()
        .test_id("acct-toolbar")
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .flex_1()
        .min_w(px(0.0))
        .child(left)
        .child(view().flex_1().min_w(px(16.0)))
        .child(right)
        .into_element()
}
