//! 设置页的测试：后台任务回来时页面状态的轮换（`flows`），和画出来的东西（`view`）。
//!
//! 页面跑在无头引擎的线程上：流程测试经 [`crate::test_support::Steps`] 在页面上走一步、
//! 读页面里的字段，点击和打字照常走无头引擎；后台工作由 [`super::fake_bridge::FakeBridge`]
//! 假扮，可以由闸门卡住。壳层确认卡（`crate::dialog::Confirm`）的「确定」从无头按
//! `id:confirm-ok` 驱动，不绕开。

mod flows;
mod keyboard;
mod view;

use std::{rc::Rc, sync::Arc};

use nsh_core::prelude::*;
use nsh_engine::Root;
use nsh_testing::Headless;

use super::{fake_bridge::FakeBridge, host::SettingsHost, view::SettingsPage};
use crate::{
    page::Cx,
    shell::PageHost,
    test_support::{self, Steps, WithSteps},
};

/// 一个只装着设置页的窗口：测试经 `steps` 在页面上走（[`Harness`] 在组件体里听它）。
/// 确认卡画在壳根挂的弹窗层里：夹具照壳同款挂上。
#[component]
fn Harness(props: WithSteps<SettingsPage>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(SettingsPage::default());
    steps.listen(&page);
    let host = SettingsHost::with(page.clone());
    let dialog_page = page.clone();
    test_support::window(move || {
        let locale_page = dialog_page.clone();
        view()
            .flex()
            .flex_col()
            .size_full()
            .child(host.view())
            .child(host.layer_view())
            .child(crate::dialog::layer(move || locale_page.read(|page| page.locale)))
            .into_element()
    })
}

fn open(steps: &Arc<Steps<SettingsPage>>) -> Headless {
    let steps = steps.clone();
    test_support::desktop(Root::new::<Harness>(move || WithSteps(steps.clone())))
}

/// 等按钮画回接点击的样子（在飞的禁用态收回去之后）。`wait_for` 只看元素在不在，
/// 禁用态的按钮照样在，所以这里问它接不接按压。
pub(super) fn wait_pressable(app: &mut Headless, selector: &str) -> Result<(), String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !test_support::geom::takes_presses(app, selector) {
        if std::time::Instant::now() > deadline {
            return Err(format!("{selector} never takes presses again"));
        }
        app.wait(std::time::Duration::from_millis(20))?;
    }
    Ok(())
}

/// 装上假桥，记下页面所在的线程（假桥在 worker 上做的每一步都不许落回这个线程）。
fn install(page: &mut SettingsPage, mut bridge: FakeBridge) {
    bridge.window_thread = Some(std::thread::current().id());
    page.set_bridge(Rc::new(bridge));
}

/// 壳事件的静态槽：引擎线程上订一份（[`subscribe`](crate::events::subscribe_shell_event)
/// 是线程局部的，得在页面那头订），把发出来的
/// [`PrefsChanged`](crate::events::ShellEvent::PrefsChanged) 与
/// [`RestartForUpdate`](crate::events::ShellEvent::RestartForUpdate) 送回测试线程。
pub(super) fn shell_event_slot() -> &'static crate::test_support::Post<crate::events::ShellEvent> {
    static SLOT: crate::test_support::Post<crate::events::ShellEvent> =
        crate::test_support::Post::new();
    &SLOT
}

/// 在引擎线程上订一份壳事件（进 [`Steps::step`] 里调）。
pub(super) fn watch_shell_events(page: &mut SettingsPage, _cx: &Cx<SettingsPage>) {
    let slot = shell_event_slot();
    crate::events::subscribe_shell_event(Rc::new(move |event| match event {
        crate::events::ShellEvent::PrefsChanged(_)
        | crate::events::ShellEvent::RestartForUpdate
        | crate::events::ShellEvent::TranslationPrefsChanged
        | crate::events::ShellEvent::AgentsChanged => slot.send(event.clone()),
        _ => {}
    }));
    let _ = page; // 夹具形状统一；订阅不需要页面本身。
}

/// [`watch_shell_events`] 的自带通道版：一次测试一条通道，不占上面那个全局槽——并行的
/// 另一条用例一 `open` 就把槽换成它的了，这边的事件会送进别人的接收端。
pub(super) fn watch_shell_events_into(
    tx: std::sync::mpsc::Sender<crate::events::ShellEvent>,
) -> impl FnOnce(&mut SettingsPage, &Cx<SettingsPage>) + Send + 'static {
    move |_page, _cx| {
        crate::events::subscribe_shell_event(Rc::new(move |event| match event {
            crate::events::ShellEvent::PrefsChanged(_)
            | crate::events::ShellEvent::RestartForUpdate
            | crate::events::ShellEvent::TranslationPrefsChanged
            | crate::events::ShellEvent::AgentsChanged => {
                if let Err(_gone) = tx.send(event.clone()) {
                    // 测试收工以后没人收是正常的。
                }
            }
            _ => {}
        }));
    }
}

/// 壳的测试用（`shell/tests_pages.rs`）：设置页装着齐全的假桥建出来（存储总览、备份、
/// 模型、镜像、关于快照都在），给壳带着真页面跑跨页的流程。在引擎线程上调；页面状态
/// 只能从界面上驱动。
pub(crate) fn fake_host() -> Rc<dyn PageHost> {
    let page = Cx::live(SettingsPage::default());
    page.update(|page| install(page, view::full_bridge()));
    Rc::new(SettingsHost::with(page))
}
