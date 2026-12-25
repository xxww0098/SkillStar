//! 一张账号卡（Kit 的 `view/card.rs` + `view/card_actions.rs`）：列表、紧凑、网格
//! 三种视图都从这里出。列表行是表格里带下边线的一行（主题主题色），紧凑 / 网格是
//! 圆角品牌卡（`CARD_MODE` 常量主题）；动作排（切换 / 刷新 / 删除）与 Kit 的
//! `card_actions` 同一套 id 与禁用态。
//!
//! 标题的两端省略（Kit `title.rs` 用 canvas 按字宽收缩、首尾各留一半）在 nsh 用引擎的
//! `text-overflow: ellipsis-middle`；列表窄列的 `crowded` 变形（行区不足 820 时只压徽标的
//! 间距和内边距）读的是列表滚动体量到的宽度（[`super::list_view`] 经 [`crate::card_shell::measured`]）。
//! 速览窗「需关注」带出来的那张卡在这里挂落位句柄（[`AccountsPage::carries_reveal_anchor`]）。

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::checkin_view;
use super::display::{account_name, account_title_tip, can_switch, switch_unsupported_tip};
use super::equality::is_api_key;
use super::filter::AccountViewMode;
use super::types::AccountView;
use super::usage_backdrop::{self, borders};
use super::usage_section_view::{reauth_bar, usage_section};
use super::view::{AccountsPage, PageCx};
use crate::i18n::t;
use crate::theme::{ThemeMode, Token};

/// 列宽常量（Kit 的 `list.rs`）：全选框 / 订阅列 / 动作列。
pub(super) const SELECT: f32 = 18.0;
pub(super) const EXPIRES: f32 = 116.0;
pub(super) const ACTIONS: f32 = 100.0;

/// 一张账号卡。`drag_columns` 是网格的列数：有值就包抓握拖动（列表行也给，
/// Kit 的列表与网格行同样经 `draggable`）。`row` 是网格 / 紧凑视图包在卡外面的那一层定宽
/// 的行（行 id 在它上面）：卡放进它里面，抓握拖动包在**它**外面——行是滚动容器的直接孩子，
/// 登记给拖动的框才和别的卡在同一个参照系里。
pub(in crate::pages::accounts) fn card(
    page: &AccountsPage,
    cx: &PageCx,
    account: &AccountView,
    drag_columns: Option<usize>,
    row: Option<nsh_core::element::View>,
) -> AnyElement {
    let list = page.state.view_mode == AccountViewMode::List;
    let compact = page.state.view_mode == AccountViewMode::Compact;
    let mode = if list {
        crate::theme::mode().get()
    } else {
        usage_backdrop::CARD_MODE
    };
    let selected = page.state.selected_ids.iter().any(|entry| entry == &account.id);
    let active = page.state.serving(account);
    let usage_error = account
        .usage
        .as_ref()
        .and_then(|usage| usage.error.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    // 窄列表（行区不足 820 pt）里，带「当前」胶囊或读取失败角标的 API key 账号只缩小徽标的
    // 间距和内边距：账号名首尾都留着，别的列不动（Kit `view/card.rs` 的 `crowded`）。
    let crowded = list
        && page.board_width.available(false) < 820.0
        && is_api_key(account)
        && (active || usage_error.is_some());
    let masked = page.state.privacy_mode;
    let raw = account_name(account);
    let title = if raw.is_empty() {
        t(page.locale, "accountsPage.noEmail").to_owned()
    } else {
        super::display::mask_account_text(&raw, masked)
    };
    let tip = account_title_tip(account, masked);
    let backdrop_bg = rgb(usage_backdrop::brand_card_bg(&account.agent)).to_hsla();
    let (card_border, hover_border) = borders(&account.agent, selected, active);
    let mut card = view()
        .test_id(format!("acct-card-{}", account.id).as_str())
        .label(t(page.locale, "accountsPage.reorderHint"))
        .text_color(Token::Fg.color(mode))
        .relative()
        .flex()
        .w_full()
        .overflow_hidden()
        .on_context_menu(cx.listener({
            let id = account.id.clone();
            move |page, cx, event: &ContextMenuEvent| {
                // 速览窗开着时页面在窗底下，右键归窗里的行（Kit 的托盘是独立的
                // MenuHost，底下的页面收不到）。
                if page.quota_popover_open {
                    return;
                }
                // 菜单开在按下的那一点上（Kit 的 `open(view, &id, event.position, ..)`）。
                page.context_menu_at = event.page_position;
                page.context_menu_account = Some(id.clone());
                cx.notify();
            }
        }));
    // 速览窗「需关注」带出来的那张卡（Kit `list.rs` 的「落位」）挂着落位句柄；请求还在时
    // 再挂一个布局监听——布局一完就把请求取走、让卡落到视口顶上（`land_reveal`）。
    if page.carries_reveal_anchor(&account.id) {
        let handle = page.reveal_anchor();
        card = card.element_ref(&handle);
        if page.state.reveal_account_id.as_deref() == Some(account.id.as_str()) {
            let id = account.id.clone();
            card = card.on_layout(cx.listener(move |page, cx, _frame: &Bounds<Points>| {
                page.land_reveal(&id, handle, cx);
            }));
        }
    }
    if list {
        card = card
            .items_center()
            .flex_shrink_0()
            .min_h(px(56.0))
            .px(px(14.0))
            .py(px(10.0))
            .gap(px(12.0))
            .border_b_1()
            .border_color(Token::BorderSoft.color(mode))
            .when(selected, |el| el.bg(Token::CardActive.color(mode)))
            .hover(move |el| {
                el.bg(if selected {
                    Token::CardActiveHover
                } else {
                    Token::PanelHover
                }
                .color(mode))
            });
    } else {
        card = card
            .flex_col()
            .gap(px(if compact { 8.0 } else { 6.0 }))
            .px(px(12.0))
            .pt(px(10.0))
            .pb(px(if compact { 10.0 } else { 9.0 }))
            .rounded(px(12.0))
            .border_1()
            .border_color(card_border)
            .hover(move |el| el.border_color(hover_border))
            .bg(backdrop_bg);
        card = card.child(
            view()
                .test_id(format!("acct-backdrop-{}", account.id).as_str())
                .absolute()
                .inset_0()
                .children(usage_backdrop::brand_artwork(&account.agent, 336.0)),
        );
    }
    let selection = select_box(page, cx, account, &title, mode);
    let mut head = view()
        .test_id(format!("acct-card-head-{}", account.id).as_str())
        .when(list, |s| s.line_height(px(15.0)))
        .when(drag_columns.is_some(), |head| head.cursor_pointer())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(if crowded {
            2.0
        } else if list || compact {
            6.0
        } else {
            5.0
        }))
        .w_full();
    if list {
        card = card.child(selection.flex_shrink_0());
    } else {
        head = head.child(selection);
    }
    head = head
        .child(
            view()
                .test_id(format!("acct-agent-icon-{}", account.id).as_str())
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .size(px(14.0))
                .child(crate::agent_icons::agent_icon_image(&account.agent, mode.is_light(), 14.0, false)),
        )
        .child(
            view()
                .test_id(format!("acct-name-{}", account.id).as_str())
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .text_size(px(if compact || list { 12.0 } else { 13.0 }))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(
                    if raw.is_empty() {
                        Token::FgMuted
                    } else {
                        Token::Fg
                    }
                    .color(mode),
                )
                .overflow_hidden()
                .line_height(px(if list {
                    15.0
                } else if compact {
                    18.0
                } else {
                    19.0
                }))
                .when_some(tip, |el, tip| el.tooltip(crate::chrome::tip(tip)))
                .label(title.clone())
                // 中间省略：首尾各留一半，不拆组合字符（Kit 的 `AccountTitle`）。
                .child(
                    text(title.clone())
                        .number_of_lines(1u32)
                        .text_overflow(nsh_core::EllipsizeMode::Middle),
                ),
        );
    if active {
        head = head.child(
            view()
                .test_id(format!("acct-current-{}", account.id).as_str())
                .flex()
                .items_center()
                .flex_shrink_0()
                .h(px(if list || compact { 17.0 } else { 18.0 }))
                .px(px(if crowded {
                    2.0
                } else if list || compact {
                    5.0
                } else {
                    6.0
                }))
                .rounded(px(999.0))
                .border_1()
                .border_color(Token::OkBorder.color(mode))
                .bg(Token::OkBg.color(mode))
                .text_size(px(10.0))
                .text_color(Token::Ok.color(mode))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(t(page.locale, "accountsPage.current"))),
        );
    }
    let warning = usage_error.as_ref().map(|error| {
        let prefix = t(page.locale, "accountsPage.quotaFailed");
        let warning = if masked {
            prefix.to_owned()
        } else {
            format!("{prefix}: {error}")
        };
        view().flex_shrink_0().child(
            view()
                .test_id(format!("acct-warning-{}", account.id).as_str())
                .tooltip(crate::chrome::tip(warning))
                .flex()
                .items_center()
                .justify_center()
                .size(px(18.0))
                .rounded(px(999.0))
                .border_1()
                .border_color(Token::DangerBorder.color(mode))
                .bg(Token::DangerBg.color(mode))
                .child(crate::icons::icon("alertTriangle", 10.0, Token::Danger.color(mode))),
        )
    });
    let mut tags = view()
        .flex()
        .items_center()
        .flex_shrink_0()
        .gap(px(if crowded {
            2.0
        } else if list {
            6.0
        } else {
            4.0
        }));
    if is_api_key(account) {
        tags = tags.child(
            view()
                .test_id(format!("acct-credential-{}", account.id).as_str())
                .tooltip(crate::chrome::tip(t(page.locale, "accountsPage.apiKeyBadgeTip")))
                .flex()
                .items_center()
                .flex_shrink_0()
                .h(px(if list || compact { 17.0 } else { 18.0 }))
                .px(px(if crowded {
                    2.0
                } else if list || compact {
                    5.0
                } else {
                    6.0
                }))
                .rounded(px(999.0))
                .bg(rgba(0xffffff1a).to_hsla())
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(10.0))
                .text_color(Token::FgMuted.color(mode))
                .child(text("API key")),
        );
    }
    tags = tags.children(super::plan_badge::badge(
        account,
        mode,
        list || compact,
        !list,
        format!("acct-plan-{}", account.id),
    ));
    head = if list {
        head.child(tags).children(warning)
    } else {
        // Kit 用 `ml_auto` 把徽标推到右端；nsh 没有 auto-margin，用弹性占位。
        head.children(warning).child(view().flex_1().min_w(px(0.0))).child(tags)
    };
    if list {
        let mut identity = identity_column();
        identity = identity.child(head);
        if account.supports_check_in == Some(true) {
            identity = identity.child(
                checkin_view::checkin_section(page, account, AccountViewMode::List, mode, cx)
                    .unwrap_or_else(|| view().into_element()),
            );
        }
        card = card.child(identity);
    } else {
        card = card.child(head);
        if !compact && account.requires_reauth {
            card = card.child(reauth_row(page, cx, account, mode));
        }
    }
    let mut quota = if list {
        quota_column()
    } else {
        view().flex().flex_col().w_full().flex_1()
    };
    if (list || compact) && account.requires_reauth {
        quota = quota.child(reauth_row(page, cx, account, mode));
    } else {
        quota = quota.child(usage_section(
            account,
            page.state.view_mode,
            page.locale,
            mode,
            page.state.row_busy(&account.id),
            masked,
            cx,
        ));
    }
    card = card.child(quota.test_id(format!("acct-quota-{}", account.id).as_str()));
    if list {
        card = card.children(subscription_column(page, account, mode));
    } else if account.supports_check_in == Some(true) {
        card = card.child(
            checkin_view::checkin_section(page, account, page.state.view_mode, mode, cx)
                .unwrap_or_else(|| view().into_element()),
        );
    }
    let mut actions = view()
        .test_id(format!("acct-actions-{}", account.id).as_str())
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .gap(px(4.0))
        .w_full();
    if list {
        actions = actions.w(px(ACTIONS)).flex_shrink_0();
    } else {
        let mut meta = view()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(4.0))
            .min_w(px(0.0));
        meta = meta.children(subscription_meta(page, account, mode));
        actions = actions.child(meta);
    }
    actions = actions
        .pt(px(if list {
            0.0
        } else if compact {
            2.0
        } else {
            3.0
        }))
        .children(action_row(page, cx, account, list, mode));
    card = card.child(actions);
    if let Some(columns) = drag_columns {
        use crate::chrome::reorder::{DragRow, List, draggable};
        let agent = account.agent.clone();
        let layout = if list {
            List::Accounts(agent.clone())
        } else {
            List::Grid(agent.clone(), columns)
        };
        // 这张卡所在的行容器（拖动的可视范围按它算）：列表视图在列表的滚动体里，其余按视图
        // 落在网格或紧凑视图的滚动体里（`content.rs` 建滚动容器时写的是同一个标识）。
        let rows = if list {
            super::content::LIST_ROWS
        } else if compact {
            super::content::COMPACT_ROWS
        } else {
            super::content::GRID_ROWS
        };
        let reorder = move |page: &mut AccountsPage, from: &str, to: &str, cx: &PageCx| {
            let visible = page.visible_rows();
            let rows = page.sorted_rows("", super::filter::AccountFilter::All);
            page.state
                .move_account(&agent, &rows, &visible, from, to, true);
            page.commit_order(cx);
            cx.notify();
        };
        let dragged = draggable(
            match row {
                Some(row) => row.child(card),
                None => card,
            },
            DragRow {
                list: layout,
                rows,
                grip: format!("acct-grip-{}", account.id).as_str(),
                id: &account.id,
                title,
            },
            mode,
            cx,
            reorder,
        );
        // 右键菜单锚在这一行上（`page_row_menu`：菜单开着时包一层 popover）。
        return super::account_context_menu_view::page_row_menu(dragged, page, cx, &account.id);
    }
    match row {
        Some(row) => row.child(card),
        None => card,
    }
    .into_element()
}

/// 列表行左边的身份列（Kit 的 `list::identity`）。
pub(super) fn identity_column() -> View {
    view()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .flex_1()
        .flex_grow(2.2)
        .min_w(px(180.0))
}

/// 列表行的额度列（Kit 的 `list::quota`）。
pub(super) fn quota_column() -> View {
    view()
        .flex()
        .flex_col()
        .flex_1()
        .flex_grow(3.0)
        .min_w(px(220.0))
}

/// 行 / 卡头部的选择框（Kit 的 `selection`）。
pub(in crate::pages::accounts) fn select_box(
    page: &AccountsPage,
    cx: &PageCx,
    account: &AccountView,
    title: &str,
    mode: ThemeMode,
) -> View {
    let list = page.state.view_mode == AccountViewMode::List;
    let selected = page.state.selected_ids.iter().any(|id| id == &account.id);
    let id = account.id.clone();
    view()
        .test_id(format!("acct-select-{}", account.id).as_str())
        .role(nsh_core::element::AccessibilityRole::Checkbox)
        .accessibility_state(AccessibilityState {
            selected,
            ..AccessibilityState::default()
        })
        .label(title.to_owned())
        .flex_shrink_0()
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .size(px(SELECT))
        .rounded(px(5.0))
        .hover(move |s| {
            s.bg(if list {
                Token::PanelHover.color(mode)
            } else {
                rgba(0xffffff1a).to_hsla()
            })
        })
        .child(crate::icons::icon(
            if selected { "squareCheck" } else { "square" },
            14.0,
            if selected {
                Token::Accent.color(mode)
            } else {
                Token::FgFaint.color(mode)
            },
        ))
        .on_press(cx.listener(move |page, cx, _: &PressEvent| {
            page.state.toggle_select(&id);
            cx.notify();
        }))
}

/// 网格 / 紧凑视图里接在动作行前的订阅到期读数（Kit 的 `subscription_meta`）。
pub(in crate::pages::accounts) fn subscription_meta(
    page: &AccountsPage,
    account: &AccountView,
    mode: ThemeMode,
) -> Option<AnyElement> {
    use super::window_pace::{subscription_expires_at, subscription_text};
    let at = subscription_expires_at(account)?;
    let now = chrono::Utc::now().timestamp();
    let ink = if at <= now {
        Token::Danger
    } else {
        Token::FgFaint
    }
    .color(mode);
    Some(
        view()
            .test_id(format!("acct-subscription-{}", account.id).as_str())
            .flex()
            .items_center()
            .min_w(px(0.0))
            .gap(px(4.0))
            .text_size(px(10.0))
            .text_color(ink)
            .child(crate::icons::icon("badgeCheck", 12.0, ink))
            .child(
                view()
                    .min_w(px(0.0))
                    .child(text(subscription_text(page.locale, at, now)).truncate()),
            )
            .into_element(),
    )
}

/// 列表视图的订阅列（Kit 的 `subscription_column`：定宽容器，没到期就整列空着）。
fn subscription_column(page: &AccountsPage, account: &AccountView, mode: ThemeMode) -> Option<AnyElement> {
    Some(
        view()
            .test_id(format!("acct-expiry-{}", account.id).as_str())
            .w(px(EXPIRES))
            .flex_shrink_0()
            .children(subscription_meta(page, account, mode))
            .into_element(),
    )
}

/// 重授权条（Kit 的 `reauth`：条里的按钮归页面动作）。
fn reauth_row(page: &AccountsPage, cx: &PageCx, account: &AccountView, mode: ThemeMode) -> AnyElement {
    let id = account.id.clone();
    reauth_bar(
        account,
        page.locale,
        mode,
        false,
        page.state.row_busy(&id),
        move |page, cx| page.run_reauth(&id, cx),
        cx,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Switch,
    Refresh,
    Delete,
}

/// 卡片 / 列表行的动作排（Kit 的 `card_actions`）：切换、刷新、删除三枚。
fn action_row(
    page: &AccountsPage,
    cx: &PageCx,
    account: &AccountView,
    list: bool,
    mode: ThemeMode,
) -> [AnyElement; 3] {
    let active = page.state.serving(account);
    let switchable = can_switch(account);
    let busy = page.state.row_busy(&account.id);
    let refreshing = page.state.refreshing_ids.contains(&account.id);
    let deleting = page.state.deleting_id.as_ref() == Some(&account.id);
    let switch_tip = if active {
        t(page.locale, "accountsPage.current").to_owned()
    } else if switchable {
        t(page.locale, "accountsPage.switch").to_owned()
    } else {
        let name = page
            .state
            .agents
            .iter()
            .find(|row| row.id == account.agent)
            .map(|row| row.display_name.as_str())
            .unwrap_or(&account.agent);
        switch_unsupported_tip(page.locale, name)
    };
    [Action::Switch, Action::Refresh, Action::Delete].map(|action| {
        let (key, icon, label, disabled, spin, color) = match action {
            Action::Switch => (
                "switch",
                if active { "checkCircle" } else { "play" },
                switch_tip.clone(),
                active || busy || !switchable,
                false,
                if active || switchable {
                    Token::Ok
                } else {
                    Token::FgMuted
                },
            ),
            Action::Refresh => (
                "refresh",
                "refresh",
                t(page.locale, "common.refresh").to_owned(),
                busy,
                refreshing,
                if refreshing {
                    Token::AccentFg
                } else {
                    Token::FgMuted
                },
            ),
            Action::Delete => (
                "delete",
                "trash",
                t(page.locale, "common.delete").to_owned(),
                busy || deleting,
                deleting,
                if deleting {
                    Token::Danger
                } else {
                    Token::FgMuted
                },
            ),
        };
        let id = account.id.clone();
        let highlight = action == Action::Switch && !disabled;
        let size = if list { 13.0 } else { 11.0 };
        let ink = color.color(mode);
        let mut button = view()
            .test_id(format!("acct-{key}-{id}").as_str())
            .role(nsh_core::element::AccessibilityRole::Button)
            .label(label.clone())
            .tooltip(crate::chrome::tip(label.clone()))
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(if list { 28.0 } else { 22.0 }))
            .rounded(px(if list { 8.0 } else { 6.0 }))
            .border_1()
            .border_color(if highlight {
                Token::OkBorder.color(mode)
            } else if list {
                Token::BorderSoft.color(mode)
            } else {
                rgba(0xffffff24).to_hsla()
            })
            .bg(if highlight {
                Token::OkBg.color(mode)
            } else if list {
                Token::Well.color(mode)
            } else {
                rgba(0x0709108f).to_hsla()
            });
        if disabled && !spin {
            button = button.opacity(0.44);
        }
        button = button.child(if spin {
            crate::icons::spin(format!("acct-{key}-spin-{id}"), icon, size, ink)
        } else {
            crate::icons::icon(icon, size, ink)
        });
        if action == Action::Switch && !switchable {
            button = button.child(
                view()
                    .test_id(format!("acct-switch-tip-{id}").as_str())
                    .absolute()
                    .inset_0()
                    .label(label.clone()),
            );
        }
        if !disabled {
            button = button
                .cursor_pointer()
                .hover(move |s| match action {
                    Action::Switch => s
                        .bg(Token::OkHover.color(mode))
                        .border_color(Token::Ok.color(mode)),
                    Action::Delete => s
                        .bg(Token::DangerBg.color(mode))
                        .border_color(Token::DangerBorder.color(mode)),
                    Action::Refresh => s
                        .bg(if list {
                            Token::PanelHover.color(mode)
                        } else {
                            rgba(0xffffff1f).to_hsla()
                        })
                        .border_color(Token::Edge.color(mode)),
                })
                .on_press(cx.listener(move |page, cx, _: &PressEvent| match action {
                    Action::Switch => page.run_activate(&id, cx),
                    Action::Refresh => page.run_refresh(&id, cx),
                    Action::Delete => page.request_remove(&id, cx),
                }));
        }
        button.into_element()
    })
}
