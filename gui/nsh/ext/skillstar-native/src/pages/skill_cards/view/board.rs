//! 看板：骨架屏、空态、无匹配，和卡片列表（右边带上详情抽屉）。
use std::rc::Rc;

use nsh_core::prelude::*;

use super::{PageCx, SkillCardsPage};
use crate::{
    card_shell,
    layout::{CARD_GAP, PAGE_PAD, SKILL_CARD_H, SKILL_CARD_W, SKILL_SCROLL_PB, SKILL_SCROLL_PT},
    pages::skill_cards::{deck_strings::dt, detail_drawer, state::SkillCardsState},
    theme::{ThemeMode, Token},
    toolbar::view_slot,
};

/// 顶栏的搜索框：`deck-search-editor`（检索词直接进 `state.search_query`）。
pub(super) fn search(page: &SkillCardsPage, cx: &PageCx, focus: bool) -> AnyElement {
    crate::chrome::field::field(
        cx,
        "deck-search-editor",
        &page.state.search_query,
        dt(page.locale, "skillCards.searchPlaceholder"),
        |page, text, _cx| page.state.search_query = text,
    )
    .request_focus(focus)
    .toolbar_search("deck-search", crate::theme::mode().get(), page.locale)
    .into_element()
}

/// 顶栏的匹配计数胶囊（`deck-count-filter`）。
pub(super) fn count_pill(page: &SkillCardsPage, theme: ThemeMode) -> View {
    let count = page.state.matching_decks().count().to_string();
    view()
        .test_id("deck-count-filter")
        .relative()
        .left(px(-1.0))
        .top(px(-1.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Well.color(theme))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(Token::Fg.color(theme))
        .child(crate::icons::icon("layers", 14.0, Token::AccentFg.color(theme)))
        .child(text(count))
}

/// 顶栏的「导入」按钮（`deck-import-btn`）。
pub(super) fn import_button(page: &SkillCardsPage, theme: ThemeMode, cx: &PageCx) -> View {
    crate::toolbar::keyboard_target(view().test_id("deck-import-btn"), theme)
        .role(AccessibilityRole::Button)
        .relative()
        .top(px(-1.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Input.color(theme))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(Token::Fg.color(theme))
        .child(crate::icons::icon("download", 14.0, Token::FgMuted.color(theme)))
        .child(text(dt(page.locale, "common.import")))
        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.open_import();
            cx.notify();
        }))
}

/// 顶栏的「新建卡组」按钮（`deck-new-btn`）。
pub(super) fn new_button(page: &SkillCardsPage, theme: ThemeMode, cx: &PageCx) -> View {
    crate::toolbar::keyboard_target(view().test_id("deck-new-btn"), theme)
        .role(AccessibilityRole::Button)
        .relative()
        .top(px(-1.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(32.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::Accent.color(theme))
        .bg(Token::Accent.color(theme))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(Token::OnAccent.color(theme))
        .child(crate::icons::icon("plus", 14.0, Token::OnAccent.color(theme)))
        .child(text(dt(page.locale, "skillCards.newGroup")))
        .on_press(cx.listener(|page, cx, _event: &PressEvent| {
            page.open_create_group(cx);
            cx.notify();
        }))
}

/// 顶栏的网格 / 列表视图切换（`deck-view-grid` / `deck-view-list`）。
pub(super) fn view_switcher(page: &SkillCardsPage, theme: ThemeMode, cx: &PageCx) -> View {
    view()
        .test_id("deck-view-switcher")
        .relative()
        .top(px(-1.0))
        .flex()
        .items_center()
        .gap(px(2.0))
        .h(px(32.0))
        .px(px(2.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(Token::Border.color(theme))
        .bg(Token::Well.color(theme))
        .child(
            view_slot(
                "deck-view-grid",
                "layoutGrid",
                dt(page.locale, "toolbar.viewGrid"),
                !page.state.view_list,
                theme,
            )
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                if page.state.view_list {
                    page.board_scroll.reset();
                    page.state.set_view_list(false);
                }
                cx.notify();
            })),
        )
        .child(
            view_slot(
                "deck-view-list",
                "list",
                dt(page.locale, "toolbar.viewList"),
                page.state.view_list,
                theme,
            )
            .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                if !page.state.view_list {
                    page.board_scroll.reset();
                    page.state.set_view_list(true);
                }
                cx.notify();
            })),
        )
}

/// 看板：按快照与骨架门分派到骨架 / 空态 / 无匹配 / 卡片列表。
pub(super) fn content(page: &SkillCardsPage, cx: &PageCx) -> AnyElement {
    let theme = crate::theme::mode().get();
    let skeleton_visible = page.snapshot.gate.is_shown();
    if !page.state.loaded && page.snapshot.active.is_some() && !skeleton_visible {
        // 页面刚激活、骨架还没亮起来的那几百毫秒：什么都不画（Kit 同款）。
        return view().into_element();
    }
    if !page.state.loaded || skeleton_visible {
        return skeleton(page.state.view_list, theme);
    }
    if page.state.decks.is_empty() {
        return empty(page, theme, cx);
    }
    if page.state.matching_decks().count() == 0 {
        return no_match(page, theme);
    }
    let detail = page.state.selected_deck().is_some();
    let board = view()
        .test_id("deck-grid")
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w_full();
    let board = card_shell::measured(board, &page.board_width, detail, PAGE_PAD, cx);
    let board = board
        .px(px(PAGE_PAD))
        .pt(px(SKILL_SCROLL_PT))
        .pb(px(SKILL_SCROLL_PB));
    let list_mode = page.state.view_list;
    let rows = page.board_width.row_count(page.state.matching_decks().count(), detail);
    let stride = page.board_width.row_stride(list_mode, detail);
    // 行闭包要活过这次渲染：数据快照（每轮重画重取）、量到的容器宽和句柄各克隆一份
    // 再 move 进去。
    let row_ctx = Rc::new(RowCtx {
        state: Rc::new(page.state.clone()),
        indices: page.state.matching_decks().map(|(at, _)| at).collect::<Vec<_>>(),
        board_width: page.board_width.clone(),
        cx: cx.clone(),
        detail,
        list_mode,
        width: page.board_width.card(detail),
        locale: page.locale,
    });
    // 行与行之间的缝（Kit 的每一行自带下边距）：网格是卡距 16，列表一行竖排 columns 张卡，
    // 行里行外都是 8。`estimated_item_size` 是行自己的高，不含这道缝；`row_stride` 含。
    let row_gap = if list_mode {
        card_shell::LIST_GAP
    } else {
        CARD_GAP
    };
    // 格子的内容只建一次：格子被回收去显示另一行时，引擎不重新调用行闭包，只重跑读了
    // `at.index()` 的绑定。所以整行包在 `dynamic` 里，下标在里面读。
    //
    // 网格和列表是同一个 `list` 换行高：按视图给不同的 key，切视图时是一张新表（Kit 同款）。
    // 不换 key 的话旧表量过的行高（网格的 160）还记着，新行高一行行量回去、滚过的行把
    // 滚动偏移一路顶走，`reset` 回不到顶。
    let deck_list = list(rows, move |at| {
        let row_ctx = row_ctx.clone();
        dynamic(move || board_row(&row_ctx, at.index()))
    })
    .key(if list_mode {
        "deck-board-list"
    } else {
        "deck-board-grid"
    })
    .row_gap(px(row_gap))
        .estimated_item_size(px(stride - row_gap))
        .viewport(ListViewport::Parent);
    let scroller = crate::chrome::scroller()
        .test_id("deck-board-scroll")
        .w_full()
        .child(board.child(deck_list));
    let grid = page.board_scroll.surface(scroller, theme, page.locale);
    if detail {
        return view()
            .flex()
            .flex_1()
            .min_h(px(0.0))
            .child(grid)
            .child(detail_drawer::detail_drawer(&page.state, page.locale, theme, cx))
            .into_element();
    }
    grid
}

/// 一行卡片的入参（行闭包要活过这次渲染，入参打包成一份 owned 快照再 move 进去）。
struct RowCtx {
    state: Rc<SkillCardsState>,
    /// 筛选后卡组的下标。
    indices: Vec<usize>,
    board_width: card_shell::BoardWidth,
    cx: PageCx,
    detail: bool,
    list_mode: bool,
    width: f32,
    locale: crate::i18n::Locale,
}

/// 一行卡片（网格一行一排，列表一行竖排 columns 张）。
fn board_row(ctx: &RowCtx, row: usize) -> AnyElement {
    let theme = crate::theme::mode().get();
    let range = ctx
        .board_width
        .row_range(row, ctx.indices.len(), ctx.detail);
    let mut line = view().key(format!("row-{row}")).flex().flex_col();
    line = if ctx.list_mode {
        line.gap(px(card_shell::LIST_GAP))
    } else {
        line.flex_row().gap(px(CARD_GAP))
    };
    for index in range {
        let Some(deck_index) = ctx.indices.get(index) else {
            continue;
        };
        let Some(deck) = ctx.state.decks.get(*deck_index) else {
            continue;
        };
        line = line.child(crate::pages::skill_cards::deck_card::deck_card(
            ctx.width, deck, &ctx.state, ctx.locale, theme, &ctx.cx,
        ));
    }
    line.into_element()
}

/// 注册表还没读回来（或门还没放行）时的占位。
fn skeleton(list_mode: bool, theme: ThemeMode) -> AnyElement {
    let mut container = view()
        .test_id("deck-skeleton")
        .flex()
        .gap(px(if list_mode { 8.0 } else { CARD_GAP }))
        .px(px(PAGE_PAD))
        .pt(px(SKILL_SCROLL_PT))
        .pb(px(SKILL_SCROLL_PB))
        .w_full();
    container = if list_mode {
        container.flex_col()
    } else {
        container.flex_wrap()
    };
    for index in 0..6usize {
        let mut block = view()
            .test_id(&format!("deck-skel-{index}"))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .p(px(14.0))
            .rounded(px(16.0))
            .border_1()
            .border_color(Token::Border.color(theme))
            .bg(Token::Card.color(theme))
            .flex_shrink_0()
            .h(px(SKILL_CARD_H));
        block = if list_mode {
            block.w_full()
        } else {
            block.w(px(SKILL_CARD_W))
        };
        // 整张占位卡明暗脉动照 Kit（2 秒一轮、每秒 20 帧）；系统开了「减少动态效果」就静止。
        let block = if crate::motion::motion_enabled() {
            block.animation(crate::motion::pulse(2000.0))
        } else {
            block
        };
        // 三根灰条装在卡壳里（Kit 的 `deck-skel-{n}` 是整张占位卡）。
        container = container.child(
            block
                .child(
                    view()
                        .test_id(&format!("deck-skel-{index}-title"))
                        .h(px(16.0))
                        .w(px(140.0))
                        .rounded(px(6.0))
                        .bg(Token::Well.color(theme)),
                )
                .child(
                    view()
                        .test_id(&format!("deck-skel-{index}-line"))
                        .h(px(12.0))
                        .w_full()
                        .rounded(px(6.0))
                        .opacity(0.5)
                        .bg(Token::Well.color(theme)),
                )
                .child(
                    view()
                        .test_id(&format!("deck-skel-{index}-meta"))
                        .h(px(12.0))
                        .w(px(200.0))
                        .rounded(px(6.0))
                        .opacity(0.5)
                        .bg(Token::Well.color(theme)),
                ),
        );
    }
    container.into_element()
}

/// 一张卡组都没有：图标 + 标题 + 描述 + 「创建第一个卡组」。
fn empty(page: &SkillCardsPage, theme: ThemeMode, cx: &PageCx) -> AnyElement {
    let locale = page.locale;
    view()
        .test_id("deck-empty")
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w_full()
        .flex_1()
        .gap(px(12.0))
        .child(
            view()
                .test_id("deck-empty-icon")
                .flex()
                .items_center()
                .justify_center()
                .size(px(56.0))
                .rounded(px(16.0))
                .bg(Token::AccentSoft.color(theme))
                .border_1()
                .border_color(Token::Accent.color(theme))
                .child(crate::icons::icon("deck", 28.0, Token::AccentFg.color(theme))),
        )
        .child(
            text(dt(locale, "skillCards.emptyTitle"))
                .test_id("deck-empty-title")
                .text_size(px(17.0))
                .font_weight(FontWeight::BOLD)
                .text_color(Token::Fg.color(theme)),
        )
        .child(
            text(dt(locale, "skillCards.emptyDesc"))
                .test_id("deck-empty-desc")
                .max_w(px(360.0))
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(theme)),
        )
        .child(
            view()
                .test_id("deck-empty-create")
                .flex()
                .items_center()
                .gap(px(4.0))
                .h(px(32.0))
                .px(px(10.0))
                .rounded(px(10.0))
                .bg(Token::Accent.color(theme))
                .text_color(Token::AccentFg.color(theme))
                .text_size(px(12.0))
                .child(crate::icons::icon("plus", 14.0, Token::AccentFg.color(theme)))
                .child(text(dt(locale, "skillCards.createFirst")))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.open_create_group(cx);
                    cx.notify();
                })),
        )
        .into_element()
}

/// 检索词筛掉了全部卡组。
fn no_match(page: &SkillCardsPage, theme: ThemeMode) -> AnyElement {
    let locale = page.locale;
    view()
        .test_id("deck-no-match")
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w_full()
        .flex_1()
        .gap(px(8.0))
        .child(crate::icons::icon("search", 32.0, Token::FgMuted.color(theme)))
        .child(
            text(dt(locale, "skillCards.noMatching"))
                .test_id("deck-no-match-title")
                .text_size(px(15.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(Token::Fg.color(theme)),
        )
        .child(
            text(dt(locale, "skillCards.tryDifferent"))
                .test_id("deck-no-match-desc")
                .max_w(px(360.0))
                .text_size(px(11.0))
                .text_color(Token::FgMuted.color(theme)),
        )
        .into_element()
}
