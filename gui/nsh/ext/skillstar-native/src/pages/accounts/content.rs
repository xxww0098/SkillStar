//! 账号页内容区（Kit 的 `view/content.rs`）：骨架、错误条、横幅、空态与无匹配、
//! 多选条、三视图的行区。整列统一内边距（`SKILL_SCROLL_PT` / `PAGE_PAD`、行距 12），
//! 空态与无匹配态上方没有横幅 / 错误条时把顶部内边距去掉，整组落在面板正中。
//! 卡片本体在 [`super::card`]，列表的表头在 [`super::list_view`]。

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::card;
use super::filter::AccountViewMode;
use super::list_view;
use super::state::BannerState;
use super::types::AccountView;
use super::view::{AccountsPage, PageCx};
use crate::card_shell;
use crate::chrome::reorder::scroll_grid_body;
use crate::theme::{ThemeMode, Token};

/// 内容区（含浮层的挂点：额度速览层）。
pub(super) fn content(page: &AccountsPage, cx: &PageCx, theme: ThemeMode) -> AnyElement {
    let mut inner = view()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .pt(px(crate::layout::SKILL_SCROLL_PT))
        .px(px(crate::layout::PAGE_PAD))
        .gap(px(12.0));
    if page.state.loading {
        return body_with(
            skeleton(page, theme),
            page.quota_popover_open && !page.native_quota,
            page.quota_popover_layer(cx),
        );
    }
    let rows = page.agent_rows();
    let visible = page.visible_rows();
    // 错误条、横幅和多选条（下面）会来去：各占自己的区域，不参与这一列里无键兄弟的对位
    // （[`Cx::transient`]）。直接做兄弟的话，它们一出现，行区就被顶到别的节点上整块重来，
    // 滚回顶上——勾一下卡片、后台刷新失败都会这样。空区域不占位，版面和原来一样。
    inner = inner
        .child(cx.transient(move |page, cx| {
            page.state
                .error
                .as_deref()
                .map(|error| error_alert(page, cx, error, theme))
        }))
        .child(cx.transient(move |page, cx| {
            page.state
                .banner
                .as_ref()
                .map(|banner| banner_alert(page, cx, banner, theme))
        }));
    // 空态与无匹配态撑满面板后居中。上方没有横幅时去掉内容列的顶部内边距，
    // 整组才落在面板正中，而不是偏下半个内边距。
    if (rows.is_empty() || visible.is_empty())
        && page.state.error.is_none()
        && page.state.banner.is_none()
    {
        inner = inner.pt(px(0.0));
    }
    if rows.is_empty() {
        return body_with(
            inner.child(empty_state(page, cx, theme)),
            page.quota_popover_open && !page.native_quota,
            page.quota_popover_layer(cx),
        );
    }
    let visible_ids: Vec<String> = visible.iter().map(|row| row.id.clone()).collect();
    // 选择栏只在有选中时出现，只读已选数；批量删除在工具栏（见 `toolbar`），
    // 刷新用工具栏原有的那枚。全选只有列表视图表头那一枚（见 `list_view`）；
    // 网格与紧凑视图没有全选入口，逐个勾选。
    inner = inner.child(cx.transient(move |page, _cx| {
        let count = visible_ids
            .iter()
            .filter(|id| page.state.selected_ids.contains(id))
            .count();
        (count > 0).then(|| selection_bar(page, count))
    }));
    if visible.is_empty() {
        return body_with(
            inner.child(no_match(page, cx, theme)),
            page.quota_popover_open && !page.native_quota,
            page.quota_popover_layer(cx),
        );
    }
    if page.state.view_mode == AccountViewMode::List {
        inner = inner
            .pb(px(crate::layout::PAGE_PAD))
            .child(list_view::table(page, cx, &visible, theme));
    } else {
        // 网格 / 紧凑：外层只管给行区让位，滚动容器在 `scroll_body`（它的 id 是视图名）。
        // 这时 view_mode 只能是网格或紧凑（列表在上面那个分支返回了）。
        let grid = page.state.view_mode == AccountViewMode::Grid;
        let mode_id = if grid { GRID_ROWS } else { COMPACT_ROWS };
        // 一行几张卡按行区量到的宽度算（第一帧还没量到，按放得下一行卡的默认宽度排；
        // 量到了要是变了，`measured` 让页面重画一轮）。拖动的列数用的也是它。
        let columns = page.board_width.columns(false).max(1);
        let wrapped = if grid {
            grid_rows(page, cx, &visible, columns)
        } else {
            compact_rows(page, cx, &visible, columns)
        };
        let scroller = card_shell::measured(
            view()
                .test_id("acct-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .w_full(),
            &page.board_width,
            false,
            0.0,
            cx,
        );
        inner = inner.child(scroller.child(scroll_grid_body(wrapped, mode_id)));
    }
    body_with(
        inner,
        page.quota_popover_open && !page.native_quota,
        page.quota_popover_layer(cx),
    )
}

/// 面板外壳（`accounts-content`）+ 内容列 + 额度速览浮层（开着时盖在行区上；画在托盘那扇
/// 独立窗里的时候页内不画）。
fn body_with(
    inner: nsh_core::element::View,
    popover_open: bool,
    popover: AnyElement,
) -> AnyElement {
    let mut body = view()
        .test_id("accounts-content")
        .flex_1()
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .min_w(px(0.0))
        .overflow_hidden()
        .child(inner);
    if popover_open {
        body = body.child(popover);
    }
    body.into_element()
}

/// 骨架（Kit 同款：三张卡片形的灰块，网格用额度卡宽、其余用技能卡宽）。
fn skeleton(page: &AccountsPage, theme: ThemeMode) -> nsh_core::element::View {
    let full_cards = page.state.view_mode == AccountViewMode::Grid;
    let card_w = if full_cards {
        crate::layout::QUOTA_CARD_W
    } else {
        crate::layout::SKILL_CARD_W
    };
    let mut skeleton = view()
        .test_id("acct-skeleton")
        .flex()
        .flex_wrap()
        .gap(px(crate::layout::CARD_GAP))
        .w_full();
    for index in 0..3 {
        let well = Token::Well.color(theme);
        skeleton = skeleton.child(
            view()
                .test_id(format!("acct-skel-{index}").as_str())
                .flex()
                .flex_col()
                .gap(px(8.0))
                .w(px(card_w))
                .py(px(10.0))
                .px(px(12.0))
                .rounded(px(12.0))
                .border_1()
                .border_color(Token::Border.color(theme))
                .bg(Token::Card.color(theme))
                .child(
                    view()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            view()
                                .test_id(format!("acct-skel-{index}-title").as_str())
                                .w(px(card_w * 0.56))
                                .h(px(14.0))
                                .rounded(px(6.0))
                                .bg(well),
                        )
                        .child(
                            view()
                                .test_id(format!("acct-skel-{index}-badge").as_str())
                                .w(px(46.0))
                                .h(px(18.0))
                                .rounded(px(999.0))
                                .opacity(0.5)
                                .bg(well),
                        ),
                )
                .child(
                    view()
                        .test_id(format!("acct-skel-{index}-sub").as_str())
                        .w(px(card_w * 0.74))
                        .h(px(11.0))
                        .rounded(px(5.0))
                        .opacity(0.5)
                        .bg(well),
                )
                .child(
                    view()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .p(px(10.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(Token::BorderSoft.color(theme))
                        .bg(well)
                        .child(
                            view()
                                .test_id(format!("acct-skel-{index}-q1").as_str())
                                .w(px(card_w * 0.86))
                                .h(px(10.0))
                                .rounded(px(5.0))
                                .bg(well),
                        )
                        .child(
                            view()
                                .test_id(format!("acct-skel-{index}-q2").as_str())
                                .w(px(card_w * 0.68))
                                .h(px(8.0))
                                .rounded(px(4.0))
                                .opacity(0.5)
                                .bg(well),
                        ),
                )
                .child(
                    view()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt(px(6.0))
                        .child(
                            view()
                                .test_id(format!("acct-skel-{index}-meta").as_str())
                                .w(px(card_w * 0.40))
                                .h(px(10.0))
                                .rounded(px(5.0))
                                .opacity(0.5)
                                .bg(well),
                        )
                        .child(
                            view()
                                .test_id(format!("acct-skel-{index}-act").as_str())
                                .w(px(58.0))
                                .h(px(22.0))
                                .rounded(px(999.0))
                                .bg(well),
                        ),
                ),
        );
    }
    skeleton
}

fn error_alert(_page: &AccountsPage, cx: &PageCx, error: &str, theme: ThemeMode) -> AnyElement {
    // Kit 的那一条：红描边的一行，消息在左，右边一枚 24×24 的叉（没有字）。
    view()
        .test_id("acct-error")
        .flex()
        .items_center()
        .gap(px(8.0))
        .p(px(8.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(Token::Danger.color(theme))
        .text_size(px(11.0))
        .text_color(Token::Danger.color(theme))
        .child(text(error.to_owned()).flex_1().min_w(px(0.0)))
        .child(
            view()
                .test_id("acct-error-close")
                .flex()
                .items_center()
                .justify_center()
                .size(px(24.0))
                .rounded(px(6.0))
                .flex_shrink_0()
                .on_press(cx.listener(|page, cx, _: &PressEvent| {
                    page.state.dismiss_error();
                    cx.notify();
                }))
                .child(crate::icons::icon("x", 14.0, Token::FgMuted.color(theme))),
        )
        .into_element()
}

fn banner_alert(
    page: &AccountsPage,
    cx: &PageCx,
    banner: &BannerState,
    theme: ThemeMode,
) -> AnyElement {
    let retryable = banner.retry_id.clone();
    view()
        .test_id("acct-banner")
        .flex()
        .items_center()
        .gap(px(8.0))
        .p(px(8.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(Token::Info.color(theme))
        .text_size(px(11.0))
        .child(text(banner.text.clone()).flex_1().min_w(px(0.0)))
        .children(retryable.map(|id| {
            view()
                .test_id("acct-banner-retry")
                .flex()
                .items_center()
                .justify_center()
                .h(px(26.0))
                .px(px(8.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(Token::Border.color(theme))
                .text_size(px(11.0))
                .on_press(cx.listener(move |page, cx, _: &PressEvent| page.run_refresh(&id, cx)))
                .child(text(crate::i18n::t(page.locale, "common.retry").to_owned()))
        }))
        .child(
            view()
                .test_id("acct-banner-close")
                .flex()
                .items_center()
                .justify_center()
                .size(px(24.0))
                .rounded(px(6.0))
                .flex_shrink_0()
                .on_press(cx.listener(|page, cx, _: &PressEvent| {
                    page.state.dismiss_banner();
                    cx.notify();
                }))
                .child(crate::icons::icon("x", 14.0, Token::FgMuted.color(theme))),
        )
        .into_element()
}

fn empty_state(page: &AccountsPage, cx: &PageCx, theme: ThemeMode) -> AnyElement {
    let locale = page.locale;
    let agent_id = page.state.selected.clone().unwrap_or_default();
    let agent_name = page
        .state
        .agents
        .iter()
        .find(|row| row.id == agent_id)
        .map(|row| row.display_name.clone())
        .unwrap_or_else(|| agent_id.clone());
    let mut empty = centered_state("acct-empty")
        .child(
            view()
                .test_id(format!("acct-empty-icon-{agent_id}").as_str())
                .text_size(px(24.0))
                .child(crate::icons::icon("users", 28.0, Token::FgMuted.color(theme))),
        )
        .child(
            view()
                .test_id("acct-add-label")
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(crate::i18n::tf(
                    locale,
                    "accountsPage.emptyTitle",
                    &[("agent", agent_name.as_str())],
                ))),
        )
        .child(
            view()
                .test_id("acct-empty-hint")
                .text_size(px(12.0))
                .text_color(Token::FgMuted.color(theme))
                .child(text(crate::i18n::t(locale, "accountsPage.emptyHint"))),
        );
    if !agent_id.is_empty() {
        let label = crate::i18n::t(locale, "accountsPage.addAccount");
        empty = empty.child(
            view()
                .test_id(format!("acct-add-{agent_id}").as_str())
                .flex()
                .items_center()
                .justify_center()
                .h(px(30.0))
                .px(px(10.0))
                .rounded(px(6.0))
                .bg(Token::Accent.color(theme))
                // 实心强调色按钮的字用 on_accent；`AccentFg` 是浅底上的蓝字。
                .text_color(Token::OnAccent.color(theme))
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .hover(move |s| s.bg(Token::AccentHover.color(theme)))
                .on_press(cx.listener(move |page, cx, _: &PressEvent| {
                    let target = page.state.selected.clone();
                    page.open_add(target.as_deref());
                    cx.notify();
                }))
                .child(
                    view()
                        .test_id(format!("acct-add-{agent_id}-label").as_str())
                        .child(text(label)),
                ),
        );
    }
    empty.into_element()
}

/// 多选条（只读已选数；`count` 是当前可见行里被选中的数）。
fn selection_bar(page: &AccountsPage, count: usize) -> AnyElement {
    view()
        .test_id("acct-selection-bar")
        .border_1()
        .border_color(rgba(0x00000000).to_hsla())
        .flex()
        .items_center()
        .gap(px(10.0))
        .w_full()
        .flex_shrink_0()
        .min_h(px(40.0))
        .px(px(14.0))
        .py(px(6.0))
        .child(
            view()
                .test_id("acct-selected-count")
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(crate::i18n::tf(
                    page.locale,
                    "accountsPage.selectedCount",
                    &[("count", &count.to_string())],
                ))),
        )
        .into_element()
}

fn no_match(page: &AccountsPage, cx: &PageCx, theme: ThemeMode) -> AnyElement {
    centered_state("acct-no-match")
        .child(
            view()
                .test_id("acct-no-match-title")
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(crate::i18n::t(page.locale, "accountsPage.noMatchingTitle"))),
        )
        .child(
            view()
                .test_id("acct-no-match-hint")
                .text_size(px(12.0))
                .text_color(Token::FgMuted.color(theme))
                .child(text(crate::i18n::t(page.locale, "accountsPage.noMatchingHint"))),
        )
        .child(
            view()
                .test_id("acct-clear-filters")
                .flex()
                .items_center()
                .justify_center()
                .h(px(26.0))
                .px(px(8.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(Token::Border.color(theme))
                .text_size(px(11.0))
                .cursor_pointer()
                .on_press(cx.listener(|page, cx, _: &PressEvent| {
                    page.state.search_query.clear();
                    page.state.filter = super::filter::AccountFilter::All;
                    cx.notify();
                }))
                .child(text(crate::i18n::t(page.locale, "accountsPage.clearFilters"))),
        )
        .into_element()
}

/// 空态与无匹配态的高度下限：面板比它还矮时（极矮窗口）才生效，容器从顶部
/// 排下来、溢出面板底部的部分被面板裁掉。
const EMPTY_STATE_MIN_H: f32 = 240.0;

/// 三个视图各自的滚动体（测试标识）。账号卡声明自己所在的行容器（拖动的可视范围按它算，
/// `chrome::reorder::draggable` 的 `rows`）时写的是同一组标识。
pub(super) const GRID_ROWS: &str = "acct-grid-view";
pub(super) const COMPACT_ROWS: &str = "acct-compact-view";
pub(in crate::pages::accounts) const LIST_ROWS: &str = "acct-scroll";

/// 空态与无匹配态共用的容器：撑满面板的剩余高度，内容在水平和垂直方向居中。
/// 不撑满的话 `justify_center` 只在自身内容高度内生效，整组会贴在面板顶上。
fn centered_state(id: &'static str) -> nsh_core::element::View {
    view()
        .test_id(id)
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(EMPTY_STATE_MIN_H))
        .w_full()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .p(px(24.0))
}

/// 网格的行：每张卡外面一层定宽的行（Kit 的行 id `acct-grid-row-{index}`），是行容器的直接
/// 孩子；一行排几张由 [`scroll_grid_body`] 按宽度换行决定，`columns` 是同一个宽度算出来的
/// 列数（给拖动算落点）。一张的时候不包拖动（Kit 同此）。
fn grid_rows(
    page: &AccountsPage,
    cx: &PageCx,
    visible: &[AccountView],
    columns: usize,
) -> Vec<AnyElement> {
    visible
        .iter()
        .enumerate()
        .map(|(index, account)| {
            card::card(
                page,
                cx,
                account,
                (visible.len() > 1).then_some(columns),
                Some(row(format!("acct-grid-row-{index}"))),
            )
        })
        .collect()
}

/// 紧凑视图的行：同网格的包法（行 id `acct-compact-row-{index}`），卡用紧凑落法。
fn compact_rows(
    page: &AccountsPage,
    cx: &PageCx,
    visible: &[AccountView],
    columns: usize,
) -> Vec<AnyElement> {
    visible
        .iter()
        .enumerate()
        .map(|(index, account)| {
            card::card(
                page,
                cx,
                account,
                (visible.len() > 1).then_some(columns),
                Some(row(format!("acct-compact-row-{index}"))),
            )
        })
        .collect()
}

/// 网格 / 紧凑视图包在卡外面的那一层：定宽、不撑高。
fn row(id: String) -> nsh_core::element::View {
    view()
        .test_id(id.as_str())
        .flex()
        .w(px(crate::layout::QUOTA_CARD_W))
        .min_h(px(0.0))
}
