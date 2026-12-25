//! 卡组页的测试：后台任务回来时页面状态的轮换（`flows`），画出来的东西（`view`：看板、
//! 检索、详情抽屉、卡面菜单；`layout`：量出来的位置和大小；`dialogs`：三种弹窗里的交互），
//! 和点出来的接线（`links`：卡面和抽屉里的 agent 开关）。
//!
//! 页面跑在无头引擎的线程上：流程测试经 [`crate::test_support::Steps`] 在页面上走一步、
//! 读页面里的字段，点击和打字照常走无头引擎；后台工作由 [`super::fake_bridge::FakeBridge`]
//! 假扮，可以由闸门卡住。

mod dialogs;
mod flows;
mod layout;
mod links;
mod view;

use std::{
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use nsh_core::prelude::*;
use nsh_engine::Root;
use nsh_testing::Headless;

use super::{
    SkillCardsPage,
    fake_bridge::{FakeBridge, Gate, ReadHook, deck, skill_row},
    host::SkillCardsHost,
};
use crate::{
    page::Cx,
    shell::PageHost,
    test_support::{self, Steps, WithSteps},
};

/// 一个只装着卡组页的窗口：测试经 `steps` 在页面上走（[`Harness`] 在组件体里听它）。
#[component]
fn Harness(props: WithSteps<SkillCardsPage>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(SkillCardsPage::default());
    steps.listen(&page);
    let host = SkillCardsHost::with(page.clone());
    // 确认卡（dialog::Confirm）画在壳根挂的弹窗层里：夹具照壳同款挂上。
    let dialog_page = page.clone();
    // 放到后台的导入是壳画在右上角的角卡（`corner_cards`）：照壳的任务卡栏摆，跟着页面重画。
    let cards_page = page.clone();
    test_support::window(move || {
        let locale_page = dialog_page.clone();
        let cards_page = cards_page.clone();
        view()
            .flex()
            .flex_col()
            .size_full()
            .child(host.view())
            .child(host.layer_view())
            .child(crate::dialog::layer(move || locale_page.read(|page| page.locale)))
            .child(cards_page.view(move |_page, cx| {
                view()
                    .absolute()
                    .right(px(12.0))
                    .top(px(crate::layout::TOOLBAR_H + 12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .w(px(320.0))
                    .children(SkillCardsHost::with(cx.clone()).corner_cards())
            }))
            .into_element()
    })
}

fn open(steps: &Arc<Steps<SkillCardsPage>>) -> Headless {
    let steps = steps.clone();
    test_support::desktop(Root::new::<Harness>(move || WithSteps(steps.clone())))
}

/// 装上假桥（四个域桥同一份），记下页面所在的线程（假桥在 worker 上做的每一步都不许
/// 落回这个线程）。
fn install(page: &mut SkillCardsPage, mut bridge: FakeBridge) {
    bridge.window_thread = Some(std::thread::current().id());
    let bridge = Rc::new(bridge);
    page.set_skill_bridge(bridge.clone());
    page.set_create_bridge(bridge.clone());
    page.set_share_bridge(bridge.clone());
    page.set_import_bridge(bridge);
    // 壳里建页的时候快照先挂起（host::new 同款）：等第一次激活再读。
    page.defer_snapshots();
}

/// 中途换桥（页面已经活过一轮）：只换桥，不再挂起快照。
fn reinstall(page: &mut SkillCardsPage, mut bridge: FakeBridge) {
    bridge.window_thread = Some(std::thread::current().id());
    let bridge = Rc::new(bridge);
    page.set_skill_bridge(bridge.clone());
    page.set_create_bridge(bridge.clone());
    page.set_share_bridge(bridge.clone());
    page.set_import_bridge(bridge);
}

/// 壳的测试用（`shell/tests_pages.rs`）：这一页装着假桥建出来，给壳带着真页面跑跨页的流程。
/// 在引擎线程上调（壳的夹具在组件体里建页）；页面状态只能从界面上驱动，所以假桥用
/// 页面自己的那一份默认（两张卡组，候选成员 demo / extra）。
pub(crate) fn fake_host() -> Rc<dyn PageHost> {
    let page = Cx::live(SkillCardsPage::default());
    let mut bridge = FakeBridge::with_decks(vec![
        deck("alpha", "Alpha", &["demo"], &["codex"]),
        deck("beta", "Beta", &["extra"], &[]),
    ]);
    bridge.rows = vec![skill_row("demo"), skill_row("extra")];
    page.update(|page| install(page, bridge));
    Rc::new(SkillCardsHost::with(page))
}

/// 等一样东西消失最多给这么久。
pub(super) const GONE: std::time::Duration = std::time::Duration::from_secs(5);

pub(super) type StepsRef = Arc<Steps<SkillCardsPage>>;

/// 打开页面，装上假桥（两张卡组，候选成员 demo / extra），还没激活。
pub(super) fn page() -> (StepsRef, Headless, FakeBridge) {
    page_with(FakeBridge::with_decks(vec![
        deck("alpha", "Alpha", &["demo"], &["codex"]),
        deck("beta", "Beta", &["extra"], &[]),
    ]))
}

/// [`page`]，换一份桥：`rows`（新建卡组的候选成员）和重名口径照默认的两行 / `taken`。
pub(super) fn page_with(mut bridge: FakeBridge) -> (StepsRef, Headless, FakeBridge) {
    if bridge.rows.is_empty() {
        bridge.rows = vec![skill_row("demo"), skill_row("extra")];
    }
    if bridge.existing_names.is_empty() {
        // 重名口径对每个测试都在：只有新建卡组的用例拿它当输入。
        bridge.existing_names = vec!["taken".to_string()];
    }
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    steps.step(&mut app, {
        let bridge = bridge.clone();
        move |page, _cx| install(page, bridge)
    });
    (steps, app, bridge)
}

/// 激活页面，等快照读回来、两张卡都画出来。
pub(super) fn opened() -> Result<(StepsRef, Headless, FakeBridge), String> {
    let (steps, mut app, bridge) = page();
    activate(&steps, &mut app)?;
    app.wait_for("id:deck-card-alpha")?;
    app.wait_for("id:deck-card-beta")?;
    Ok((steps, app, bridge))
}

/// 激活页面，等快照读回来（[`page_with`] 的页面用）。
pub(super) fn activate(
    steps: &StepsRef,
    app: &mut Headless,
) -> Result<(), String> {
    steps.step(app, |page, cx| page.set_active(true, cx));
    steps.until(app, "the snapshot is loaded", |page| {
        page.state().loaded.then_some(())
    });
    Ok(())
}

pub(super) fn count(app: &Headless, selector: &str) -> usize {
    app.screen()
        .count(selector)
        .unwrap_or_else(|error| panic!("{selector}: {error}"))
}

pub(super) fn deck_links(page: &SkillCardsPage, id: &str) -> Vec<String> {
    page.state()
        .decks
        .iter()
        .find(|deck| deck.id == id)
        .map(|deck| deck.agent_links.clone().unwrap_or_default())
        .unwrap_or_else(|| panic!("{id} is in the snapshot"))
}

/// 域调用的计数（每个名字来一次记一笔）。
pub(super) fn counting_hook(log: &Arc<Mutex<Vec<String>>>) -> ReadHook {
    let log = log.clone();
    Arc::new(move |name| {
        log.lock()
            .expect("the call log locks")
            .push(name.to_owned())
    })
}

pub(super) fn calls(log: &Arc<Mutex<Vec<String>>>, name: &str) -> usize {
    log.lock()
        .expect("the call log locks")
        .iter()
        .filter(|heard| heard.as_str() == name)
        .count()
}

/// 只卡第一次 `name` 调用的钩子：第一次等 `gate`，之后的直接过。回来的是钩子和
/// 「已经卡上了」的旗。
pub(super) fn gate_first(name: &'static str, gate: Gate) -> (ReadHook, Arc<AtomicBool>) {
    let fired = Arc::new(AtomicBool::new(false));
    let hook_fired = fired.clone();
    let hook: ReadHook = Arc::new(move |heard| {
        if heard == name && !hook_fired.swap(true, Ordering::SeqCst) {
            gate.wait();
        }
    });
    (hook, fired)
}
