//! 通知带的渲染：顶部居中一行，带徽章、文字和按钮；进退场与交换的动画值（建在
//! [`crate::notice_band`] 的状态里）绑定在各自的元素上，渲染函数只把它们挂上。
//!
//! 壳把 [`crate::notice_band::NoticeBandView`] 的 `Cx` 挂进常驻树
//! （`band.view(band)`），藏不藏读壳自己的 [`crate::shell::signals`] 信号；这里不管
//! 藏，只管「有一条时画成什么样」。行为以原 Kit 的 `notice_band_view.rs` 为准。

use std::rc::Rc;

use nsh_core::{keymap::Modifiers, prelude::*};

use crate::{
    events::{ToastAction, ToastKind, ToastRequest, ToastTone},
    i18n::t,
    icons,
    layout,
    material::Surface,
    motion::motion_enabled,
    notice_band::is_undo,
    notice_board::NOTICE_MAX_W,
    page::Cx,
    theme::{ThemeMode, Token},
};

pub use crate::notice_band::NoticeBandView;

/// 倒计时环的 SVG 源：两圈同色描边，弧长按百分比展开（Kit 的 `ring`）。
fn ring_source(percent: u32, ink: &str) -> String {
    let sweep = std::f32::consts::TAU * 9. * percent.min(100) as f32 / 100.;
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" fill="none" stroke="{ink}" stroke-width="2">
    <circle cx="12" cy="12" r="9" stroke-opacity=".28"/>
    <circle cx="12" cy="12" r="9" transform="rotate(-90 12 12)" stroke-linecap="round" stroke-dasharray="{sweep} 60"/>
    </svg>"#
    )
}

/// 一份 SVG 源编成 `data:` URI（整串百分号编码；图标集的做法，颜色直接烘进源里）。
fn svg_uri(source: &str) -> SharedString {
    let mut uri = String::with_capacity(source.len() * 3 + 22);
    uri.push_str("data:image/svg+xml,");
    for byte in source.bytes() {
        use std::fmt::Write as _;
        // 写进 `String` 不会失败；失败也只能是不完整的一条 URI。
        if write!(uri, "%{byte:02X}").is_err() {
            break;
        }
    }
    uri.into()
}

fn ring_uri(percent: u32, ink: Hsla) -> SharedString {
    svg_uri(&ring_source(percent, &ink.to_hex()))
}

/// 一只 24pt 的倒计时环。
fn ring(percent: u32, ink: Hsla) -> Svg {
    svg(ring_uri(percent, ink)).size(px(24.)).flex_shrink_0()
}

/// 剩余毫秒折成环的百分比。
fn ring_percent(remaining_ms: u64, life_ms: u32) -> u32 {
    let life = life_ms.max(1) as f32;
    ((remaining_ms as f32 / life) * 100.).round() as u32
}

/// 行首的徽章：undo 的倒计时环、pending 的 spinner，或色调图标。
fn badge(page: &NoticeBandView, entry: &crate::notice_board::NoticeEntry, mode: ThemeMode) -> AnyElement {
    let progress = entry.kind == ToastKind::Progress && entry.request.pending != Some(false);
    let accent = Token::AccentFg.color(mode);
    let well = view()
        .size(px(24.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .bg(Token::AccentSoft.color(mode));
    if is_undo(entry) {
        let life = entry.life_ms.unwrap_or(1);
        let tick = page.undo_tick;
        let seconds = move || tick.get().div_ceil(1000).to_string();
        return well
            .test_id("notice-undo")
            .relative()
            .label(seconds())
            .child(svg(move || ring_uri(ring_percent(tick.get(), life), accent)))
            .child(
                view()
                    .absolute()
                    .text_size(px(10.))
                    .line_height(px(12.))
                    .text_color(accent)
                    .child(text(seconds)),
            )
            .into_element();
    }
    if progress {
        let spinner = ring(28, accent);
        let spinner = if motion_enabled() {
            spinner
                .animation(KeyframeAnimation::new(Keyframes::Spin)
                    .duration(crate::delayed_flag::TURN_MS as f32)
                    .frame_rate(30.))
        } else {
            spinner
        };
        return well.test_id("notice-progress").child(spinner).into_element();
    }
    let (icon, fg, bg) = match entry.request.tone {
        _ if entry.restored => ("check", Token::AccentFg, Token::AccentSoft),
        ToastTone::Success => ("check", Token::AccentFg, Token::AccentSoft),
        ToastTone::Warning => ("alertTriangle", Token::Warn, Token::WarnBg),
        ToastTone::Error => ("x", Token::DangerFg, Token::DangerBg),
        ToastTone::Info => ("info", Token::Info, Token::InfoBg),
    };
    well.bg(bg.color(mode))
        .child(icons::icon(icon, 14., fg.color(mode)))
        .into_element()
}

/// 高光扫过：两条 48pt 的渐变短条拼成一条 96pt 的光带，整体从左扫到右。
fn sheen(mode: ThemeMode, x: &AnimatedValue) -> AnyElement {
    let ink = Token::AccentFg.color(mode);
    let peak = if mode.is_light() { 0.2 } else { 0.1 };
    let stripe = |from: f32, to: f32| {
        view()
            .w(px(48.))
            .h_full()
            .bg_linear(deg(90.))
            .gradient_from(ink.opacity(from))
            .gradient_to(ink.opacity(to))
    };
    view()
        .absolute()
        .top(px(0.))
        .bottom(px(0.))
        .flex()
        .w(px(96.))
        .bind_translate_x(x)
        .child(stripe(0., peak))
        .child(stripe(peak, 0.))
        .into_element()
}

/// 通知文字；换通知时旧文字上移淡出、新文字落位淡入（Kit 的 `copy`）。
fn copy(page: &NoticeBandView, entry: &crate::notice_board::NoticeEntry, reduce: bool) -> AnyElement {
    let body = if entry.restored {
        t(page.locale, "notify.restored").to_owned()
    } else {
        entry.request.message.clone()
    };
    // 徽章与按钮（有 action 时再加一枚）让出的宽度。
    let max_w = NOTICE_MAX_W - 82. - if entry.request.action.is_some() { 88. } else { 0. };
    let current = view()
        .test_id("notice-message")
        .role(AccessibilityRole::Status)
        .label(body.clone())
        .min_w(px(0.))
        .max_w(px(max_w))
        .child(text(body));
    let swap = page.swap.as_ref().filter(|_| !reduce && !entry.closing);
    let Some((_, _, old_y, old_fade, new_y, new_fade)) = swap else {
        return current.into_element();
    };
    let Some(previous) = page.previous.clone() else {
        return current.into_element();
    };
    let outgoing = view()
        .absolute()
        .left(px(0.))
        .right(px(0.))
        .bind_translate_y(old_y)
        .bind_opacity(old_fade)
        .child(text(previous));
    let incoming = view()
        .relative()
        .bind_translate_y(new_y)
        .bind_opacity(new_fade)
        .child(current);
    view()
        .min_w(px(0.))
        .max_w(px(max_w))
        .relative()
        .child(outgoing)
        .child(incoming)
        .into_element()
}

/// 通知带的渲染函数：无通知时是一块空的浮层占位；有通知时居中一行，带徽章、
/// 文字和按钮，进退场与交换的动画值已经绑定在各自的元素上。
pub(crate) fn band(page: &NoticeBandView, cx: &Cx<NoticeBandView>) -> AnyElement {
    let Some(entry) = page.board.current().cloned() else {
        return view().absolute().into_element();
    };
    let seq = entry.seq;
    let mode = page.mode;
    let reduce = !motion_enabled();
    // 焦点进带暂停、出带恢复：两个按钮各自维护（nsh 没有 Kit 的 `contains_focus`，
    // 改成事件驱动）。
    let button = |id: &'static str, label: String, cx: &Cx<NoticeBandView>| {
        let gain = cx.listener(move |view, cx, _event: &()| {
            view.set_focused(true, cx);
            cx.notify();
        });
        let lose = cx.listener(move |view, cx, _event: &()| {
            view.set_focused(false, cx);
            cx.notify();
        });
        view()
            .test_id(id)
            .role(AccessibilityRole::Button)
            .label(label)
            .cursor_pointer()
            .rounded(px(10.))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .h(px(28.))
            .focusable(true)
            .focus(move |s| {
                s.bg(Token::AccentSoft.color(mode))
                    .border_1()
                    .border_color(Token::Accent.color(mode))
            })
            .on_focus(gain)
            .on_blur(lose)
    };
    let mut actions = view()
        .test_id("notice-controls")
        .flex()
        .items_center()
        .gap(px(4.))
        .flex_shrink_0()
        .on_key_down(cx.listener(move |view, cx, event: &KeyEvent| {
            if event.key == "Escape" && event.modifiers == Modifiers::default() {
                view.close(seq, cx);
                cx.notify();
            }
        }));
    if let Some(action) = entry.request.action.clone() {
        let generation = entry.generation;
        let label = action.label.clone();
        actions = actions.child(
            button("notice-action", label.clone(), cx)
                .px(px(10.))
                .text_color(Token::AccentFg.color(mode))
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(11.))
                .hover(move |s| s.bg(Token::AccentSoft.color(mode)))
                .child(text(label))
                .on_press(cx.listener(move |view, cx, _event: &PressEvent| {
                    if view.undo_accepted(seq, generation, &action, cx) {
                        cx.notify();
                    }
                })),
        );
    }
    // 「关闭」认键对回去：前面那枚动作按钮只在带撤销的通知上有，换了通知它一出现 / 一走，
    // 不认键的话「关闭」就被顶到别的节点上重来，键盘停在它上面的焦点跟着丢（nsh 的无键对位
    // 是「游标之后第一个同类旧兄弟」）。
    actions = actions.child(
        button("notice-close", t(page.locale, "common.close").to_owned(), cx)
            .key("notice-close")
            .w(px(28.))
            .hover(move |el| el.bg(Token::PanelHover.color(mode)))
            .child(icons::icon("x", 14., Token::FgMuted.color(mode)))
            .on_press(cx.listener(move |view, cx, _event: &PressEvent| {
                view.close(seq, cx);
                cx.notify();
            })),
    );
    let row = view()
        .test_id(format!("notice-row-{seq}").as_str())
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
        // 浮层只取投影；凹槽底色与它自己的细边保留（材质的 fill/line 不铺）。
        .shadow(Surface::Floating.shadow(mode))
        .text_color(Token::Fg.color(mode))
        .text_size(px(13.))
        .line_height(px(20.))
        .overflow_hidden();
    // 高光条会来去（带动作的通知没有它），排在徽章、文字和按钮前面：占自己的区域，不参与
    // 这一行里无键兄弟的对位（[`Cx::transient`]）。直接做兄弟的话，它一走，后面三个就各被
    // 顶到前一个的节点上，按钮整块重来——焦点丢了、按到一半的按压落空。位置由绑定的动画值
    // 给，区域每轮重画重建也照样跟着走；空区域不占位。
    let sheen_on = entry.sheen && !reduce;
    let row = row.child(cx.transient(move |page, _cx| {
        page.sheen
            .as_ref()
            .filter(|_| sheen_on)
            .map(|(_, _, x)| sheen(mode, x))
    }));
    let mut mover = view()
        .relative()
        .flex()
        .child(row.child(badge(page, &entry, mode)).child(copy(page, &entry, reduce)).child(actions));
    match (&page.exit, &page.arrive) {
        // 退场动画跟行走；进场动画只属于当前这条。
        (Some((y, fade)), _) if entry.closing => {
            mover = mover.bind_translate_y(y).bind_opacity(fade);
        }
        (_, Some((arrive_seq, y, fade))) if *arrive_seq == seq => {
            mover = mover.bind_translate_y(y).bind_opacity(fade);
        }
        _ => {}
    }
    let target = view()
        .test_id("notice-target")
        .flex()
        .on_mouse_enter(cx.listener(move |view, cx, _event: &MouseEvent| {
            if view.board.current().is_some_and(|e| e.seq == seq) {
                view.set_hovered(true, cx);
                cx.notify();
            }
        }))
        .on_mouse_leave(cx.listener(move |view, cx, _event: &MouseEvent| {
            if view.board.current().is_some_and(|e| e.seq == seq) {
                view.set_hovered(false, cx);
                cx.notify();
            }
        }))
        .child(mover);
    view()
        .test_id("notice-band")
        .absolute()
        .top(px(layout::TOOLBAR_H + 12.))
        .left(px(0.))
        .right(px(0.))
        .flex()
        .justify_center()
        // 这一行横贯整个宽度只为把带子摆到正中：行里带子以外的空白不接点击。nsh 里一块
        // 没声明这个的视图会挡住它下面的一切（Kit 的带子不 `occlude`，点击本来就穿过去）。
        .pointer_events(PointerEvents::BoxNone)
        .child(target)
        .into_element()
}

/// 画廊演示件：三枚触发按钮和一条通知带（普通 / 带撤销 / 钉住）。调用方在组件体里
/// 建状态并挂在窗口内容里（跟壳的挂法一致）：
///
/// ```ignore
/// let band = Cx::live(NoticeBandView::new());
/// test_support::window(move || view().child(crate::notice_band_view::gallery_demo(&band)))
/// ```
///
/// 通知带没有输入框和滚动位置，嵌在调用方的渲染函数里重画是安全的。
#[cfg(debug_assertions)]
pub(crate) fn gallery_demo(band_view: &Cx<NoticeBandView>) -> AnyElement {
    let band_view = band_view.clone();
    let plain = Rc::new(move || ToastRequest {
        tone: ToastTone::Info,
        message: "画廊：一条普通通知，悬停暂停，3 秒后自己走".into(),
        replace_key: None,
        pinned: false,
        action: None,
        ttl_ms: None,
        kind: None,
        pending: None,
        undo: false,
    });
    let undoable = Rc::new(move || ToastRequest {
        tone: ToastTone::Info,
        message: "画廊：删除了 3 个技能".into(),
        replace_key: None,
        pinned: false,
        action: Some(ToastAction { label: "撤销".into(), run: Rc::new(|| {}) }),
        ttl_ms: None,
        kind: None,
        pending: None,
        undo: true,
    });
    let pinned = Rc::new(move || ToastRequest {
        tone: ToastTone::Error,
        message: "画廊：钉住的错误不会自己走".into(),
        replace_key: None,
        pinned: true,
        action: None,
        ttl_ms: None,
        kind: None,
        pending: None,
        undo: false,
    });
    band_view.view(move |page, cx| {
        let trigger = |id: &'static str,
                       label: &'static str,
                       make: Rc<dyn Fn() -> ToastRequest>,
                       cx: &Cx<NoticeBandView>| {
            let mode = page.mode;
            view()
                .test_id(id)
                .px(px(8.))
                .py(px(4.))
                .rounded(px(8.))
                .border_1()
                .border_color(Token::Border.color(mode))
                .cursor_pointer()
                .child(text(label))
                .on_press(cx.listener(move |page, cx, _event: &PressEvent| {
                    // 画廊没有壳的同步，主题模式在按下的时机抄一份。
                    page.mode = crate::theme::mode().get();
                    page.display(&make(), cx);
                }))
        };
        view()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                view()
                    .flex()
                    .gap(px(8.))
                    .child(trigger("gallery-notice-plain", "普通通知", plain.clone(), cx))
                    .child(trigger("gallery-notice-undo", "带撤销", undoable.clone(), cx))
                    .child(trigger("gallery-notice-pinned", "钉住", pinned.clone(), cx)),
            )
            .child(band(page, cx))
            .into_element()
    })
}

#[cfg(test)]
mod tests;
