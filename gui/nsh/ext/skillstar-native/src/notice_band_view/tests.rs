//! 通知带的无头测试：显示与到期、钉住、悬停暂停、Esc、undo 恢复、文案交换，
//! 和画廊演示件画得出来。真机再看：退场动画、投影、倒计时环的原生观感。

use std::rc::Rc;

use nsh_core::{platform::{ColorScheme, Os}, prelude::*};

use super::{band, gallery_demo};
use crate::{
    events::{ToastRequest, ToastTone},
    notice_band::NoticeBandView,
    page::Cx,
    test_support::{self, desktop, open},
};

fn request(message: &str) -> ToastRequest {
    ToastRequest {
        tone: ToastTone::Info,
        message: message.into(),
        replace_key: None,
        pinned: false,
        action: None,
        ttl_ms: None,
        kind: None,
        pending: None,
        undo: false,
    }
}

/// pinned 的报错（不会自己走）和带 undo 动作的请求。
fn pinned() -> ToastRequest {
    ToastRequest { tone: ToastTone::Error, pinned: true, message: "boom".into(), ..request("boom") }
}

fn undoable() -> ToastRequest {
    ToastRequest {
        undo: true,
        action: Some(crate::events::ToastAction { label: "Undo".into(), run: Rc::new(|| {}) }),
        ..request("undo me")
    }
}

#[component]
fn Harness() -> impl IntoElement {
    let band_view = Cx::live(NoticeBandView::new());
    test_support::window(move || {
        band_view.view(|page, cx| {
            let show = |id: &'static str, make: Rc<dyn Fn() -> ToastRequest>| {
                view()
                    .test_id(id)
                    .px_2()
                    .py_1()
                    .child(text(id))
                    .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                        let request = make();
                        page.display(&request, cx);
                    }))
            };
            view()
                .flex()
                .flex_col()
                .items_center()
                .child(show("show", Rc::new(|| request("hello"))))
                .child(show("show-again", Rc::new(|| request("again"))))
                .child(show("show-pinned", Rc::new(pinned)))
                .child(show("show-undo", Rc::new(undoable)))
                // 暂停状态的读数：焦点与悬停的测试靠它核对监听器有没有走到。
                .child(text(format!("held:{}", page.hovered || page.focused)).test_id("held"))
                .child(band(page, cx))
        })
    })
}

/// 画廊演示件的夹具：状态由调用方持有（跟壳的挂法一样），演示件自带按钮和通知带。
#[component]
fn GalleryHarness() -> impl IntoElement {
    let band_view = Cx::live(NoticeBandView::new());
    test_support::window(move || view().child(gallery_demo(&band_view)).into_element())
}

/// 显示之后屏上出现文字；没人悬停时按 TTL 自己退场。
#[test]
fn displaying_shows_the_message_and_it_leaves_when_due() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:show")?;
    app.press("id:show")?;
    app.wait_for("text:hello")?;
    // "hello" 的默认寿命 3s，退场动画 200ms。
    app.wait_for_gone("text:hello", std::time::Duration::from_secs(4))?;
    Ok(())
}

/// 钉住的报错不会自己走，点 × 才退场。
#[test]
fn pressing_close_removes_a_pinned_notice() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:show-pinned")?;
    app.press("id:show-pinned")?;
    app.wait_for("text:boom")?;
    assert!(
        app.wait_for_gone("text:boom", std::time::Duration::from_millis(1200)).is_err(),
        "a pinned notice stays"
    );
    app.press("id:notice-close")?;
    app.wait_for_gone("text:boom", std::time::Duration::from_secs(2))?;
    Ok(())
}

/// 指针进带冻结剩余时间，离开后接着走完。
#[test]
fn hovering_pauses_the_countdown_until_the_pointer_leaves() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:show")?;
    app.press("id:show")?;
    app.wait_for("text:hello")?;
    app.hover("id:notice-target")?;
    app.wait_for("text:held:true")?;
    // 冻结住：3.5s 后通知还在（不悬停的话 3s 就走了）。
    assert!(
        app.wait_for_gone("text:hello", std::time::Duration::from_millis(3500)).is_err(),
        "hovering holds the notice"
    );
    // 指针移开，剩余的寿命走完。
    app.hover("id:show")?;
    app.wait_for("text:held:false")?;
    app.wait_for_gone("text:hello", std::time::Duration::from_secs(4))?;
    Ok(())
}

/// 焦点在通知带的按钮上时按 Esc 关掉。元素的按键通知只有 Linux 的无头
/// 引擎分发（macOS 的原生输入自己接键），这条夹具用 Linux 环境；真机再核对。
#[test]
fn escape_closes_the_band_while_a_button_holds_the_focus() -> Result<(), String> {
    let environment = nsh_engine::Environment {
        os: Os::Linux,
        color_scheme: ColorScheme::Dark,
        ..nsh_engine::Environment::default()
    };
    let mut app = open(nsh_engine::Root::of::<Harness>(), test_support::WINDOW, environment);
    app.wait_for("id:show-pinned")?;
    app.press("id:show-pinned")?;
    app.wait_for("text:boom")?;
    // 树序的 Tab 停靠点：show、show-again、show-pinned、show-undo、通知带的 close。
    for _ in 0..5 {
        app.press_key("tab")?;
    }
    app.wait_for("text:held:true")?;
    app.press_key("escape")?;
    app.wait_for_gone("text:boom", std::time::Duration::from_secs(2))?;
    Ok(())
}

/// 点 undo 动作：执行回调，换「已恢复」的文案并播一次倒计时环，1.5s 后自己走。
#[test]
fn the_undo_action_restores_the_message_and_counts_down() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:show-undo")?;
    app.press("id:show-undo")?;
    app.wait_for("text:undo me")?;
    app.wait_for("id:notice-undo")?;
    app.press("id:notice-action")?;
    app.wait_for("text:已恢复")?;
    // restored 的寿命 1.5s + 退场 200ms。
    app.wait_for_gone("text:已恢复", std::time::Duration::from_secs(3))?;
    Ok(())
}

/// 带 undo 动作的通知点 × 也要走完退场：撤销倒计时留着的 100ms 任务不能把
/// 「× 排下的退场」取消掉（nsh 的任务句柄 drop 不取消任务，旧任务靠代数自弃）。
#[test]
fn closing_an_undo_notice_with_the_close_button_still_leaves() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:show-undo")?;
    app.press("id:show-undo")?;
    app.wait_for("text:undo me")?;
    // 让撤销倒计时的 tick 任务至少转起来，再点 ×。
    app.wait_for("id:notice-undo")?;
    app.press("id:notice-close")?;
    app.wait_for_gone("text:undo me", std::time::Duration::from_secs(2))?;
    Ok(())
}

/// 连发两条不同的通知：第二条顶掉第一条（文案交换），并按它自己的寿命走完。
#[test]
fn a_new_message_replaces_the_current_one_and_leaves_on_its_own_ttl() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:show")?;
    app.press("id:show")?;
    app.wait_for("text:hello")?;
    app.press("id:show-again")?;
    app.wait_for("text:again")?;
    // 替换下来的那条按 3s 的默认寿命自己走（第一版实现曾在这里卡住不退场）。
    app.wait_for_gone("text:again", std::time::Duration::from_secs(4))?;
    Ok(())
}

/// 高光条会来去（带动作的通知没有它），排在徽章、文字和按钮前面：它进来时按钮还是原来
/// 那个节点——上面的焦点不丢，按到一半的按压不落空。（只试「进来」这一向：通知带着的时候
/// 「带撤销」那枚按钮被通知带盖住，按不到。文字不比：换通知时它外面套一层交换动画的
/// 包装，前后本来就不是同一个节点。）
#[test]
fn the_sheen_coming_keeps_the_buttons() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:show-undo")?;
    app.press("id:show-undo")?;
    app.wait_for("id:notice-action")?;
    let controls = app.screen().id("id:notice-controls")?;
    app.press("id:show")?;
    app.wait_for_gone("id:notice-action", std::time::Duration::from_secs(2))?;
    assert_eq!(
        app.screen().id("id:notice-controls")?,
        controls,
        "the sheen coming remade the buttons"
    );
    Ok(())
}

/// 「关闭」前面会多出一枚动作按钮（带撤销的通知）：换了通知它也还是原来那个节点——键盘
/// 停在上面的焦点不会跳到新来的动作按钮上。（只试「动作按钮走掉」这一向，理由同上。）
#[test]
fn the_close_button_keeps_its_node_across_a_notice_that_drops_the_action() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<Harness>());
    app.wait_for("id:show-undo")?;
    app.press("id:show-undo")?;
    app.wait_for("id:notice-action")?;
    app.wait_for("id:notice-close")?;
    let close = app.screen().id("id:notice-close")?;
    app.press("id:show-again")?;
    app.wait_for_gone("id:notice-action", std::time::Duration::from_secs(2))?;
    assert_eq!(
        app.screen().id("id:notice-close")?,
        close,
        "the action button leaving moved the close button onto a new node"
    );
    Ok(())
}

/// 画廊演示件画得出来，三枚按钮各能点出一条通知；「带撤销」点 Undo 换「已恢复」。
#[test]
fn the_gallery_demo_paints_and_triggers_notices() -> Result<(), String> {
    let mut app = desktop(nsh_engine::Root::of::<GalleryHarness>());
    app.wait_for("id:gallery-notice-plain")?;
    app.press("id:gallery-notice-plain")?;
    app.wait_for("text:画廊：一条普通通知，悬停暂停，3 秒后自己走")?;
    app.press("id:gallery-notice-undo")?;
    app.wait_for("text:画廊：删除了 3 个技能")?;
    app.press("id:notice-action")?;
    app.wait_for("text:已恢复")?;
    app.press("id:gallery-notice-pinned")?;
    app.wait_for("text:画廊：钉住的错误不会自己走")?;
    Ok(())
}
