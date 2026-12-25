//! 测试夹具（只在测试里编译）：桌面环境的无头引擎，和把引擎线程上量到的东西
//! 交给测试线程的通道。
//!
//! 无头引擎跑在自己的线程上，页面里的 `Rc` / 信号都过不到测试线程；夹具要
//! 核对「画了几次」「发过什么事件」这类东西时，经 [`Post`] 送只含 `Send` 数据的
//! 消息出来。看用户看得见的东西照常走 `app.screen()`。要直接动页面状态的（走一步
//! 流程、读页面里的字段）用 [`Steps`]：测试线程排一步，引擎线程在页面上跑，结果送回来。
//! 量几何（一块在屏上的地方、用户看不看得见）用 [`geom`]。

pub mod geom;

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, Weak, mpsc},
};

use nsh_core::{
    element::{AnyValue, Children, PropError, PropSpec, Slot, TsTypes},
    prelude::*,
};
use nsh_engine::{Environment, Points, Root, Size};
use nsh_testing::Headless;
use nsh_core::platform::{ColorScheme, Os};

use crate::page::Cx;

/// 主窗的默认大小（`layout::WINDOW_W` × `layout::WINDOW_H`）。
pub const WINDOW: Size<Points> = Size::new(Points(1286.0), Points(800.0));

/// 桌面（macOS、桌面 idiom）环境。产品是桌面应用：夹具照桌面 idiom 摆（`Environment::default()`
/// 的 idiom 是手机，悬停这类桌面态的分支都不一样）。
pub fn desktop_environment() -> Environment {
    Environment {
        os: Os::MacOs,
        idiom: nsh_core::platform::Idiom::Desktop,
        color_scheme: ColorScheme::Dark,
        reduce_motion: reduce_motion(),
        ..Environment::default()
    }
}

/// 环境变量 `SS_NSH_TEST_REDUCE_MOTION` 设了且不是 `0`：夹具一律按系统开了「减少动态效果」摆。
/// 带 `reduced` 分支的代码（[`crate::motion::motion_enabled`] 关着才走）平时的用例走不到：
/// 改过它，就把全量用例在这个开关下再跑一遍。
pub(crate) fn reduce_motion() -> bool {
    std::env::var_os("SS_NSH_TEST_REDUCE_MOTION")
        .is_some_and(|value| value != "0")
}

/// 桌面（macOS、桌面 idiom）环境、主窗大小的无头引擎，跑 `root`。
pub fn desktop(root: Root) -> nsh_testing::Headless {
    open(root, WINDOW, desktop_environment())
}

/// 桌面环境 + 手动时钟的无头引擎：`run_for` 推进的计时器（防抖、骨架延时）只在
/// 手动时钟上走。平时不要用它——时钟不随帧走，动画不会自己前进。
pub fn desktop_manual(root: Root) -> nsh_testing::Headless {
    nsh_testing::Headless::start(nsh_engine::EngineConfig {
        viewport: WINDOW,
        environment: desktop_environment(),
        clock: nsh_core::time::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
        ..nsh_engine::EngineConfig::new(root)
    })
    .unwrap_or_else(|error| panic!("the headless engine did not start: {error}"))
}

/// 指定视口的无头引擎：窄窗口（手机布局的断点以下）用 [`phone_width`]。
pub fn open(root: Root, viewport: Size<Points>, environment: Environment) -> nsh_testing::Headless {
    let environment = if reduce_motion() {
        Environment {
            reduce_motion: true,
            ..environment
        }
    } else {
        environment
    };
    nsh_testing::Headless::start(nsh_engine::EngineConfig {
        viewport,
        environment,
        ..nsh_engine::EngineConfig::new(root)
    })
    .unwrap_or_else(|error| panic!("the headless engine did not start: {error}"))
}

/// 夹具的根：桌面环境里引擎只画根组件声明的窗口（手机环境才直接画根的视图），
/// 所以每个夹具的根组件都返回它，内容在闭包里现搭。
pub fn window(content: impl Fn() -> nsh_core::element::AnyElement + 'static) -> nsh_core::element::desktop::Window {
    // 壳每轮同步开头抄一次系统的「减少动态效果」（`Shell::sync`）；夹具没挂壳，在这里抄。
    nsh_core::element::desktop::window().id("main").content(move || {
        crate::motion::refresh();
        content()
    })
}

/// 一次测试的取数通道：组件（引擎线程）[`Post::send`]，测试线程 [`Post::open`]
/// 拿接收端。
pub struct Post<T: Send + 'static> {
    slot: std::sync::Mutex<Option<mpsc::Sender<T>>>,
}

impl<T: Send + 'static> Post<T> {
    /// 空的通道；放进 `static`，每个测试开头 [`Self::open`]。
    pub const fn new() -> Self {
        Self {
            slot: std::sync::Mutex::new(None),
        }
    }

    /// 接收端。换掉上一个测试留下的发送端。
    pub fn open(&'static self) -> mpsc::Receiver<T> {
        let (sender, receiver) = mpsc::channel();
        *self.slot.lock().expect("a test slot is never poisoned") = Some(sender);
        receiver
    }

    /// 送一条消息；没有测试在听（或已经收工）时丢掉。
    pub fn send(&self, message: T) {
        if let Ok(guard) = self.slot.lock()
            && let Some(sender) = guard.as_ref()
            && let Err(_gone) = sender.send(message)
        {
            // 测试已经结束：没人收是正常的，不是失败。
        }
    }

    /// 等到一条消息。
    pub fn next(
        receiver: &mpsc::Receiver<T>,
        what: &str,
    ) -> T {
        receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap_or_else(|error| panic!("{what}: nothing arrived ({error})"))
    }

    /// 等到第一条满足 `done` 的消息，前面的读掉。
    pub fn next_matching(
        receiver: &mpsc::Receiver<T>,
        what: &str,
        done: impl Fn(&T) -> bool,
    ) -> T {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let message = receiver.recv_timeout(left).unwrap_or_else(|error| {
                panic!("{what}: nothing matching arrived ({error})")
            });
            if done(&message) {
                return message;
            }
        }
    }
}

/// 等无头引擎的剪贴板变成 `text`。`set_clipboard_text` 是经命令通道落到引擎的记录上的，
/// `press` 回来的那一刻不一定已经记下（机器忙的时候更晚）：断言剪贴板的用例都从这里等，
/// 别 `press` 完直接读。
pub fn wait_clipboard(app: &mut Headless, text: &str, what: &str) -> Result<(), String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        // `wait` 先把通道里的命令收进记录。
        app.wait(std::time::Duration::from_millis(16))?;
        if app.screen().clipboard() == Some(text) {
            return Ok(());
        }
        if std::time::Instant::now() > deadline {
            return Err(format!(
                "{what}: the clipboard holds {:?}, not {text:?}",
                app.screen().clipboard()
            ));
        }
    }
}

/// 夹具根组件的 props：带着一个 [`Steps`] 进组件体（nsh 的 props 要能克隆、能比较，也比不了
/// 闭包队列，所以包一层）。
pub struct WithSteps<P: 'static>(pub Arc<Steps<P>>);

impl<P: 'static> Clone for WithSteps<P> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<P: 'static> PartialEq for WithSteps<P> {
    fn eq(&self, other: &Self) -> bool {
        self.0.event == other.0.event
    }
}

impl<P: 'static> Props for WithSteps<P> {
    fn spec(_types: &mut TsTypes) -> Vec<PropSpec> {
        Vec::new()
    }

    fn initial() -> Self {
        Self(Arc::new(Steps::new("")))
    }

    fn set(&mut self, name: &str, _value: Option<AnyValue>) -> Result<bool, PropError> {
        Err(PropError(format!("unknown prop `{name}`")))
    }

    fn set_slot(&mut self, _name: &str, _slot: Option<Slot>) -> bool {
        false
    }

    fn set_children(&mut self, _children: Children) -> bool {
        false
    }
}

/// 排着的一步：在页面上跑，页面的句柄也交给它。
type Step<P> = Box<dyn FnOnce(&mut P, &Cx<P>) + Send>;

/// 让测试线程在引擎线程（页面的线程）上对页面走一步。
///
/// 夹具的根组件带着它（[`Root::new`] 的 props），在组件体里 [`Steps::listen`]：此后测试线程每
/// 送一次宿主事件，排着的步骤各在页面上跑一遍。步骤只抓 `Send` 的东西（假桥的闸门、
/// 记录调用的日志），结果经一次性通道送回测试线程。步骤里的断言在引擎线程上炸，引擎把
/// 它报成应用的错误，[`Steps::step`] 跟着带着原文失败。
pub struct Steps<P: 'static> {
    event: String,
    queue: Mutex<VecDeque<Step<P>>>,
}

impl<P: 'static> Steps<P> {
    /// `event` 是夹具和测试线程约好的宿主事件名。
    pub fn new(event: &str) -> Self {
        Self {
            event: event.to_owned(),
            queue: Mutex::new(VecDeque::new()),
        }
    }

    fn take(self: &Arc<Self>) -> Option<Step<P>> {
        self.queue
            .lock()
            .expect("a test queue is never poisoned")
            .pop_front()
    }

    /// 夹具的根组件里调一次（根那一方下）：宿主每送一次 `event`，排着的步骤各跑一步。
    pub fn listen(self: &Arc<Self>, page: &Cx<P>) {
        let steps: Weak<Self> = Arc::downgrade(self);
        let page = page.clone();
        on_host_event(self.event.clone(), move |_data: &nsh_core::JsonValue| {
            let Some(steps) = steps.upgrade() else {
                return;
            };
            while let Some(step) = steps.take() {
                // `update` 只改状态；步骤改了字段之后要摇一下重画
                //（步骤自己调过 `cx.notify()` 的多摇一次无害）。
                page.with(|state, cx| step(state, cx));
                page.notify();
            }
        });
    }

    /// 在页面上跑一步，拿回它的结果。
    pub fn step<T: Send + 'static>(
        &self,
        app: &mut nsh_testing::Headless,
        action: impl FnOnce(&mut P, &Cx<P>) -> T + Send + 'static,
    ) -> T {
        let (sender, receiver) = mpsc::channel();
        self.queue
            .lock()
            .expect("a test queue is never poisoned")
            .push_back(Box::new(move |page, cx| {
                let outcome = action(page, cx);
                // 测试已经超时收工：没人收是正常的，不是失败。
                sender.send(outcome).ok();
            }));
        if let Err(error) = app.send_host_event(&self.event, nsh_core::JsonValue::Null) {
            panic!("the step failed on the engine thread: {error}");
        }
        receiver.recv_timeout(std::time::Duration::from_secs(5)).unwrap_or_else(|error| {
            panic!("the step never ran on the engine thread ({error})")
        })
    }

    /// 等到 `ready` 对页面成立（最多五秒），拿回它给的东西。
    pub fn until<T: Send + 'static>(
        &self,
        app: &mut nsh_testing::Headless,
        what: &str,
        ready: impl Fn(&P) -> Option<T> + Send + Sync + 'static,
    ) -> T {
        let ready = Arc::new(ready);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let probe = ready.clone();
            if let Some(outcome) = self.step(app, move |page, _cx| probe(page)) {
                return outcome;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "{what}: never happened"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Post;

    static WORDS: Post<&'static str> = Post::new();

    #[test]
    fn a_post_hands_messages_to_the_thread_that_opened_it() {
        let receiver = WORDS.open();
        WORDS.send("first");
        assert_eq!(Post::next(&receiver, "the first word"), "first");
        WORDS.send("skip");
        WORDS.send("wanted");
        assert_eq!(
            Post::next_matching(&receiver, "the wanted word", |word| *word == "wanted"),
            "wanted"
        );
    }

    #[test]
    fn sending_with_no_test_listening_is_not_a_failure() {
        static IDLE: Post<u8> = Post::new();
        IDLE.open();
        IDLE.send(1);
    }
}
