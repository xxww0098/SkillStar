//! 六点手柄：贴左缘悬浮、不占位，悬停或键盘聚焦时淡入，抓握光标。按下由它认出拖动
//! （接管手势的那一下），聚焦后按 Alt（macOS 为 Option）加上下（多列网格还有左右）键
//! 调序。几何约定、状态和帧泵都在 [`super`]。

use super::*;

/// 六点手柄的六枚圆点：三行两列，每枚 2 pt。
fn dots(mode: ThemeMode) -> AnyElement {
    let dot = || view().size(px(2.)).rounded_full().bg(Token::FgMuted.color(mode));
    let mut dots = view().flex().flex_col().gap(px(4.));
    for _ in 0..3 {
        dots = dots.child(
            view()
                .flex()
                .gap(px(4.))
                .child(dot())
                .child(dot()),
        );
    }
    dots.into_element()
}

/// 六点手柄：贴左缘悬浮、不占位，悬停或键盘聚焦时淡入，抓握光标。
/// 聚焦后按 Alt（macOS 为 Option）加上下（多列网格还有左右）键调序。
pub(super) fn grip<P: 'static>(
    id: &str,
    title: String,
    mode: ThemeMode,
    slot: &Rc<Slot>,
    cx: &Cx<P>,
    reorder: &Reorder<P>,
) -> View {
    let item = slot.item.clone();
    let hovered_sig = hover_signal(&item);
    let area = slot.area.clone();
    let rows = slot.rows.clone();
    let reorder_key = reorder.clone();
    view()
        .test_id(id)
        .label(title)
        .focusable(true)
        .cursor(Cursor::Grab)
        .absolute()
        .top(px(2.))
        .left(px(0.))
        .w(px(11.))
        .h(px(28.))
        .flex()
        .justify_center()
        .items_center()
        .transition_opacity()
        .duration(crate::motion::DURATION_SM_OUT as f32)
        .opacity(move || if hovered_sig.get() { 1.0_f32 } else { 0.0_f32 })
        .focus_visible(move |style| {
            style
                .bg(Token::AccentSoft.color(mode))
                .border_1()
                .border_color(Token::Accent.color(mode))
        })
        .on_key_down(cx.listener(move |page, cx, event: &KeyEvent| {
            if !event.modifiers.alt {
                return;
            }
            let key = match event.key.as_ref() {
                "ArrowUp" => "up",
                "ArrowDown" => "down",
                "ArrowLeft" => "left",
                "ArrowRight" => "right",
                _ => return,
            };
            let reduced = !motion_enabled();
            let center = area.get().center();
            let destination = with_motion_mut(|drag| {
                // 拖动中不接键盘。
                if drag
                    .as_ref()
                    .is_some_and(|drag| drag.motion.phase == Phase::Dragging)
                {
                    return None;
                }
                // 每按一次都从当前布局重新起手（Kit 同此）：上一键的落位
                // 已经提交过顺序，沿用那份 Motion 会拿旧起点再算一遍，
                // 连按方向键会走回头路。
                let slots = slots_for(item.owner, &item.list);
                let mut motion = Motion::press(item.clone(), center, slots, clip_for(&rows))?;
                let destination = motion.keyboard(key);
                // 按成了才摆落位动画（减少动态效果直接就位）；没动成
                // （到头了）什么都不留，别盖掉别的列表正在进行的拖动。
                *drag = match destination {
                    Some((_, _)) if !reduced => Some(Drag {
                        motion,
                        anchor: center,
                        claim_delta: Default::default(),
                        anchor_at: Default::default(),
                        // 键盘起手不经过按下点，用不上行容器的页面原点。
                        page: None,
                        released: false,
                        scroll_from: None,
                        // 顺序马上提交（下面 `reorder_key`），新布局要等下一帧。
                        relayout: true,
                        rows: rows.clone(),
                    }),
                    _ => None,
                };
                destination
            });
            if let Some((from, to)) = destination {
                reorder_key(page, &from, &to, cx);
            }
            cx.notify();
            pump(cx);
        }))
        .child(dots(mode))
}
