//! 跨页控件：提示条、工作区面板、下拉菜单、提示条带、模态弹窗和详情列。
//!
//! 页面私有的组件留在页面目录；第二个页面要复用、且能独立命名的才到这里
//! （`docs/boundaries.md`）。nsh_base 的部件只给行为不带外观，每一件在这里包一次、
//! 铺上 SkillStar 的样子，页面只调这里的出口。

pub(crate) mod agent_rail;
pub(crate) mod detail;
pub(crate) mod field;
pub(crate) mod markdown;
pub(crate) mod picker;
pub(crate) mod reorder;
pub(crate) mod source;
pub(crate) mod usage_meter;

use nsh_base::{dialog, tooltip};
use nsh_core::prelude::*;

use crate::{
    layout,
    theme::{ThemeMode, Token},
};

/// 提示条文字的最大宽度。更长的文字在断行点换行，一行放不下的长串在字素处硬断。
const TIP_MAX_WIDTH: f32 = 320.0;
/// 提示条与窗口两侧共让出的宽度：kit 提示条自带的 12 pt 外边距，加上定位器的 4 pt 窗口边距。
const TIP_VIEWPORT_INSET: f32 = 32.0;

/// 应用里提示条的唯一出口：页面不自己拼 `tooltip()`，长文案才会处处换行。
/// 提示条两种主题都是黑底白字（模式无关），宽度跟着窗口走。
pub(crate) fn tip(label: impl Into<SharedString>) -> nsh_base::TooltipElement {
    tooltip()
        .max_w(move || px(tip_max_width(window().width.0)))
        .bg(black())
        .text_color(white())
        .text_size(px(crate::tooltip::TIP_TEXT_SIZE))
        .px(px(crate::tooltip::TIP_PAD_X))
        .py(px(crate::tooltip::TIP_PAD_Y))
        .rounded(px(crate::tooltip::TIP_RADIUS))
        .border_1()
        .border_color(white().opacity(0.16))
        .child(text(label.into()))
}

/// 提示条的最大宽度：到不了 [`TIP_MAX_WIDTH`] 就让到窗口以内，托盘额度窗这类窄窗口里也不出界。
fn tip_max_width(viewport_width: f32) -> f32 {
    TIP_MAX_WIDTH.min((viewport_width - TIP_VIEWPORT_INSET).max(0.0))
}

/// 各工作区共用同一种描边与外沿几何，空状态也一样。
pub(crate) fn workspace_pane(mode: crate::theme::ThemeMode) -> View {
    view()
        .flex()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0))
        .mt(px(layout::WORKSPACE_PANE_GAP))
        .rounded(px(layout::PANEL_RADIUS))
        .border_1()
        .border_color(Token::BorderSoft.color(mode))
        .bg(Token::Panel.color(mode))
        .overflow_hidden()
}

/// 页面自己的模态弹窗：压住整窗的一层（nsh 的 `dialog` 是窗口自己的层，盖住一切），
/// 遮罩虚化压暗，卡片居中。按 Esc 或点遮罩走 `on_close`（页面把它的弹窗状态摘掉）；
/// 卡片自己接住按压。卡片用 [`modal_card`] 铺材质。
pub(crate) fn modal(card: impl IntoElement, on_close: impl Fn() + Clone + 'static) -> AnyElement {
    modal_with(card, on_close, None)
}

/// [`modal`]，外加一样画在弹窗**之上**的东西（`above`）。nsh 的 dialog 盖住一切，放在它外面
/// 的东西浮不到弹窗上面；要浮在上面的（设置弹窗开着时的通知带）只能放进同一个 dialog 里，
/// 排在卡片之后。`above` 自己摆位置（坐标是整扇窗口的内容区）。
pub(crate) fn modal_with(
    card: impl IntoElement,
    on_close: impl Fn() + Clone + 'static,
    above: Option<AnyElement>,
) -> AnyElement {
    let mode = crate::theme::mode();
    let press_on_veil = on_close.clone();
    // macOS 的默认滑出会同步截取整层，长文档和模糊背景一起重绘时尤其慢。
    // Fade 由系统直接合成现有图层，遮罩在退场期间也能保留真实的模糊。
    let dialog = dialog()
        .animation(if crate::motion::motion_enabled() {
            ModalAnimation::Fade
        } else {
            ModalAnimation::None
        })
        .flex_1()
        .on_cancel(on_close)
        .child(
            view()
                // 遮罩统一挂这个 test id：用例量「弹窗压满整窗」、按遮罩收弹窗都找它。
                .test_id("modal-veil")
                .flex_1()
                .items_center()
                .justify_center()
                .text_color(move || Token::Fg.color(mode.get()))
                .child(modal_backdrop())
                .on_press(press_on_veil)
                .child(view().on_press(|_event: &PressEvent| {}).child(card)),
        );
    match above {
        Some(above) => dialog.child(above).into_element(),
        None => dialog.into_element(),
    }
}

/// 弹窗里的卡片：压在遮罩上的那一种材质（圆角、底色、细边、投影）。
pub(crate) fn modal_card(mode: ThemeMode) -> View {
    view()
        .rounded(px(16.0))
        .map(|card| crate::material::Surface::Modal.style(card, mode))
}

/// [`modal_card`]，整卡自己滚（Kit 里写 `overflow_y_scroll` 的那种卡）：高度跟着内容走，
/// 内容长了在卡里滚，上限走 [`modal_fit`]。别在自动高度的卡片里再套一层 `flex_1` 的滚动区：
/// 那一层会被压成 0，内容整块被裁掉。
pub(crate) fn modal_scroll_card(mode: ThemeMode) -> Scroll {
    crate::material::Surface::Modal.style(scroller(), mode).rounded(px(16.0))
}

/// 应用里滚动容器的唯一出口：页面和跨页控件不直接写 `scroll()`，都从这里起。
///
/// macOS 上滚轮的一行走 Kit 的行高（[`crate::chrome_tokens::wheel_line_height`]：GPUI 的原生滚动
/// 是一行 × 行高，根字号下 26 pt），不走 nsh 平台默认的 10 pt——那是刻度滚轮「显得慢」的那一档
/// （[errors.md](../../../../docs/errors.md) 2026-12-10）。别的系统仍是平台自己的步长。触控板是精确
/// 位移，不读这个值。
pub(crate) fn scroller() -> Scroll {
    kit_wheel(scroll())
}

/// 给一个滚动容器套上 [`scroller`] 的滚轮行高（`scroll_y()` 这类别的构造也走它）。
pub(crate) fn kit_wheel<S: Scrollable>(scroll: S) -> S {
    scroll.wheel_line_height(px(crate::chrome_tokens::wheel_line_height(cfg!(target_os = "macos"))))
}

/// 弹窗卡片收在窗口里的上限：宽最多窗口的 95%，高最多 94%（Kit 的卡片写
/// `max_w(relative(0.95))`、`max_h(relative(0.94))`）。nsh 的百分比是对着卡片外面那层
/// 「接住按压」的包装算的，包装又跟着卡片的大小走：卡片先按想要的宽高量出来，再被算成
/// 那一次的 95% / 94%，窄一截、矮一截。所以这里直接按窗口大小给，窗口变了跟着变。
pub(crate) fn modal_fit<S: Styled>(card: S) -> S {
    card.max_w(move || px(window().width.0 * 0.95))
        .max_h(move || px(window().height.0 * 0.94))
}

/// 与 TSX 的 ModalBackdrop 一致，实色蒙版让 macOS 使用原生高斯模糊，卡片单独合成。
pub(crate) fn modal_backdrop() -> View {
    let mode = crate::theme::mode();
    view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::None)
        .bg(move || ThemeMode::veil(mode.get()))
        .mask_linear(deg(180.0), [white(), white()])
        .backdrop_blur(px(crate::dialog::VEIL_BLUR_PX))
}

/// 最近一次量到的面板弹窗遮罩的大小（宽，高），见 [`pane_veil`]。
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct PaneVeil(pub f32, pub f32);

/// 只盖工作区面板的弹窗的遮罩（Kit 的 workspace dialog）：铺满面板那一层（调用方已经把它
/// 裁进面板里，见 `shell::workspace::pane_layer`），点遮罩走 `on_press`；卡片由调用方接住
/// 按压，上限用 [`pane_fit`] 给。遮罩每轮量到的大小记在全局信号里：卡片上写的百分比算的
/// 是它外面那层跟着卡片走的包装，够不到这一层。
pub(crate) fn pane_veil(mode: ThemeMode, on_press: impl Fn() + Clone + 'static) -> View {
    view()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .text_color(Token::Fg.color(mode))
        .on_layout(|bounds: &Bounds<Points>| {
            global::<PaneVeil>().set(PaneVeil(bounds.size.width.0, bounds.size.height.0));
        })
        .on_press(on_press)
}

/// 面板弹窗的卡片收在面板里的上限：宽最多铺满遮罩，高最多遮罩的 `fraction`（Kit 的卡片写
/// `max_w(relative(1.))` 和 `max_h(relative(..))`）。遮罩还没量过的时候（弹窗开出的第一轮）
/// 按窗口去掉面板四周的间隙估一个，下一轮就换成量到的。
pub(crate) fn pane_fit<S: Styled>(card: S, fraction: f32) -> S {
    card.max_w(move || px(pane_veil_box().0))
        .max_h(move || px(pane_veil_box().1 * fraction))
}

fn pane_veil_box() -> PaneVeil {
    let measured = global::<PaneVeil>().get();
    if measured.0 > 0.0 && measured.1 > 0.0 {
        return measured;
    }
    PaneVeil(
        (window().width.0 - 3.0 * layout::SHELL_GAP).max(0.0),
        (window().height.0 - 2.0 * layout::SHELL_GAP).max(0.0),
    )
}

/// 菜单相对触发器打开的角。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Anchor {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

thread_local! {
    /// 弹层里有键盘焦点的那个菜单：它触发器的节点。焦点进了弹层记下、离开弹层清掉；
    /// 菜单收起的那一轮，节点对得上的那个触发器把焦点接回去（[`menu_at`]）。
    static FOCUS_IN_MENU: std::cell::Cell<Option<nsh_core::NodeId>> = const { std::cell::Cell::new(None) };
}

/// 菜单的宿主。`View` 带得上句柄，菜单收起后键盘焦点还得回它身上；别的元素（卡片行上的
/// 右键菜单挂的整行）只管定位。
pub(crate) trait MenuHost {
    /// 挂上焦点句柄 `focus`：之后每次布局完调 `laid_out`；按下它的时候把键盘焦点给它。
    /// 只有 `View` 挂得上。
    fn focusing(self, focus: &ElementRef, laid_out: impl Fn() + 'static) -> AnyElement;
}

impl MenuHost for View {
    fn focusing(self, focus: &ElementRef, laid_out: impl Fn() + 'static) -> AnyElement {
        let laid_out = std::rc::Rc::new(laid_out);
        // Kit 的按钮按下即得焦点（gpui-base `Button` 默认 `focusable`），nsh 的指针按下不动
        // 键盘焦点。这里照 Kit：按下触发器就把焦点给它（和页面自己的 `on_press` 并存），
        // 指针点开的菜单后面按 Tab 才会走进菜单项，Esc 之后焦点也回得到触发器上。
        // 焦点环走 `focus_visible`，指针给的焦点不画环。
        let pressed = *focus;
        self.element_ref(focus)
            .on_press(move || pressed.focus())
            .on_layout(move |_bounds: &Bounds<Points>| laid_out())
            .into_element()
    }
}

impl MenuHost for AnyElement {
    fn focusing(self, _focus: &ElementRef, _laid_out: impl Fn() + 'static) -> AnyElement {
        self
    }
}

/// 工具栏控件的高：[`dropdown`] 的触发器都是它。
const TOOLBAR_CONTROL_HEIGHT: f32 = 32.0;
/// 下开的菜单，上沿离触发器上沿多远（Kit `chrome::menu_at` 的 `top(38)`）。
const MENU_OPENS_BELOW_AT: f32 = 38.0;
/// 上开的菜单，下沿离触发器下沿多远（Kit 的 `bottom(34)`）。
const MENU_OPENS_ABOVE_AT: f32 = 34.0;

/// 菜单和触发器之间的间隙。Kit 的 `chrome::menu_at` 把面板的位置对着 34 高的控件写死——下开
/// 的菜单上沿在触发器上沿之下 [`MENU_OPENS_BELOW_AT`]，上开的菜单下沿在触发器下沿之上
/// [`MENU_OPENS_ABOVE_AT`]——触发器的高矮都算在这两个数里，所以间隙跟着它变：32 高的工具栏
/// 控件是 6 / 2，28 高的卡组「更多」钮是 10 / 6，36 高的代理类型选钮是 2。触发器多高由
/// 调用处给（它自己写的高度），别按一个数对所有触发器用。
pub(crate) fn menu_gap(corner: Anchor, trigger_height: f32) -> f32 {
    match corner {
        Anchor::BottomLeft | Anchor::BottomRight => MENU_OPENS_BELOW_AT - trigger_height,
        Anchor::TopLeft | Anchor::TopRight => MENU_OPENS_ABOVE_AT - trigger_height,
    }
}

/// 把菜单层锚在它自己的触发器上：包住工具栏不会改变菜单相对那个按钮的位置。触发器是
/// [`TOOLBAR_CONTROL_HEIGHT`] 高的工具栏控件，间隙照 [`menu_gap`] 算；别的高矮走 [`menu_at`]。
/// `menu` 是 `None` 时只有触发器；有菜单时弹层作为触发器的兄弟挂上去、挂上就开着，
/// 点外面或按 Esc 走 `close`（把页面里的菜单状态摘掉，接着 `notify`）；再点触发器
/// 由页面自己的开关摘掉状态。
///
/// 键盘（Kit 的 `protocol_menu_contains_focus_and_restores_it_…`）：触发器在开、关两态
/// 下是同一个节点，键盘开的菜单收起后焦点还在它上面。弹层开着时 Tab 从触发器走进
/// 菜单项（引擎把弹层内容排在触发器后面）；焦点进了弹层又收起（选中一项、Esc），
/// 下一轮由 [`FOCUS_IN_MENU`] 认出是哪个触发器，把焦点接回去。Tab 不在菜单里循环：
/// 末项再 Tab 就走到菜单后面的控件（nsh 的弹层不是焦点陷阱，见移植手册 §7）。
pub(crate) fn dropdown<P: 'static>(
    trigger: impl MenuHost,
    menu: Option<impl IntoElement + 'static>,
    align_right: bool,
    cx: &crate::page::Cx<P>,
    close: impl Fn(&mut P) + 'static,
) -> AnyElement {
    let corner = if align_right {
        Anchor::BottomRight
    } else {
        Anchor::BottomLeft
    };
    menu_at(trigger, menu, corner, menu_gap(corner, TOOLBAR_CONTROL_HEIGHT), cx, close)
}

/// [`dropdown`] 的通用形状：菜单开在触发器的哪个角、隔多远（[`menu_gap`]）；键盘同
/// [`dropdown`]。
pub(crate) fn menu_at<P: 'static>(
    trigger: impl MenuHost,
    menu: Option<impl IntoElement + 'static>,
    corner: Anchor,
    gap: f32,
    cx: &crate::page::Cx<P>,
    close: impl Fn(&mut P) + 'static,
) -> AnyElement {
    let anchor = element_ref();
    let focus = element_ref();
    let (placement, align) = match corner {
        Anchor::TopLeft => (Placement::Top, Align::Start),
        Anchor::TopRight => (Placement::Top, Align::End),
        Anchor::BottomLeft => (Placement::Bottom, Align::Start),
        Anchor::BottomRight => (Placement::Bottom, Align::End),
    };
    let open = menu.is_some();
    let popup = menu.map(|menu| {
        let close: std::rc::Rc<dyn Fn(&mut P)> = std::rc::Rc::new(close);
        menu_popup(
            move |overlay| {
                overlay
                    .anchor_content(&anchor)
                    .placement(placement)
                    .align(align)
                    .offset(px(gap))
            },
            menu.into_element(),
            focus,
            cx,
            close,
            false,
        )
    });
    // 这一轮渲染时记着的「弹层里有焦点」：等这一轮布局好了，节点对得上就把焦点接回
    // 触发器，只做一次。别的菜单的 `menu_at` 也读到同一个值，节点对不上就不动。
    let held = if open {
        None
    } else {
        FOCUS_IN_MENU.with(std::cell::Cell::get)
    };
    let returned = std::cell::Cell::new(false);
    let trigger = trigger.focusing(&focus, move || {
        if returned.get() {
            return;
        }
        if held.is_some() && focus.node() == held {
            returned.set(true);
            FOCUS_IN_MENU.with(|held_by| held_by.set(None));
            focus.focus();
        }
    });
    // 两个句柄：`anchor` 挂在包住触发器的那一层上——弹层照它定位，引擎也照它认「按在
    // 里面」（按触发器不算点外面，开关全由页面自己的按压监听做）；`focus` 挂在触发器
    // 本身上——它才是 Tab 的停靠点，焦点还得回它身上。
    let mut host = view().relative().child(trigger).element_ref(&anchor);
    if let Some(popup) = popup {
        host = host.child(popup);
    }
    host.into_element()
}

/// 右键菜单：开在按下点上。Kit 的应用内右键菜单是 `anchored().position(按下点)
/// .snap_to_window_with_margin(4)`——菜单左上角落在按下点，出窗就挪回窗内、离窗沿 4
/// （macOS / Windows 上 Kit 先试系统原生菜单，也开在按下点；nsh 没有那条原生路）。下沿放
/// 不下时引擎把它翻到按下点的上方（Kit 只往上挪；系统菜单也是往上翻的）。
///
/// 菜单挂在被右键的那一行上，行只管把它放进树里：锚点是根视图里的一个点，没有「锚点
/// 节点」，所以按在哪里都算点外面，按在行上也收。行不接焦点（没有「触发器」可回）。
pub(crate) fn point_menu_at<P: 'static>(
    row: AnyElement,
    menu: AnyElement,
    at: Point<Points>,
    cx: &crate::page::Cx<P>,
    close: impl Fn(&mut P) + 'static,
) -> AnyElement {
    let close: std::rc::Rc<dyn Fn(&mut P)> = std::rc::Rc::new(close);
    let popup = menu_popup(
        move |overlay| {
            overlay
                .anchor_point(move || at)
                .placement(Placement::Bottom)
                .align(Align::Start)
                .offset(px(0.0))
                .margin(px(4.0))
        },
        menu,
        element_ref(),
        cx,
        close,
        true,
    );
    view().relative().child(row).child(popup).into_element()
}

/// 弹层本体：登记弹层里的焦点进出，点外面、Esc 都收起；怎么定位由 `place` 给。
/// `defer_close` 时点外面的收起推后一帧：收起会让被右键的那一行脱掉外面这层包装，行里的
/// 控件整批重来——按下那一刻就收，这一下按在行上别处的按钮（展开钮）松手时就落了空；
/// 等一帧，让它先按完。
fn menu_popup<P: 'static>(
    place: impl FnOnce(Overlay) -> Overlay,
    menu: AnyElement,
    focus: ElementRef,
    cx: &crate::page::Cx<P>,
    close: std::rc::Rc<dyn Fn(&mut P)>,
    defer_close: bool,
) -> AnyElement {
    // 弹层里的焦点进出：进的时候记下这是哪个菜单的（它的触发器节点）。
    let inside = element_ref();
    let held = focus;
    inside.on_focus_in(move || FOCUS_IN_MENU.with(|held_by| held_by.set(held.node())));
    inside.on_focus_out(move || FOCUS_IN_MENU.with(|held_by| held_by.set(None)));
    // 直接用引擎的弹层，不用 nsh 的 `popover()`：`popover()` 把弹层自己 trigger 槽的根
    // 当成「里面」的全部（没有 trigger 槽时连锚点都不算），弹层挂在触发器旁边（不包住
    // 它）的时候，按触发器会先报「点外面」、页面的开关紧接着又把菜单翻开。
    let escaped = close.clone();
    place(overlay())
        .on_press_outside(cx.listener(
            move |page, cx, _point: &Point<Points>| {
                let pressed = close.clone();
                if defer_close {
                    cx.spawn_with(move |cx| async move {
                        next_frame().await;
                        cx.update(|page| pressed(page));
                        cx.notify();
                    });
                } else {
                    pressed(page);
                    cx.notify();
                }
            },
        ))
        .on_cancel(cx.listener(move |page, cx, _unit: &()| {
            escaped(page);
            cx.notify();
        }))
        .child(view().relative().child(menu).element_ref(&inside))
        .into_element()
}

pub(crate) fn error_alert(mode: crate::theme::ThemeMode, id: &'static str, message: &str) -> AnyElement {
    alert(
        mode,
        id,
        message,
        "xCircle",
        [Token::DangerFg, Token::Danger, Token::DangerBg, Token::DangerBorder],
    )
}

pub(crate) fn warning_alert(mode: crate::theme::ThemeMode, id: &'static str, message: &str) -> AnyElement {
    alert(
        mode,
        id,
        message,
        "alertTriangle",
        [Token::Warn, Token::Warn, Token::WarnBg, Token::WarnBorder],
    )
}

pub(crate) fn info_alert(mode: crate::theme::ThemeMode, id: &'static str, message: &str) -> AnyElement {
    alert(
        mode,
        id,
        message,
        "info",
        [Token::Info, Token::Info, Token::InfoBg, Token::InfoBorder],
    )
}

fn alert(
    mode: crate::theme::ThemeMode,
    id: &'static str,
    message: &str,
    glyph: &str,
    [ink, tone, bg, border]: [Token; 4],
) -> AnyElement {
    let ink = ink.color(mode);
    let (bg, border) = if mode.is_light() {
        (bg.color(mode), border.color(mode))
    } else {
        let color = tone.color(mode);
        (color.opacity(0.1), color.opacity(0.28))
    };
    view()
        .test_id(id)
        .role(AccessibilityRole::Alert)
        .label(message.to_owned())
        .flex()
        .items_center()
        .gap(px(8.))
        .flex_shrink_0()
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .bg(bg)
        .child(crate::icons::icon(glyph, 14., ink))
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(11.))
                .line_height(px(18.))
                .text_color(ink)
                .child(text(message.to_owned())),
        )
        .into_element()
}

#[cfg(test)]
mod menu_tests;
#[cfg(test)]
mod tests {
    use super::{TIP_MAX_WIDTH, tip_max_width};
    use crate::layout::WINDOW_MIN_W;

    #[test]
    fn tip_width_caps_at_the_limit_on_wide_windows() {
        assert_eq!(tip_max_width(WINDOW_MIN_W), TIP_MAX_WIDTH);
    }

    #[test]
    fn tip_width_yields_to_narrower_windows() {
        // 托盘额度窗宽 340 pt。
        assert_eq!(tip_max_width(340.), 308.);
        // 窄到放不下两侧留白的窗口也不给出负宽度。
        assert_eq!(tip_max_width(20.), 0.);
    }

    /// 提示条只有 `tip` 这一个出口：页面里另起 `tooltip()` 会丢掉宽度上限，长文案又横着铺开。
    #[test]
    fn tooltips_are_only_built_by_the_factory() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        sources(&root, &mut found);
        found.sort();
        let factory = root.join("chrome").join("mod.rs");
        let raw: Vec<_> = found
            .iter()
            .filter(|path| **path != factory)
            .filter(|path| std::fs::read_to_string(*path).is_ok_and(|text| text.contains("tooltip()")))
            .collect();
        assert!(
            raw.is_empty(),
            "build tooltips with chrome::tip; raw tooltip() in {raw:#?}"
        );
    }

    /// 滚动容器也只有 [`super::scroller`] 这一个出口：页面里另起 `scroll()` 会丢掉 macOS 的滚轮行高
    /// （回到平台默认的一格 10 pt）。
    #[test]
    fn scroll_containers_are_only_built_by_the_factory() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        sources(&root, &mut found);
        found.sort();
        let factory = root.join("chrome").join("mod.rs");
        let raw: Vec<_> = found
            .iter()
            .filter(|path| **path != factory)
            .filter(|path| std::fs::read_to_string(*path).is_ok_and(|text| raw_scrolls(&text) > 0))
            .collect();
        assert!(
            raw.is_empty(),
            "build scroll containers with chrome::scroller; raw scroll() in {raw:#?}"
        );
    }

    /// 文本里直接调 `scroll()` 的处数：`scroller()`、`reset_scroll()` 这类不算。
    fn raw_scrolls(text: &str) -> usize {
        text.match_indices("scroll()")
            .filter(|(at, _)| {
                text[..*at]
                    .chars()
                    .next_back()
                    .is_none_or(|last| !last.is_alphanumeric() && last != '_')
            })
            .count()
    }

    fn sources(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }
}
