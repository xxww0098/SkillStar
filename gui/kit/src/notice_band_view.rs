//! 工作区通知在工具栏下方居中，按单调时钟计时，悬停或键盘焦点进入时暂停。
use crate::events::{ToastKind, ToastRequest, ToastTone};
use crate::i18n::{Locale, t};
use crate::motion::{DURATION_LG, DURATION_MD, DURATION_REDUCED, DURATION_SM, DURATION_SM_OUT};
use crate::notice_board::NoticeBoard;
use crate::notice_board::{NOTICE_MAX_W, NoticeEntry, notice_remaining_ms};
use crate::theme::{ThemeMode, Token};
use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct NoticeBandView {
    pub board: NoticeBoard,
    pub mode: ThemeMode,
    pub locale: Locale,
    buttons: Option<[FocusHandle; 2]>,
    hovered: bool,
    focused: bool,
    previous: Option<String>,
    origin: Option<Instant>,
    timer: Option<Task<()>>,
}

impl NoticeBandView {
    pub fn push(&mut self, request: &ToastRequest, now: u64) {
        self.previous = self
            .board
            .current()
            .filter(|e| !e.closing && e.request.message != request.message && !e.restored)
            .map(|e| e.request.message.clone());
        let entry = self.board.push(request, now);
        if self.focused || self.hovered {
            self.board.hold(entry.seq, now);
        } else {
            self.board.release(entry.seq, now);
        }
    }

    fn now(&mut self, cx: &Context<Self>) -> u64 {
        let now = cx.background_executor().now();
        now.saturating_duration_since(*self.origin.get_or_insert(now))
            .as_millis() as u64
    }

    pub(crate) fn display(&mut self, request: &ToastRequest, cx: &mut Context<Self>) {
        let now = self.now(cx);
        self.push(request, now);
        self.schedule(cx);
        cx.notify();
    }

    pub(crate) fn dismiss_key(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.board.dismiss_replace_key(key) {
            self.timer = None;
            self.hidden(cx);
            cx.notify();
        }
    }

    pub(crate) fn contains_focus(&self, window: &Window) -> bool {
        self.board.current().is_some_and(|e| {
            self.buttons.as_ref().is_some_and(|buttons| {
                buttons[1].is_focused(window)
                    || (e.request.action.is_some() && buttons[0].is_focused(window))
            })
        })
    }

    pub(crate) fn hidden(&mut self, cx: &mut Context<Self>) {
        self.hovered = false;
        self.focused = false;
        self.sync_hold(cx);
    }

    fn sync_hold(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.board.current() else {
            return;
        };
        let held = self.hovered || self.focused;
        if entry.closing || entry.held == held {
            return;
        }
        let seq = entry.seq;
        let now = self.now(cx);
        if held {
            self.board.hold(seq, now);
        } else {
            self.board.release(seq, now);
        }
        self.schedule(cx);
        cx.notify();
    }

    fn close(&mut self, seq: u64, cx: &mut Context<Self>) {
        if !self.board.close(seq, true) {
            return;
        }
        let timer = cx.background_executor().timer(exit_time(cx));
        self.timer = Some(cx.spawn(async move |view, cx| {
            timer.await;
            // Closing the workspace also releases the notice.
            view.update(cx, |this, cx| {
                if this
                    .board
                    .current()
                    .is_some_and(|entry| entry.closing && entry.seq == seq)
                {
                    this.board.remove(seq);
                    this.hidden(cx);
                    cx.notify();
                }
            })
            .ok();
        }));
        cx.notify();
    }

    fn schedule(&mut self, cx: &mut Context<Self>) {
        self.timer = None;
        let Some(deadline) = self.board.current().and_then(|entry| entry.deadline) else {
            return;
        };
        let delay = Duration::from_millis(deadline.saturating_sub(self.now(cx)));
        let countdown = self.board.current().is_some_and(is_undo);
        let timer = cx.background_executor().timer(if countdown {
            delay.min(Duration::from_millis(100))
        } else {
            delay
        });
        self.timer = Some(cx.spawn(async move |view, cx| {
            timer.await;
            // The owner drops its timer when the window closes.
            view.update(cx, |view, cx| {
                let now = view.now(cx);
                if let Some(seq) = view.board.due(now) {
                    view.close(seq, cx);
                } else {
                    if countdown {
                        cx.notify();
                    }
                    view.schedule(cx);
                }
            })
            .ok();
        }));
    }
}

fn exit_time(cx: &App) -> Duration {
    Duration::from_millis(
        if cx.reduce_motion() {
            DURATION_REDUCED
        } else {
            DURATION_SM
        }
        .into(),
    )
}

fn is_undo(entry: &NoticeEntry) -> bool {
    entry.kind == ToastKind::Action && entry.request.undo && !entry.pinned && !entry.restored
}

// One cached SVG per percentage. The progress spinner rotates a single image.
fn ring(percent: u32, ink: Hsla) -> Svg {
    let sweep = std::f32::consts::TAU * 9. * percent.min(100) as f32 / 100.;
    let data = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" fill="none" stroke="black" stroke-width="2">
    <circle cx="12" cy="12" r="9" stroke-opacity=".28"/>
    <circle cx="12" cy="12" r="9" transform="rotate(-90 12 12)" stroke-linecap="round" stroke-dasharray="{sweep} 60"/>
    </svg>"#
    );
    svg().data(data.as_bytes()).size(px(24.)).text_color(ink)
}

fn badge(entry: &NoticeEntry, now: u64, mode: ThemeMode, cx: &App) -> AnyElement {
    let progress = entry.kind == ToastKind::Progress && entry.request.pending != Some(false);
    let accent = Token::AccentFg.color(mode);
    let well = div()
        .size(px(24.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .bg(Token::AccentSoft.color(mode));
    if is_undo(entry) {
        let remain = notice_remaining_ms(entry, now);
        let fraction = remain as f32 / entry.life_ms.unwrap_or(1).max(1) as f32;
        let seconds = remain.div_ceil(1000).to_string();
        return well
            .id("notice-undo")
            .relative()
            .aria_label(seconds.clone())
            .child(ring((fraction * 100.).round() as u32, accent))
            .child(
                div()
                    .absolute()
                    .text_size(px(10.))
                    .line_height(px(12.))
                    .text_color(accent)
                    .child(seconds),
            )
            .test_support()
            .into_any_element();
    }
    if progress {
        let spinner = ring(28, accent);
        return well
            .id("notice-progress")
            .child(if cx.reduce_motion() {
                spinner.into_any_element()
            } else {
                spinner
                    .with_animation(
                        "notice-spin",
                        Animation::new(Duration::from_millis(crate::delayed_flag::TURN_MS))
                            .repeat()
                            .with_max_fps(30.),
                        |svg, t| {
                            svg.with_transformation(Transformation::rotate(radians(
                                t * std::f32::consts::TAU,
                            )))
                        },
                    )
                    .into_any_element()
            })
            .test_support()
            .into_any_element();
    }
    let (icon, fg, bg) = match entry.request.tone {
        _ if entry.restored => ("check", Token::AccentFg, Token::AccentSoft),
        ToastTone::Success => ("check", Token::AccentFg, Token::AccentSoft),
        ToastTone::Warning => ("alertTriangle", Token::Warn, Token::WarnBg),
        ToastTone::Error => ("x", Token::DangerFg, Token::DangerBg),
        ToastTone::Info => ("info", Token::Info, Token::InfoBg),
    };
    well.bg(bg.color(mode))
        .child(crate::icons::icon(icon, 14., fg.color(mode)))
        .into_any_element()
}

fn sheen(entry: &NoticeEntry, mode: ThemeMode) -> AnyElement {
    let ink = Token::AccentFg.color(mode);
    let peak = if mode.is_light() { 0.2 } else { 0.1 };
    let stripe = |l, r| {
        div().w(px(48.)).h_full().bg(linear_gradient(
            90.,
            linear_color_stop(ink.opacity(l), 0.),
            linear_color_stop(ink.opacity(r), 1.),
        ))
    };
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .flex()
        .w(px(96.))
        .child(stripe(0., peak))
        .child(stripe(peak, 0.))
        .with_animation(
            format!("notice-sheen-{}-{}", entry.seq, entry.generation),
            Animation::new(Duration::from_millis(900)),
            |s, t| s.left(px(-160. + 840. * (1. - (1. - t).powi(2)))),
        )
        .into_any_element()
}

impl NoticeBandView {
    fn copy(&self, entry: &NoticeEntry, reduce: bool) -> AnyElement {
        let text = if entry.restored {
            t(self.locale, "notify.restored").to_owned()
        } else {
            entry.request.message.clone()
        };
        let max_w = NOTICE_MAX_W
            - 82.
            - if entry.request.action.is_some() {
                88.
            } else {
                0.
            };
        let current = div()
            .id("notice-message")
            .role(Role::Status)
            .aria_label(text.clone())
            .min_w(px(0.))
            .max_w(px(max_w))
            .child(text)
            .test_support();
        let Some(previous) = self.previous.clone().filter(|_| !reduce && !entry.closing) else {
            return current.into_any_element();
        };
        let outgoing = div()
            .absolute()
            .left_0()
            .right_0()
            .child(previous)
            .with_animation(
                format!("notice-old-{}-{}", entry.seq, entry.generation),
                Animation::new(Duration::from_millis(DURATION_SM_OUT.into())),
                |old, t| old.top(px(-5. * t)).opacity(1. - t),
            );
        let incoming = div().relative().child(current).with_animation(
            format!("notice-new-{}-{}", entry.seq, entry.generation),
            Animation::new(Duration::from_millis(DURATION_LG.into())),
            |line, t| {
                let fraction = ((t * DURATION_LG as f32 - 100.) / DURATION_MD as f32).clamp(0., 1.);
                line.top(px(5. * (1. - fraction))).opacity(fraction)
            },
        );
        div()
            .min_w(px(0.))
            .max_w(px(max_w))
            .relative()
            .child(outgoing)
            .child(incoming)
            .into_any_element()
    }
}

impl Render for NoticeBandView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.contains_focus(window);
        if self.focused != focused {
            self.focused = focused;
            self.sync_hold(cx);
        }
        let Some(entry) = self.board.current().cloned() else {
            return div().absolute().into_any_element();
        };
        let seq = entry.seq;
        let mode = self.mode;
        let reduce = cx.reduce_motion();
        let now = self.now(cx);
        let buttons = self.buttons.get_or_insert_with(|| {
            [
                cx.focus_handle().tab_index(0).tab_stop(true),
                cx.focus_handle().tab_index(1).tab_stop(true),
            ]
        });
        let button = |id: &'static str, index: isize| {
            div()
                .id(id)
                .tab_index(index)
                .role(Role::Button)
                .cursor_pointer()
                .rounded(px(10.))
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .h(px(28.))
                .focus(move |s| {
                    s.bg(Token::AccentSoft.color(mode))
                        .border_1()
                        .border_color(Token::Accent.color(mode))
                })
        };
        let mut actions = div()
            .id("notice-controls")
            .flex()
            .items_center()
            .gap(px(4.))
            .flex_shrink_0()
            .tab_group()
            .tab_stop(false)
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape"
                    && event.keystroke.modifiers == Modifiers::default()
                {
                    cx.stop_propagation();
                    this.close(seq, cx);
                }
            }));
        if let Some(action) = entry.request.action.clone() {
            let undo = entry.request.undo;
            let generation = entry.generation;
            actions = actions.child(
                button("notice-action", 0)
                    .px(px(10.))
                    .aria_label(action.label.clone())
                    .text_color(Token::AccentFg.color(mode))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(11.))
                    .child(action.label)
                    .hover(move |s| s.bg(Token::AccentSoft.color(mode)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.board.current().is_some_and(|e| {
                            e.seq == seq && e.generation == generation && !e.closing
                        }) {
                            return;
                        }
                        (action.run)(cx);
                        if undo {
                            let now = this.now(cx);
                            this.previous = this.board.current().map(|e| e.request.message.clone());
                            this.board.show_restored(seq, now);
                            this.sync_hold(cx);
                            this.schedule(cx);
                            cx.notify();
                        }
                    }))
                    .test_support()
                    .track_focus(&buttons[0]),
            );
        }
        actions = actions.child(
            button("notice-close", 1)
                .w(px(28.))
                .aria_label(t(self.locale, "common.close"))
                .hover(move |el| el.bg(Token::PanelHover.color(mode)))
                .child(crate::icons::icon("x", 14., Token::FgMuted.color(mode)))
                .on_click(cx.listener(move |this, _, _, cx| this.close(seq, cx)))
                .test_support()
                .track_focus(&buttons[1]),
        );
        let row = div()
            .id(format!("notice-row-{seq}"))
            .relative()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(8.))
            .pr(px(6.))
            .py(px(6.))
            .min_h(px(40.))
            .max_w(px(NOTICE_MAX_W))
            .rounded(px(16.))
            .border_1()
            .border_color(Token::Border.color(mode))
            .bg(Token::Well.color(mode))
            .text_color(Token::Fg.color(mode))
            .text_size(px(13.))
            .line_height(px(20.))
            .overflow_hidden()
            .when(entry.sheen && !reduce, |el| el.child(sheen(&entry, mode)))
            .child(badge(&entry, now, mode, cx))
            .child(self.copy(&entry, reduce))
            .child(actions)
            .test_support();
        let mover = div().relative().flex().child(row);
        let mover = if entry.closing {
            mover
                .with_animation(
                    ("notice-exit", seq),
                    Animation::new(exit_time(cx)),
                    move |el, t| {
                        el.top(px(if reduce { 0. } else { -6. * t * t }))
                            .opacity(1. - t * t)
                    },
                )
                .into_any_element()
        } else if !reduce {
            mover
                .with_animation(
                    "notice-arrive",
                    Animation::new(Duration::from_millis(DURATION_LG.into())),
                    |el, t| {
                        el.top(px(-10. * (1. - t).powi(2)))
                            .opacity((t * DURATION_LG as f32 / DURATION_MD as f32).min(1.))
                    },
                )
                .into_any_element()
        } else {
            mover.into_any_element()
        };
        div()
            .id("notice-band")
            .absolute()
            .top(px(crate::layout::TOOLBAR_H + 12.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .id("notice-target")
                    .flex()
                    .occlude()
                    .on_hover(cx.listener(move |this, hover: &bool, _, cx| {
                        if this.board.current().is_some_and(|e| e.seq == seq) {
                            this.hovered = *hover;
                            this.sync_hold(cx);
                        }
                    }))
                    .child(mover),
            )
            .test_support()
            .into_any_element()
    }
}
