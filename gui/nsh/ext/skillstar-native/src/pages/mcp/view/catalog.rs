//! 「服务」与「商店」两个页签的正文骨架：状态摘要行（计数 + 探测中 + 状态筛选）、
//! 服务列表（虚拟行）、空 / 无匹配 / 加载骨架，商店的筛选行、骨架与卡片网格。

use std::rc::Rc;

use nsh_core::prelude::*;

use super::super::{
    mcp_strings::ms,
    state_filters::{McpTab, StatusFilter, paused_count, quick_agents},
    store_state::filter_store_items,
    types::McpAgentTarget,
    view::{McpPage, PageCx, selected_state},
};
use crate::{
    card_shell,
    layout::PAGE_PAD,
    theme::{ThemeMode, Token},
};

/// 状态摘要行：可见数 / 总数、探测中转圈、暂停筛选胶囊（有暂停的服务才有）。
fn status_summary(page: &McpPage, visible: usize, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    let total = page.state.servers.len();
    let number = if total == visible {
        total.to_string()
    } else {
        format!("{visible} / {total}")
    };
    let mut bar = view()
        .test_id("mcp-status-summary")
        .flex()
        .items_center()
        .gap(px(10.))
        .h(px(34.))
        .pt(px(6.))
        .px(px(PAGE_PAD))
        .flex_shrink_0()
        .text_size(px(11.))
        .line_height(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(Token::FgMuted.color(mode))
        .child(text(format!("{} {}", number, ms(page.locale, "countSuffix"))))
        .children((!page.state.probing.is_empty()).then(|| {
            view()
                .flex()
                .gap(px(4.))
                .items_center()
                .text_size(px(10.))
                .text_color(Token::AccentFg.color(mode))
                .child(crate::icons::spin(
                    "mcp-checking".into(),
                    "loader",
                    12.,
                    Token::AccentFg.color(mode),
                ))
                .child(text(ms(page.locale, "probingShort")))
                .into_element()
        }))
        .child(view().flex_1());
    if paused_count(&page.state.servers) > 0 {
        let mut switches = view().flex().gap(px(4.)).items_center();
        for (filter, label) in [
            (StatusFilter::All, "statusFilterAll"),
            (StatusFilter::Active, "statusFilterActive"),
            (StatusFilter::Paused, "statusFilterPaused"),
        ] {
            let selected = page.state.status_filter == filter;
            let mut pill = view()
                .test_id(&format!("mcp-status-filter-{}", filter.as_str()))
                .role(AccessibilityRole::Tab)
                .accessibility_state(selected_state(selected))
                .label(ms(page.locale, label))
                .h(px(24.))
                .px(px(9.))
                .flex()
                .items_center()
                .text_size(px(10.))
                .rounded(px(999.))
                .border_1()
                .cursor_pointer()
                .child(text(ms(page.locale, label)));
            if selected {
                pill = pill
                    .bg(Token::AccentSoft.color(mode))
                    .border_color(Token::AccentSoftEdge.color(mode))
                    .text_color(Token::AccentFg.color(mode))
                    .font_weight(FontWeight::SEMIBOLD);
            } else {
                pill = pill
                    .border_color(transparent_black())
                    .hover(move |s| s.bg(Token::PanelHover.color(mode)));
            }
            switches = switches.child(
                pill.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    page.state.status_filter = filter;
                    cx.notify();
                })),
            );
        }
        bar = bar.child(switches);
    }
    bar.into_element()
}

/// 「服务」页签：提醒条、摘要行、虚拟列表（或占位）、批量胶囊。
pub(super) fn library(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    let visible = page.state.visible_server_indices();
    let batch_bar = page
        .state
        .selection_mode
        .then(|| super::discovery::batch_bar(page, &visible, cx));
    let mut root = view()
        .test_id("mcp-scroll")
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .min_h(px(0.));
    // 提醒条（同步失败、发现的服务）和摘要行会来去，各占自己的区域，不参与这一列里无键
    // 兄弟的对位（[`Cx::transient`]）。直接做兄弟的话它们一出现，下面的列表就被顶到别的
    // 节点上整块重来，滚回顶上。空区域不占位，版面和原来一样。
    root = root
        .child(cx.transient(move |page, cx| {
            (!page.state.warnings.is_empty() || !page.state.found.is_empty()).then(|| {
                let mut strips = view()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .px(px(PAGE_PAD))
                    .pt(px(10.));
                if !page.state.warnings.is_empty() {
                    strips = strips.child(super::discovery::warning_strip(page, cx));
                }
                if !page.state.found.is_empty() {
                    strips = strips.child(super::discovery::found_strip(page, cx));
                }
                strips
            })
        }))
        .child(cx.transient(move |page, cx| {
            (!page.state.servers.is_empty()).then(|| {
                let count = page.state.visible_server_indices().len();
                status_summary(page, count, cx, mode)
            })
        }));
    if visible.is_empty() {
        root = root.child(library_placeholder(page, cx, mode));
    } else {
        let quick = quick_agents(&page.state.agents, &page.state.servers);
        // 行闭包要活过这次渲染：状态快照、可见下标和句柄各克隆一份再 move 进去。
        let row_ctx = Rc::new(LibraryRowCtx {
            state: Rc::new(page.state.clone()),
            indices: visible,
            quick: quick.to_vec(),
            cx: cx.clone(),
            locale: page.locale,
        });
        let count = row_ctx.indices.len();
        let selection_mode = row_ctx.state.selection_mode;
        // 格子的内容只构建一次：行闭包回 `dynamic`，在里面响应式地读 `at.index()`。
        let rows = list(count, {
            let row_ctx = row_ctx.clone();
            move |at| {
                let row_ctx = row_ctx.clone();
                dynamic(move || library_row(&row_ctx, at.index()))
            }
        })
            .estimated_item_size(px(78.))
            .pt(px(6.))
            .pb(px(if selection_mode { 66. } else { 10. }))
            .flex_1()
            .min_h(px(0.));
        root = root.child(
            view()
                .test_id("mcp-library-list")
                .flex_1()
                .min_h(px(0.))
                .child(rows),
        );
    }
    root = root.children(batch_bar);
    root.into_element()
}

/// 一行服务的入参（行闭包要活过这次渲染，入参打包成一份 owned 快照再 move 进去）。
struct LibraryRowCtx {
    state: Rc<super::super::view::McpPageState>,
    /// 筛选排序后的服务下标。
    indices: Vec<usize>,
    quick: Vec<McpAgentTarget>,
    cx: PageCx,
    locale: crate::i18n::Locale,
}

fn library_row(ctx: &LibraryRowCtx, at: usize) -> AnyElement {
    let Some(index) = ctx.indices.get(at) else {
        return view().into_element();
    };
    let Some(server) = ctx.state.servers.get(*index) else {
        return view().into_element();
    };
    view()
        .key(format!("row-{at}"))
        .w_full()
        .h(px(78.))
        .px(px(PAGE_PAD))
        .child(super::server::server_row(
            &ctx.state,
            ctx.locale,
            server,
            &ctx.quick,
            &ctx.cx,
        ))
        .into_element()
}

fn library_placeholder(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    if page.state.loading && page.state.servers.is_empty() {
        let mut skeleton = view()
            .test_id("mcp-library-skeleton")
            .flex()
            .flex_col()
            .gap(px(10.))
            .px(px(PAGE_PAD))
            .pt(px(6.))
            .pb(px(20.))
            .w_full();
        for index in 0..5 {
            skeleton = skeleton.child(
                view()
                    .test_id(&format!("mcp-skel-{index}"))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .w_full()
                    .h(px(68.))
                    .px(px(14.))
                    .rounded(px(14.))
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Card.color(mode))
                    .flex_shrink_0()
                    .child(
                        view()
                            .test_id(&format!("mcp-skel-{index}-icon"))
                            .w(px(36.))
                            .h(px(36.))
                            .rounded(px(10.))
                            .bg(Token::Well.color(mode))
                            .flex_shrink_0(),
                    )
                    .child(
                        view()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(6.))
                            .child(
                                view()
                                    .test_id(&format!("mcp-skel-{index}-name"))
                                    .w(px(crate::layout::CARD_ROW_W * 0.32))
                                    .h(px(14.))
                                    .rounded(px(6.))
                                    .bg(Token::Well.color(mode)),
                            )
                            .child(
                                view()
                                    .test_id(&format!("mcp-skel-{index}-cmd"))
                                    .w(px(crate::layout::CARD_ROW_W * 0.58))
                                    .h(px(12.))
                                    .rounded(px(5.))
                                    .opacity(0.5)
                                    .bg(Token::Well.color(mode)),
                            ),
                    )
                    .child(
                        view()
                            .test_id(&format!("mcp-skel-{index}-switch"))
                            .w(px(38.))
                            .h(px(22.))
                            .rounded(px(11.))
                            .opacity(0.5)
                            .bg(Token::Well.color(mode))
                            .flex_shrink_0(),
                    ),
            );
        }
        return skeleton.into_element();
    }
    if !page.state.servers.is_empty() {
        return view()
            .test_id("mcp-no-match")
            .flex()
            .flex_col()
            .flex_1()
            .gap(px(6.))
            .items_center()
            .justify_center()
            .text_size(px(11.))
            .text_color(Token::FgMuted.color(mode))
            .child(crate::icons::icon("search", 20., Token::FgFaint.color(mode)))
            .child(text(ms(page.locale, "noMatchTitle")))
            .into_element();
    }
    view()
        .test_id("mcp-empty-state")
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w_full()
        .flex_1()
        .gap(px(10.))
        .px(px(24.))
        .pb(px(10.))
        .child(
            view()
                .flex()
                .items_center()
                .justify_center()
                .relative()
                .top(px(6.))
                .w(px(52.))
                .h(px(52.))
                .rounded(px(999.))
                .border_1()
                .border_color(Token::Border.color(mode))
                .bg(Token::Well.color(mode))
                .child(crate::icons::icon("server", 22., Token::FgMuted.color(mode))),
        )
        .child(
            view()
                .test_id("mcp-empty-title")
                .relative()
                .top(px(3.))
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(ms(page.locale, "emptyManagedTitle"))),
        )
        .child(
            view()
                .test_id("mcp-empty-body")
                .relative()
                .top(px(0.5))
                .text_size(px(11.))
                .line_height(px(18.))
                .text_color(Token::FgMuted.color(mode))
                .max_w(px(420.))
                .child(text(ms(page.locale, "emptyManagedBody"))),
        )
        .child(
            view()
                .test_id("mcp-empty-actions")
                .flex()
                .gap(px(8.))
                .mt(px(4.))
                .child(
                    view()
                        .test_id("mcp-empty-store")
                        .role(AccessibilityRole::Button)
                        .label(ms(page.locale, "emptyStoreBtn"))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .h(px(32.))
                        .px(px(14.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Token::Accent.color(mode))
                        .bg(Token::Accent.color(mode))
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(Token::OnAccent.color(mode))
                        .child(crate::icons::icon("store", 14., Token::OnAccent.color(mode)))
                        .child(text(ms(page.locale, "emptyStoreBtn")))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.select_tab(McpTab::Store, cx);
                            cx.notify();
                        })),
                )
                .child(
                    view()
                        .test_id("mcp-empty-new")
                        .role(AccessibilityRole::Button)
                        .label(ms(page.locale, "emptyAddBtn"))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .h(px(32.))
                        .px(px(14.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Token::Border.color(mode))
                        .bg(Token::Well.color(mode))
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(Token::Fg.color(mode))
                        .child(crate::icons::icon("plus", 14., Token::FgMuted.color(mode)))
                        .child(text(ms(page.locale, "emptyAddBtn")))
                        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                            page.open_new_server_editor();
                            cx.notify();
                        })),
                ),
        )
        .into_element()
}

/// 「商店」页签：筛选行、量宽、加载骨架 / 空态 / 卡片网格。
pub(super) fn store_body(page: &McpPage, cx: &PageCx, mode: ThemeMode) -> AnyElement {
    let mut root = view()
        .test_id("mcp-store-view")
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .min_w(px(0.))
        .overflow_hidden();
    // 这里不再留内边距：面板那一层（`body`）已经留了 PAGE_PAD，商店的筛选行和卡片格与
    // 顶栏两缘齐平、铺满内容宽（默认窗口下三列 336 的卡，和 Kit 一样）。再留一层的话
    // 量到的宽度少 80，三列会变两列。
    root = root
        .child(super::store::store_filters(page, cx))
        .child(card_shell::measured(
            view().flex().flex_col(),
            &page.state.store_width,
            false,
            0.,
            cx,
        ));
    if page.state.store_loading && page.state.store_items.is_empty() {
        if page.store_delay {
            return root.into_element();
        }
        let mut skeleton = view()
            .test_id("mcp-store-skeletons")
            .flex()
            .flex_wrap()
            .gap(px(crate::layout::CARD_GAP))
            .w_full()
            .pt(px(4.))
            .pb(px(20.));
        for index in 0..6 {
            skeleton = skeleton.child(
                view()
                    .test_id(&format!("mcp-store-skel-{index}"))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .w(px(page.state.store_width.card(false)))
                    .h(px(super::store::CARD_HEIGHT))
                    .rounded(px(16.))
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Card.color(mode))
                    .flex_shrink_0()
                    .child(
                        view()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .p(px(14.))
                            .child(
                                view()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        view()
                                            .test_id(&format!("mcp-store-skel-{index}-avatar"))
                                            .w(px(34.))
                                            .h(px(34.))
                                            .rounded(px(9.))
                                            .bg(Token::Well.color(mode))
                                            .flex_shrink_0(),
                                    )
                                    .child(
                                        view()
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .gap(px(5.))
                                            .child(
                                                view()
                                                    .test_id(&format!(
                                                        "mcp-store-skel-{index}-title"
                                                    ))
                                                    .w(px(crate::layout::SKILL_CARD_W * 0.58))
                                                    .h(px(14.))
                                                    .rounded(px(5.))
                                                    .bg(Token::Well.color(mode)),
                                            )
                                            .child(
                                                view()
                                                    .test_id(&format!(
                                                        "mcp-store-skel-{index}-pub"
                                                    ))
                                                    .w(px(crate::layout::SKILL_CARD_W * 0.36))
                                                    .h(px(11.))
                                                    .rounded(px(4.))
                                                    .opacity(0.5)
                                                    .bg(Token::Well.color(mode)),
                                            ),
                                    ),
                            )
                            .child(
                                view()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.))
                                    .child(
                                        view()
                                            .test_id(&format!("mcp-store-skel-{index}-d1"))
                                            .w(px(crate::layout::SKILL_CARD_W * 0.92))
                                            .h(px(12.))
                                            .rounded(px(4.))
                                            .opacity(0.5)
                                            .bg(Token::Well.color(mode)),
                                    )
                                    .child(
                                        view()
                                            .test_id(&format!("mcp-store-skel-{index}-d2"))
                                            .w(px(crate::layout::SKILL_CARD_W * 0.68))
                                            .h(px(12.))
                                            .rounded(px(4.))
                                            .opacity(0.5)
                                            .bg(Token::Well.color(mode)),
                                    ),
                            ),
                    )
                    .child(
                        view()
                            .flex()
                            .items_center()
                            .justify_between()
                            .h(px(38.))
                            .px(px(14.))
                            .border_t_1()
                            .border_color(Token::BorderSoft.color(mode))
                            .bg(Token::Well.color(mode))
                            .child(
                                view()
                                    .test_id(&format!("mcp-store-skel-{index}-meta"))
                                    .w(px(88.))
                                    .h(px(12.))
                                    .rounded(px(4.))
                                    .opacity(0.5)
                                    .bg(Token::Well.color(mode)),
                            )
                            .child(
                                view()
                                    .test_id(&format!("mcp-store-skel-{index}-cta"))
                                    .w(px(64.))
                                    .h(px(26.))
                                    .rounded(px(7.))
                                    .bg(Token::Well.color(mode)),
                            ),
                    ),
            );
        }
        return root.child(skeleton).into_element();
    }
    let id_to_idx: std::collections::HashMap<&str, usize> = page
        .state
        .store_items
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.as_str(), i))
        .collect();
    let items: Vec<usize> = filter_store_items(&page.state.store_items, page.state.store_filter)
        .iter()
        .filter_map(|item| id_to_idx.get(item.id.as_str()).copied())
        .collect();
    if items.is_empty() {
        let mut empty = view()
            .test_id("mcp-store-empty")
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .text_size(px(12.))
            .text_color(Token::FgMuted.color(mode))
            .child(
                view()
                    .flex()
                    .size(px(52.))
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_1()
                    .border_color(Token::Border.color(mode))
                    .bg(Token::Well.color(mode))
                    .child(crate::icons::icon("store", 20., Token::FgMuted.color(mode))),
            )
            .child(text(ms(page.locale, "storeEmpty")));
        if !page.state.store_online {
            empty = empty.child(
                view()
                    .test_id("mcp-store-try-online")
                    .role(AccessibilityRole::Button)
                    .label(ms(page.locale, "storeTryOnlineBtn"))
                    .cursor_pointer()
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(32.))
                    .px(px(14.))
                    .rounded(px(8.))
                    .bg(Token::Accent.color(mode))
                    .text_size(px(11.))
                    .text_color(Token::OnAccent.color(mode))
                    .child(crate::icons::icon("globe", 13., Token::OnAccent.color(mode)))
                    .child(text(ms(page.locale, "storeTryOnlineBtn")))
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.set_store_online(true, cx);
                        cx.notify();
                    })),
            );
        }
        return root.child(empty).into_element();
    }
    let columns = page.state.store_width.columns(false).max(1);
    let gap = crate::layout::CARD_GAP;
    let rows = items.len().div_ceil(columns);
    // 行闭包要活过这次渲染：条目下标和量到的卡宽各克隆一份再 move 进去。
    let row_ctx = Rc::new(StoreRowCtx {
        state: Rc::new(page.state.clone()),
        items,
        columns,
        gap,
        cx: cx.clone(),
        locale: page.locale,
    });
    // 格子的内容只构建一次：行闭包回 `dynamic`，在里面响应式地读 `at.index()`。
    let grid = list(rows, {
        let row_ctx = row_ctx.clone();
        move |at| {
            let row_ctx = row_ctx.clone();
            dynamic(move || store_row(&row_ctx, at.index()))
        }
    })
    .row_gap(px(gap))
    .estimated_item_size(px(super::store::CARD_HEIGHT + gap))
        .pt(px(4.))
        .pb(px(20.))
        .flex_1()
        .min_h(px(0.));
    root.child(view().test_id("mcp-store-grid").min_h(px(0.)).flex_1().child(grid))
        .into_element()
}

/// 一排商店卡的入参（行闭包要活过这次渲染，入参打包成一份 owned 快照再 move 进去）。
struct StoreRowCtx {
    state: Rc<super::super::view::McpPageState>,
    /// 筛选后的条目下标。
    items: Vec<usize>,
    columns: usize,
    gap: f32,
    cx: PageCx,
    locale: crate::i18n::Locale,
}

fn store_row(ctx: &StoreRowCtx, row: usize) -> AnyElement {
    let start = row * ctx.columns;
    let end = (start + ctx.columns).min(ctx.items.len());
    let cards: Vec<AnyElement> = ctx.items[start..end]
        .iter()
        .filter_map(|&index| ctx.state.store_items.get(index))
        .map(|item| super::store::store_card(&ctx.state, ctx.locale, item, &ctx.cx))
        .collect();
    view()
        .key(format!("row-{row}"))
        .flex()
        .w_full()
        .items_start()
        .gap(px(ctx.gap))
        .h(px(super::store::CARD_HEIGHT + ctx.gap))
        .children(cards)
        .into_element()
}
