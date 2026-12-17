//! accounts 左侧 agent 竖排的纯判读与 GPUI Kit 骨架。

use std::collections::BTreeMap;

use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::pages::accounts::types::AgentRow;

pub const RAIL_ROW_H: f32 = 32.0;
pub const RAIL_ROW_GAP: f32 = 4.0;
pub const RAIL_ROW_STRIDE: f32 = RAIL_ROW_H + RAIL_ROW_GAP;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RailIndicatorState {
    pub visible: bool,
    pub slot: i32,
    pub slide: bool,
}

pub fn next_rail_indicator(
    prev_index: i32,
    last_slot: i32,
    next_index: i32,
) -> (RailIndicatorState, i32, i32) {
    let slide = prev_index >= 0 && next_index >= 0;
    let slot = if next_index >= 0 {
        next_index
    } else {
        last_slot
    };
    (
        RailIndicatorState {
            visible: next_index >= 0,
            slot,
            slide,
        },
        next_index,
        slot,
    )
}

#[derive(Default)]
pub struct AccountsRailView {
    pub agents: Vec<AgentRow>,
    pub selected: Option<String>,
    pub counts: BTreeMap<String, usize>,
    pub collapsed: bool,
}

impl AccountsRailView {
    pub fn active_index(&self) -> i32 {
        let Some(selected) = self.selected.as_deref() else {
            return -1;
        };
        self.agents
            .iter()
            .position(|agent| agent.id == selected)
            .map_or(-1, |index| index as i32)
    }
}

impl Render for AccountsRailView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        accounts_rail_element(
            self,
            &mut Default::default(),
            Default::default(),
            cx,
            |view, id, cx| {
                view.selected = Some(id.to_owned());
                cx.notify();
            },
            |view, from, to, _| {
                super::order::move_agent(&mut view.agents, from, to);
            },
        )
    }
}

/// 独立视图和壳共用同一套行与命中区，选择由宿主写回。
pub(crate) fn accounts_rail_element<V: 'static>(
    view: &AccountsRailView,
    glide: &mut crate::motion::Glide,
    mode: crate::theme::ThemeMode,
    cx: &mut Context<V>,
    select: impl Fn(&mut V, &str, &mut Context<V>) + Clone + 'static,
    reorder: impl Fn(&mut V, &str, &str, &mut Context<V>) + Clone + 'static,
) -> AnyElement {
    let mut rail = div()
        .id("accounts-rail")
        .flex()
        .flex_col()
        .gap(px(RAIL_ROW_GAP))
        .w_full();
    let active_index = view.active_index();
    if active_index < 0 {
        *glide = Default::default();
    }
    let icon_size = if view.collapsed { 18. } else { 16. };
    let dragging = cx.has_active_drag();
    let marker = || {
        div()
            .id("accounts-rail-box")
            .absolute()
            .left(px(0.))
            .w_full()
            .h(px(RAIL_ROW_H))
            .rounded(px(8.))
            .border_1()
            .border_color(crate::theme::Token::SidebarBorder.color(mode))
            .bg(crate::theme::Token::PanelActive.color(mode))
    };
    // 常态在全部文字下方滑动，拖动时高亮跟着整行让位。
    if !dragging && let Ok(index) = usize::try_from(active_index) {
        rail = rail.child(glide.position(
            marker(),
            "account-nav-glide",
            index,
            cx.reduce_motion(),
            |el, slot| el.top(px(slot * RAIL_ROW_STRIDE)),
        ));
    }
    for agent in &view.agents {
        let active = view.selected.as_deref() == Some(agent.id.as_str());
        let count = view.counts.get(&agent.id).copied().unwrap_or(0).to_string();
        let mut row = div()
            .id(format!("rail-{}", agent.id))
            .relative()
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(if view.collapsed { 0. } else { 10. }))
            .w_full()
            .h(px(RAIL_ROW_H))
            .px(px(if view.collapsed { 0. } else { 10. }))
            .when(view.collapsed, |el| {
                el.justify_center()
                    .tooltip(crate::chrome::tip(agent.display_name.clone()))
            })
            .rounded(px(8.0))
            .when(!active, |el| {
                el.hover(move |s| s.bg(crate::theme::Token::PanelHover.color(mode)))
            })
            .when(active && dragging, |this| {
                this.child(marker().top(px(0.)).test_support())
            })
            .child(
                div()
                    .id(format!("rail-icon-{}", agent.id))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(icon_size))
                    .child(
                        crate::agent_icons::agent_icon_image(
                            &agent.id,
                            mode.is_light(),
                            icon_size,
                            false,
                        )
                        .unwrap_or_else(|| {
                            crate::icons::icon(
                                "sparkles",
                                10.0,
                                crate::theme::Token::AccentFg.color(mode),
                            )
                            .into_any_element()
                        }),
                    )
                    .test_support(),
            );
        if !view.collapsed {
            row = row
                .child(
                    div()
                        .id(format!("rail-name-{}", agent.id))
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(12.0))
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(
                            if active {
                                crate::theme::Token::Fg
                            } else {
                                crate::theme::Token::FgMuted
                            }
                            .color(mode),
                        )
                        .truncate()
                        .child(agent.display_name.clone())
                        .test_support(),
                )
                .child(
                    div()
                        .id(format!("rail-count-{}", agent.id))
                        .text_size(px(10.0))
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(
                            if active {
                                crate::theme::Token::Fg
                            } else {
                                crate::theme::Token::FgFaint
                            }
                            .color(mode),
                        )
                        .child(count)
                        .test_support(),
                );
        }
        let id = agent.id.clone();
        let select = select.clone();
        let row = row
            .aria_label(agent.display_name.clone())
            .on_click(cx.listener(move |this, _, _, cx| select(this, &id, cx)));
        rail = rail.child(crate::chrome::reorder::draggable(
            row,
            crate::chrome::reorder::List::Agents,
            format!("rail-grip-{}", agent.id),
            (&agent.id, agent.display_name.clone()),
            mode,
            cx,
            reorder.clone(),
        ));
    }
    rail.test_support().into_any_element()
}
/// `AccountsProviderMenu` 的静态视图（侧栏 accounts 模式槽位；不带 on_click）。
#[cfg(test)]
mod tests {
    use super::next_rail_indicator;

    #[test]
    fn next_rail_indicator_covers_jump_glide_and_hide() {
        let (state, prev, last) = next_rail_indicator(-1, 0, 2);
        assert!(state.visible);
        assert_eq!(state.slot, 2);
        assert!(!state.slide);
        assert_eq!((prev, last), (2, 2));

        let (state, _, _) = next_rail_indicator(2, 2, 0);
        assert!(state.slide);
        assert_eq!(state.slot, 0);

        let (state, _, last) = next_rail_indicator(0, 0, -1);
        assert!(!state.visible);
        assert_eq!(state.slot, 0);
        assert_eq!(last, 0);
    }
}
