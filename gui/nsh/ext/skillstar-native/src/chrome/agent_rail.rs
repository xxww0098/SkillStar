//! 技能卡上的 agent 轮播轨道：槽位排成一行，放得下就一行摆完，放不下两头出箭头、
//! 按箭头按步滚动。
//!
//! Kit 的 `Rail` 是 `RenderOnce`，滚动状态挂在窗口的 keyed state 上；nsh 这里
//! 改成「攒槽位的结构 + [`IntoElement`] 渲染」（调用点还是 `.child(rail)`），滚动
//! 状态放在按轨道 id 记的全局信号里——整页重画不丢箭头的可用状态，横向滚动用
//! nsh 自己的 [`scroll`]。

use std::collections::HashMap;

use nsh_core::prelude::*;

use crate::theme::{ThemeMode, Token};

// 几何常量与轨道本体在 Kit 里的调用方是卡组页（skill_cards/deck_card.rs）、
// 技能页（my_skills/view/canvas.rs）和项目页（projects/agent_item.rs），等这些
// 页面搬过来才接上；badge/sized_badge 分别等着卡组详情、技能轨道与设置存储页。
pub const RAIL_SLOT_SIZE: f32 = 28.0;
pub const RAIL_SLOT_GAP: f32 = 6.0;
pub const RAIL_MAX_VISIBLE: usize = 7;
pub const RAIL_VIEWPORT_W: f32 =
    RAIL_MAX_VISIBLE as f32 * RAIL_SLOT_SIZE + (RAIL_MAX_VISIBLE as f32 - 1.0) * RAIL_SLOT_GAP;
pub const RAIL_ARROW_W: f32 = 16.0;
pub const RAIL_STEP_PX: f32 = 2.0 * (RAIL_SLOT_SIZE + RAIL_SLOT_GAP);

/// `railMaxScrollX`：7 槽视口下的最大横向滚动量。
pub fn rail_max_scroll_x(count: usize) -> f32 {
    (count as f32 * (RAIL_SLOT_SIZE + RAIL_SLOT_GAP) - RAIL_SLOT_GAP - RAIL_VIEWPORT_W).max(0.0)
}

/// Per-runtime map of per-rail scroll offset signals: scrolling one card's rail
/// updates only that card's 2 arrows with zero `HashMap` cloning, zero sibling
/// invalidation, and zero cross-runtime signal leaks.
#[derive(Clone, Default)]
struct RailSignals(std::rc::Rc<std::cell::RefCell<HashMap<String, Signal<f32>>>>);

fn rail_signal(id: &str) -> Signal<f32> {
    let holder = global::<RailSignals>().get_untracked();
    let mut map = holder.0.borrow_mut();
    if let Some(&sig) = map.get(id)
        && untracked(|| sig.try_get()).is_some()
    {
        return sig;
    }
    let (_, sig) = nsh_core::element::create_root(|| signal(0.0_f32));
    map.insert(id.to_owned(), sig);
    sig
}

/// The link picker has no checked state. The deployment list also dims unlinked icons.
pub(crate) fn badge(id: &str, name: &str, active: Option<bool>, mode: ThemeMode) -> View {
    sized_badge(id, name, active, mode, 18.)
}

pub(crate) fn sized_badge(
    id: &str,
    name: &str,
    active: Option<bool>,
    mode: ThemeMode,
    size: f32,
) -> View {
    let linked = active == Some(true);
    let dim = active == Some(false);
    let image = crate::agent_icons::agent_icon_image(id, mode.is_light(), size - 6., dim);
    view()
        .test_id(&format!("agent-{id}"))
        .label(name.to_owned())
        .flex()
        .items_center()
        .justify_center()
        .size(px(size))
        .flex_shrink_0()
        .rounded(px(6.))
        .border_1()
        .border_color(
            if linked {
                Token::AccentSoftEdge
            } else {
                Token::BorderSoft
            }
            .color(mode),
        )
        .bg(if linked {
            Token::AccentSoft
        } else {
            Token::Well
        }
        .color(mode))
        .child(
            view()
                .flex()
                .opacity(if dim { 0.6 } else { 1. })
                .child(image),
        )
}

/// 一条攒好槽位的轨道。[`IntoElement`] 把它画出来：槽位少的时候一行摆完，
/// 多了在两头出箭头、中间是定宽的横向滚动视口。
pub(crate) struct Rail {
    id: String,
    mode: ThemeMode,
    slots: Vec<AnyElement>,
}

impl Rail {
    pub(crate) fn new(id: String, mode: ThemeMode) -> Self {
        Self {
            id,
            mode,
            slots: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, slot: impl IntoElement) {
        self.slots.push(slot.into_element());
    }
}

impl IntoElement for Rail {
    fn into_element(self) -> AnyElement {
        self.paint()
    }
}

impl Rail {
    fn paint(self) -> AnyElement {
        let count = self.slots.len();
        // 行定宽为内容宽：滚动范围（内容宽 − 视口宽）才对得上 `railMaxScrollX`。
        let content_w = count as f32 * (RAIL_SLOT_SIZE + RAIL_SLOT_GAP) - RAIL_SLOT_GAP;
        let row = view()
            .flex()
            .items_center()
            .gap(px(RAIL_SLOT_GAP))
            .h(px(RAIL_SLOT_SIZE))
            .w(px(content_w))
            .children(self.slots);
        let root = view()
            .test_id(&self.id)
            .flex()
            .items_center()
            .gap(px(2.))
            .min_w(px(0.));
        if count <= RAIL_MAX_VISIBLE {
            return root.child(row).into_element();
        }
        let max = rail_max_scroll_x(count);
        let offset = rail_signal(&self.id);
        let handle = element_ref();
        let id = self.id;
        let mode = self.mode;
        let viewport = crate::chrome::scroller()
            .test_id(&format!("{id}-viewport"))
            .horizontal()
            .w(px(RAIL_VIEWPORT_W))
            .min_w(px(0.))
            .element_ref(&handle)
            .on_scroll(move |event: &ScrollEvent| {
                let next = event.offset.x.0.max(0.0);
                if (offset.get_untracked() - next).abs() > 0.01 {
                    offset.set(next);
                }
            })
            .child(row);
        let arrow = |prev: bool| {
            // nsh 的内容偏移是正数制（0 在左端，向右滚增大），和 Kit 的滚动句柄
            // 相反：「下一个」加一步，「上一个」减一步。
            let (glyph, tag, step) = if prev {
                ("chevronLeft", "prev", -RAIL_STEP_PX)
            } else {
                ("chevronRight", "next", RAIL_STEP_PX)
            };
            view()
                .test_id(&format!("{id}-{tag}"))
                .label(if prev { "Previous" } else { "Next" }.to_owned())
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .w(px(RAIL_ARROW_W))
                .h(px(RAIL_SLOT_SIZE))
                .cursor_pointer()
                .flex_shrink_0()
                .opacity(move || {
                    let x = offset.get();
                    let active = if prev { x > 1.0 } else { x < max - 1.0 };
                    if active { 1.0_f32 } else { 0.32_f32 }
                })
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .child(crate::icons::icon(glyph, 12., Token::FgMuted.color(mode)))
                .on_press(move || {
                    let next = (offset.get_untracked() + step).clamp(0.0, max);
                    handle.scroll_to(point(px(next), px(0.0)), false);
                })
        };
        root.child(arrow(true))
            .child(viewport)
            .child(arrow(false))
            .into_element()
    }
}

/// 画廊演示件：一条放不下要出箭头的满轨和一条一行摆完的短轨，无状态，
/// 调用方直接 `.child(agent_rail::gallery_demo(mode))`。
pub(crate) fn gallery_demo(mode: ThemeMode) -> AnyElement {
    let mut full = Rail::new("gallery-rail-full".to_owned(), mode);
    for _ in 0..(RAIL_MAX_VISIBLE + 2) {
        full.push(
            view()
                .flex_shrink_0()
                .child(sized_badge("claude", "Claude", Some(true), mode, RAIL_SLOT_SIZE)),
        );
    }
    let mut short = Rail::new("gallery-rail-short".to_owned(), mode);
    for _ in 0..3 {
        short.push(
            view()
                .flex_shrink_0()
                .child(sized_badge("codex", "Codex", None, mode, RAIL_SLOT_SIZE)),
        );
    }
    view()
        .test_id("gallery-rails")
        .flex()
        .flex_col()
        .items_start()
        .gap(px(12.0))
        .child(full)
        .child(short)
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{self, desktop};

    /// 滚动上限：放得下的数量是 0，多了按几何算。
    #[test]
    fn rail_max_scroll_x_matches_the_viewport_geometry() {
        assert_eq!(rail_max_scroll_x(0), 0.0);
        assert_eq!(rail_max_scroll_x(RAIL_MAX_VISIBLE), 0.0);
        let count = RAIL_MAX_VISIBLE + 2;
        assert_eq!(
            rail_max_scroll_x(count),
            count as f32 * (RAIL_SLOT_SIZE + RAIL_SLOT_GAP) - RAIL_SLOT_GAP - RAIL_VIEWPORT_W
        );
    }

    /// 放不下的轨道：徽标都摆出来，按箭头一步一滚，到头夹住，箭头来回都能走。
    #[test]
    fn a_full_rail_scrolls_stepwise_and_clamps_at_the_ends() -> Result<(), String> {
        const COUNT: usize = RAIL_MAX_VISIBLE + 2;
        const IDS: [&str; 3] = ["claude", "codex", "gemini-cli"];

        #[component]
        fn Harness() -> impl IntoElement {
            test_support::window(move || {
                let mut rail = Rail::new("test-rail".to_owned(), crate::theme::ThemeMode::Current);
                for at in 0..COUNT {
                    rail.push(
                        view()
                            .test_id(&format!("rail-slot-{at}"))
                            .flex_shrink_0()
                            .child(sized_badge(
                                IDS[at % IDS.len()],
                                IDS[at % IDS.len()],
                                Some(true),
                                crate::theme::ThemeMode::Current,
                                RAIL_SLOT_SIZE,
                            )),
                    );
                }
                view()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(rail)
                    .into_element()
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:test-rail")?;
        // 9 枚徽标（三种 id 轮着来）都摆出来了。
        for id in IDS {
            let painted = app
                .screen()
                .count(&format!("id:agent-{id}"))
                .map_err(|error| error.to_string())?;
            assert_eq!(painted, COUNT / IDS.len(), "{id}");
        }
        // 视口是定宽的 7 槽。
        let viewport = app
            .screen()
            .layout("id:test-rail-viewport")?
            .expect("the rail viewport is on screen");
        assert_eq!(viewport.bounds.size.width.0, RAIL_VIEWPORT_W);
        let start = app
            .screen()
            .layout("id:rail-slot-8")?
            .expect("the slot is on screen")
            .bounds
            .origin
            .x
            .0;
        // 「下一个」滚一步。
        app.press("id:test-rail-next")?;
        app.wait_until("next scrolls one step", std::time::Duration::from_secs(2), |screen| {
            screen
                .layout("id:rail-slot-8")
                .ok()
                .flatten()
                .is_some_and(|slot| (slot.bounds.origin.x.0 - (start - RAIL_STEP_PX)).abs() < 1.0)
        })?;
        // 再按到了头：夹住不动（这条轨道的最大滚动量恰好也是一步）。
        app.press("id:test-rail-next")?;
        let at_end = app
            .screen()
            .layout("id:rail-slot-8")?
            .expect("the slot is on screen")
            .bounds
            .origin
            .x
            .0;
        assert!(
            (at_end - (start - RAIL_STEP_PX)).abs() < 1.0,
            "the rail clamps at the end: {at_end}"
        );
        // 「上一个」滚回来。
        app.press("id:test-rail-prev")?;
        app.wait_until("prev scrolls back", std::time::Duration::from_secs(2), |screen| {
            screen
                .layout("id:rail-slot-8")
                .ok()
                .flatten()
                .is_some_and(|slot| (slot.bounds.origin.x.0 - start).abs() < 1.0)
        })?;
        Ok(())
    }

    /// 放得下的轨道：不出箭头，一行摆完。
    #[test]
    fn a_short_rail_fits_without_arrows() -> Result<(), String> {
        #[component]
        fn Harness() -> impl IntoElement {
            test_support::window(|| {
                let mut rail = Rail::new("short-rail".to_owned(), crate::theme::ThemeMode::Current);
                for at in 0..RAIL_MAX_VISIBLE {
                    rail.push(
                        view()
                            .test_id(&format!("short-slot-{at}"))
                            .flex_shrink_0()
                            .child(badge(
                                "claude",
                                "Claude",
                                Some(true),
                                crate::theme::ThemeMode::Current,
                            )),
                    );
                }
                view()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(rail)
                    .into_element()
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:short-rail")?;
        let painted = app
            .screen()
            .count("id:agent-claude")
            .map_err(|error| error.to_string())?;
        assert_eq!(painted, RAIL_MAX_VISIBLE);
        assert!(
            app.screen().layout("id:short-rail-prev")?.is_none()
                && app.screen().layout("id:short-rail-next")?.is_none(),
            "a rail that fits has no arrows"
        );
        Ok(())
    }

    /// 演示件：满轨出箭头（9 槽 > 7）、短轨一行摆完，徽标都画得出来。
    #[test]
    fn the_gallery_demo_shows_a_full_rail_and_a_short_one() -> Result<(), String> {
        #[component]
        fn Harness() -> impl IntoElement {
            test_support::window(|| {
                view()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(gallery_demo(crate::theme::ThemeMode::Current))
                    .into_element()
            })
        }

        let mut app = desktop(nsh_engine::Root::of::<Harness>());
        app.wait_for("id:gallery-rails")?;
        // 满轨的两枚箭头都在。
        let prev = app
            .screen()
            .layout("id:gallery-rail-full-prev")
            .map_err(|error| error.to_string())?
            .expect("the prev arrow is on screen");
        assert_eq!(prev.bounds.size.width.0, RAIL_ARROW_W);
        app.wait_for("id:gallery-rail-full-next")?;
        // 短轨没有箭头，三枚徽标都在。
        assert!(
            app.screen().layout("id:gallery-rail-short-prev")?.is_none()
                && app.screen().layout("id:gallery-rail-short-next")?.is_none(),
            "the short rail has no arrows"
        );
        let badges = app
            .screen()
            .count("id:agent-codex")
            .map_err(|error| error.to_string())?;
        assert_eq!(badges, 3);
        Ok(())
    }
}
