//! 页面模型：状态结构 + 整页重画的渲染函数。
//!
//! Kit 壳的页面是一个状态结构（`ProjectsPage`）加上每次改动整页重画的渲染函数，
//! 取色、分支、循环都照普通代码写。nsh 的组件只跑一次，这里保留页面的那个形状：
//!
//! - 页面状态放在 `Rc<RefCell<P>>`，由 [`Cx`] 持着；`cx.read(..)` / `cx.update(..)`
//!   读写，`cx.notify()`（改完状态后）让页面重画——对应 GPUI 的 `cx.notify()`。
//! - 页面组件是「只跑一次」的壳：[`Cx::view`] 把渲染函数挂在一个 `dynamic` 区域里，
//!   失效信号一跳（或主题模式变了）整块重画。渲染函数拿 `&P`，里面不改状态。
//! - 监听器用 [`Cx::listener`]：拿到 `&mut P`，改完照常 `cx.notify()`。
//! - 子状态（对话框、抽屉这类在 Kit 里是 `Entity<..>` 的东西）也是 [`Cx`]：
//!   [`Cx::child`] 建出来、和父页面共用失效信号，子状态 `notify` 等于父页面的
//!   `cx.observe(..).notify()`。
//!
//! 这样渲染函数里的 `Token::X.color(mode)`、`if` / `for`、`.when(..)` 都原样保留，
//! 不必改成信号绑定。代价是改动面是整页：每帧都变的动效、很长的列表，另用 nsh 的
//! 绑定和 `list` 画。
//!
//! [`Cx::detached`] 给不进界面的单测用：没有失效信号，`notify` 什么都不做，页面的
//! 纯逻辑方法照常调。
//!
//! 监听器跑的时候页面状态被独占着（`borrow_mut`）：监听器里只经 `this`（`&mut P`）
//! 读写状态，别再对同一个页面 `cx.read` / `cx.update`。渲染函数反过来只拿 `&P`。
//!
//! 借着页面的几个入口（`update` / `with` / 监听器 / [`Cx::callback`]）都跑在一个更新轮里：
//! 里头的 `cx.notify()`——Kit 的方法在 `&mut self` 里到处这么写——等这一次返回、页面放开
//! 以后才重画。后台任务回来时尤其要紧：`domain_task::run` 的回调在 `cx.update` 里跑，
//! 没有这一层，回调里第一个 `notify` 就让视图当场重跑、再借一次页面。
//!
//! 渲染函数里再套监听器时，内层监听器用的是它自己的那个 `cx` 参数，不要去拿外层
//! 渲染的 `cx`：那是借来的引用，塞进要活过这次渲染的闭包里编译不过（`borrowed data
//! escapes`）。要长期持有就先 `clone` 一份句柄再 `move` 进去。
//!
//! ## 重画一轮时，上一轮的东西怎么算
//!
//! nsh 的区域（`dynamic`）每重跑一轮，上一轮造的东西就归上一轮：节点按位置对回去留着，
//! 监听器换成新一轮的，但换要等提交。这中间有两件事要页面模型自己兜住：
//!
//! - **同一轮里排在后面的文件事件**（连着的第二个按键、拖动的下一帧）找不到活的监听器，
//!   会被静默丢掉。所以每轮渲染的监听器挂在这一轮自己的 owner 下，等这一轮提交、新的
//!   监听器换上了才清更早的（[`repaint`]）。打字、拖动因此不用躲着 `notify`。
//! - **监听器里起的东西**（任务、定时器、信号）归谁。监听器里一律照常 `cx.spawn_with`：
//!   它们挂在页面的生命周期下（[`Cx::live`] 时所在的那一方），页面在它们就在，不随某一轮
//!   渲染被清。渲染函数里别起任务、别建信号——那是某一轮的，下一次重画就没了。

use std::{cell::RefCell, future::Future, rc::Rc};

use nsh_core::{element::create_root, prelude::*};

use crate::{events, theme};

/// 一个页面的句柄：状态、失效信号，和页面代码要的那几个入口。
pub struct Cx<P> {
    page: Rc<RefCell<P>>,
    dirty: Option<Signal<u32>>,
    /// 页面的生命周期：监听器里起的任务、定时器挂在它下面。是建页面时所在的那一方
    /// （组件体、或壳的 `mount`），所以页面要在那儿建，别在渲染函数、监听器里建。
    life: Owner,
}

impl<P> Clone for Cx<P> {
    fn clone(&self) -> Self {
        Self {
            page: self.page.clone(),
            dirty: self.dirty,
            life: self.life,
        }
    }
}

impl<P> Cx<P> {
    /// 界面上的页面：失效信号是真的，[`Self::notify`] 让页面重画。
    pub fn live(page: P) -> Self {
        Self::live_shared(Rc::new(RefCell::new(page)))
    }

    /// [`Self::live`]，状态已经和别人共享着（测试夹具）。
    pub fn live_shared(page: Rc<RefCell<P>>) -> Self {
        Self {
            page,
            dirty: Some(signal(0u32)),
            life: Owner::current(),
        }
    }

    /// 不在界面上跑的页面（纯逻辑单测）：`notify` 什么都不做。
    pub fn detached(page: P) -> Self {
        Self {
            page: Rc::new(RefCell::new(page)),
            dirty: None,
            life: Owner::detached(),
        }
    }

    /// 状态本体，给要在页面之外长期持有它的地方（测试夹具）。
    pub fn shared(&self) -> Rc<RefCell<P>> {
        self.page.clone()
    }

    /// 读状态。渲染函数里全程持着共享借用：其间可以再 `read`，不能 `update`。
    pub fn read<R>(&self, f: impl FnOnce(&P) -> R) -> R {
        f(&self.page.borrow())
    }

    /// 改状态（对应 GPUI 里拿 `&mut self` 的那一下），不自动重画——要重画接着调
    /// [`Self::notify`]（里头调也行：重画等这一次返回、页面放开以后才跑，见 [`Self::holding`]）。
    pub fn update<R>(&self, f: impl FnOnce(&mut P) -> R) -> R {
        self.holding(|| f(&mut self.page.borrow_mut()))
    }

    /// 改状态，同时把句柄交给它（Kit 里 `entity.update(cx, |this, cx| ..)` 的形状）。
    pub fn with<R>(&self, f: impl FnOnce(&mut P, &Self) -> R) -> R {
        self.holding(|| f(&mut self.page.borrow_mut(), self))
    }

    /// 改完状态让页面重画（GPUI 的 `cx.notify()`）。
    pub fn notify(&self) {
        if let Some(dirty) = self.dirty {
            dirty.update(|count| *count = count.wrapping_add(1));
        }
    }

    /// 这个页面的子状态：共用失效信号，所以子状态 `notify` 时带着它的页面重画。
    pub fn child<Q>(&self, state: Q) -> Cx<Q> {
        Cx {
            page: Rc::new(RefCell::new(state)),
            dirty: self.dirty,
            life: self.life,
        }
    }

    /// 借着页面跑 `f`：里面对信号的写入（[`Self::notify`]、往壳发的事件）都等 `f` 返回、
    /// 页面放开以后才生效。nsh 在更新轮收尾的那一刻同步跑副作用，而页面视图重跑要再借
    /// 一次页面。监听器跑在引擎的更新轮里，从来没事；后台任务回来是引擎直接轮询的，
    /// 外面没有轮——任务里 `update` 还借着页面，里头一 `notify` 就当场重画，撞车（GPUI 的
    /// `notify` 只是记一笔，不在这里重画）。已经在一轮里就并入那一轮。不在界面上的页面
    /// 没有引擎，照常直接跑。
    fn holding<R>(&self, f: impl FnOnce() -> R) -> R {
        if self.life == Owner::detached() {
            f()
        } else {
            batch(f)
        }
    }

    /// 在页面的生命周期下跑一段代码：里面起的任务、定时器、信号归页面，不归此刻
    /// 正在跑的那一轮渲染。不在界面上的页面没有引擎，照常直接跑。
    fn living<R>(&self, f: impl FnOnce() -> R) -> R {
        if self.life == Owner::detached() {
            f()
        } else {
            self.life.run(f)
        }
    }

    /// 页面的失效信号（每次 [`Self::notify`] 跳一下）。壳读它，页面一改壳跟着重画
    /// （[`crate::shell::PageHost::changes`]）；不在界面上的页面没有。
    pub(crate) fn dirty_signal(&self) -> Option<Signal<u32>> {
        self.dirty
    }
}

impl<P> Cx<P> {
    /// 页面什么时候重画：失效信号跳了，或主题模式变了。
    fn track(&self) -> impl Fn() + use<P> {
        let dirty = self.dirty;
        move || {
            if let Some(dirty) = dirty {
                dirty.get();
            }
            theme::mode().get();
        }
    }
}

impl<P: 'static> Cx<P> {
    /// 事件监听器（GPUI 的 `cx.listener`）：`this` 是页面状态，改完照常
    /// `cx.notify()`。`event` 照 nsh 的监听器按引用给。
    pub fn listener<E: ?Sized + 'static, H>(&self, handler: H) -> impl Fn(&E) + Clone + 'static
    where
        H: for<'a> Fn(&'a mut P, &'a Cx<P>, &'a E) + 'static,
    {
        let cx = self.clone();
        let handler = Rc::new(handler);
        move |event: &E| {
            cx.living(|| cx.holding(|| handler(&mut cx.page.borrow_mut(), &cx, event)))
        }
    }

    /// 无参回调（nsh 的 `on_cancel`、遮罩的按压只要 `Fn()`）：在页面上跑 `handler`。
    pub fn callback<H>(&self, handler: H) -> impl Fn() + Clone + 'static
    where
        H: for<'a> Fn(&'a mut P, &'a Cx<P>) + Clone + 'static,
    {
        let cx = self.clone();
        move || cx.living(|| cx.holding(|| handler(&mut cx.page.borrow_mut(), &cx)))
    }

    /// 往壳发事件（GPUI 的 `cx.emit(..)`）：壳订阅 `events::subscribe_shell_event`。
    /// 发布排到当前这轮更新之后：订阅方常会再进同一个页面（市场页装完技能当场
    /// `emit(SkillsChanged)`，host 订着它重读），当场发布会撞上页面还没放开的借用
    /// （`Cx::with` 的 `RefCell`），Kit 的可重入更新在 nsh 里要走这一步延迟。
    pub fn emit(&self, event: events::ShellEvent) {
        if self.life == Owner::detached() {
            events::publish_shell_event(event);
            return;
        }
        let cx = self.clone();
        self.living(move || {
            cx.spawn_with(move |_| async move { events::publish_shell_event(event) });
        });
    }

    /// 页面的视图：`render` 在失效信号或主题模式变化时整块重跑。
    pub fn view<R, E: IntoElements>(&self, render: R) -> AnyElement
    where
        R: for<'a> Fn(&'a P, &'a Cx<P>) -> E + 'static,
    {
        let cx = self.clone();
        repaint(cx.track(), move || cx.read(|page| render(page, &cx)))
    }

    /// [`Self::view`]，渲染函数拿 `&mut P`——Kit 里 `Render::render(&mut self, ..)` 的
    /// 形状：壳的 render 开头有一段「先把子页面的可见性、退出提示同步好」要改状态。
    /// 渲染期间页面状态被独占着：里头别对同一个页面 `read` / `update`（Kit 里对自己
    /// `read` 同样会炸）；子状态各是各的，照常读写。
    pub fn view_mut<R, E: IntoElements>(&self, render: R) -> AnyElement
    where
        R: for<'a> Fn(&'a mut P, &'a Cx<P>) -> E + 'static,
    {
        let cx = self.clone();
        repaint(cx.track(), move || cx.update(|this| render(this, &cx)))
    }

    /// 会来去的一块（校验提示、检测结果、出错的警报条）：包成它自己的区域，不参与父视图里
    /// 无键兄弟的对位。nsh 把无键的新元素配给「游标之后第一个同类的旧兄弟」，这样的一块要是
    /// 直接做兄弟，它一出现（或一消失），排在后面的输入框、滚动列表会被顶到别的节点上整块
    /// 重建——真机上输入框丢焦点、列表滚回顶上（手册 §2.2 第 4 条）。种类不同也挡不住：它
    /// 认走的可能是更后面的同类，游标越过了中间那个。空的区域不占位、不吃间距。里面别放带
    /// 输入框、带滚动位置的东西：区域跟着页面每轮重画整个重来；会来去的那块自己带着这些的，
    /// 改成给排在它后面的带状态兄弟 `.key(..)`。
    pub fn transient<E: IntoElements>(&self, render: impl Fn(&P, &Self) -> E + 'static) -> AnyElement {
        self.view(render)
    }

    /// 页面里的异步任务（GPUI 的 `cx.spawn`）：在引擎线程上跑，随页面活着——在监听器里
    /// 起的也一样，不随那一轮渲染被清。任务里要用页面句柄的，走 [`Self::spawn_with`]。
    pub fn spawn<T: 'static>(&self, future: impl Future<Output = T> + 'static) -> Spawned<T> {
        self.living(|| spawn(future))
    }

    /// 页面里的异步任务，句柄交给它（GPUI 的 `cx.spawn(async move |this, cx| ..)`）：
    /// `make` 拿到页面句柄的克隆，返回要跑的 future。和 [`Self::spawn`] 一样归页面的
    /// 生命周期——不管是在监听器里起的，还是经 [`Self::update`] 从别的原生回调里起的
    /// （确认卡的「确定」）：不这么挂的话任务跟着那一刻的 owner 走，回调一返回、页面一
    /// 重画就被丢掉。
    pub fn spawn_with<T: 'static, F>(&self, make: impl FnOnce(Cx<P>) -> F) -> Spawned<T>
    where
        F: Future<Output = T> + 'static,
    {
        self.living(|| spawn(make(self.clone())))
    }

    /// 在页面的生命周期和它的一次借用里跑 `f`：监听器 / 回调之外的地方要改页面、在页面
    /// 上起任务时用（确认卡的「确定」），和 [`Self::listener`] 一样归页面，不归此刻正在
    /// 跑的那一轮。不在界面上的页面没有引擎，照常直接跑。
    pub(crate) fn in_page<R>(&self, f: impl FnOnce() -> R) -> R {
        self.living(|| self.holding(f))
    }
}

/// 一个会整块重跑的区域：`track` 读到的东西变了，`render` 就从头再跑一遍（页面视图、
/// 壳的那些区域都走它）。和 nsh 的 `dynamic` 只差一件事：每一轮造出来的监听器挂在
/// 这一轮自己的 owner 下，等这一轮提交、新的监听器换上了才清更早的几轮。
///
/// 不这么做的后果是丢事件：`dynamic` 每一轮的监听器归那一轮，下一轮一开始就清掉，可
/// 新一轮的监听器要等提交才换上。整页重画的页面每个按键都会重画一轮，同一轮里接着
/// 来的第二个按键就没人接，静默丢了。节点本身不受影响（按位置对回去，输入框还是
/// 原来那个），变的只是监听器多活一轮。
pub(crate) fn repaint<E: IntoElements>(
    track: impl Fn() + 'static,
    render: impl Fn() -> E + 'static,
) -> AnyElement {
    let rounds = Rc::new(Rounds::default());
    dynamic(move || {
        track();
        rounds.run(|| render().into_elements())
    })
}

/// 一个区域活着的几轮：每轮一个 owner，最新一轮换上之后才清更早的。
#[derive(Default)]
struct Rounds {
    owners: RefCell<Vec<Owner>>,
}

impl Rounds {
    fn run<R>(self: &Rc<Self>, f: impl FnOnce() -> R) -> R {
        let (owner, ()) = create_root(|| ());
        self.owners.borrow_mut().push(owner);
        let rounds = Rc::downgrade(self);
        nsh_core::element::after_render(move || {
            if let Some(rounds) = rounds.upgrade() {
                rounds.settled();
            }
        });
        owner.run(f)
    }

    /// 这一轮提交了，它的监听器换上了：更早的几轮没人再用，清掉。
    fn settled(&self) {
        let spent: Vec<Owner> = {
            let mut owners = self.owners.borrow_mut();
            let keep = owners.len().saturating_sub(1);
            owners.drain(..keep).collect()
        };
        for owner in spent {
            owner.dispose();
        }
    }
}

impl Drop for Rounds {
    /// 区域没了（页面关了、窗口拆了）：没等到提交的那一轮也清掉。引擎已经不在了就
    /// 没有可清的，那边的任务随执行器一起没了。
    fn drop(&mut self) {
        if nsh_core::element::engine_id().is_some() {
            for owner in self.owners.borrow_mut().drain(..) {
                owner.dispose();
            }
        }
    }
}

#[cfg(test)]
mod tests;
