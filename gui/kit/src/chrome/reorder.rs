//! 只在同一列表内移动，目标由业务标识决定，避免刷新后沿用旧下标。
use crate::theme::{ThemeMode, Token};
use gpui_kit::{prelude::FluentBuilder as _, *};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum List {
    Agents,
    Groups,
    Accounts(String),
    Alternates(String),
    Grid(String, usize),
    Mirrors,
}

impl List {
    fn horizontal(&self) -> bool {
        matches!(self, Self::Grid(_, cols) if *cols > 1)
    }

    fn header_only(&self) -> bool {
        matches!(self, Self::Grid(..) | Self::Groups)
    }
}

#[derive(Clone)]
struct Item {
    owner: EntityId,
    list: List,
    id: String,
}

mod motion;
mod visual;
use motion::{Motion, Phase};
use std::{
    cell::Cell,
    rc::{Rc, Weak},
};
use visual::Row;

// Keep only weak references. Removing a row from the tree also removes it
// from keyboard navigation and pointer hit testing on the next frame.
struct Slot {
    item: Item,
    area: Cell<Bounds<Pixels>>,
    clip: Cell<Bounds<Pixels>>,
}

#[derive(Default)]
struct Mounted(Vec<Weak<Slot>>);
impl Global for Mounted {}

impl Slot {
    fn press(&self, position: Point<Pixels>, cx: &App) -> Option<Motion> {
        let slots = cx
            .try_global::<Mounted>()?
            .0
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|s| s.item.owner == self.item.owner && s.item.list == self.item.list)
            .map(|s| (s.item.id.clone(), s.area.get()))
            .collect();
        Motion::press(self.item.clone(), position, slots, self.clip.get())
    }
}

// GPUI owns pointer capture and Escape interception. The source row paints
// both overlays so the same image can continue moving after capture ends.
struct Preview {
    _cancel: Subscription,
}
impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

fn dots(mode: ThemeMode) -> Div {
    let mut dots = div().flex().flex_col().gap(px(4.));
    for _ in 0..3 {
        let dot = || {
            div()
                .size(px(2.))
                .rounded_full()
                .bg(Token::FgMuted.color(mode))
        };
        dots = dots.child(div().flex().gap(px(4.)).child(dot()).child(dot()));
    }
    dots
}

/// Keep the fade with the mounted grip rather than the page. A recycled
/// list row never inherits the hover state of another account.
struct Fade {
    from: f32,
    shown: bool,
    focus: FocusHandle,
    started: Instant,
}

impl Fade {
    fn sample(&self, reduced: bool) -> (f32, bool) {
        if reduced {
            return (f32::from(self.shown), false);
        }
        let duration = crate::motion::DURATION_SM_OUT;
        let t = (self.started.elapsed().as_secs_f32() * 1000. / duration as f32).min(1.);
        let target = if self.shown { 1. } else { 0. };
        (
            target + (self.from - target) * (1. - t).powi(2),
            t < 1. && self.from != target,
        )
    }
}

type GripKey = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
struct Grip {
    id: String,
    mode: ThemeMode,
    title: String,
    key: GripKey,
    state: std::rc::Rc<std::cell::OnceCell<Entity<Fade>>>,
}

impl RenderOnce for Grip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(format!("{}-fade", self.id), cx, |_, cx| Fade {
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            from: 0.,
            shown: false,
            started: Instant::now(),
        });
        let (opacity, animating) = state.read(cx).sample(cx.reduce_motion());
        let focus = state.read(cx).focus.clone();
        let opacity = if focus.is_focused(window) {
            1.
        } else {
            opacity
        };
        self.state.get_or_init(|| state);
        if animating {
            window.request_animation_frame();
        }
        let mode = self.mode;
        div()
            .id(self.id)
            .track_focus(&focus)
            .aria_label(self.title)
            .focus_visible(move |s| {
                s.bg(Token::AccentSoft.color(mode))
                    .border_1()
                    .border_color(Token::Accent.color(mode))
            })
            .on_key_down(self.key)
            .absolute()
            .top(px(2.))
            .left(px(0.))
            .w(px(11.))
            .h(px(28.))
            .cursor(CursorStyle::PointingHand)
            .flex()
            .justify_center()
            .items_center()
            .child(dots(self.mode).opacity(opacity))
            .test_support()
    }
}

/// Register before the cards, so a press in the body pans the scroll
/// viewport without starting a native reorder on the parent card.
pub(crate) fn scroll_body<V: 'static>(
    handle: &ScrollHandle,
    cx: &Context<V>,
) -> impl IntoElement + use<V> {
    let handle = handle.clone();
    let owner = cx.entity_id();
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if !phase.capture() || event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let Some(motion) = cx.try_global::<Motion>() else {
                    return;
                };
                if motion.source.owner != owner || !matches!(motion.phase, Phase::Scroll(_)) {
                    return;
                }
                let dy = event.position.y - motion.press.y;
                if let Phase::Scroll(initial) = &mut cx.global_mut::<Motion>().phase
                    && (initial.is_some() || dy.abs() >= px(6.))
                {
                    let current = handle.offset();
                    let start = *initial.get_or_insert(current.y);
                    let y = (start + dy).max(-handle.max_offset().y).min(px(0.));
                    handle.set_offset(point(current.x, y));
                    window.refresh();
                }
                cx.stop_propagation();
            });
        },
    )
    .absolute()
    .inset_0()
}

pub(crate) fn draggable<V: 'static>(
    row: Stateful<Div>,
    list: List,
    grip: String,
    item: (&str, String),
    mode: ThemeMode,
    cx: &mut Context<V>,
    reorder: impl Fn(&mut V, &str, &str, &mut Context<V>) + 'static,
) -> AnyElement {
    let owner = cx.entity_id();
    let (id, title) = item;
    let item = Item {
        list,
        id: id.to_owned(),
        owner,
    };
    let slot = Rc::new(Slot {
        item: item.clone(),
        area: Cell::default(),
        clip: Cell::default(),
    });
    let mounted = &mut cx.default_global::<Mounted>().0;
    if mounted.len() == mounted.capacity() {
        mounted.retain(|s| s.strong_count() > 0);
    }
    mounted.push(Rc::downgrade(&slot));
    let reorder = Rc::new(reorder);
    // The gap belongs to the surrounding panel. Branded card handles
    // stay on dark artwork even when that panel uses the paper palette.
    let grip = Grip {
        id: grip,
        mode: match item.list {
            List::Grid(..) | List::Groups => ThemeMode::Current,
            _ => mode,
        },
        title: title.clone(),
        state: Default::default(),
        key: {
            let slot = slot.clone();
            let reorder = reorder.clone();
            Box::new(cx.listener(move |page, event: &KeyDownEvent, _, cx| {
                let key = &event.keystroke;
                if !key.modifiers.alt
                    || cx.has_active_drag()
                    || !matches!(key.key.as_str(), "up" | "down" | "left" | "right")
                {
                    return;
                }
                cx.stop_propagation();
                if let Some(mut motion) = slot.press(slot.area.get().center(), cx)
                    && let Some((from, to)) = motion.keyboard(&key.key)
                {
                    if !cx.reduce_motion() {
                        cx.set_global(motion);
                    }
                    reorder(page, &from, &to, cx);
                    cx.notify();
                }
            }))
        },
    };
    let fade = grip.state.clone();
    let pressed = slot.clone();
    let moving = item.clone();
    let released = item.clone();
    let view = cx.weak_entity();
    let row = row
        .relative()
        .when(!item.list.header_only(), |row| row.cursor_pointer())
        .on_hover(move |shown, _, cx| {
            if let Some(state) = fade.get() {
                state.update(cx, |fade, cx| {
                    if fade.shown != *shown {
                        fade.from = fade.sample(cx.reduce_motion()).0;
                        fade.started = Instant::now();
                        fade.shown = *shown;
                        cx.notify();
                    }
                });
            }
        })
        .capture_any_mouse_down(move |event, _, cx| {
            if event.button == MouseButton::Left
                && let Some(motion) = pressed.press(event.position, cx)
            {
                cx.set_global(motion);
            }
        })
        .child(
            canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if event.pressed_button != Some(MouseButton::Left) || !phase.capture() {
                            return;
                        }
                        if !is_source(cx, &moving) {
                            return;
                        }
                        let reduced = cx.reduce_motion();
                        let motion = cx.global_mut::<Motion>();
                        if motion.phase == Phase::Dragging {
                            motion.update_target(event.position, reduced);
                            cx.notify(owner);
                        } else if !motion.can_start(event.position) {
                            cx.stop_propagation();
                        }
                    });
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if event.button != MouseButton::Left
                            || !phase.capture()
                            || !is_source(cx, &released)
                        {
                            return;
                        }
                        let motion = cx.global::<Motion>();
                        if motion.phase != Phase::Dragging || !cx.has_active_drag() {
                            if matches!(motion.phase, Phase::Scroll(Some(_))) {
                                cx.stop_propagation();
                            }
                            cx.remove_global::<Motion>();
                            return;
                        }
                        let destination = cx.global_mut::<Motion>().finish(Some(event.position));
                        cx.stop_active_drag(window);
                        cx.stop_propagation();
                        if let Some(view) = view.upgrade() {
                            view.update(cx, |page, cx| {
                                if let Some((source, destination)) = destination {
                                    reorder(page, &source, &destination, cx);
                                }
                                cx.notify();
                            });
                        }
                    });
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(grip)
        .on_drag(item, {
            let slot = slot.clone();
            move |source, _, window, cx| {
                let area = slot.area.get();
                let reduced = cx.reduce_motion();
                if is_source(cx, source) {
                    let motion = cx.global_mut::<Motion>();
                    motion.start(
                        window.mouse_position(),
                        reduced,
                        window.viewport_size().width,
                    );
                    if !reduced && area.intersect(&slot.clip.get()) == area {
                        motion.image = visual::preview(window, area);
                    }
                }
                let handle = window.window_handle();
                let cancel = cx.intercept_keystrokes(move |event, window, cx| {
                    if event.keystroke.key == "escape"
                        && window.window_handle() == handle
                        && cx.has_active_drag()
                    {
                        cancel_drag(owner, cx);
                        cx.stop_active_drag(window);
                        cx.stop_propagation();
                    }
                });
                cx.notify(owner);
                cx.new(|cx| {
                    cx.on_release(move |_: &mut Preview, cx| cancel_drag(owner, cx))
                        .detach();
                    Preview { _cancel: cancel }
                })
            }
        });
    Row {
        child: row.test_support().into_any_element(),
        slot,
        title,
        mode,
    }
    .into_any_element()
}

fn is_source(cx: &App, item: &Item) -> bool {
    cx.try_global::<Motion>()
        .is_some_and(|m| m.matches(item) && m.source.id == item.id && m.phase != Phase::Landing)
}

fn cancel_drag(owner: EntityId, cx: &mut App) {
    if cx
        .try_global::<Motion>()
        .is_some_and(|m| m.source.owner == owner && m.phase == Phase::Dragging)
    {
        cx.global_mut::<Motion>().finish(None);
        cx.notify(owner);
    }
}
