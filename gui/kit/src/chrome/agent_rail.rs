use crate::theme::{ThemeMode, Token};
use gpui_kit::*;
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

/// The link picker has no checked state. The deployment list also dims unlinked icons.
pub(crate) fn badge(id: &str, name: &str, active: Option<bool>, mode: ThemeMode) -> Div {
    sized_badge(id, name, active, mode, 18.)
}

pub(crate) fn sized_badge(
    id: &str,
    name: &str,
    active: Option<bool>,
    mode: ThemeMode,
    size: f32,
) -> Div {
    let linked = active == Some(true);
    let dim = active == Some(false);
    let image = crate::agent_icons::agent_icon_image(id, mode.is_light(), size - 6., dim)
        .unwrap_or_else(|| {
            div()
                .text_size(px(10.))
                .child(name.chars().take(1).collect::<String>())
                .into_any_element()
        });
    div()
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
            div()
                .flex()
                .opacity(if dim { 0.6 } else { 1. })
                .child(image),
        )
}

#[derive(IntoElement)]
pub(crate) struct Rail {
    id: SharedString,
    mode: ThemeMode,
    slots: Vec<AnyElement>,
}

impl Rail {
    pub(crate) fn new(id: String, mode: ThemeMode) -> Self {
        Self {
            id: id.into(),
            mode,
            slots: Vec::new(),
        }
    }
    pub(crate) fn push(&mut self, slot: impl IntoElement) {
        self.slots.push(slot.into_any_element());
    }
}

impl RenderOnce for Rail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.slots.len();
        let row = div()
            .flex()
            .items_center()
            .gap(px(RAIL_SLOT_GAP))
            .h(px(RAIL_SLOT_SIZE))
            .children(self.slots);
        let root = div()
            .id(self.id.clone())
            .flex()
            .items_center()
            .gap(px(2.))
            .min_w(px(0.))
            .test_support();
        if count <= RAIL_MAX_VISIBLE {
            return root.child(row);
        }
        let handle = window
            .use_keyed_state(self.id.clone(), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        let max = px(rail_max_scroll_x(count));
        let mode = self.mode;
        let arrow = |prev: bool| {
            let handle = handle.clone();
            let (icon, id, step) = if prev {
                ("chevronLeft", "prev", RAIL_STEP_PX)
            } else {
                ("chevronRight", "next", -RAIL_STEP_PX)
            };
            let inactive = if prev {
                handle.offset().x >= px(-1.)
            } else {
                handle.offset().x <= -max + px(1.)
            };
            div()
                .id(format!("{}-{id}", self.id))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .w(px(RAIL_ARROW_W))
                .h(px(RAIL_SLOT_SIZE))
                .cursor_pointer()
                .flex_shrink_0()
                .opacity(if inactive { 0.32 } else { 1. })
                .hover(move |s| s.bg(Token::PanelHover.color(mode)))
                .child(crate::icons::icon(icon, 12., Token::FgMuted.color(mode)))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    handle.set_offset(point(
                        (handle.offset().x + px(step)).clamp(-max, px(0.)),
                        px(0.),
                    ));
                    window.refresh();
                })
                .test_support()
        };
        root.child(arrow(true))
            .child(
                row.id(format!("{}-viewport", self.id))
                    .w(px(RAIL_VIEWPORT_W))
                    .min_w(px(0.))
                    .overflow_x_scroll()
                    .track_scroll(&handle)
                    .test_support(),
            )
            .child(arrow(false))
    }
}
