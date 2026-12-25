//! 通知带的状态与计时（页面模型的状态结构）。
//!
//! 与 [`crate::notice_band_view`]（渲染函数）分工：这里管一次一条的队列、悬停与焦点
//! 冻结、undo 倒计时、进退场与文案交换的一次性动画值；那里只把状态绑定到元素上。
//! 行为以原 Kit 的 `notice_band_view.rs` 为准，两处对应关系：
//!
//! - **计时**：Kit 读 `cx.background_executor().now()` 并拿显示时刻做原点；这里用
//!   引擎时钟（[`nsh_core::time::now`]），无头引擎的手动时钟也走它。
//! - **焦点**：Kit 的 `contains_focus(window)` 在渲染开头查焦点句柄来同步 `focused`；
//!   nsh 没有对应入口，改成按钮的 `on_focus` / `on_blur` 事件直接维护
//!   （[`Self::set_focused`]，视图侧接），语义相同且是事件驱动的。
//!
//! 进场、文案交换、高光扫过、退场这些一次性动画在页面模型下不能再靠「每次渲染重播」
//! 的帧回调：整页重画会重建元素，动画值若在渲染里现建就会跟着重置。所以动画值
//! （[`AnimatedValue`]）放在页面状态里，[`Self::display`] / 点按这些改动状态的时机
//! 建值并驱动，渲染函数只把值绑定到元素上——值是连续的，重画不重播。undo 倒计时的
//! 读数每 100ms 变一次，走 [`Signal`] 绑定刷新，不走整页重画。
//!
//! 两个 nsh 引擎的坑，[`surface_value`] / [`surface_task`] 和调用点的 `notify` 纪律
//! 都是为它们留的：
//!
//! - 监听器跑在它绑定的节点名下，而通知带的行被整页重画反复重建——在行节点名下
//!   起的任务、建的动画值会在下一次重画时被一并带走。计时与退场的任务、一次性动画值
//!   都在无 owner 的上下文里建，随表面（窗口）活，对应 Kit 里「任务随 view 活」。
//! - 任务被引擎轮到时不在更新轮里：那时 `notify` 或写一个信号都会**同步**跑一轮
//!   更新（连渲染一起），撞上任务自己还持有的页面借用。所以 [`Self::close`] 和
//!   计时任务只改状态，`notify` 与信号写在 `cx.update` 之外做；`display` /
//!   `dismiss_key` 的 `notify` 则依赖「更新轮内的通知只排队」，只能在更新轮里调。
//!
//! 还有一处与 Kit 的语义差别要靠 `epoch` 兜住：GPUI 的 `Task` 句柄一 drop 就取消
//! 任务，nsh 的 `Spawned` 要显式 `cancel`（drop 不取消）。每次重新排程把 `epoch`
//! 加一，旧任务醒来发现代数过期就什么都不做——不然撤销倒计时的残留任务会在
//! 「× 关闭」之后醒来重排计时，把刚排下的退场任务取消掉，行就卡在屏上不消失。

use std::time::Duration;

use nsh_core::{
    prelude::*,
    time::{self, Instant},
};

use crate::{
    events::{ToastAction, ToastKind, ToastRequest},
    motion::{DURATION_LG, DURATION_MD, DURATION_REDUCED, DURATION_SM, DURATION_SM_OUT, motion_enabled},
    notice_board::NoticeBoard,
    page::Cx,
};

/// 进场：seq 加上一对值（行从上 10pt 落下、淡入）。
type Arrive = (u64, AnimatedValue, AnimatedValue);
/// 文案交换：seq、generation 加四个值（旧行上移淡出、新行落位淡入）。
type Swap = (u64, u64, AnimatedValue, AnimatedValue, AnimatedValue, AnimatedValue);
/// 高光扫过：seq、generation 加一个值（横条从左扫到右）。
type Sheen = (u64, u64, AnimatedValue);
/// 退场：行上移、淡出的一对值。
type Exit = (AnimatedValue, AnimatedValue);

pub struct NoticeBandView {
    pub(crate) board: NoticeBoard,
    pub(crate) mode: crate::theme::ThemeMode,
    pub(crate) locale: crate::i18n::Locale,
    pub(crate) hovered: bool,
    pub(crate) focused: bool,
    pub(crate) previous: Option<String>,
    pub(crate) origin: Option<Instant>,
    pub(crate) timer: Option<Spawned<()>>,
    /// 排程代数：每次重新排计时或退场就加一，旧任务醒来比对，过期即弃（见模块头）。
    epoch: u64,
    pub(crate) arrive: Option<Arrive>,
    pub(crate) swap: Option<Swap>,
    pub(crate) sheen: Option<Sheen>,
    pub(crate) exit: Option<Exit>,
    /// undo 倒计时的剩余毫秒；环与秒数是它的绑定，tick 时只刷新它们，不重画整页。
    pub(crate) undo_tick: Signal<u64>,
}

impl NoticeBandView {
    /// 壳（或测试夹具）在引擎线程上建；`undo_tick` 是一个信号，不在页面上时没有意义。
    /// 没有实现 `Default`：默认值会掩盖「信号要引擎上下文」这件事。
    #[allow(clippy::new_without_default, reason = "signal() 要引擎上下文，Default 会误导在测试线程构造")]
    pub fn new() -> Self {
        Self {
            board: NoticeBoard::default(),
            mode: crate::theme::ThemeMode::default(),
            locale: crate::i18n::Locale::default(),
            hovered: false,
            focused: false,
            previous: None,
            origin: None,
            timer: None,
            epoch: 0,
            arrive: None,
            swap: None,
            sheen: None,
            exit: None,
            undo_tick: signal(0u64),
        }
    }

    /// 收一条 toast：记下被替换那条的文字（文案交换用），进状态机，返回落下的那条。
    fn push(&mut self, request: &ToastRequest, now: u64) -> crate::notice_board::NoticeEntry {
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
        entry
    }

    /// 显示以来的毫秒数（状态机的时间原点是第一次显示）。
    fn now(&mut self) -> u64 {
        let now = time::now();
        now.saturating_duration_since(*self.origin.get_or_insert(now)).as_millis() as u64
    }

    /// 收到请求的入口（Kit 的 `display`）：排程、落动画、整页重画。
    /// 要在更新轮里调（壳的事件订阅、监听器就是）：这里结尾的 `notify` 依赖
    /// 「更新轮内的通知只排队」；从任务里调会同步重画，撞上调用方的借用。
    pub fn display(&mut self, request: &ToastRequest, cx: &Cx<Self>) {
        let now = self.now();
        let entry = self.push(request, now);
        self.stage_entry(&entry);
        self.schedule(cx);
        cx.notify();
    }

    /// 按 replace_key 摘掉一条：清计时、复位悬停与焦点、重画。
    /// 同 [`Self::display`]，在更新轮里调。
    pub fn dismiss_key(&mut self, key: &str, cx: &Cx<Self>) {
        if self.board.dismiss_replace_key(key) {
            self.cancel_timer();
            self.hidden(cx);
            cx.notify();
        }
    }

    /// 通知带离开屏幕（窗口失焦、退场完毕）时复位暂停的两侧。
    ///
    /// 不 `notify`：复位悬停与焦点、可能改 hold 只影响计时，不改变这一帧画什么；
    /// 后续的到期仍由已排的任务驱动。调用方（壳的同步、[`Self::dismiss_key`]、
    /// 退场任务）各自决定要不要重画。
    pub fn hidden(&mut self, cx: &Cx<Self>) {
        self.hovered = false;
        self.focused = false;
        self.sync_hold(cx);
    }

    /// 指针进带 / 出带（[`crate::notice_band_view::band`] 的鼠标监听器）。
    pub fn set_hovered(&mut self, hovered: bool, cx: &Cx<Self>) {
        self.hovered = hovered;
        self.sync_hold(cx);
    }

    /// 键盘焦点进带 / 出带（按钮的 `on_focus` / `on_blur`）。
    pub fn set_focused(&mut self, focused: bool, cx: &Cx<Self>) {
        self.focused = focused;
        self.sync_hold(cx);
    }

    /// 悬停或焦点进带就冻结剩余时间，出带按剩余时间续走。
    /// 改完状态不起通知：`notify` 由调用方在自己的借用之外做。
    fn sync_hold(&mut self, cx: &Cx<Self>) {
        let Some(entry) = self.board.current() else {
            return;
        };
        let held = self.hovered || self.focused;
        if entry.closing || entry.held == held {
            return;
        }
        let seq = entry.seq;
        let now = self.now();
        if held {
            self.board.hold(seq, now);
        } else {
            self.board.release(seq, now);
        }
        self.schedule(cx);
    }

    /// 走退场动画（Kit 的 `close`，动画形态一致）后把这条摘掉。
    /// 改完状态不起通知，调用方在借用之外 `notify`。
    pub(crate) fn close(&mut self, seq: u64, cx: &Cx<Self>) {
        if !self.board.close(seq, true) {
            return;
        }
        // 不在这里显式 cancel 还在跑的计时任务：close 也可能正被某只任务调着
        // （cancel 自己的句柄没有意义）。把代数加一，残留任务醒来会自己收摊。
        self.epoch = self.epoch.wrapping_add(1);
        let epoch = self.epoch;
        let y = surface_value(0.);
        let fade = surface_value(1.);
        self.exit = Some((y, fade));
        let wait = exit_wait_ms();
        self.timer = Some(surface_task(cx, move |cx| async move {
            // 行和它的绑定挂上之后再动，否则前一两帧动画值就先走了。
            next_frame().await;
            if motion_enabled() {
                // Kit: top -6·t²、opacity 1−t²；ease-in 近似二次加速。
                y.timing(-6., DURATION_SM as f32, Easing::EaseIn);
                fade.timing(0., DURATION_SM as f32, Easing::EaseIn);
            } else {
                y.set(0.);
                fade.set(0.);
            }
            timer(Duration::from_millis(wait)).await;
            let removed = cx.update(|view| {
                // 退场中途来了一条新通知（display 重排了代数）：这条已经被顶掉，不用再收。
                if view.epoch != epoch {
                    return false;
                }
                let due = view
                    .board
                    .current()
                    .is_some_and(|entry| entry.closing && entry.seq == seq);
                if due {
                    view.board.remove(seq);
                    view.exit = None;
                    view.hidden(&cx);
                }
                due
            });
            if removed {
                cx.notify();
            }
        }));
    }

    /// 按 deadline 排计时：undo 倒计时每 100ms 刷新一次读数绑定（不重画整页），
    /// 到期走 [`Self::close`]。
    fn schedule(&mut self, cx: &Cx<Self>) {
        self.cancel_timer();
        self.epoch = self.epoch.wrapping_add(1);
        let epoch = self.epoch;
        let deadline = self.board.current().and_then(|entry| entry.deadline);
        let Some(deadline) = deadline else {
            return;
        };
        let countdown = self.board.current().is_some_and(is_undo);
        let delay = Duration::from_millis(deadline.saturating_sub(self.now()));
        let wait = if countdown { delay.min(Duration::from_millis(100)) } else { delay };
        let tick = self.undo_tick;
        self.timer = Some(surface_task(cx, move |cx| async move {
            timer(wait).await;
            // 到期就走退场；否则是 undo 倒计时的 tick：剩余值在借用之外写进信号
            // （signal 的写会同步跑一轮更新，不能在页面的借用里做）。
            enum Tick {
                Stale,
                Due,
                Wait { remaining: u64 },
            }
            let outcome = cx.update(|view| {
                // 别处已经重新排程（新通知、重新冻结、退场）：这只过期任务什么都别做，
                // 免得把新排的任务 cancel 掉。
                if view.epoch != epoch {
                    return Tick::Stale;
                }
                // 续期的这只就是自己：先放下句柄，schedule 里的 cancel 才不会取消自己。
                view.timer = None;
                let now = view.now();
                if let Some(seq) = view.board.due(now) {
                    view.close(seq, &cx);
                    return Tick::Due;
                }
                if countdown {
                    view.schedule(&cx);
                }
                let remaining = if countdown {
                    view.board
                        .current()
                        .and_then(|entry| entry.deadline)
                        .map(|deadline| deadline.saturating_sub(now))
                        .unwrap_or(0)
                } else {
                    0
                };
                Tick::Wait { remaining }
            });
            match outcome {
                Tick::Due => cx.notify(),
                Tick::Wait { remaining } if countdown => tick.set(remaining),
                _ => {}
            }
        }));
    }

    /// 丢掉还在跑的计时任务（nsh 的任务句柄 drop 不会取消它）。
    fn cancel_timer(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.cancel();
        }
    }

    /// 点了带撤销的动作：执行回调，把这条换成「已恢复」并重播交换与高光、按
    /// 「已恢复」的 1.5s 重新倒计时（Kit 的 undo `on_click`）。守卫不过（这条已经
    /// 换了代、正在退场或被顶掉）时什么都不做，返回 `false`——调用方不用重画。
    /// 在更新轮里调（按钮的监听器）。
    pub(crate) fn undo_accepted(
        &mut self,
        seq: u64,
        generation: u64,
        action: &ToastAction,
        cx: &Cx<Self>,
    ) -> bool {
        if !self.board.current().is_some_and(|e| {
            e.seq == seq && e.generation == generation && !e.closing
        }) {
            return false;
        }
        (action.run)();
        let now = self.now();
        self.previous = self.board.current().map(|e| e.request.message.clone());
        self.board.show_restored(seq, now);
        if let Some(entry) = self.board.current().cloned() {
            self.stage_entry(&entry);
        }
        self.sync_hold(cx);
        self.schedule(cx);
        true
    }

    /// 为刚显示的这条落一次性动画：进场、文案交换、高光扫过。动画值建在这里
    /// （页面被改动的时机），渲染函数只挂绑定；换代（generation 变了）才重播交换与高光。
    fn stage_entry(&mut self, entry: &crate::notice_board::NoticeEntry) {
        // 新的一条进场或换文案：上一条的退场值不再有意义（display 顶掉一条正在
        // 退场的通知时它还挂着）。
        self.exit = None;
        if !entry.closing {
            let same = self.arrive.as_ref().is_some_and(|(seq, _, _)| *seq == entry.seq);
            if !same {
                let y = surface_value(-10.);
                let fade = surface_value(0.);
                if motion_enabled() {
                    // Kit: top -10·(1−t)²（ease-out 的落定），opacity 100ms 后 300ms 淡入。
                    y.timing(0., DURATION_LG as f32, Easing::Bezier(0.22, 1., 0.36, 1.));
                    fade.timing_with(
                        1.,
                        Timing {
                            duration_ms: DURATION_MD as f32,
                            easing: Easing::Linear,
                            delay_ms: 100.,
                            frame_rate: None,
                        },
                    );
                } else {
                    y.set(0.);
                    fade.set(1.);
                }
                self.arrive = Some((entry.seq, y, fade));
            }
        }
        if self.previous.is_some() && !entry.closing && motion_enabled() {
            let old_y = surface_value(0.);
            let old_fade = surface_value(1.);
            let new_y = surface_value(5.);
            let new_fade = surface_value(0.);
            // Kit: 旧行 160ms 上移淡出；新行 100ms 后 300ms 落位淡入，都是线性。
            old_y.timing(-5., DURATION_SM_OUT as f32, Easing::Linear);
            old_fade.timing(0., DURATION_SM_OUT as f32, Easing::Linear);
            for (value, to) in [(&new_y, 0.), (&new_fade, 1.)] {
                value.timing_with(
                    to,
                    Timing {
                        duration_ms: DURATION_MD as f32,
                        easing: Easing::Linear,
                        delay_ms: 100.,
                        frame_rate: None,
                    },
                );
            }
            self.swap = Some((entry.seq, entry.generation, old_y, old_fade, new_y, new_fade));
        } else {
            self.swap = None;
        }
        if entry.sheen && motion_enabled() {
            let replay = !self
                .sheen
                .as_ref()
                .is_some_and(|(seq, generation, _)| *seq == entry.seq && *generation == entry.generation);
            if replay {
                let x = surface_value(-160.);
                // Kit: left −160 + 840·(1−(1−t)²)，ease-out quad 的贝塞尔近似。
                x.timing(680., 900., Easing::Bezier(0.25, 0.46, 0.45, 0.94));
                self.sheen = Some((entry.seq, entry.generation, x));
            }
        } else {
            self.sheen = None;
        }
        if is_undo(entry) {
            let life = entry.life_ms.unwrap_or(0);
            self.undo_tick.set(u64::from(life));
        }
    }
}

/// 一只随表面（窗口）活的动画值：监听器跑在被整页重画反复重建的行节点上，
/// 在它名下建的值重画就被带走，页面状态里存不住。
fn surface_value(start: f32) -> AnimatedValue {
    Owner::detached().run(|| animated_value(start))
}

/// 一只随表面（窗口）活的任务：计时与退场的任务可能从按钮的监听器（行节点上）
/// 里起，挂在那个节点名下会在下一次整页重画时被一并取消。Kit 里这些任务随 view
/// 活；这里对应「窗口关了任务才没了」。
fn surface_task<P: 'static, T: 'static, F: std::future::Future<Output = T> + 'static>(
    cx: &Cx<P>,
    make: impl FnOnce(Cx<P>) -> F,
) -> Spawned<T> {
    let cx = cx.clone();
    Owner::detached().run(|| spawn(make(cx)))
}

/// 退场动画的时长：减速时用短的那档。
fn exit_wait_ms() -> u64 {
    u64::from(if motion_enabled() { DURATION_SM } else { DURATION_REDUCED })
}

pub(crate) fn is_undo(entry: &crate::notice_board::NoticeEntry) -> bool {
    entry.kind == ToastKind::Action && entry.request.undo && !entry.pinned && !entry.restored
}
