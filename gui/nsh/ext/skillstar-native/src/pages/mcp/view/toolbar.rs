//! MCP 页的顶栏：四个页签、各页签的搜索框与右侧动作（更多菜单、添加、监控的刷新与
//! 清空）。顶栏由 [`crate::toolbar::page_bar`] 组合：它自己就是窗口拖动区，量到的高度
//! 写进页面的 `bar_height`。

use nsh_core::prelude::*;

use super::super::{
    mcp_strings::ms,
    state_filters::{McpTab, SortOrder},
    view::{McpPage, PageCx},
};
use crate::{
    material::Surface,
    pages::mcp::{actions, store_state::STORE_DEBOUNCE_MS},
    theme::{ThemeMode, Token},
    toolbar::{self, PageBarProps},
};

fn tab_bar(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    let mut bar = view()
        .test_id("mcp-tabs")
        .flex()
        .flex_row()
        .items_center()
        .h(px(toolbar::BAR_H))
        .rounded(px(toolbar::BAR_RADIUS))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Well.color(mode))
        .p(px(toolbar::BAR_SLOT_PAD))
        .gap(px(toolbar::BAR_SLOT_GAP));
    let tabs = [
        ("mcp-tab-managed", "tabManaged"),
        ("mcp-tab-store", "tabStore"),
        ("mcp-tab-project", "tabProject"),
        ("mcp-tab-calls", "tabCalls"),
    ];
    let order = [
        McpTab::Managed,
        McpTab::Store,
        McpTab::Project,
        McpTab::Calls,
    ];
    for ((id, key), tab) in tabs.into_iter().zip(order) {
        let active = page.state.tab == tab;
        bar = bar.child(
            toolbar::mode_slot(id, active, mode)
                .px(px(toolbar::BAR_PAD_X))
                .child(text(ms(page.locale, key)))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.select_tab(tab, cx);
                    cx.notify();
                })),
        );
    }
    bar.into_element()
}

/// 商店搜索框的防抖：停顿 [`STORE_DEBOUNCE_MS`] 才查。nsh 的任务不随句柄 drop 取消，
/// 改串时把代数加一，旧定时器醒来发现过期自己退出（Kit 的 `store_search_changed`）。
fn store_search_changed(page: &mut McpPage, text: String, cx: &PageCx) {
    page.state.store_query = text;
    page.state.store_query_epoch = page.state.store_query_epoch.wrapping_add(1);
    page.store_debounce_epoch = page.store_debounce_epoch.wrapping_add(1);
    let epoch = page.store_debounce_epoch;
    cx.spawn_with(move |cx| async move {
        timer(std::time::Duration::from_millis(STORE_DEBOUNCE_MS)).await;
        let stale = cx.update(|page| page.store_debounce_epoch != epoch);
        if stale {
            return;
        }
        cx.with(|page, cx| page.search_store(cx));
        cx.notify();
    });
}

/// 顶栏：页签 + 分隔线，商店 / 服务的搜索框，右侧的更多菜单与添加（商店、服务两页签），
/// 或监控的刷新与清空。
pub(super) fn page_bar(
    page: &McpPage,
    cx: &PageCx,
    focus_search: bool,
    mode: ThemeMode,
) -> AnyElement {
    let on_list_tab = matches!(page.state.tab, McpTab::Managed | McpTab::Store);
    let divider = view()
        .w(px(1.0))
        .h(px(18.0))
        .ml(px(4.0))
        .mr(px(2.0))
        .bg(Token::BorderSoft.color(mode))
        .into_element();
    let search = match page.state.tab {
        McpTab::Store => crate::chrome::field::field(
            cx,
            "mcp-store-search-input-editor",
            &page.state.store_query,
            ms(page.locale, "searchStore"),
            store_search_changed,
        )
        .toolbar_search("mcp-store-search-input", mode, page.locale)
        .into_element(),
        McpTab::Managed => crate::chrome::field::field(
            cx,
            "mcp-search-input-editor",
            &page.state.search,
            ms(page.locale, "searchManaged"),
            |page, text, _cx| page.state.search = text,
        )
        .request_focus(focus_search)
        .toolbar_search("mcp-search-input", mode, page.locale)
        .into_element(),
        _ => view().into_element(),
    };
    let mut actions: Vec<AnyElement> = Vec::new();
    if on_list_tab {
        actions.push(more_button(page, cx, mode).into_element());
        actions.push(new_button(page, cx, mode).into_element());
    }
    if page.state.tab == McpTab::Calls {
        actions.push(calls_refresh_button(page, cx, mode).into_element());
        actions.push(calls_clear_button(page, cx, mode).into_element());
    }
    toolbar::page_bar(
        PageBarProps {
            drag_id: Some("mcp".into()),
            title_extras: vec![tab_bar(page, cx, mode), divider],
            search: Some(search),
            filters: Vec::new(),
            actions,
        },
        mode,
        cx,
        |page| &mut page.bar_height,
    )
}

fn new_button(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> View {
    toolbar::keyboard_target(view().test_id("mcp-btn-new"), mode)
        .role(AccessibilityRole::Button)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(toolbar::BAR_RADIUS))
        .border_1()
        .border_color(Token::Accent.color(mode))
        .bg(Token::Accent.color(mode))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(Token::OnAccent.color(mode))
        .child(crate::icons::icon(
            "plus",
            14.0,
            Token::OnAccent.color(mode),
        ))
        .child(text(ms(page.locale, "btnNew")))
        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.open_new_server_editor();
            cx.notify();
        }))
}

/// 「···」更多菜单：开着时菜单挂在触发器下面，点外面 / Esc 走 `close`。
fn more_button(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    let menu = page
        .state
        .more_open
        .then(|| Surface::Floating.style(more_menu(page, cx, mode), mode).into_element());
    let trigger = toolbar::keyboard_target(view().test_id("mcp-btn-more"), mode)
        .role(AccessibilityRole::Button)
        .accessibility_state(AccessibilityState {
            selected: page.state.more_open,
            ..AccessibilityState::default()
        })
        .label(ms(page.locale, "btnMore"))
        .tooltip(crate::chrome::tip(ms(page.locale, "btnMore")))
        .flex()
        .items_center()
        .justify_center()
        .size(px(32.0))
        .rounded(px(toolbar::BAR_RADIUS))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Input.color(mode))
        .child(crate::icons::icon(
            "ellipsis",
            14.0,
            Token::FgMuted.color(mode),
        ))
        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.state.more_open = !page.state.more_open;
            cx.notify();
        }));
    crate::chrome::dropdown(trigger, menu, true, cx, |page| page.state.more_open = false)
}

fn more_menu(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> View {
    let mut items = vec![("mcp-btn-sync", "refreshCw", "btnSync")];
    if page.state.tab == McpTab::Managed {
        items.extend([
            ("mcp-btn-probe-all", "activity", "libraryProbeAll"),
            (
                "mcp-sort-toggle",
                "arrowUpDown",
                if page.state.sort_order == SortOrder::Asc {
                    "sortAsc"
                } else {
                    "sortDesc"
                },
            ),
            (
                "mcp-select-toggle",
                "check",
                if page.state.selection_mode {
                    "cancelSelectBtn"
                } else {
                    "selectBtn"
                },
            ),
        ]);
    }
    items.push(("mcp-btn-backups", "rotateCcw", "btnBackups"));
    let mut menu = view()
        .test_id("mcp-more-menu")
        .flex()
        .flex_col()
        .w(px(192.))
        .p(px(5.))
        .rounded(px(12.));
    for (id, icon, label) in items {
        menu = menu.child(
            toolbar::keyboard_target(view().test_id(id), mode)
                .role(AccessibilityRole::Button)
                .label(ms(page.locale, label))
                .flex()
                .items_center()
                .h(px(32.))
                .px(px(8.))
                .gap(px(8.))
                .rounded(px(7.))
                .text_size(px(11.))
                .hover(move |s| s.bg(Token::CardHover.color(mode)))
                .child(crate::icons::icon(icon, 14., Token::FgMuted.color(mode)))
                .child(text(ms(page.locale, label)))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.state.more_open = false;
                    match id {
                        "mcp-btn-sync" => page.sync_all(cx),
                        "mcp-btn-probe-all" => actions::probe_all(page, cx),
                        "mcp-btn-backups" => actions::open_backups(page, cx),
                        "mcp-sort-toggle" => {
                            page.state.sort_order = match page.state.sort_order {
                                SortOrder::Asc => SortOrder::Desc,
                                SortOrder::Desc => SortOrder::Asc,
                            }
                        }
                        "mcp-select-toggle" => {
                            page.state.selection_mode = !page.state.selection_mode;
                            if !page.state.selection_mode {
                                page.state.selected_names.clear();
                            }
                        }
                        _ => {}
                    }
                    cx.notify();
                })),
        );
    }
    menu
}

/// 监控页签的「刷新」：读取中转圈、置灰。
fn calls_refresh_button(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> View {
    let loading = page.state.calls.activity_loading && page.page_active;
    let ink = Token::FgMuted.color(mode);
    let mut button = view()
        .test_id("mcp-calls-refresh")
        .role(AccessibilityRole::Button)
        .label(ms(page.locale, "callsRefresh"))
        .tooltip(crate::chrome::tip(ms(page.locale, "callsRefresh")))
        .flex()
        .items_center()
        .justify_center()
        .size(px(toolbar::BAR_H))
        .rounded(px(toolbar::BAR_RADIUS))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .cursor_pointer()
        .hover(move |s| s.bg(Token::PanelHover.color(mode)))
        .child(if loading {
            crate::icons::spin("mcp-calls-refresh-spin".to_owned(), "refresh", 14., ink)
        } else {
            crate::icons::icon("refresh", 14., ink)
        });
    if !page.state.calls.activity_loading {
        button = toolbar::keyboard_target(button, mode).on_press(cx.listener(
            |page, cx, _event: &PressEvent| {
                if !page.state.calls.activity_loading {
                    actions::refresh_calls(page, cx);
                }
                cx.notify();
            },
        ));
    } else {
        button = button.opacity(0.5);
    }
    button
}

/// 监控页签的「清空记录」：确认卡放行才清（Kit 的 `callsClearConfirm*`）。
fn calls_clear_button(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> View {
    let clearing = page.state.calls.clearing;
    let ink = Token::FgMuted.color(mode);
    let mut button = view()
        .test_id("mcp-calls-clear")
        .role(AccessibilityRole::Button)
        .label(ms(page.locale, "callsClear"))
        .tooltip(crate::chrome::tip(ms(page.locale, "callsClear")))
        .flex()
        .items_center()
        .justify_center()
        .size(px(toolbar::BAR_H))
        .rounded(px(toolbar::BAR_RADIUS))
        .border_1()
        .border_color(Token::Border.color(mode))
        .bg(Token::Card.color(mode))
        .cursor_pointer()
        .hover(move |s| s.bg(Token::PanelHover.color(mode)))
        .child(crate::icons::icon("trash", 14., ink));
    if !clearing {
        button = toolbar::keyboard_target(button, mode).on_press(cx.listener(
            |page, cx, _event: &PressEvent| {
                if page.state.calls.clearing {
                    return;
                }
                let locale = page.locale;
                crate::dialog::Confirm {
                    title: ms(locale, "callsClearConfirmTitle"),
                    body: ms(locale, "callsClearConfirmBody"),
                    ok: ms(locale, "callsClearConfirmOk"),
                }
                .open(cx, |page, cx| {
                    actions::clear_calls(page, cx);
                });
                cx.notify();
            },
        ));
    } else {
        button = button.opacity(0.5);
    }
    button
}
