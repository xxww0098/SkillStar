//! 抓握拖动调序：全应用只有这一种拖动手感（AGENTS.md 红线）。
//!
//! 抓握光标、六点手柄贴左缘悬浮且不占位、悬停淡入、按下即浮起跟手、越过让位、
//! 弹簧落位；不做上移 / 下移按钮，也不做第二种手感。几何约定见
//! `docs/features/frontend/README.md` 的「拖动排序」。
//!
//! 与 Kit 的差别只在驱动层：GPUI 用捕获阶段的鼠标事件加全局状态，nsh 用
//! 触摸应答器（[`TouchClaim`]）认出拖动——按下不动时行内的点击照常生效，
//! 移动过阈值（纵向 6 pt；横移超过 16 pt 放弃）才由行接管手势，接管后的
//! `on_responder_move` 逐帧驱动 [`Motion`]。行框由 `on_layout` 登记，全部
//! 在行框坐标系里（行必须是 [`scroll_body`] 行容器的直接孩子，各行的框才
//! 同一参照系）。按下点是手指的页面位置减去行容器的页面原点——这个原点由
//! 行容器上的鼠标移动记下（[`ROWS_PAGE`]，按容器记）；应答器事件的 `location` 是相对
//! **按下去的那个视图**的，不能直接当成行里的位置。
//!
//! 行容器里还可以套一层行容器（速览窗的组卡套着备选行清单：[`rows_container`]）：里层
//! 的行以里层容器为参照系、声明它当 `rows`，各组之间互不干扰。引擎问「谁接这次手势」
//! 是从外往里问的，外层一接里层就轮不到——外层行的按下点落在它套着的里层行上时
//! 它不接（[`inside_nested`]）。
//!
//! 可视范围（裁剪框）按容器记：每个拖动行声明自己所在的行容器（[`draggable`] 的 `rows`，
//! 写滚动容器的标识），容器布局时报来尺寸，拖动按被拖的那一行声明的容器取。同一屏上有
//! 几个行容器（侧栏的 agent 栏、账号列表、速览窗），谁后布局过都不抢别人的。键盘调序一格
//! 一格走、不读它。
//!
//! 拖动状态放在引擎线程的 thread-local 里（对应 Kit 的全局 `Motion`）：
//! 行的渲染问 [`visual::pose`] 要位移，落位动画期间由帧泵任务逐帧重画。
//! 帧泵只在事件监听器里起（[`Cx::spawn_with`]，挂在页面的生命周期下），
//! 渲染函数不建任务——那是页面模型（`crate::page`）的规矩。
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use nsh_core::{
    geometry::{Bounds, Point, Points, point, px, size},
    prelude::*,
};

use crate::{
    motion::motion_enabled,
    page::Cx,
    theme::{ThemeMode, Token},
};

mod handle;
mod motion;
mod registry;
mod visual;

#[cfg(test)]
mod pose_log;

#[cfg(debug_assertions)]
mod demo;

use handle::grip;
use motion::{Motion, Phase};
use registry::{area_laid_out, area_of, clear_hover, hovered, set_hovered, settle_hover};

#[cfg(test)]
pub(crate) use pose_log::{LoggedPose, POSE_LOG, page_owner};

/// 落位回调：松手（或键盘）落位后页面改顺序（from 落到 to 的槽位）。
type Reorder<P> = Rc<dyn Fn(&mut P, &str, &str, &Cx<P>)>;

/// 行框（行框坐标系）：`on_layout` 报来的 frame。
pub(crate) type Rect = Bounds<Points>;

/// 只在同一列表内移动，目标由业务标识决定，避免刷新后沿用旧下标。
#[allow(
    dead_code,
    reason = "等账号页、设置页搬过来；Kit 里 accounts 的 rail/列表/卡片/额度窗与 settings 的镜像列表在调"
)]
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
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

/// 一行在登记表里的身份：哪个页面、哪个列表、哪个业务标识。
#[derive(Clone)]
pub(crate) struct Item {
    pub(crate) owner: usize,
    pub(crate) list: List,
    pub(crate) id: String,
}

/// 一行的槽位：布局记下的框，弱引用挂在登记表里；`rows` 是它所在的行容器（裁剪框按它取）。
struct Slot {
    item: Item,
    area: Cell<Rect>,
    rows: String,
}

thread_local! {
    /// 挂着的行槽位。只留弱引用：行从树里摘掉，下一次布局就不再参与。
    static MOUNTED: RefCell<Vec<Weak<Slot>>> = const { RefCell::new(Vec::new()) };
    /// 正在进行的拖动（对应 Kit 的全局 `Motion`）。
    static ACTIVE: RefCell<Option<Drag>> = const { RefCell::new(None) };
    /// 最近布局过的那个行容器的尺寸。行声明的容器还没报过尺寸时兜底用（[`clip_for`]）——
    /// 能按到一行，它所在的容器总已经布局过了，正常走不到。
    static ROWS: Cell<(f32, f32)> = const { Cell::new((0., 0.)) };
    /// 各行容器报来的尺寸（按容器的标识）。拖动的裁剪框按被拖的那一行声明的容器从这里取。
    static ROWS_SIZE: RefCell<std::collections::HashMap<String, (f32, f32)>> =
        RefCell::new(std::collections::HashMap::new());
    /// 各行容器上一次报来的框（按容器的测试标识）。
    static ROWS_FRAME: RefCell<std::collections::HashMap<String, Rect>> =
        RefCell::new(std::collections::HashMap::new());
    /// 鼠标最近挪过的那个行容器的左上角在页面上的位置，和触摸的 `page` 同一参照系
    /// （[`scroll_body`] 行容器上的 `on_mouse_move` 记的），按容器的标识记。容器自己的框
    /// 一变就作废。按下点靠它从页面坐标换回行框坐标系——行声明的那个容器的。
    static ROWS_PAGE: RefCell<std::collections::HashMap<String, Point<Points>>> =
        RefCell::new(std::collections::HashMap::new());
    /// 会滚的行容器（[`drag_scroll`]）的句柄和它最近报来的滚动位置，按容器的标识记：
    /// 按住组卡的额度正文拖动时靠它滚面板。
    static ROWS_SCROLL: RefCell<std::collections::HashMap<String, RowScroll>> =
        RefCell::new(std::collections::HashMap::new());
    /// 帧泵任务是否在跑（拖动与落位的逐帧重画）。
    static PUMPING: Cell<bool> = const { Cell::new(false) };
    /// 悬停着的手柄，按（页面、列表、行）键控。整页重画把行整个重来，
    /// 悬停状态不能跟着某一轮渲染走——不然每次重画都把手柄暗下去
    /// （Kit 里这是 keyed window state）。行删掉后的条目留着：行 id 集合
    /// 有限，一条几十字节，不值得为清理多养一套登记。
    static HOVER: RefCell<std::collections::HashMap<(usize, List, String), bool>> =
        RefCell::new(std::collections::HashMap::new());
    /// 各行最近一次布局报来的框（行框坐标系），按（页面、列表、行）记。渲染问 pose 要用行此刻的框，
    /// 而每次渲染新建的行元素要等这一帧布局时才报自己的框——渲染时读它只会读到空的（2026-12-22
    /// 真机上被拖的行因此多平移了一个行框中心，宽行整行飞出窗口）。
    static AREAS: RefCell<std::collections::HashMap<(usize, List, String), Rect>> =
        RefCell::new(std::collections::HashMap::new());
}

/// 拖动的活状态：纯逻辑 [`Motion`] 加驱动用的锚点。
struct Drag {
    motion: Motion,
    /// 按下点，行框坐标系。接管手势前手指的位移记在 `claim_delta`，
    /// 接管那一刻并入锚点，之后 `on_responder_move` 的位移直接续上。
    anchor: Point<Points>,
    claim_delta: Point<Points>,
    /// 这一次按下在 surface 上的位置：认出「同一次按下」，不把上一次的
    /// 拖动状态带给新的一按。
    anchor_at: Point<Points>,
    /// 锚点换算时用的行容器页面原点（[`ROWS_PAGE`]）。鼠标事后才报上来（或容器
    /// 挪了）就跟不上了：按下的位置是绝对的，拿新的原点重算一遍。
    page: Option<Point<Points>>,
    /// 跟手时按了 Esc（[`cancel_drag`]）：行已经在回原位，手指还按着——之后的移动、
    /// 松手都不再驱动这一次，回位的动画照常走完。
    released: bool,
    /// 按住组卡的额度正文拖（`Phase::Scroll`）时，面板在起拖那一刻的滚动位置（纵向）；
    /// 之后按手指的位移从它算。
    scroll_from: Option<Points>,
    /// 落位后的头一帧：顺序已经提交，行的新位置要等这一帧布局才量得出来（[`AREAS`] 里
    /// 还是按旧顺序排的框）。那一帧用 [`Motion::relaid_of`] 按新顺序重排的框；行容器量完
    /// 新布局（[`rows_laid_out`]）就收掉。
    relayout: bool,
    /// 被拖的行所在的行容器（[`rows_laid_out`] 按它认这一场拖动）。
    rows: String,
}

/// 滚动的行容器（[`drag_scroll`]）的句柄和它最近报来的滚动位置。偏移照 nsh 的记法：
/// 0 是顶上，往下滚是正数（Kit 的 `ScrollHandle` 是负数）。
#[derive(Clone, Default)]
struct RowScroll {
    handle: Option<ElementRef>,
    offset: Point<Points>,
}

impl Drag {
    /// 手指此刻的位置（行框坐标系）：锚点加接管后的位移。
    fn position(&self, delta: Point<Points>) -> Point<Points> {
        self.anchor + self.claim_delta + delta
    }
}

/// 读改拖动状态。子模块（渲染问 pose、画落点线）也走这一个口。
fn with_motion_mut<R>(f: impl FnOnce(&mut Option<Drag>) -> R) -> R {
    ACTIVE.with(|active| f(&mut active.borrow_mut()))
}

/// Esc 取消正在跟手的拖动（Kit 的 `cancel_drag`）：行回原位、不提交顺序；之后到松手为止
/// 的移动、抬手都不再驱动它。壳把它接在 Esc 的最前面（`shell::workspace.rs` 的
/// `menu_key`）。有拖动在跟手才取消，返回「取消了」。
pub(crate) fn cancel_drag() -> bool {
    with_motion_mut(|drag| {
        let Some(drag) = drag.as_mut() else {
            return false;
        };
        if drag.motion.phase != Phase::Dragging {
            return false;
        }
        drag.motion.finish(None);
        drag.released = true;
        true
    })
}

/// 一列行的可视框当裁剪框用（行框坐标系原点在行容器左上角）：被拖的那一行声明的行容器
/// （`rows`）报来的尺寸。同一屏上有几个行容器时（侧栏的 agent 栏、账号列表、速览窗）各用
/// 各的。
fn clip_for(rows: &str) -> Rect {
    let (width, height) = ROWS_SIZE
        .with(|sizes| sizes.borrow().get(rows).copied())
        .unwrap_or_else(|| ROWS.with(|rows| rows.get()));
    Bounds::new(point(px(0.), px(0.)), size(px(width), px(height)))
}

/// 行容器报来它的框：记尺寸；框和上一次不一样，它在页面上的位置多半跟着变，
/// 鼠标报的页面位置作废（等下一次移动再报）。
fn rows_laid_out(id: &str, bounds: &Bounds<Points>) {
    let size = (bounds.size.width.0, bounds.size.height.0);
    ROWS_SIZE.with(|sizes| sizes.borrow_mut().insert(id.to_owned(), size));
    ROWS.with(|rows| rows.set(size));
    let moved = ROWS_FRAME.with(|frames| {
        frames
            .borrow_mut()
            .insert(id.to_owned(), *bounds)
            != Some(*bounds)
    });
    if moved {
        ROWS_PAGE.with(|pages| pages.borrow_mut().remove(id));
    }
    // 落位后的第一帧到这里为止：行容器按新顺序量完了，各行的新位置都记在册
    // （[`area_laid_out`]），下一帧行照常排在流里。
    with_motion_mut(|drag| {
        if let Some(drag) = drag.as_mut().filter(|drag| drag.rows == id) {
            drag.relayout = false;
        }
    });
}

/// 鼠标挪到行容器上（带不带按键都算）：它在页面上的位置 = 手指的页面位置 − 手指在容器里的位置。
fn rows_under_mouse(id: &str, event: &MouseEvent) {
    ROWS_PAGE.with(|pages| {
        pages
            .borrow_mut()
            .insert(id.to_owned(), event.page_position - event.position);
    });
}

/// 某个行容器最近报上来的页面原点（鼠标挪过它才有）。
fn rows_page(id: &str) -> Option<Point<Points>> {
    ROWS_PAGE.with(|pages| pages.borrow().get(id).copied())
}

/// 按下点（行框坐标系）落在本行套着的内层行上：速览窗的组卡套着备选行清单。外层行
/// 这一次不接手势，留给内层行——引擎从外往里问，外层一接里层就轮不到（Kit 里是每一行
/// 都记一份、里层的那份盖掉外层的）。`area` 是本行的框：内层行的框相对它自己的行容器，
/// 那个容器是本行的孩子，两个原点串起来才是行框坐标系里的位置。鼠标还没报行容器的位置
/// （`press` 是 `None`：手指，或者指针没挪过就按）时按下去的点说不准——这时只要套着
/// 内层行就不接：内层行接得了就它接，接不了也不过是不拖，总好过把备选行的那一下拖成
/// 整个组挪位。
fn inside_nested(owner: usize, item: &Item, press: Option<Point<Points>>, area: Rect) -> bool {
    let nested = match &item.list {
        List::Groups => List::Alternates(item.id.clone()),
        _ => return false,
    };
    MOUNTED.with(|mounted| {
        mounted
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|slot| slot.item.owner == owner && slot.item.list == nested)
            .any(|slot| {
                let Some(press) = press else { return true; };
                ROWS_FRAME.with(|frames| {
                    frames
                        .borrow()
                        .get(&slot.rows)
                        .map(|container| {
                            let inner = laid_out(&slot).unwrap_or_default();
                            Bounds::new(
                                area.origin + container.origin + inner.origin,
                                inner.size,
                            )
                            .contains(&press)
                        })
                        .unwrap_or(false)
                })
            })
    })
}

/// 手指按下去的位置（`pressed`，页面坐标）换到行框坐标系。行容器的页面原点鼠标报过
/// （[`ROWS_PAGE`]）就直接减，这是准的。没报过（触摸屏没有悬停，或者窗口刚出现在指针
/// 底下）而手指已经挪出起拖的距离，就当是手指在摸，退回近似——把「相对按下去的那个
/// 视图」的位置当成相对行的，只对贴着行左上角的手柄是准的。还没挪够就先不判（`None`）：
/// 同一帧里鼠标的移动会把行容器的位置送来。
fn press_point(
    pressed: Point<Points>,
    page: Option<Point<Points>>,
    slot: &Slot,
    event: &ResponderEvent,
) -> Option<Point<Points>> {
    if let Some(page) = page {
        return Some(pressed - page);
    }
    let delta = event.gesture.delta;
    let active = px(crate::chrome_tokens::LIST_PAN_ACTIVE_OFFSET_Y);
    (delta.x.abs() >= active || delta.y.abs() >= active)
        .then(|| slot.area.get().origin + event.location - delta)
}

/// 一个行槽最近一次布局报来的框（[`area_of`]），不读槽自己的框。
///
/// 一次通知当场重建元素树，布局留到这一步事件处理完：指针一下跳出被按的那一行时，
/// `on_mouse_leave` 的重画就落在「问是否接管」之前，新一代的行已经挂上、框还是零（2026-12-22
/// 真机上因此把零框读了进去，落点算回原槽，松手弹回）。从没布局过的行（刚加进来的）位置
/// 还没定，读不到。
fn laid_out(slot: &Slot) -> Option<Rect> {
    area_of(&slot.item)
}

/// 收集同页面、同列表的已挂载行框，一行一条，每行取它最近一次布局的框（[`laid_out`]）。
fn slots_for(owner: usize, list: &List) -> Vec<(String, Rect)> {
    let mut slots: Vec<(String, Rect)> = Vec::new();
    MOUNTED.with(|mounted| {
        for slot in mounted.borrow().iter().filter_map(Weak::upgrade) {
            if slot.item.owner != owner || slot.item.list != *list {
                continue;
            }
            let Some(area) = laid_out(&slot) else {
                continue;
            };
            match slots.iter_mut().find(|(id, _)| *id == slot.item.id) {
                Some((_, known)) => *known = area,
                None => slots.push((slot.item.id.clone(), area)),
            }
        }
    });
    slots
}

/// 页面实例的标识：页面状态那一份 `Rc` 的地址，同一页面稳定、别的页面不同。
fn owner_of<P>(cx: &Cx<P>) -> usize {
    Rc::as_ptr(&cx.shared()) as *const () as usize
}

/// 帧泵：拖动与落位期间逐帧重画，弹簧走完就停。已有人在泵就不再起。
fn pump<P: 'static>(cx: &Cx<P>) {
    if PUMPING.with(|pumping| pumping.replace(true)) {
        return;
    }
    cx.spawn_with(|cx| async move {
        loop {
            next_frame().await;
            let busy = with_motion_mut(|drag| {
                drag.as_ref().is_some_and(|drag| {
                    drag.motion.phase == Phase::Dragging || drag.motion.animating()
                })
            });
            if !busy {
                break;
            }
            cx.notify();
        }
        PUMPING.with(|pumping| pumping.set(false));
        // 落位走完就收尾；visual 的渲染在下一帧也会清，这里兜底。
        with_motion_mut(|drag| {
            if drag.as_ref().is_some_and(|drag| {
                drag.motion.phase == Phase::Landing && !drag.motion.animating()
            }) {
                *drag = None;
            }
        });
    });
}

/// 可拖列表的滚动容器：行都放在这里的行容器里，拖动的行框、落点线都以它为参照。撑满
/// 外面给它让位的那一块（账号页的行区），行与行之间不留缝。
pub(crate) fn scroll_body(rows: impl IntoElements, id: &str) -> AnyElement {
    drag_scroll(rows, id, 0.0).flex_1().into_element()
}

/// [`scroll_body`] 的滚动容器本体（还没定高、没留内边距）：外面没有给它让位的定高容器、
/// 只有上限的时候用（速览窗的面板自己按内容定高），由调用方给它 `.max_h(..)`、内边距。
/// 带 `flex_1` 的 [`scroll_body`] 基准是 0，放进这样的面板里会塌成 0 高。`gap` 是行与行之间
/// 的缝。
pub(crate) fn drag_scroll(rows: impl IntoElements, id: &str, gap: f32) -> Scroll {
    let handle = element_ref();
    let key = id.to_owned();
    let key_for_scroll = key.clone();
    ROWS_SCROLL.with(|all| {
        all.borrow_mut().insert(
            key,
            RowScroll {
                handle: Some(handle),
                ..Default::default()
            },
        );
    });
    crate::chrome::scroller()
        .test_id(id)
        .min_h(px(0.))
        .on_scroll(move |event: &ScrollEvent| {
            ROWS_SCROLL.with(|all| {
                if let Some(entry) = all.borrow_mut().get_mut(&key_for_scroll) {
                    entry.offset = event.offset;
                }
            });
        })
        .element_ref(&handle)
        .child(drag_rows(None, rows, id, gap))
}

/// 行容器本体（[`drag_scroll`] 里那一层）：登记自己的框、记下鼠标在它上的位置，行是它的
/// 直接孩子。滚动容器不归这一层管的时候用——壳的侧栏放账号页的 agent 栏：滚动容器归壳
/// （`shell/sidebar.rs` 的 `sidebar-accounts-slot`），行归页面（`PageHost::rail`），`id` 写
/// 滚动容器的标识，裁剪框和鼠标位置才对得上。`under` 画在行的下面（agent 栏滑动的选中
/// 框），落点线画在最上面。
pub(crate) fn drag_rows(
    under: Option<AnyElement>,
    rows: impl IntoElements,
    id: &str,
    gap: f32,
) -> View {
    let mode = crate::theme::mode().get();
    rows_container(id)
        .flex()
        .flex_col()
        .gap(px(gap))
        .children(under)
        .children(rows.into_elements())
        .children(visual::hint(mode))
}

/// 行容器的登记本体：报自己的框、记鼠标在它上的页面位置。调用方接着往上加排布、样式和
/// 孩子——行必须是它的直接孩子，[`draggable`] 的 `rows` 写同一个 `id`。套在另一组行的
/// 某一行里的行容器（速览窗组卡里的备选行清单）也用它：里层的行以它为参照系。
pub(crate) fn rows_container(id: &str) -> View {
    let key = id.to_owned();
    let key_for_mouse = key.clone();
    view()
        .relative()
        .on_layout(move |bounds: &Bounds<Points>| rows_laid_out(&key, bounds))
        .on_mouse_move(move |event: &MouseEvent| rows_under_mouse(&key_for_mouse, event))
}

/// 按住组卡的额度正文拖：面板跟着手指滚（Kit `scroll_body` 的做法——组卡只认头那一条起拖，
/// 正文上按住拖是滚面板、不挪组）。起拖那一刻记下面板的滚动位置，之后按手指的位移算：
/// 手指往上（`dy` 是负的）内容往下滚；顶、底两头由滚动容器自己收住。回「滚了」。
fn scroll_with(rows: &str, drag: &mut Drag, dy: Points) -> bool {
    let Some(row) = ROWS_SCROLL.with(|all| all.borrow().get(rows).cloned()) else {
        return false;
    };
    let Some(handle) = row.handle else {
        return false;
    };
    let from = *drag.scroll_from.get_or_insert(row.offset.y);
    handle.scroll_to(point(row.offset.x, px(from.0 - dy.0)), false);
    true
}

/// 这一组列表里有没有正在进行的拖动（跟手、让位中）。行要跟着拖动改样子时问它
/// （agent 栏的选中框：拖动时不再滑，跟着被拖的行走）。
pub(crate) fn dragging(list: &List) -> bool {
    ACTIVE.with(|active| {
        active.borrow().as_ref().is_some_and(|drag| {
            drag.motion.phase == Phase::Dragging && drag.motion.source.list == *list
        })
    })
}

/// 网格的滚动容器（账号页的网格 / 紧凑视图）：登记和 [`scroll_body`] 是同一套，只是行容器
/// 换成会换行的横排——每张卡还是它的直接孩子（框才在同一参照系里），一行放得下几张排几张，
/// 行内、行间的缝都是 [`crate::layout::CARD_GAP`]。列数由页面按量到的宽度算（每张卡定宽，
/// 放不下的换行），给 [`List::Grid`] 的列数要是同一个数。
pub(crate) fn scroll_grid_body(items: impl IntoElements, id: &str) -> AnyElement {
    let mode = crate::theme::mode().get();
    crate::chrome::scroller()
        .test_id(id)
        .flex_1()
        .min_h(px(0.))
        .child(
            rows_container(id)
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(crate::layout::CARD_GAP))
                .pb(px(crate::layout::CARD_GAP))
                .children(items.into_elements())
                .children(visual::hint(mode)),
        )
        .into_element()
}

/// 把一行交给拖动时报的几样身份（[`draggable`] 的第二个参数）：
/// - `list`：哪一种列表，只在同一列表内移动。
/// - `rows`：所在的行容器——[`scroll_body`] / [`scroll_grid_body`] / [`drag_scroll`] /
///   [`drag_rows`] / [`rows_container`] 的 `id`，两处写同一个标识。拖动的可视范围按它算，
///   按下点也按它的页面原点换算。
/// - `grip`：手柄的测试标识。
/// - `id`：业务标识；`title`：手柄的可访问名称，也是拖动预览的文字。
pub(crate) struct DragRow<'a> {
    pub(crate) list: List,
    pub(crate) rows: &'a str,
    pub(crate) grip: &'a str,
    pub(crate) id: &'a str,
    pub(crate) title: String,
}

/// 把一行包成可抓握拖动的行。
///
/// - `row`：行的内容（必须直接放进 [`scroll_body`] 的行容器，见模块注释）。
/// - `dragged`：身份，见 [`DragRow`]。
/// - `reorder(page, from, to, cx)`：松手（或键盘）落位后由页面改顺序。
#[allow(
    dead_code,
    reason = "等账号页、设置页搬过来；Kit 里 accounts 的 rail/列表/卡片/额度窗与 settings 的镜像列表在调"
)]
pub(crate) fn draggable<P: 'static>(
    row: View,
    dragged: DragRow<'_>,
    mode: ThemeMode,
    cx: &Cx<P>,
    reorder: impl Fn(&mut P, &str, &str, &Cx<P>) + 'static,
) -> AnyElement {
    let DragRow {
        list,
        rows,
        grip: grip_id,
        id: item_id,
        title,
    } = dragged;
    let owner = owner_of(cx);
    let item = Item {
        owner,
        list: list.clone(),
        id: item_id.to_owned(),
    };
    let slot = Rc::new(Slot {
        item: item.clone(),
        area: Cell::default(),
        rows: rows.to_owned(),
    });
    MOUNTED.with(|mounted| {
        let mut mounted = mounted.borrow_mut();
        if mounted.len() == mounted.capacity() {
            mounted.retain(|slot| slot.strong_count() > 0);
        }
        mounted.push(Rc::downgrade(&slot));
    });
    // 装箱成 trait 对象：grip（键盘）和 release（松手）各留一份克隆。
    let reorder: Reorder<P> = Rc::new(reorder);

    let item_for_touch = item.clone();
    let slot_for_touch = slot.clone();
    let slot_for_layout = slot.clone();
    let item_for_grant = item.clone();
    let item_for_move = item.clone();
    let slot_for_move = slot.clone();
    let item_for_release = item.clone();
    let item_for_settle = item.clone();
    let item_for_cancel = item.clone();
    let item_for_enter = item.clone();
    let item_for_leave = item.clone();
    let reorder_for_release = reorder.clone();

    // 行的 pose 在渲染时算：浮起跟手、让位、落位都落在位移上。
    let pose = visual::pose(item_id, owner, &list);
    let grip_mode = match list {
        List::Grid(..) | List::Groups => ThemeMode::Current,
        _ => mode,
    };
    let grip = grip(grip_id, title, grip_mode, &slot, cx, &reorder);

    let item_for_layout = item.clone();
    let mut row = row
        .relative()
        .when(!list.header_only(), |row| row.cursor_pointer())
        .on_layout(move |bounds: &Bounds<Points>| {
            slot_for_layout.area.set(*bounds);
            area_laid_out(&item_for_layout, *bounds);
        })
        .on_mouse_enter(cx.listener(move |_page, cx, _event: &MouseEvent| {
            if set_hovered(&item_for_enter, true) {
                cx.notify();
            }
        }))
        .on_mouse_leave(cx.listener(move |_page, cx, _event: &MouseEvent| {
            if set_hovered(&item_for_leave, false) {
                cx.notify();
            }
        }))
        .claim_touches(
            TouchClaim::on_move().capture().ask(cx.listener(
                move |_page, cx, request: &ClaimRequest| {
                    let event = &request.event;
                    // 按下点（不是此刻手指的位置）：判定「按在哪儿」的列表（只认卡片头的网格）
                    // 不能被按下后的头几下挪动改写——不然从卡片正文起手往上挪一点就绕过去了。
                    let pressed = event.page - event.gesture.delta;
                    let page = rows_page(&slot_for_touch.rows);
                    let claim = with_motion_mut(|drag| {
                        // 同一次按下、还停在等判定阶段的状态才沿用；别的
                        // （上一次的落位动画、别的行）都重建。
                        let same = drag.as_ref().is_some_and(|drag| {
                            drag.motion.matches(&item_for_touch)
                                && (drag.motion.phase == Phase::Pending
                                    || matches!(drag.motion.phase, Phase::Scroll(_)))
                                && drag.anchor_at == event.gesture.origin
                                && drag.page == page
                        });
                        if !same {
                            let Some(anchor) =
                                press_point(pressed, page, &slot_for_touch, event)
                            else {
                                return false;
                            };
                            if inside_nested(
                                item_for_touch.owner,
                                &item_for_touch,
                                page.map(|_| anchor),
                                slot_for_touch.area.get(),
                            ) {
                                return false;
                            }
                            let slots = slots_for(item_for_touch.owner, &item_for_touch.list);
                            *drag = Motion::press(
                                item_for_touch.clone(),
                                anchor,
                                slots,
                                clip_for(&slot_for_touch.rows),
                            )
                            .map(|motion| Drag {
                                motion,
                                anchor,
                                claim_delta: Default::default(),
                                anchor_at: event.gesture.origin,
                                page,
                                released: false,
                                scroll_from: None,
                                relayout: false,
                                rows: slot_for_touch.rows.clone(),
                            });
                        }
                        let mut claim = false;
                        if let Some(drag) = drag.as_mut() {
                            let position = drag.anchor + event.gesture.delta;
                            claim = drag.motion.can_start(position)
                                || drag.motion.can_scroll(position);
                        }
                        if claim && let Some(drag) = drag.as_mut() {
                            // 接管那一刻的累计位移，grant 事件的位移从零起算。
                            drag.claim_delta = event.gesture.delta;
                        }
                        claim
                    });
                    if claim {
                        request.claim();
                        pump(cx);
                    }
                },
            )),
        )
        .on_responder_grant(cx.listener(move |_page, cx, _event: &ResponderEvent| {
            let reduced = !motion_enabled();
            let taken = with_motion_mut(|drag| {
                let Some(drag) = drag else { return false };
                if !drag.motion.matches(&item_for_grant) {
                    return false;
                }
                drag.anchor += drag.claim_delta;
                drag.claim_delta = Default::default();
                if matches!(drag.motion.phase, Phase::Scroll(_)) {
                    return true;
                }
                drag.motion
                    .start(drag.anchor, reduced, px(window().width.0));
                true
            });
            if taken {
                // 浮起（scale、投影）这一帧就要画出来，不等帧泵的下一拍。
                cx.notify();
                if with_motion_mut(|drag| {
                    drag.as_ref().is_some_and(|drag| drag.motion.phase == Phase::Dragging)
                }) {
                    pump(cx);
                }
            }
        }))
        .on_responder_move(cx.listener(move |_page, cx, event: &ResponderEvent| {
            let reduced = !motion_enabled();
            let moved = with_motion_mut(|drag| {
                let Some(drag) = drag else { return false };
                if !drag.motion.matches(&item_for_move) || drag.released {
                    return false;
                }
                if matches!(drag.motion.phase, Phase::Scroll(_)) {
                    let finger = drag.anchor + event.gesture.delta;
                    let dy = px(finger.y.0 - drag.motion.press_y().0);
                    return scroll_with(&slot_for_move.rows, drag, dy);
                }
                if drag.motion.phase != Phase::Dragging {
                    return false;
                }
                drag.motion
                    .update_target(drag.position(event.gesture.delta), reduced);
                true
            });
            if moved {
                cx.notify();
            }
        }))
        .on_responder_release(cx.listener(move |page, cx, event: &ResponderEvent| {
            let (destination, cancelled) = with_motion_mut(|drag| {
                let Some(state) = drag.as_mut() else {
                    return (None, false);
                };
                if !state.motion.matches(&item_for_release) {
                    return (None, false);
                }
                if state.released {
                    // Esc 取消过：回原位的动画还在走，这一下只是把手指抬起来。
                    return (None, true);
                }
                if state.motion.phase != Phase::Dragging {
                    // 没起拖就松手（或按在标题区外）：收掉，什么都不提交。
                    *drag = None;
                    return (None, false);
                }
                (
                    state
                        .motion
                        .finish(Some(state.position(event.gesture.delta))),
                    false,
                )
            });
            if let Some((from, to)) = destination {
                reorder_for_release(page, &from, &to, cx);
                settle_hover(&item_for_settle);
                // 顺序提交了，行的新位置要等这一帧布局才量得出来。
                with_motion_mut(|drag| {
                    if let Some(drag) = drag.as_mut() {
                        drag.relayout = true;
                    }
                });
            }
            if cancelled {
                clear_hover(&item_for_settle);
            }
            cx.notify();
            pump(cx);
        }))
        .on_responder_terminate(cx.listener(move |_page, cx, _event: &ResponderEvent| {
            let cancelled = with_motion_mut(|drag| {
                let Some(state) = drag.as_mut() else { return false };
                if !state.motion.matches(&item_for_cancel) || state.released {
                    return false;
                }
                if state.motion.phase != Phase::Dragging {
                    *drag = None;
                    return false;
                }
                // 被滚动视图或系统抢走：回原位，不提交。
                state.motion.finish(None);
                true
            });
            if cancelled {
                cx.notify();
                pump(cx);
            }
        }))
        .child(grip);
    if pose.scale != 1. {
        row = row.scale(pose.scale);
    }
    if pose.offset != Point::default() {
        row = row
            .translate_x(px(pose.offset.x.0))
            .translate_y(px(pose.offset.y.0));
    }
    if pose.floating {
        // 浮起的行画在兄弟之上（Kit 的浮影在最上层）：行按树的先后画，排在前面的被拖的行
        // 不抬层就从后面几行的底下穿过，落位时还被让开的行盖着。落位滑行期间同样在上面，
        // 落定才回到原来的层。
        row = row.z_index(1);
        row = visual::lift_shadow(row, mode);
    }
    row.into_element()
}

#[cfg(debug_assertions)]
pub(crate) use demo::{ReorderDemo, gallery_demo};

#[cfg(test)]
mod tests;
