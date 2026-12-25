//! 侧栏的 agent 栏（Kit 的 `rail.rs`）：每个 agent 一行——图标、名称、实时的账号数；收起时
//! 只剩图标（名称进悬停气泡）；选中框在行下面滑到当前行，拖动时不再滑、跟着被拖的行走；
//! 抓握手柄拖动调 agent 的顺序（[`List::Agents`]，和账号列表同一套拖动）。点的选择和调序
//! 都经页面的 `cx.listener` 落回页面。
//!
//! 滚动容器归壳（`shell/sidebar.rs` 的 `sidebar-accounts-slot`），这里是它的行容器
//! （[`drag_rows`]）：行是它的直接孩子，拖动的行框才在同一参照系里。

use std::collections::BTreeMap;

use nsh_core::prelude::*;
use nsh_core::PressEvent;

use super::types::{AccountView, AgentRow};
use super::view::PageCx;
use crate::chrome::reorder::{DragRow, List, drag_rows, draggable, dragging};
use crate::motion::DURATION_SM;
use crate::theme::{ThemeMode, Token};
use crate::{agent_icons, chrome};

/// 行高（Kit 的 `RAIL_ROW_H`，和侧栏导航行一样）。
pub(super) const RAIL_ROW_H: f32 = 32.0;
/// 行距（Kit 的 `RAIL_ROW_GAP`）。
pub(super) const RAIL_ROW_GAP: f32 = 4.0;
/// 行容器的标识（和壳 `shell/sidebar.rs` 里滚动容器的标识一样）：行声明自己所在的行容器，
/// 拖动的可视范围按它算。
const RAIL_ROWS: &str = "sidebar-accounts-slot";

/// 名册里各 agent 名下的账号数：行上实时显示的计数（Kit 的侧栏同此，不走快照）。
pub(in crate::pages::accounts) fn account_counts(accounts: &[AccountView]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for account in accounts {
        *counts.entry(account.agent.clone()).or_default() += 1;
    }
    counts
}

/// 选中框该滑到第几行：选中的 agent 在名册里的位置。没选、或者查无此号就不画。
pub(super) fn marker_slot(agents: &[AgentRow], selected: Option<&str>) -> Option<usize> {
    selected.and_then(|id| agents.iter().position(|agent| agent.id == id))
}

/// 侧栏那一栏里 agent 的行。`counts` 是各 agent 名下的账号数（[`account_counts`]）。
pub(super) fn rail(
    agents: &[AgentRow],
    selected: Option<&str>,
    counts: &BTreeMap<String, usize>,
    collapsed: bool,
    cx: &PageCx,
) -> AnyElement {
    let mode = crate::theme::mode().get();
    let icon_size = if collapsed { 18.0 } else { 16.0 };
    let drag_active = dragging(&List::Agents);
    let slot = marker_slot(agents, selected);
    let rows: Vec<AnyElement> = agents
        .iter()
        .map(|agent| {
            let active = selected == Some(agent.id.as_str());
            let count = counts.get(&agent.id).copied().unwrap_or(0).to_string();
            // 按 agent 的 id 认节点（Kit 的 `rail-{id}`）：调序以后行换了位置，键盘焦点跟着
            // 这一行走，不留在原来的位置上落到别的 agent 头上。
            let mut row = view()
                .key(agent.id.clone())
                .test_id(format!("rail-{}", agent.id).as_str())
                .label(agent.display_name.clone())
                .role(AccessibilityRole::Tab)
                .accessibility_state(AccessibilityState {
                    selected: active,
                    ..AccessibilityState::default()
                })
                .flex_shrink_0()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(if collapsed { 0.0 } else { 10.0 }))
                .w_full()
                .h(px(RAIL_ROW_H))
                .px(px(if collapsed { 0.0 } else { 10.0 }))
                .rounded(px(8.0));
            if collapsed {
                row = row
                    .justify_center()
                    .tooltip(chrome::tip(agent.display_name.clone()));
            }
            if !active {
                row = row.hover(move |style| style.bg(Token::PanelHover.color(mode)));
            } else if drag_active {
                // 拖动时高亮跟着整行让位：框画在进行中的那一行里。
                row = row.child(marker(mode));
            }
            row = row.child(
                view()
                    .test_id(format!("rail-icon-{}", agent.id).as_str())
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(icon_size))
                    .child(agent_icons::agent_icon_image(
                        &agent.id,
                        mode.is_light(),
                        icon_size,
                        false,
                    )),
            );
            if !collapsed {
                let weight = if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                };
                row = row
                    .child(
                        view()
                            .test_id(format!("rail-name-{}", agent.id).as_str())
                            .flex_1()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .text_size(px(12.0))
                            .font_weight(weight)
                            .text_color(if active {
                                Token::Fg.color(mode)
                            } else {
                                Token::FgMuted.color(mode)
                            })
                            .child(text(agent.display_name.clone()).truncate()),
                    )
                    .child(
                        view()
                            .test_id(format!("rail-count-{}", agent.id).as_str())
                            .text_size(px(10.0))
                            .font_weight(weight)
                            .text_color(if active {
                                Token::Fg.color(mode)
                            } else {
                                Token::FgFaint.color(mode)
                            })
                            .child(text(count)),
                    );
            }
            let pressed = agent.id.clone();
            let row = row.on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                page.state.select_agent(&pressed, None);
                page.dismiss_menu();
                page.scroll_rows_to_top();
                cx.notify();
            }));
            draggable(
                row,
                DragRow {
                    list: List::Agents,
                    rows: RAIL_ROWS,
                    grip: format!("rail-grip-{}", agent.id).as_str(),
                    id: &agent.id,
                    title: agent.display_name.clone(),
                },
                mode,
                cx,
                |page, from, to, cx| {
                    super::order::move_agent(&mut page.state.agents, from, to);
                    page.commit_order(cx);
                    cx.notify();
                },
            )
        })
        .collect();
    // 常态在全部文字下方滑动；选中的 agent 不在名册里就不画。
    let gliding = if drag_active {
        None
    } else {
        slot.map(|slot| {
            marker(mode)
                .translate_y(px((RAIL_ROW_H + RAIL_ROW_GAP) * slot as f32))
                .transition_transform()
                .duration(DURATION_SM as f32)
                .ease_in_out()
                .into_element()
        })
    };
    drag_rows(gliding, rows, RAIL_ROWS, RAIL_ROW_GAP)
    .test_id("accounts-rail")
    .into_element()
}

/// 选中框：贴着行的那一块圆角面板（Kit 的 `accounts-rail-box`）。
fn marker(mode: ThemeMode) -> View {
    view()
        .test_id("accounts-rail-box")
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .w_full()
        .h(px(RAIL_ROW_H))
        .rounded(px(8.0))
        .border_1()
        .border_color(Token::SidebarBorder.color(mode))
        .bg(Token::PanelActive.color(mode))
}

#[cfg(test)]
mod tests {
    use super::{AgentRow, marker_slot};

    fn agent(id: &str) -> AgentRow {
        AgentRow {
            id: id.to_string(),
            ..Default::default()
        }
    }

    /// 选中框跟着选中的 agent 走；没选或查无此号不画（Kit 的 `active_index`）。
    #[test]
    fn marker_slot_follows_the_selected_agent() {
        let agents = vec![agent("codex"), agent("claude"), agent("grok")];
        assert_eq!(marker_slot(&agents, Some("codex")), Some(0));
        assert_eq!(marker_slot(&agents, Some("grok")), Some(2));
        assert_eq!(marker_slot(&agents, Some("nope")), None);
        assert_eq!(marker_slot(&agents, None), None);
        assert_eq!(marker_slot(&[], Some("codex")), None);
    }
}
