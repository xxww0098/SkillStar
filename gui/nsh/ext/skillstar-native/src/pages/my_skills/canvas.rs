//! 技能看板：骨架屏、错误条、两种空态和卡片列表（Kit 的 `view/canvas.rs`）。
//!
//! 行的闭包要活过这次渲染：数据快照、量到的容器宽和页面句柄各克隆一份打进
//! [`RowCtx`] 再 move 进 `list`（照卡组页 `view/board.rs` 的写法）。

use std::rc::Rc;

use nsh_core::prelude::*;

use super::{MySkillsPage, view::PageCx};
use super::canvas_card::skill_card;
use crate::{
    card_shell,
    i18n::t,
    layout::{CARD_GAP, PAGE_PAD, SKILL_CARD_H, SKILL_SCROLL_PB, SKILL_SCROLL_PT},
    pages::my_skills::{
        empty_states::{connection_failed_text, empty_search_desc_key, is_empty_library, is_empty_search},
        filters::AgentProfileRecord,
    },
    theme::{Token, mode},
};

pub(super) fn canvas(page: &MySkillsPage, cx: &PageCx) -> AnyElement {
    let theme = mode().get();
    if page.state.loading {
        return skeleton(page.state.view_list, theme);
    }
    if let Some(error) = &page.state.error {
        return view()
            .test_id("my-skills-error")
            .child(text(connection_failed_text(page.locale, error)))
            .into_element();
    }
    let skills = crate::pages::my_skills::filters::filtered_indices(
        &page.state.skills,
        &page.state.profiles,
        &page.state.query_state(),
    );
    if is_empty_library(page.state.skills.len()) {
        return empty_library(page, theme, cx);
    }
    if is_empty_search(page.state.skills.len(), skills.len()) {
        return empty_search(page, theme, cx);
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let targetable = page.state.targetable_profiles();
    let detail = page.state.selected_skill.is_some();
    let list_mode = page.state.view_list;
    let rows = page.board_width.row_count(skills.len(), detail);
    let stride = page.board_width.row_stride(list_mode, detail);
    let row_ctx = Rc::new(RowCtx {
        state: Rc::new(page.state.clone()),
        batch: page.state.selected_batch.clone(),
        selected_skill: page.state.selected_skill.clone(),
        pending: page.links.pending.clone(),
        drawer_lookup: page.drawer_lookup.clone(),
        choices: page.state.description_choices.clone(),
        busy: page.state.busy.clone(),
        updating_batch: page.state.updating_batch.clone(),
        settled: page.state.settled_updates.clone(),
        indices: skills,
        targetable,
        board_width: page.board_width.clone(),
        cx: cx.clone(),
        detail,
        list_mode,
        width: page.board_width.card(detail),
        locale: page.locale,
        home,
    });
    let board = view()
        .test_id("skills-board")
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w_full();
    let board = card_shell::measured(board, &page.board_width, detail, PAGE_PAD, cx);
    let board = board
        .px(px(PAGE_PAD))
        .pt(px(SKILL_SCROLL_PT))
        .pb(px(SKILL_SCROLL_PB));
    // `estimated_item_size` 是行自己的高、不含缝（引擎按 estimated + gap 算步长）；
    // `stride` 是含缝的步长（skill_cards 的看板同款）。
    // 行闭包只建一次：`at.index()` 要在 `dynamic` 里读，格子被回收去显示另一行时
    // 才会跟着重绑（nsh-core 的 virtual_list：Each cell's content is made once）。
    let row_gap = if list_mode { card_shell::LIST_GAP } else { CARD_GAP };
    let card_list = list(rows, move |at| {
        let row_ctx = row_ctx.clone();
        dynamic(move || board_row(&row_ctx, at.index()))
    })
        // 网格和列表是同一个 `list` 换行高：按视图给不同的 key，切视图时是一张新表
        // （卡组页同款）。不换 key 的话旧表量过的行高还记着，新行高一行行量回去时
        // 滚动锚定把偏移一路顶走，`reset` 回不到顶（对齐用例量到：不换 key 时切回
        // 网格，第一张卡停在 s5x 的行上，`scroll_to(0)` 顶不动）。
        .key(if list_mode {
            "skills-board-list"
        } else {
            "skills-board-grid"
        })
        .row_gap(px(row_gap))
        .estimated_item_size(px(stride - row_gap))
        .viewport(ListViewport::Parent);
    let scroller = crate::chrome::scroller()
        .test_id("skills-scroll")
        .smooth_wheel(true)
        .w_full()
        .child(board.child(card_list));
    let board = page.board_scroll.surface(scroller, theme, page.locale);
    let mut container = view()
        .test_id("skills-content")
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .min_w(px(0.))
        .overflow_hidden()
        .child(
            view()
                .test_id("skills-body")
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .child(board),
        );
    if !page.state.selected_batch.is_empty() {
        // Keep an outside press on the board from also toggling the drawer
        // while the popover is being dismissed. The selection bar stays above.
        if page.state.link_menu_open && page.state.busy.is_none() {
            container = container.child(
                view()
                    .test_id("batch-link-backdrop")
                    .absolute()
                    .inset_0()
                    .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                        page.state.link_menu_open = false;
                        cx.notify();
                    })),
            );
        }
        container = container.child(super::selection::selection_bar(page, cx));
    }
    container.into_element()
}

/// 注册表还没读回来时的占位（六块卡样）。
fn skeleton(list_mode: bool, theme: crate::theme::ThemeMode) -> AnyElement {
    let mut container = view()
        .test_id("skills-skeleton")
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
            .test_id(&format!("skill-skel-{index}"))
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
            block.w(px(crate::layout::SKILL_CARD_W))
        };
        // 三行占位条挂在块的壳里（Kit 同款：块是一整张卡片样的块，条在块内；
        // 挂错一层的话屏上只有三条灰线，块的边框圆角底色全丢）。
        container = container.child(
            block
                .child(
                    view()
                        .test_id(&format!("skills-load-{index}-title"))
                        .h(px(16.0))
                        .w(px(140.0))
                        .rounded(px(6.0))
                        .bg(Token::Well.color(theme)),
                )
                .child(
                    view()
                        .test_id(&format!("skills-load-{index}-line"))
                        .h(px(12.0))
                        .w_full()
                        .rounded(px(6.0))
                        .opacity(0.5)
                        .bg(Token::Well.color(theme)),
                )
                .child(
                    view()
                        .test_id(&format!("skills-load-{index}-meta"))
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

/// 一张技能都没有：标题、描述和「去市场看看」。
fn empty_library(page: &MySkillsPage, theme: crate::theme::ThemeMode, cx: &PageCx) -> AnyElement {
    view()
        .test_id("skills-content")
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w_full()
        .flex_1()
        .gap(px(8.0))
        .p(px(48.0))
        .child(
            text(t(page.locale, "emptyState.mySkillsTitle").to_string())
                .test_id("my-skills-empty-title")
                .text_size(px(16.0))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            text(t(page.locale, "emptyState.mySkillsDesc").to_string())
                .test_id("my-skills-empty-desc")
                .text_size(px(12.0))
                .text_color(Token::FgMuted.color(theme)),
        )
        .child(
            view()
                .test_id("my-skills-goto-marketplace")
                .cursor_pointer()
                .flex()
                .items_center()
                .h(px(32.0))
                .px(px(12.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(Token::Border.color(theme))
                .text_size(px(12.0))
                .child(text(t(page.locale, "emptyState.mySkillsCta").to_string()))
                .on_press(cx.listener(|_page, cx, _event: &PressEvent| {
                    cx.emit(crate::events::ShellEvent::SelectPage(crate::nav::PageId::Marketplace));
                })),
        )
        .into_element()
}

/// 库里有技能但检索词筛掉了全部：「清掉筛选」。
fn empty_search(page: &MySkillsPage, theme: crate::theme::ThemeMode, cx: &PageCx) -> AnyElement {
    view()
        .test_id("skills-content")
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w_full()
        .flex_1()
        .gap(px(8.0))
        .p(px(48.0))
        .child(
            text(t(page.locale, "emptyState.noMatchingTitle").to_string())
                .test_id("my-skills-empty-title")
                .text_size(px(16.0))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            text(t(page.locale, empty_search_desc_key(&page.state.search_query)).to_string())
                .test_id("my-skills-empty-desc")
                .text_size(px(12.0))
                .text_color(Token::FgMuted.color(theme)),
        )
        .child(
            view()
                .test_id("my-skills-clear-search")
                .h(px(32.0))
                .px(px(12.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(Token::Border.color(theme))
                .text_size(px(12.0))
                .child(text(t(page.locale, "settings.clearAgentFilters").to_string()))
                .on_press(cx.listener(|page, cx, _event: &PressEvent| {
                    page.state.clear_filters();
                    cx.notify();
                })),
        )
        .into_element()
}

/// 一行卡片的入参（行闭包要活过这次渲染，入参打包成一份 owned 快照再 move 进去）。
pub(super) struct RowCtx {
    pub(super) state: Rc<crate::pages::my_skills::state::MySkillsState>,
    pub(super) batch: std::collections::BTreeSet<String>,
    pub(super) selected_skill: Option<String>,
    pub(super) pending: std::collections::BTreeSet<String>,
    pub(super) drawer_lookup: std::collections::BTreeMap<String, String>,
    pub(super) choices: std::collections::BTreeMap<String, bool>,
    pub(super) busy: Option<String>,
    pub(super) updating_batch: std::collections::BTreeSet<String>,
    pub(super) settled: std::collections::BTreeMap<String, super::updates::SettledUpdateOutcome>,
    pub(super) indices: Vec<usize>,
    pub(super) targetable: Vec<AgentProfileRecord>,
    pub(super) board_width: card_shell::BoardWidth,
    pub(super) cx: PageCx,
    pub(super) detail: bool,
    pub(super) list_mode: bool,
    pub(super) width: f32,
    pub(super) locale: crate::i18n::Locale,
    pub(super) home: String,
}

/// 一行卡片（网格一行一排，列表一行竖排 columns 张）。
fn board_row(ctx: &RowCtx, row: usize) -> AnyElement {
    let theme = mode().get();
    let range = ctx.board_width.row_range(row, ctx.indices.len(), ctx.detail);
    // 虚拟列表已管理行复用。只有带独立横向滚动位置的长轨道需要按行重建。
    let mut line = view().flex().flex_col();
    if ctx.targetable.len() > crate::chrome::agent_rail::RAIL_MAX_VISIBLE {
        line = line.key(format!("row-{row}"));
    }
    line = if ctx.list_mode {
        line.gap(px(card_shell::LIST_GAP))
    } else {
        line.flex_row().gap(px(CARD_GAP))
    };
    for index in range {
        let Some(skill_index) = ctx.indices.get(index) else {
            continue;
        };
        let Some(skill) = ctx.state.skills.get(*skill_index) else {
            continue;
        };
        line = line.child(skill_card(ctx, skill, &ctx.home, &ctx.targetable, theme));
    }
    line.into_element()
}
