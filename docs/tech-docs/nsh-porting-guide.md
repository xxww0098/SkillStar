# nsh 移植手册：从 GPUI Kit 到 Native Shell（TSX + Rust `nshm`）

> 状态：长期维护的开发手册（[D-145](../decisions.md#d-145桌面界面升级为-nsh-首推的-tsx-ui-dsl--rust-nshm-扩展范式) 已于 2026-12-23 将桌面界面升级为 **TSX UI DSL + Rust `nshm` 扩展**范式：`gui/nsh` 薄宿主 `ss-gui-nsh` + `gui/nsh/ext/skillstar-native` 原生扩展 `ss-gui-nshm`；下文 §1–§9 保留 D-144 迁移期间积累的原生层与页面宿主参考）
> nsh 版本：0.11.0（以 `Cargo.lock` 与 `nsh --version` 为准）
> 路径说明：现行 TSX 层在 `gui/nsh/{App.tsx,src/}`，原 Rust 壳/页面宿主代码已移至 `gui/nsh/ext/skillstar-native/src/`（`nshm_api/` 对 TSX 导出 `Runtime`、`Platform`、`BrandAssets`、`DragOrder`、`ShellBridge`、`ProjectsDomain`、`SettingsDomain` 及 `NativeHostRoot`、`SkyBackdrop`、`UsageMeter`、`MarkdownView` 等组件）。

## 0.0 现行范式速览（D-145）

- **启动链路**：`./dev.sh`（默认或 `--no-pull`）先执行 `nsh build -o gui/nsh/gen gui/nsh`，再构建并运行 `skillstar`（`ss-bin` → `ss_gui_nsh::run` → `AppSource::Bundle` 加载 `gen/bundle.js`，注册 `nsh_base` + `skillstar-native`）。热重载调试使用 `./dev.sh --hot`（`nsh run gui/nsh`）。
- **TSX 约定**：响应式属性直接写表达式读信号（不用 `() =>` thunk）；`Input` 使用 `onChange={(e) => ...}`；`pointerEvents` 与 `numberOfLines` 放在 `style` 内；`windowDrag` 放在 `desktop={{ windowDrag }}` 内；`nsh/test` 默认视口是手机尺寸 `390×844`，桌面用例需给 `open(entry, { width: 1080, height: 720 })`。
- **Rust `nshm` 约定**：会碰 `Cx<P>` 响应式信号的调用必须落在 `#[component]`、`effect` 或带 `_cx: &mut ModuleCx` 的 op 里；跨页 `nshm_api/` 源文件保持在 1000 行以内（已将 `SkyBackdrop`/`UsageMeter`/`MarkdownView`/`GallerySurface` 拆分到 `nshm_api/components.rs`）。

## 0. 三处事实，各管一段

| 要知道什么 | 看哪里 |
| --- | --- |
| SkillStar 的规则：目录归属、页面模型、测试夹具、红线 | 本文；目录与依赖方向以 [boundaries.md](../boundaries.md#gui-壳native-shell--nsh) 为准 |
| nsh 的 API 长什么样、有哪些部件 | nsh 仓库的 `skills/nsh/references/`：`rust.md`（信号与任务）、`rust-ui.md`（元素、样式、弹层）、`rust-testing.md`（无头驱动）；部件目录是 nsh 仓库的 `website/elements/` |
| nsh 到底怎么做的（文档没写细的） | 本机 registry 里的源码：`~/.cargo/registry/src/*/nsh-core-0.11.0`、`nsh-base-0.11.0`、`nsh-platform-macos-0.11.0`。macOS 原生输入框的行为在 `nsh-platform-macos/src/text_input.rs` 的模块头 |

拿不准一个调用能不能编译，先写十行无头测试试，再往页面里写。本文里每条规则在 `gui/nsh/src` 里都有一个带测试的落点（文中括号给出）。

## 1. 目录：和 `gui/kit/src` 一一对应

`gui/nsh/src` 照 `gui/kit/src` 的模块划分长：根上同名的基础模块（`theme.rs`、`i18n.rs`、`icons.rs`、`layout.rs`、`events.rs`、`toolbar.rs`、`dialog.rs` …），`chrome/` 放跨页控件，`shell/` 放壳，`pages/<页面>/` 放页面。搬一个模块就是新建同名文件：

- **不碰框架的文件原样搬**（状态、桥接、类型、格式化、纯函数和它们的单测）：`theme_data.rs`、`i18n_data.rs`、`layout.rs`、`nav.rs`、`drag_order.rs`、`save_status.rs`、各页面的 `bridge.rs` / `state.rs` / `domain.rs` 这类。搬完只改 `use` 路径。
- **视图按页面模型重写**（§2），测试换成无头流程（§4）。
- 单个源文件不超过约 1000 行，接近 800 行按职责拆（和 `gui/kit` 同一条规矩）。
- 跨页控件进 `chrome/`，页面私有的留在页面目录；页面之间不互相 `use`（走 `events.rs` 的壳事件）。

## 2. 页面模型：状态结构 + 整页重画

nsh 的组件**只跑一次**，只有绑定会重跑。Kit 的页面是「状态结构 + 每次改动整页重画的渲染函数」。[`page.rs`](../../gui/nsh/src/page.rs) 把这个形状原样留下，所以 Kit 视图里的 `Token::X.color(mode)`、`if` / `for`、`.when(..)` 都照普通代码写，不必改成信号绑定。

### 2.1 一个页面长这样

```rust
use nsh_core::prelude::*;
use crate::{chrome, page::Cx, theme::{ThemeMode, Token}, toolbar};

#[derive(Default)]
struct ProjectsPage {
    query: String,
    projects: Vec<ProjectRow>,
    bar_height: f32,
    dialog: Option<PathDialog>,   // 页面自己的弹窗状态
}

#[component]
pub fn Projects() -> impl IntoElement {
    let page = Cx::live(ProjectsPage::default());
    crate::test_support::window(move || page.view(move |page, cx| root(page, cx)))   // 夹具里；产品里由壳挂（§3.4）
}

// 渲染函数：拿 &P，不改状态。
fn root(page: &ProjectsPage, cx: &Cx<ProjectsPage>) -> AnyElement {
    let mode = crate::theme::mode().get();
    let mut root = toolbar::page_root()
        .bg(Token::Background.color(mode))
        .child(toolbar::page_bar(toolbox(page, cx), mode, cx, |page| &mut page.bar_height));
    if let Some(dialog) = &page.dialog {
        root = root.child(chrome::modal(dialog_card(dialog, cx), cx.callback(|page, cx| {
            page.dialog = None;
            cx.notify();
        })));
    }
    root.into_element()
}
```

[`Cx`](../../gui/nsh/src/page.rs) 是页面的句柄（`Rc<RefCell<P>>` + 失效信号）。入口只有这几个：

| 想做什么 | 写法 | 对应 Kit |
| --- | --- | --- |
| 建界面上的页面 | `Cx::live(state)` | `cx.new(\|cx\| Page::new)` |
| 读 / 改状态 | `cx.read(\|page\| ..)` / `cx.update(\|page\| ..)`；改状态并拿句柄 `cx.with(\|page, cx\| ..)` | `entity.read(cx, ..)` / `entity.update(cx, ..)` |
| 改完重画 | `cx.notify()` | `cx.notify()` |
| 事件监听器 | `cx.listener(\|page, cx, event: &PressEvent\| { ..; cx.notify(); })` | `cx.listener(\|this, event, window, cx\| ..)` |
| 无参回调（`on_cancel`、遮罩按压） | `cx.callback(\|page, cx\| ..)` | — |
| 子状态（对话框、抽屉这类 Kit 里是 `Entity<..>` 的） | `let dialog = page.child(DialogState::default());` | `cx.new(..)` |
| 往壳发事件 | `cx.emit(events::ShellEvent::GroupsChanged)` | `cx.emit(ShellEvent::..)` |
| 异步任务 | `cx.spawn_with(\|cx\| async move { .. })`（任务里要用页面）；`cx.spawn(fut)`（不用页面） | `cx.spawn(async move \|this, cx\| ..)` |
| 阻塞的域调用 | `crate::domain_task::run(cx, work, apply)`（[`domain_task.rs`](../../gui/nsh/src/domain_task.rs)） | 同名 |
| 系统选择器 | `chrome::picker::pick(cx, directory, apply)`（[`chrome/picker.rs`](../../gui/nsh/src/chrome/picker.rs)） | `chrome::picker::pick` |
| 整窗确认卡 | `crate::dialog::Confirm { title, body, ok }.open(cx, commit)`（[`dialog.rs`](../../gui/nsh/src/dialog.rs)） | `Confirm { .. }.open(locale, mode, window, cx, commit)` |

`cx.update` 和监听器都**不自动重画**：改完状态自己 `cx.notify()`。在 `update` / 监听器 / 任务回调的里面调就行：借页面的这几个入口都跑在一个更新轮里，重画等这一次返回、页面放开以后才跑（§2.2 第 9 条）。上面是骨架；第一个照这套搬完的整页是 [`pages/projects/`](../../gui/nsh/src/pages/projects)——`view.rs`（页面状态 + 渲染入口）、`view/jobs.rs`（后台任务）、`dialog_view.rs`（弹窗）、`host.rs`（交给壳的那一面）、`tests/`（流程和视图的无头测试），搬下一页照它的样子（§6.1）。市场页是另一个照这套搬完的整页（[`pages/marketplace/`](../../gui/nsh/src/pages/marketplace)：`view.rs` 与 `view/`（工具条、技能板面、官方表）、`publisher/`（发布者详情与仓库下钻）、`progress.rs`、`host.rs`、`tests/`）；它的技能板面、官方表和仓库表都是长列表，行闭包包在 `dynamic` 里、内部读 `at.index()`，滚动容器的复位经 `scroll_top::BoardScroll`。第二个是 [`pages/skill_cards/`](../../gui/nsh/src/pages/skill_cards)，多出三样东西的样子：四个域桥一份假实现（`fake_bridge.rs`）、跨页请求页面自己订阅（`RequestCreateGroup`，`host.rs` 的 `new`），和「状态在页面、视图是纯函数」的三个弹窗（`create_group_view` / `share_sheet_view` / `deck_import_view`，画在 `dialog_view::layer` 里）。最大的一页是 [`pages/my_skills/`](../../gui/nsh/src/pages/my_skills)，它示范长列表、多弹窗与多桥的写法：长列表用 nsh 的 `list`，行闭包里的 `at.index()` 包在 `dynamic` 里（§3.1）；八种弹窗共用 `chrome::modal_fit(chrome::modal_card(m))` 的壳、内容各自一个函数，画在 `dialog_view::layer_mut` 里按层序排；三条桥各有假实现，测试里假桥的槽位用 `Arc<Mutex<..>>` 打包（要过 `Steps::step` 的 `Send` 边界）、桥本体在引擎线程的步骤闭包里造（`tests/residual.rs`）。

### 2.2 九条硬规矩

1. **监听器跑的时候页面被独占着**（`borrow_mut`）。监听器里只经它的 `page`（`&mut P`）读写状态，别再对同一个页面 `cx.read` / `cx.update`，也别调内部会 `cx.update` 同一个页面的函数。
2. **渲染函数只拿 `&P`**，全程持着共享借用：其间可以再 `read`，不能 `update`。渲染里要同步子状态的（Kit 的 `render(&mut self, ..)` 开头那种），用 `cx.view_mut(|page, cx| ..)`：它给 `&mut P`；在里面写自己读的失效信号，引擎会再跑一轮，所以同步要带「变了才改」的判断（`page/tests.rs` 的 `a_render_that_mutates_the_page_syncs_its_children`）。
3. **嵌套监听器用它自己的 `cx` 参数**，不要去拿外层渲染的 `cx`——那是借来的引用，塞进要活过这次渲染的闭包里编译不过（`borrowed data escapes`）。同理，进任务、进回调的句柄先 `clone` 一份再 `move`（`spawn_with` 已替你做了）。
4. **整页重画不重置页面，也不丢事件**：nsh 的核心按位置和类型把新元素对回旧节点，输入框还是原来那个（节点号、文字、键盘焦点、滚动位置都在）；一轮里连着来的事件（连打的几个字、拖动的下一帧）也都落得下——[`page::repaint`](../../gui/nsh/src/page.rs) 让每一轮渲染造的监听器活到这一轮提交。nsh 自己的 `dynamic` 做不到后一半：上一轮的监听器在下一轮一开始就作废，新的要等提交才换上，排在中间的事件没人接、静默丢了。页面模型靠这两点站得住；nsh 升级后 `page/tests.rs` 的 `a_whole_page_rerender_keeps_the_input_and_the_scroll_position`、`keystrokes_arriving_in_one_turn_all_land_though_each_repaints_the_page` 红了要先查这里。
   **「按位置和类型」有前提：会来去的兄弟不能参与对位。** nsh 把无键的新元素配给「游标之后第一个还没用掉、同一种类、也没有键」的旧兄弟（`nsh-core` 的 `match_child`），游标只往后走。所以一个会来去的普通兄弟（`view()`、`scroll()` 都算）排在输入框、滚动列表、开着菜单的宿主前面时，它一出现（或一消失），后面的就被配到别的旧节点上、整块重建——真机上输入框丢焦点、丢光标，列表滚回顶上，开着的菜单断掉；无头夹具里是另一副样子：排队中的变更事件投给已销毁的旧节点，打进去的字丢尾（整套并行、机器慢的时候才露）。**别按「种类不同」放过**：横幅（`view()`）认走的是排在滚动区**后面**的底栏（也是 `view()`），游标越过滚动区，滚动区照样重来（`page/tests/siblings.rs` 的 `a_coming_sibling_remakes_even_a_scroll_of_another_kind_when_a_view_follows_it`）。不靠位置对回去、也认不走别人的，只有区域（`cx.view` / `cx.transient` / `repaint` / `dynamic` / `when`）、组件和虚拟列表 `list(..)`。三条出路，按顺手挑：① 会来去的那块用 [`Cx::transient`](../../gui/nsh/src/page.rs) 包成自己的区域——最省事，无状态的提示条、面板、按钮行都用它；里面别放带输入框、带滚动位置的东西（区域跟着页面每轮重画整个重来，同第 5 条）；② 会来去的那块自己带状态（可滚动的详情、滚动列表），或者不想动它：给排在它后面的带状态兄弟 `.key(..)` 认键对回去（认键的那个稳了，它后面无键的同类兄弟照样被顶，多半无状态、无妨；市场页的板面、通知带的「关闭」是这样写的）；③ 会来去的块并进它前面那个常驻格子的末尾（版面靠它自己的外边距补，间距和原来一样）。只在切页、切弹窗时才变的条件不算。两块互斥换着出的（空态横幅 ↔ 列表）是另一回事：列表重新出现本来就是一个新的滚动容器，Kit 也一样。审计一个页面时，顺着每个父视图的子元素链找「条件挂上的普通兄弟」，看它后面有没有带状态的兄弟，写一条无头用例：滚到中间 → 改状态让那块出现 / 消失 → 断言带状态那个的节点号没变、屏上的行只被推下去一个身位（`pages/mcp/tests/pairing.rs`、`pages/marketplace/tests/pairing.rs`、`pages/accounts/tests/layout.rs` 的 `alerts_and_the_selection_bar_push_the_rows_down_without_remaking_them`）。改了结构（包区域）再量一遍版面新旧一致（临时用例把 `layout_nodes()` 里这个页面的节点连框打出来，改前改后各跑一次比对）。把 nsh 的行为钉住的是 `page/tests/siblings.rs` 的 `a_sibling_that_comes_and_goes_remakes_what_follows_unless_it_stays_out_of_the_pairing`：nsh 升级后它红了，这一条跟着改。
5. **带输入框、带滚动位置的子状态视图要并排挂，别套在别的渲染函数里**：套在页面渲染函数里的子视图（`cx.child(..)` 的 `.view(..)`）是一个嵌套区域，页面每重画一次它整个重来——输入框丢焦点、连打丢字。并排挂在页面入口的树上（页面交给壳的 `view()` / `layer_view()`，各是一个顶层视图）就不受影响（`a_child_view_nested_in_a_render_is_remade_with_it_but_a_sibling_stays`）。Kit 里「父页面 render 到一半画出子 entity」的写法要改成这样。
6. **渲染函数里别用 `when` / `each` / `dynamic` 包住带状态的东西**：它们也是嵌套区域，外层每次重画都整个重来（行的悬停、滚动位置、里面的输入框都留不住）。条件、循环照普通 Rust 写（`if` / `for` 加 `.children(..)`，元素按位置对回去）；长列表用 `list(count, |at| row)`——它默认自己是滚动容器，要给它定高（`.flex_1().min_h(px(0.))` 这类），放进外层 `scroll()` 里和别的内容一起滚要声明 `.viewport(ListViewport::Parent)`。**格子的内容只建一次**：行闭包返回的是 `dynamic(move || ..)`，整行在它里面建、下标在里面读（写法与后果见 §3.1 的 `uniform_list` 行）——这里的 `dynamic` 是格子自己的内容，和「别拿 `dynamic` 包住页面里的带状态的东西」不冲突；行里本来就不放带状态的输入框（行本地状态跟着格子走，格子回收就串到别的行上）。页面每重画一轮列表跟着重搭，行读的是页面此刻的数据；只搭视口附近的行，滚动位置和行上的监听器过了重画还在（`page/tests.rs` 的 `a_list_in_a_page_view_follows_the_page_and_keeps_its_scroll`）。
7. **监听器一律 `cx.listener` / `cx.callback`，任务一律 `cx.spawn` / `cx.spawn_with`**：它们把里面起的东西挂在页面的生命周期下——页面在它们就在，不随某一轮渲染被清（`a_task_started_from_a_listener_outlives_the_page_repainting`）。任务挂靠的是**调用那一刻的 owner**：在不经 `cx.listener` 的原生回调里（`.on_press`、`on_submit` 直接给的闭包）起的任务跟着那一轮渲染走，回调一返回、页面一重画就被丢掉——确认卡的「确定」曾这样把「删除卡组」整个吞掉（卡收了，桥没收到）。`Cx` 的两个任务入口已经一律归页面，在哪起的都一样（`a_task_started_outside_a_listener_belongs_to_the_page_too`）；这种回调里还要改页面、建信号、起定时器的，整段放进 `cx.in_page(..)`（`dialog.rs` 的 `Confirm::show`）。渲染函数里别起任务、别建信号、别起 effect：那是某一轮的，下一次重画就没了。会变的状态放进 `P`，改完 `notify`。
8. **页面在组件体里建**（`Cx::live(..)`，或壳的 `pages::hosts()`）：它把当时所在的那一方记成页面的生命周期；别在渲染函数、监听器里建页面。
9. **`notify` 在哪里调都行，重画不会当场插进来**：nsh 在更新轮收尾的那一刻同步跑副作用，而页面视图重跑要再借一次页面。[`Cx`](../../gui/nsh/src/page.rs) 借着页面的入口（`update` / `with` / 监听器 / `callback`）都包在一个更新轮里（`Cx::holding`），里头的 `notify`、往壳发的事件都等这一次返回、页面放开以后才生效。监听器本来就这样（跑在引擎自己的更新轮里）；后台任务回来是引擎直接轮询的，外面没有轮——`domain_task::run` 的回调在 `cx.update` 里跑，没有这一层，回调里第一个 `notify` 就让视图当场重跑、再借一次页面（`page/tests.rs` 的 `a_task_notifying_inside_update_repaints_once_the_page_is_released`）。不经 `Cx` 的裸信号写入没有这层保护：在任务里仍然只改状态，`notify` 与信号写在 `cx.update` 之外（`notice_band.rs` 模块说明）。

### 2.3 什么时候不用页面模型

- **每帧都变的动效、很长的列表**：用 nsh 自己的绑定和 `list(count, |at| row)`，别让它们跟着整页重画。
- **壳**：壳不是页面，也不在渲染函数里画页面——壳和页面之间只有 `PageHost` 一个接缝（§2.4），壳自己的树怎么搭见 §2.5。
- **测试里**：`Cx::detached(state)` 给不进界面的纯逻辑单测，`notify` 什么都不做。

### 2.4 页面怎么挂进壳

页面互不认识，壳也不认识具体页面：页面交给壳的是一个 [`PageHost`](../../gui/nsh/src/shell/host.rs)（各页在自己的 `host.rs` 里实现，到 [`pages::hosts()`](../../gui/nsh/src/pages/mod.rs) 登记），壳按 `PageId` 的顺序通用调度。它回答的都是「壳排层、同步、派发按键时要知道的事」，默认实现是「这一页没有这件事」：

| 壳问什么 | 页面答什么 |
| --- | --- |
| 视图 | `view()`：页面的顶层视图。壳建树时挂一次，非当前页只是藏起来（状态、输入框、滚动位置都留着）。带输入框的弹窗、额度窗这类子状态视图**并排挂在这里**（§2.2 第 5 条），不套进页面的渲染函数 |
| 页面的层 | `layer_view()`：挂到壳根上的那一层。压住整窗的弹窗直接挂；只盖工作区面板的用 `shell::workspace::pane_layer` 包一层，并在 `modal()` 里报 `Modal::Pane`。它必须是页面自己的视图，渲染函数按此刻的状态决定画不画。弹窗开着时要把通知带留在上面的页（`notice_above_dialog`）改交 `layer_view_above(above)`：把壳给的 `above` 放进自己的 dialog、排在卡片之后（`chrome::modal_with`，§3.4） |
| 弹窗、任务、按键 | `changes()`（失效信号）、`modal()`、`jobs()` / `cancel_jobs()` / `unmeasured_work()`（Kit 壳的 `cancellable_jobs` 读哪几个页面的方法，这几页就得答：账号页的刷新任务、技能页停到后台的导入；少答一页，那一页的活进行中 ⌘Q 不出确认卡）、`key(key, shift)`；应用退出前壳先叫各页的 `will_exit()`（账号页在这里收掉添加弹窗、取消还在进行的授权登录，Kit 壳的 `on_app_quit`）（只处理自己开着的菜单、弹窗和搜索框，别的键返回 `false` 放行）、`focus_search()`、`bar_height()` |
| 侧栏里归它的那两块 | `rail(collapsed)`、`sidebar_entry(collapsed)`：都是照此刻状态现搭的元素树，壳每次重画都来取——里面别放页面视图、输入框和滚动位置（§2.5 第 3 条）；点击经页面的 `cx.listener` 落回页面（技能页的 GitHub 入口，[`pages/my_skills/sidebar_github_view.rs`](../../gui/nsh/src/pages/my_skills/sidebar_github_view.rs)，点击处理在同目录的 `github_entry_actions.rs`） |
| 同步 | `set_active`、`sync_locale`、`prefs_changed`、`dismiss_popovers`、`notice_above_dialog`（见上）、`show_about`、`update_installer`；`corner_cards` 是照此刻状态现搭的元素树，里面别放页面视图和输入框 |
| 托盘要问的 | `quota_rows()`（手上有几行额度：托盘菜单的「刷新全部配额」据此灰着）、`refresh_quotas()`（托盘菜单的「刷新全部配额」）。速览窗要的：`quota_window_size()`（宽 × 最高）、`quota_window_placement(图标在屏幕上的位置)`、`quota_window()`（窗里画的那一面，和页内的浮层是同一个视图）、`toggle_quota_popover()`。只有账号页答得上来，别的页用默认的「没有」 |

页面发往壳和别的页面的事走 `events::ShellEvent`（`cx.emit(..)`）。

各页宿主的 `new()` 是产品入口那一条（装真桥、读一次库），只有 `mount` 经 [`pages::hosts(warmup_accounts)`](../../gui/nsh/src/pages/mod.rs) 调；页面级的夹具都走 `with(page)` 装假桥，所以 `new()` 里少了东西无头用例看不出。Kit 壳的构造函数顺手做的初始化，这里一件都不能少：账号页的 `AccountsHost::new(warmup)` 先装 `real_data::initial_state()`（顺序偏好与智能体名册——快照里只有账号）再读快照，`warmup` 由 `mount` 按 Kit 壳的同一条判定算（托盘额度入口开着、或启动就落在账号页）；发布者详情页带着 Kit 的调试口——启动就落在这一页时打开 `SKILLSTAR_UI_PUBLISHER` 指定的真实发布者（默认 nvidia）。

### 2.5 壳自己怎么搭

壳（[`shell.rs`](../../gui/nsh/src/shell.rs) 与 `shell/`；两扇窗的声明、句柄和入口接线 [`mount`](../../gui/nsh/src/shell/windows.rs) 在 [`shell/windows.rs`](../../gui/nsh/src/shell/windows.rs)）没有「整页重画」：树上挂着所有页面，壳的状态每变一次不能把页面重画一轮。规矩是这几条（落点是 `Shell::tree`，`shell/tests.rs` 逐条钉着）：

1. **常驻的东西建一次**：各页的视图、页面的层、通知带、设置弹窗、确认卡那一层，都在窗口内容的树上直接建一次。
2. **会变的事实写成信号**（[`shell/signals.rs`](../../gui/nsh/src/shell/signals.rs)）：哪一页在前、侧栏多宽、通知带出不出、顶栏多高、设置弹窗开没开、语言。`Shell::sync` 每次同步时「变了才写」；常驻的东西用自己的样式绑定读它们。藏起来用 `style_when(cond, |s| s.hidden())`，不用 `when`——那会把东西拆掉重来。**开着期间不重画的层（设置弹窗：`when(开着, ..)` 里建，开着的时候里面的输入框才不丢焦点）正相反，里面跟主题走的颜色不能读一次就写死**：`Token::X.color(mode.get())` 取的是建它那一刻的那一套，换了主题还停在旧的上。写成样式绑定（`move || Token::X.color(mode.get())`；底色和细边用 [`material::Surface::follow`](../../gui/nsh/src/material.rs)），没有要留住的状态的小块（关闭按钮）放进跟着主题信号重建的 `dynamic`；`shadow` 只收静态的层，投影画在后面单独一层上（`Surface::shadow_layer`）。2026-12-22 真机上在设置弹窗里切到浅色，关闭按钮和卡片四周还是深色那一套，关掉重开才对（`shell/tests_pages.rs` 的 `the_open_settings_dialog_follows_a_theme_change`，§5 第 30 条）。
3. **易变的小块才是区域**：侧栏、窗口拖动区、任务卡这些没有自己状态的东西，放在跟着 `tick` 重画的区域里（`shell::region`，走的也是 `page::repaint`）。同步区排在树的第一个：壳、任何一页、确认卡、主题一变就跑一遍 `Shell::sync`，再把 `tick` 跳一下，其余区域读到它才重画。
4. **页面监听器里发给壳的事件延后处理**：监听器跑的时候页面被独占着，壳不能当场回头读它。事件和提示先入队，壳在同步开头处理（`an_event_sent_from_inside_a_page_listener_is_handled_afterwards`）。
5. **应用菜单、托盘和全局快捷键只在根 owner 下设**（`shell/menu.rs` 的 `install_menu`、`shell/tray.rs` 的 `install_tray`）：菜单项、托盘的回调登记在设它的那一刻的 owner 下，owner 没了它就成死的。壳的状态变了只把该有的样子写成信号，由挂在根 owner 下的 effect 去设；不在重画的区域里设。托盘是 `set_tray(tray().icon(ImageSrc::svg_markup(..)).tooltip(..).menu(items).on_click(..))`，`set_tray(None)` 撤掉；带了 `on_click`，主键点图标报上来，副键、Control 点照常开菜单。`MenuItem` 的字段读不出来（`Debug` 也截断），菜单先列成纯数据（`TrayState::entries`）再搭，测试对着纯数据写。全局快捷键 `register_global_shortcut(keystroke, on_press)` 的回调同样记在当时的 owner 下；系统认不认要 `await` 它回的 `Answer<bool>`（挂个任务去听，别占着这一轮）。
6. **按键**：Esc 用 `When::Always`（输入框聚焦时也收），壳里的 Esc 都从这一个绑定进来、由 `menu_key` 派发——设置弹窗、页面的弹窗都是壳问出来再收的，别指望 nsh 的 `dialog` 自带的 Esc 绑定替页面收（见本条末）。带命令键的字母不算往输入框里打字，默认的 `When::Auto` 在输入框里照常放行（⌘1、⌘F）；只有 ⌘B 在输入框聚焦时让给输入框（`When::NotEditing`）。派发顺序和 Kit 一致：确认卡 → 开着弹窗的页面 → 当前页 → 其余页面 → 设置页 → 壳自己的键（`shell/workspace.rs` 的 `menu_key`）。页面开着的**每一层**弹窗都要算进它的 `modal()`，壳才知道 Esc 该派给谁——整窗的层（登录、导入）和这一页不在前时也开着的层最容易漏（技能页的 GitHub 登录和导入弹窗漏过，Esc 关不掉）；**页面还要在 `key("escape")` 里自己收**：壳里先轮到的是壳的 Esc 绑定，`chrome::modal` 里 nsh dialog 自带的 `on_cancel` 靠不住——市场页的阅读器没写 `key`，在壳里 Esc 就关不掉，而页面单独挂的夹具里关得了，页面级的用例一直是绿的（`shell/tests_pages.rs` 的 `the_marketplace_shortcut_focusses_search_and_the_reader_owns_the_window`）。页面里收弹窗的次序照 Kit 壳的 `menu_key`（`pages/my_skills/view.rs` 的 `dialog_open` / `dismiss_top_dialog`）。
7. **画布和走帧**（`shell/sky.rs`）：nsh 的 `canvas(move || -> Painter)` 的闭包跑在绑定里，读到的信号一跳就重画——把会变的量（时间、尺寸）放进信号，画布自己重画，壳和页面不跟着动。尺寸在 `.on_layout(move |bounds| ..)` 里量、写进信号（`Signal::set` 值没变不通知，每次布局都写也不会打转）。走帧的任务归壳的生命周期（`Shell::start_sky`），只在画布看得见的时候走（浅色主题、主窗不在前台就停），别让后台白白重画。
8. **nsh 没有入口的平台能力，状态做成纯逻辑**：macOS 的 Dock 图标（激活策略）在 `shell/background.rs`——`Dock` 是不碰 AppKit 的状态机（无头测试钉着），动 AppKit 的只有 `apply` / `hide_app` / `activate` 三个函数；壳在测试里把这几下换成记数（`on_policy`、`stow`）。别的平台能力同理：先看 `nsh_core::element::desktop` 里有没有入口，没有才直接调平台的 API，并且只在一个文件里调。 **这三个函数跑在引擎线程上，不在 macOS 的主线程**：壳的监听器、`stow` 那一类的闭包都由引擎在它自己的线程上跑（无头引擎也是单独的线程），`objc2::MainThreadMarker::new()` 在那儿是 `None`——在这儿 `unwrap` 会崩，悄悄跳过就是「关了主窗，Dock 图标不收、应用也不藏」，日志里一个字都没有。2026-12-22 真机上就是后一种（`Dock icon: the app can only hide on the main thread`，§5 的日志表）。现在三个入口都经 [`on_main_thread`](../../gui/nsh/src/shell/background.rs)：已经在主线程上就当场做，不然 `nsh_core::prelude::run_on_main_thread(..)` 挪过去（提交之后跑；丢掉它回的结果不拦这件事；无头引擎里在提交收尾时跑）。`act()` / `run_on_main_thread` 在引擎外面调会 panic（「the core sets the executor」），先用 `nsh_core::prelude::try_global::<T>()` 问一句在不在引擎里（`T` 要 `Default + 'static`，拿一个空的标记类型就行），不在就不做。
9. **通知带让位的三种情形**（`Shell::band_hidden`、`band_above`）：设置弹窗开着，或者某页开着说了要把通知带留在上面的弹窗 → 工作区里那一份藏起来，另一份画在弹窗**之上**；别的压窗弹窗开着 → 整个不出。nsh 的 `dialog` 盖住一切，浮在弹窗上面的东西只能放进同一个 dialog、排在卡片之后（`chrome::modal_with`、`PageHost::layer_view_above`）；壳给的那一份铺满整窗、自己不接点击（`BoxNone`），通知带在工作区里相对主面板的位置在这里用 `top` / `left` 补回来，两处画在同一个地方（`shell/tests.rs` 的 `the_notice_band_stays_on_top_of_the_settings_dialog`）。通知带「离开屏幕」（复位悬停与焦点）只在它换位置的那一下做，别在每次同步里做——否则用户悬停在弹窗上那条通知带上，页面一变就断了悬停。
10. **窗口是声明出来的**（[`shell/quota.rs`](../../gui/nsh/src/shell/quota.rs)）：nsh 不养常驻的原生窗。`window()` 挂在根组件的树里，`open(..)` 的信号为真才开，内容每回开的时候现建（Kit 的托盘速览窗是先建好藏着、用的时候搬到位）。几条实测的事实：① 窗的位置在 `content` 闭包里摆——`current_window().set_bounds(WindowFrame { .. })`；壳把图标在屏幕上的位置交给页面记进 thread-local，内容开建时读到。窗高跟着内容走是 `attributes.size_to_content = Some(SizeToContent::Height)`；钉底边的窗（托盘在窗的下面）在 `on_bounds_change` 里按量到的高度把顶边挪回去。② `WindowKind::Popup`：平台按弹出窗的规矩失焦即收；收了要经 `on_open_change` 告诉壳，壳把自己那份「开着」落回去——不落的话下一次点图标只是把信号翻成 `false`，窗开不出来。③ **壳在根上登记的 Esc 处理器会吃掉弹出窗自己的「Esc 即收」**：速览窗开着时 `Shell::menu_key` 见它开着就把 Esc 收下、关窗。关窗键（⌘W、Alt+F4）倒过来：`attributes.close_on_press = Some(false)` 让平台先问壳（`on_close_press`），壳点头才收。④ `WindowAttributes`、`WindowFrame` 是 `non_exhaustive`，从 `Default` 起逐字段赋。 ⑤ **关窗键（⌘W）别交给平台角色**：菜单项给 `MenuRole::Close`，平台走 `performClose:`，对没有关闭按钮的弹出窗（速览窗）什么都不做。应用菜单的「关闭窗口」是壳自己处理的项（`MenuItem::new(..).shortcut("mod+w").on_select(..)`，`shell/menu.rs`），落到 `Shell::close_window`（[`shell/quit.rs`](../../gui/nsh/src/shell/quit.rs)）：速览窗开着先关它，不然走主窗关窗的那一套（`shell/tests_quota.rs` 的 `the_close_key_closes_the_quota_window`；无头里 `app.press_keys(&["mod+w"])` 派发的是应用菜单的快捷键）。

## 3. 对照表：Kit 的写法 → nsh 的写法

### 3.1 元素与样式

| Kit | nsh | 说明 |
| --- | --- | --- |
| `div()` | `view()` | 返回 `View`（Kit 的 `Stateful<Div>` 也是它） |
| `.id("x").test_support()` | `.test_id("x")` | 任何 `&str` 都行（内部会复制）；测试选择器写 `id:x` |
| `.child("一段字")` | `.child(text("一段字"))` | 约定一律包 `text(..)`：裸的 `&'static str` / `String` 当子元素也编译得过，但上不了样式。`text(..)` / `.label(..)` 吃 `String`、`&str`、`SharedString`，唯独不吃 `&String`（泛型参数不做自动解引用）：`text(&format!(..))`、`text(&name)` 编不过，去掉 `&` 或加 `.as_str()`。动态拼的 `test_id(..)` 写 `&format!(..)` |
| `div().id(key)` 只为身份、不给测试 | `.key(key)` | 兄弟之间靠它对回旧节点（列表项换顺序时用）。`.key` 挂在**变成 `AnyElement` 之前**的构建链上：跨函数返回 `AnyElement` 的组件在自己根 `view()` 上挂（`AnyElement` 上没有这个方法） |
| `.on_click(cx.listener(\|this, ev, window, cx\| ..))` | `.on_press(cx.listener(\|this, cx, ev: &PressEvent\| ..))` | 没有 `window` 参数：要窗口给的东西用环境函数（§3.3） |
| `cx.stop_propagation()` | 删掉 | 嵌套的可按元素不冒泡：行头里的开关、按钮按了只做自己的事，不会连行头的按压一起触发（`pages/projects/tests/view.rs` 的 `the_agent_switch_toggles_without_expanding_and_assignments_save`）；要接住空白处的按压，给容器一个空的 `on_press` |
| `.on_mouse_down(MouseButton::Left, ..)` / `.on_mouse_up(..)` / `on_mouse_move(..)` | `.on_press_down(..)` / `.on_press_up(..)` / `.on_mouse_up(..)` / `.on_mouse_move(..)` | 事件按引用给（`&MouseEvent`、`&PressEvent`） |
| `.on_hover(..)` | `.on_mouse_enter(..)` + `.on_mouse_leave(..)` | |
| `.on_scroll_wheel(..)` | `.on_wheel(..)` | |
| `.window_control_area(Drag)` + `on_mouse_down` 里 `start_window_move` | 容器上 `.window_drag(true)` | 里面的输入框和按钮照常响应；子元素 `.window_drag(false)` 可退出拖动区 |
| `.window_control_area(Close)` | `.window_control(WindowControl::Close)` | Windows 自绘的标题栏按钮 |
| `.occlude()` | 不需要 | |
| `.overflow_y_scroll()` | `scroll()` 容器 | 它自己就是滚动容器：`scroll().test_id("x").flex_1().min_h(px(0.))`。它**不会自己让位**（Kit 的 `div` 会缩）：放在 flex 列里不给 `flex_1().min_h(0)`，它长到内容那么高，把后面的兄弟顶出窗外——侧栏的账号那一栏在 30 家供应商、960×600 下撑到 1212 pt，底部的按钮全出了窗（`shell/sidebar.rs`；[`shell/tests_pages.rs`](../../gui/nsh/src/shell/tests_pages.rs) 的 `a_long_provider_list_scrolls_inside_the_rail_without_moving_the_fixed_controls`）。内容短时它按内容高（hug）、配 `.max_h(..)` 就是「短了贴内容、长了封顶出滚动条」，Kit 里整块 `overflow_y_scroll` + `max_h(..)` 的小滚动区照这个直译（市场页横幅的错误详情块） |
| `uniform_list(..)` | `list(count, \|at\| { dynamic(move \|\| row(at.index())) })`，短的直接 `.children(..)` | 四件事，少一件都是用户看得见的缺陷（卡组页对账时量出来的，用例在 [`pages/skill_cards/tests/layout.rs`](../../gui/nsh/src/pages/skill_cards/tests/layout.rs)、`dialogs.rs`）。① **格子的内容只建一次**：格子回收去显示另一行时，引擎不重新调用行闭包，只重跑读了 `at.index()` 的绑定（nsh-core `list()` 的文档原话）。行闭包里直接 `let index = at.index();` 再把下标烤进 test id / 文案 / 监听器，滚过一屏之后格子里还是最初那一行——看板滚到底还是头几张卡，候选表滚到底按一下选中的是头一行。整行包在 `dynamic` 里建；闭包要的句柄（行数据、`Cx`）先 `clone` 成 owned 再 `move`。② **行与行之间默认没有缝**：`.row_gap(px(缝))` 自己给；`estimated_item_size` 是行自己的高，**不含**这道缝（引擎的步长 = 估算 + 缝）。③ 同一个 `list` 换行高（网格 ↔ 列表）要按模式给 `.key(..)`，让它是一张新表：不换 key 的话旧表量过的行高还记着，新行高一行行量回去时滚动锚定把偏移一路顶走，`scroll_to(0)` 回不到顶（`pages/skill_cards/view/board.rs`）。④ `list` 默认自己是滚动容器，要定高；套进外层 `scroll()` 要 `.viewport(ListViewport::Parent)`（套在 `scroll()` 里又不声明，一行都不出）。页面模型里的行为见 §2.2 第 6 条 |
| `.when(cond, \|el\| ..)` | `if cond { el = el.xxx() }` | 渲染函数是普通 Rust 代码。元素级的 `when(cond, a).otherwise(b)`、`each(items, key, \|item, at\| ..)` 是嵌套区域：页面每次重画都整个重来，别拿它们包住带状态的东西（§2.2 第 6 条） |
| `svg().path(..)` / kit 资产包图标 | `crate::icons::icon(name, size, color)` | nsh 不带图标集、不认 `currentColor`：每个图标按请求的颜色画一份 `data:` URI（`icons.rs`） |
| 编进二进制的品牌 SVG（Kit 里 resvg 栅格化）、自己走 HTTP 取的仓库头像 | 品牌标 `image(..)` 吃 `embedded_image::raster_uri` 编的 PNG（`shell/sidebar.rs`）；图标 `svg(embedded_image::svg_uri(bytes))`（`agent_icons.rs`；用了滤镜 / 遮罩的那几张改交 `image(..)` 吃 PNG，`agent_icon_png`）；仓库头像只用 `repo_avatar::repo_avatar_element(..)` | 引擎自己解析、缓存、在界面线程之外加载。仓库头像的字节由域层取（`ss_marketplace::remote::github_avatar`：`probe_http_client` + 落盘缓存），界面只把它编成 `data:` URI——展示层不自己走网络（AGENTS.md 红线）；按 owner 取一次，编好的 URI 记在全局信号里，同 owner 的几张卡共用（`repo_avatar.rs`）。没到或认不出时什么都不画，占位留在底下。SVG 里的滤镜和遮罩引擎不画（§5 的日志表），用了的图交 PNG（侧栏品牌标、Dock 图标都是 `assets/brand/skillstar.png`；智能体图标里带这两样的——目前只有 Antigravity——是 `assets/agents/antigravity.png`，resvg 照 Kit 的办法从同一份 SVG 栅格化、128 px 见方，重出的命令在 `agent_icons.rs` 的模块说明里，守卫用例盯着资产里带滤镜 / 遮罩的 SVG 都有这条路） |
| `canvas(.., \|bounds, ..\| window.request_layout())` | `canvas(move \|\| -> Painter)` + `.on_layout(move \|bounds\| ..)` | 闭包跑在绑定里，读到的信号一跳就重画；`Painter::new().begin_path().arc(..).fill_color(..).fill()`，`.finish()` 得到能断言的 `Drawing`。尺寸在 `on_layout` 里量、写进信号（`Signal::set` 值没变不通知）。`shell/sky.rs` |
| 挂在窗口上的 keyed state（Kit 里 `window` 的全局状态） | 引擎线程的 thread-local，或按 id 记的全局信号 | 渲染函数里不能建状态（§2.2 第 7 条）：拖动状态是 thread-local（`chrome/reorder.rs`），轨道的滚动状态是按轨道 id 记的信号（`chrome/agent_rail.rs`） |
| 抓握拖动的行 | `chrome::reorder::draggable(row, DragRow { list, rows, grip, id, title }, mode, cx, reorder)`，行是 `scroll_body` / `scroll_grid_body` / `drag_scroll` / `drag_rows` 的直接孩子 | `rows` 写行容器的标识，和建容器时的 `id` 是同一个（账号卡按视图取 `content.rs` 的 `GRID_ROWS` / `COMPACT_ROWS` / `LIST_ROWS`）：拖动的可视范围按**被拖的那一行自己声明的容器**算。同一屏上有几个行容器（侧栏的 agent 栏、账号列表、速览窗）时，谁后布局过都不抢别人的——按「最近布局过的容器」算是错的：另一个容器一重新布局，这一列拖到它的高度以下就落不下去（`chrome/reorder/tests.rs` 的 `a_drag_keeps_its_own_clip_when_another_container_laid_out_last`）。没有行容器的拖动列表要给它建一个（设置页的加速源列表原先直接摆在面板里，裁剪框是别的页面留下的；现在是 `gh-mirror-rows`）。键盘调序（`Motion::keyboard`）按下即落位，不读可视范围。行按业务标识 `.key(..)`：无键的行按位置对回旧节点，调序之后键盘焦点留在原来的位置、落到别的行上（[`pages/accounts/rail.rs`](../../gui/nsh/src/pages/accounts/rail.rs)；用例 `pages/accounts/tests/rail.rs` 的 `alt_arrows_move_the_focused_rail_row_one_slot_per_press`） |
| `uniform_list` 的滚动句柄、手写的滚动缓动 | `ElementRef` 挂在 `scroll()` 上：`on_scroll` 把偏移记进信号，回去用 `ElementRef::scroll_to` | 引擎的滚动动画替代 Kit 手写的十步缓动；跟着滚动每帧变的读数走信号绑定，不经过整页重画（`scroll_top.rs`）。句柄在**监听器里**惰性建（`self.rail.get_or_insert_with(element_ref)`）：`element_ref()` 要有引擎才建得出，归建它那一刻的 owner，别在渲染函数里建；渲染里 `scroll().element_ref(&handle)` 挂上，回去 `handle.scroll_to(point(px(x), px(y)), false)`（`pages/projects/view.rs` 的 `scroll_rail_to_top`） |
| 把某一行滚进视口（Kit 虚拟列表的 `scroll_to_index`，账号页「需关注」的落位） | `ElementRef::reveal(RevealOptions::default().animated(false))`，等那一行报过布局再发 | 不按行号：请求落在页面状态里（账号页的 `state.reveal_account_id`），被点到的那张卡挂句柄（`card.element_ref(&handle)`）和 `on_layout`，行框报上来的那一刻 `reveal`、清掉请求。四条事实：① `reveal` 到下一次提交才换算成滚动命令，那一刻卡片得还挂着句柄——句柄因此一直挂在「最近落位过的那张卡」上，不随请求摘（`AccountsPage::carries_reveal_anchor`）；② `RevealOptions` 是 `non_exhaustive`，从 `Default` 起改（默认纵向对齐到顶、带动画，落位要 `.animated(false)`）；③ 布局监听器报过一次帧就不再报，只有「新挂上」才补报——请求取走以后把监听器摘掉，下一次请求再挂上才算新监听器；④ 检索、筛选之后请求的行不在屏上就作废，别等一个永远不来的行框（`settle_reveal`）。长命的句柄照上一行：`Owner::detached().run(element_ref)`，归页面不归某一轮（[`pages/accounts/view.rs`](../../gui/nsh/src/pages/accounts/view.rs)、[`card.rs`](../../gui/nsh/src/pages/accounts/card.rs)；用例 `pages/accounts/tests/layout.rs` 的 `revealed_accounts_land_inside_the_viewport_and_the_landing_settles`、`the_quota_popover_alerts_capsule_lands_its_account_on_the_page`）。Kit 在列数或行高一变时再落一次是虚拟列表的事，真布局里用不着 |
| `img(src)` / `asset!()` | `image(embedded_image::raster_uri(bytes))` | `asset!()` **不**内嵌字节，给的 `asset:/` 地址只有 nsh CLI 的 `run` / `package` 解析，Cargo 编出来的产品里加载失败（无头测试不加载图片，只有真机看得见）。一律 `include_bytes!` 编进来交 `data:` URI（[`embedded_image.rs`](../../gui/nsh/src/embedded_image.rs)）：栅格图（PNG / JPEG / GIF / WebP，按字节开头认）走 base64（`raster_uri`），SVG 走百分号编码（`svg_uri`）；编好的 URI 缓存起来，别在重画时编。守卫测试 `no_source_hands_the_engine_a_cli_only_asset_uri` 盯着没有人再用 `asset!` |
| `.shadow(..)` | 只在 `material.rs` 里定义（`Surface::Floating` / `Surface::Modal`、`focus_ring`、`track_shadow`） | nsh 的投影按 CSS `box-shadow` 计，数值和 GPUI 一致；全应用只有这一个出处（`material.rs` 有守卫测试） |
| `.backdrop_blur` / 遮罩 | `.backdrop_blur(px(n))`，底色 `ThemeMode::veil()` | 弹窗一律 `chrome::modal`（遮罩 + 居中），卡片一律 `chrome::modal_card`；内容会很长、Kit 里整卡 `overflow_y_scroll` 的那种走 [`chrome::modal_scroll_card` + `chrome::modal_fit`](#34-弹层) |
| `.text_xs()` 这类预设 | `.text_size(px(..))`、`.line_height(px(..))` | 半步间距（`py_2_5` 这类）不要用，一律 `px(..)` 写实数 |
| `div().truncate().child(text)` | `view()…child(text(..).truncate())` | **`.truncate()` 只认文字自己**：nsh 的行数限制（`number_of_lines`）不从 view 传给里面的文字，写在包着它的 `view()` 上一点用没有，长文案照旧折行把卡片撑高（项目页 14 处都这么错过）。`.test_id` / `.label` 和布局方法照旧挂在外面的 `view()` 上；`.tooltip` 挂在 `text()` 本身也认（市场页详情列实测），挂外层 `view()` 一样行——整行出提示还是只有文字出提示，照 Kit 的挂法选。另外**省略号要有限宽才出手**：一段文字在行里排在别的元素后面，给它 `.flex_1().min_w(px(0.))`（占剩下的宽度）或一个明确的 `.max_w(..)`，不然它按原样伸出去，压到右边的控件上。`justify_between` 行里「短时贴右、长了截断」的值用 `.flex_shrink(1.0).min_w(px(0.)).truncate()`（`flex_1` 会把它从行头排起，`flex_shrink` 只在放不下时收） |
| `.text_align(TextAlign::Center)` / `TextAlign::Right` | `.text_center()` / `.text_right()` | 没有 `.text_align(..)` |
| `.line_clamp(n)` | `.number_of_lines(n)` | |
| `.focusable().tab_stop(true)` | `.focusable(true)` | 可按元素默认就是 Tab 停靠点 |
| 事后把焦点交给一个已经在屏上的输入框（⌘F、设置弹窗里的 `/`、导入弹窗一开就在输入框里） | `Field::request_focus(true)`：页面只置标记、重画一轮 | 挂上就要焦点走 nsh 的 `auto_focus`，它只管第一次挂载。焦点句柄归输入框自己：[`chrome/field.rs`](../../gui/nsh/src/chrome/field.rs) 按输入框 id 记着，页面不持有句柄（Kit 里也归输入框）。两条 nsh 事实：`element_ref()` 建出的句柄归建它那一刻的 owner——`page::repaint` 每一轮有自己的 owner，在渲染函数里建的随那一轮就没了，要活得久的用 `Owner::detached().run(element_ref)`；句柄要先在渲染里挂上过（`editor.element_ref(&handle)`）`focus()` 才有地方落，所以**一律挂上，按标记决定要不要焦点**。⌘F 在壳里只认市场页（照 Kit，§7）（`chrome/field.rs` 的 `a_later_focus_request_reaches_the_mounted_editor`、`shell/tests_pages.rs` 的 `find_puts_the_keyboard_in_the_marketplace_search_box`） |
| 文本输入框（Kit 从不改用户打的字） | `input()`，页面一律经 `chrome::field::field(..)` | nsh 的原生输入框默认开着系统的自动更正、首字母大写、智能引号 / 破折号替换和拼写检查；`Field::editor` 一律 `auto_correct(false)` 加 `auto_capitalize(None)`。真机上验过：打 `line two -- "quoted"` 原样落下 |
| `.focus_visible(\|s\| ..)` / `.hover(\|s\| ..)` / `.active(..)` | 同名 | 闭包拿 `StyleRefinement` |
| `Role::Button` | `.role(AccessibilityRole::Button)` | 另有 `Tab`、`Alert`、`Menu`、`Image`、`Row` … |
| `.aria_label(x)` | `.label(x)` | 是 `Accessible` trait 的方法（prelude 里有） |
| `.aria_selected(b)` | `.accessibility_state(AccessibilityState { selected: b, ..Default::default() })` | |
| `.a11y_disabled(b)` | `.disabled(b)` | |
| `.tooltip(crate::chrome::tip(x))` | `.tooltip(crate::chrome::tip(x))` | 提示条只有 `chrome::tip` 这一个出口（宽度跟着窗口走；`chrome/mod.rs` 有守卫测试） |
| `gpui_kit::{px, rgb, rgba, black, white, transparent_black}` | `nsh_core::prelude` 里同名 | `Hsla` / `Rgba` 也在 |

四条在 Kit 里不成立、在 nsh 里会咬人的布局事实（前三条都是对照 Kit 的几何测试才量出来的，见 [`pages/projects/tests/layout.rs`](../../gui/nsh/src/pages/projects/tests/layout.rs)）：

- **`flex_1()` 是 `flex: 1 1 0`**：_basis_ 是 0，不是 Kit / CSS 里的 `0%`。放在按内容定高的卡片里，它被压成 0 高，内容整块被卡片裁掉。
- **百分比是对着直接父级算的，父级的大小又跟着它走时结果是错的**：`chrome::modal` 里卡片外面那层「接住按压」的包装按卡片大小定，卡片的 `max_w(relative(0.95))` 于是把 420 算成 399。要「窗口的百分之几」用 `chrome::modal_fit`。只盖工作区面板的弹窗同理，用 `chrome::pane_veil` + `chrome::pane_fit`（§3.4）。
- **行里放不下时子项不会自己让位**：Kit 里一行里最后那段文字挤了就截断，nsh 里它照原样伸出去、压在旁边的元素上——nsh 的 `flexShrink` 默认是 0（React Native 的语义），GPUI 默认是 1。Kit 里内容定宽、放不下才收缩的子项写 `.flex_shrink(1.0)`；`.flex_1()` 是基准 0 加撑满，会把同一行的兄弟顶到行尾，只给本来就撑满的那一段用（`.flex_1().min_w(px(0.))`）。谁先让位也照 Kit 写：账号卡的读数条在 1100–1204 宽之间是读数胶囊先收、名字不动，两处都得写上 `flex_shrink(1.0)`（`chrome/usage_meter.rs`；Kit `account_display_parity.rs` 的拥挤用例）。 **列里也是同一个默认值，封顶的卡片最容易漏**：卡片只给了 `max_h(..)`（没有定高）、里面是「标题 → 滚动区 → 底栏」这样一列时，滚动区哪怕写了 `.max_h(..).min_h(0)`，Kit 里内容一超出就被卡片压回去（`flex-shrink` 默认 1），nsh 里它按内容高撑开、把底栏挤出卡片，再挤出窗。滚动区本身、连同从封顶的那一层到它的每一层祖先都要 `.flex_shrink(1.0)`，少一层都不让（nsh-core `style.rs` 的默认 `Style` 是 React Native 的那一套：`flex_shrink: 0.0`、`min_size: 0`）。2026-12-22 真机上在托盘速览窗里看出来（反馈条一来，底栏不见了），回头把封顶的卡片都量了一遍：MCP 表单（编辑器、商店安装；卡片原先连窗的 90% 这个上限都没带，960×600 下高 648 pt，按钮在窗外）、技能导入弹窗（各阶段的列表）、频道弹窗是同一个毛病，都改了。钉住的是 `pages/accounts/tests/view.rs` 的 `a_feedback_strip_shrinks_the_full_popover_list_and_keeps_the_footer_in`、`pages/mcp/tests/view.rs` 的 `the_editor_keeps_its_buttons_inside_a_minimum_window`、`pages/my_skills/tests/import_publish.rs` 的 `the_import_select_list_yields_so_its_buttons_stay_in_a_minimum_window`（都在 960×600 的最小窗口下量：按钮在卡片里、卡片在窗里）。搬一个带滚动区的卡片时，在最小窗口下把内容填满，量一次最底下那排按钮的位置。
- **`top` / `right` / `bottom` / `left` 是往里缩的偏移（CSS 的语义），要伸出容器得写负值**：Kit 的绝对定位是自己拼坐标，`bounds.right() + (inset - width)` 是让图伸出容器右缘、多出来的由裁剪收掉；照字面搬成 `.right(px(inset))` 就成了缩进。账号额度井的毛玻璃层这么错过一回：模糊图缩进井里 11–12 pt，井右侧空出的那一条只剩底色加压暗层，是一条黑边（2026-12-27 托盘额度窗上看到）。钉住的是 `pages/accounts/tests/layout.rs` 的 `frosted_artwork_covers_the_whole_well`（网格卡的额度区和速览窗各量一次：模糊图的上缘、右缘都在井外）。

常用的布局方法名和 Kit 一致：`.flex()`、`.flex_row()`、`.flex_col()`、`.items_center()`、`.justify_center()`、`.justify_between()`、`.gap(px)`、`.p/.px/.py/.pt/.pb/.mt/.ml/…`、`.size/.w/.h/.min_w/.min_h/.w_full/.h_full/.size_full`、`.max_w(px(..))`、`.flex_1()`、`.flex_shrink_0()`、`.flex_shrink(factor)`（没有 `.flex_shrink_1()`）、`.rounded(px)`、`.rounded_full()`、`.border_1()`、`.border_t_1()`、`.border_b_1()`、`.border_color`、`.bg`、`.text_color`、`.font_weight(FontWeight::MEDIUM)`（常量从 `THIN` 到 `BLACK`，400 叫 `NORMAL`，没有 `REGULAR`）、`.text_center()`、`.relative()`、`.absolute()`、`.top/.left/.right/.bottom`、`.overflow_hidden()`、`.opacity(f32)`、`.cursor_pointer()`。

### 3.2 `cx` 与 `window`

| Kit | nsh |
| --- | --- |
| `cx.notify()` | `cx.notify()` |
| `cx.emit(ShellEvent::X)` | `cx.emit(events::ShellEvent::X)` |
| `cx.listener(..)` | `cx.listener(..)`（少一个 `window` 参数） |
| `cx.spawn(async move \|this, cx\| ..)` | `cx.spawn_with(\|cx\| async move { .. })` |
| 不经 `cx.listener` 的原生回调里要改页面、起任务（`.on_press(..)` 直接给的闭包） | `cx.in_page(\|cx\| cx.with(\|page, cx\| ..))` | 归页面的生命周期，不随那一轮渲染被清（§2.2 第 7 条）；壳层的确认卡「确定」是这么写的 |
| `cx.background_executor().spawn(..)`、`cx.background_spawn(..)` | `cx.spawn(..)`；阻塞的活走 `domain_task::run`（内部是 `blocking(..)`） |
| `cx.new(..)` / `Entity<X>` | `page.child(state)` / `Cx<X>` | 子状态的视图并排挂，别套进别的渲染函数（§2.2 第 5 条） |
| `entity.read(cx, \|x\| ..)` / `entity.update(cx, \|x, cx\| ..)` | `x.read(\|x\| ..)` / `x.with(\|x, cx\| ..)` |
| `cx.observe(&entity).notify()` | 不用写：子状态和页面共用失效信号 |
| `cx.subscribe(&entity, \|this, entity, event, cx\| ..)` | 没有直接对应：子状态直接写进页面；跨页通知走 `events.rs` 的通道 |
| `cx.weak_entity()` | 克隆一份 `Cx`（就是 `Rc`） |
| `cx.defer(..)` | 直接做，或任务里 `next_frame().await` 之后做 |
| `cx.reduce_motion()` | `crate::motion::motion_enabled()` |
| `window.viewport_size()` | `window().width.0` / `window().height.0`（`window()` 给的是 `Size<Points>`；绑定里读会跟着变） |
| `window.on_next_frame(..)` | 任务里 `next_frame().await` |
| `window.refresh()` | `cx.notify()` |
| `window.open_dialog(..)` / `close_dialog` | `dialog::Confirm`（整窗确认卡）或页面自己的 `chrome::modal` |
| `window.prompt_for_paths(..)` / `prompt_for_new_path` | `chrome::picker::pick` / nsh 的 `file_dialog().open_file()` / `open_folder()` / `save_file()`（任务里 `await`） |
| `window.start_window_move()` / `zoom_window()` | `.window_drag(true)`（双击跟随系统标题栏行为） |
| `window.is_maximized()` / `is_fullscreen()`、窗口的显示与关闭 | 窗口句柄 `WindowRef`（`nsh_core::element::desktop`）：`state()`、`on_mode_change`、`on_focus_change`、`show` / `hide` / `focus` / `close` / `set_bounds`；壳在 [`shell/windows.rs`](../../gui/nsh/src/shell/windows.rs) 里存着主窗的句柄 |

### 3.3 环境函数（不要 `window` / `cx` 参数）

`open_url(url)`、`set_clipboard_text` / `clipboard_text`、`file_dialog`、`reveal_path` / `open_path` / `move_to_trash`、`measure_text`、`on_key("mod+k", ..)`、`key_label(..)`、`os()`、`is_desktop()`、`idiom()`、`reduce_motion()`、`next_frame()`、`request_animation_frame`、`set_timeout` / `set_interval` / `timer`、`run_on_main_thread`、`window()`。全在 `nsh_core::prelude`。

### 3.4 弹层

| 要什么 | 用 | 要点 |
| --- | --- | --- |
| 提示条 | `chrome::tip(text)` | 黑底白字，宽度上限跟着窗口走 |
| 下拉菜单（页面管开合） | `chrome::dropdown(trigger, menu, align_right, cx, close)` / `menu_at(..)` | `menu` 是 `None` 时只有触发器；有菜单时弹层作为触发器的**兄弟**挂上去、挂上就开着（`chrome/mod.rs` 的 `menu_at`：包住触发器的那层挂锚点句柄，弹层是引擎原生的 `overlay()`，照它定位、也照它认「按在里面」），点外面 / Esc 走 `close`，再点触发器由页面自己的开关收起。键盘照 Kit（菜单收起后焦点还原到触发器）：触发器在开、关两态下是同一个节点，按下它就接下键盘焦点（Kit 的按钮按下即得焦点，nsh 的指针按下本来不动焦点，§4.3）；菜单开着时 Tab 从触发器走进菜单项；焦点进了弹层又收起（选中一项、Esc）时回到它的触发器（`FOCUS_IN_MENU`，`chrome/menu_tests.rs`）。**别换回 `nsh_base::popover()`**：它把「里面」收窄成自己 trigger 槽的根（没有 trigger 槽时连锚点都不算），弹层挂在触发器旁边时按触发器会先报「点外面」、页面的开关紧接着又把菜单翻开。和 Kit 还差两点：Tab 不在菜单里循环（末项再 Tab 走到后面的控件）、键盘打开时焦点不自动进第一项——nsh 的弹层不是焦点陷阱，别照抄这两条断言。**间隙跟着触发器的高走**：`chrome::dropdown` 只给 32 高的工具栏控件（下方 6）；别的高矮走 `menu_at(trigger, menu, corner, chrome::menu_gap(corner, 触发器的高), cx, close)`——Kit 的 `chrome::menu_at` 把面板的位置对着 34 高的控件写死（`top(38)` / `bottom(34)`），间隙就是 38 / 34 减触发器的高：36 高的代理类型选钮 2，28 高的卡组「更多」钮 10（抽屉里往上开 6），托盘速览窗底栏 24 高的自动刷新钮往上开 6（Kit 面板离它 10、菜单再垫 4）。2026-12-22 之前对所有触发器都用 6 / 2，这四处各差 4 pt；每处的距离都有用例钉着 |
| 右键菜单（开在按下点） | `chrome::point_menu_at(row, menu, at, cx, close)` | 菜单开在**按下的那一点**上（左上角落在按下点，出窗收进窗里、离窗沿 4），和 Kit 一致：Kit 在 macOS / Windows 上先试系统原生菜单（也开在按下点），它的应用内菜单（Linux、无头测试走的那条）是 `anchored().position(按下点).snap_to_window_with_margin(4)`；nsh 没有原生菜单那条路，只有应用内这一种。下沿放不下时引擎把菜单翻到按下点上方（Kit 只往上挪；系统菜单也是往上翻的）。按下点由页面记着（`on_context_menu` 的 `event.page_position`，账号页的 `context_menu_at`），菜单只在被右键的那一行开着的时候挂上去（`account_context_menu_view.rs` 的 `page_row_menu` / `panel_row_menu`），行只管把它放进树里：锚点是根视图里的一个点、没有「锚点节点」，所以按在哪里都算点外面，按在行上也收；收起推后一帧，按在行上别处的按钮（展开钮）先按完（收起会让行脱掉包装、行里的控件整批重来，按下那一刻收，松手就落空）。行不接焦点。别把锚点换回行、或行角上的记号：行当锚点引擎算「里面」，按在行上别处不会报「点外面」（`chrome/menu_tests.rs`、账号页 `the_context_menu_opens_where_the_row_was_right_clicked` 与 `quota_popover_context_menu_targets_its_row_…`） |
| 命令菜单（点触发器自己开） | `nsh_base::menu()` + `menu_item().on_select(..)` | 页面不用管开合状态时优先用它（`rust-ui.md`） |
| 页面自己的弹窗 | `chrome::modal(card, on_close)` + `chrome::modal_card(mode)`；内容会很长的那种卡片用 `chrome::modal_fit(chrome::modal_scroll_card(mode))` | 压住整窗（nsh 的 `dialog()` 是窗口自己的层）；页面状态说了算：状态是 `Some` 才把它放进树里。Esc 有两条路，**两条都要通**：页面在 `modal()` 里报层，壳才把 Esc 派给它、也不在弹窗背后换页；页面在 `key("escape")` 里收层。nsh 的 `dialog` 自带的 Esc 绑定（`on_cancel`）在页面单独挂的夹具里轮得到，挂进壳之后先轮到的是壳的 Esc 绑定（§2.5 第 6 条）——只靠它，页面级的用例是绿的、壳里按 Esc 却关不掉。页面的 `modal()` 在弹窗开着时报 `Modal::Window`（`pages/projects/dialog_view.rs`、`host.rs`）。Kit 里整卡 `overflow_y_scroll` + `max_w(relative(0.95))` / `max_h(relative(0.94))` 的卡片（各页的确认框、表单弹窗）用 `chrome::modal_scroll_card`（卡片自己是滚动容器，高度跟内容走）套 `chrome::modal_fit`（按窗口大小给 95% × 94%）；**别**在自动高度的 `modal_card` 里再套一层 `scroll().flex_1().min_h(0)`（塌成 0，整卡只剩 2 pt），**别**在卡片上直接写 `max_w(relative(..))`（§3.1 的三条布局事实） |
| 只盖工作区面板的弹窗（Kit 的 workspace dialog：卡组页的新建卡组、分享） | `chrome::pane_veil(mode, on_close)` 套 `chrome::pane_fit(card, 高度占比)` | 遮罩铺满面板那一层（四边由 `shell::workspace::pane_layer` 定），不压工具栏和侧栏；夹具里要先套 `pane_layer`（`pages/skill_cards/dialog_view.rs` 的 `workspace_pane_modal`）。卡片按量到的遮罩封顶（宽最多铺满，高最多乘占比），遮罩还没量过的第一轮按窗口减去壳的边距估；卡片外面照 `chrome::modal` 的样子套一层接住按压的 `view().on_press(\|_\| {})`。别在卡片上写 `relative(..)`：它算的是卡片外面那层跟着卡片走的包装（§3.1） |
| 弹窗之上还要浮东西（设置弹窗开着时的通知带） | `chrome::modal_with(card, on_close, Some(above))` | nsh 的 `dialog` 盖住一切，放在它外面的浮不上去；要浮在上面的只能放进同一个 dialog、排在卡片之后。`above` 自己摆位置（坐标是整扇窗口的内容区），宿主要有面积、自己不接点击（`absolute().inset_0()` 加 `BoxNone`，`Shell::band_above`） |
| 整窗确认卡 | `dialog::Confirm` | 壳在根的最后挂一次 `dialog::layer(locale)` |
| 键盘焦点环 | `toolbar::focus_ring(view, mode)` / `keyboard_target` | 外扩描边，不占布局 |

## 4. 测试：无头引擎 + 纯逻辑单测

测试分两类：不碰界面的逻辑照原来的 `#[test]` 写（页面用 `Cx::detached(state)`）；界面的用 `nsh_testing::Headless` 驱动真引擎、不出窗。

### 4.1 夹具

```rust
#[cfg(test)]
mod tests {
    use nsh_core::prelude::*;
    use crate::{page::Cx, test_support::{self, Post, desktop}};

    #[component]
    fn Harness() -> impl IntoElement {
        let page = Cx::live(Page::default());
        // 桌面环境的根必须返回一个 window（test_support::window），内容在闭包里现搭。
        test_support::window(move || page.view(move |page, cx| view() /* … */ .into_element()))
    }

    #[test]
    fn pressing_bump_recounts() -> Result<(), String> {
        let mut app = desktop(nsh_engine::Root::of::<Harness>());   // macOS 环境、主窗大小
        app.wait_for("text:count:0")?;
        app.press("id:bump")?;
        app.wait_for("text:count:1")?;
        let bounds = app.screen().layout("id:bump")?.expect("on screen").bounds;
        assert_eq!(bounds.size.height.0, 28.0);
        Ok(())
    }
}
```

夹具在 [`test_support.rs`](../../gui/nsh/src/test_support.rs)：`desktop(root)`（macOS 环境、1286×800）、`open(root, viewport, environment)`、`window(content)`（夹具的根）、`Post<T>`（引擎线程往测试线程送只含 `Send` 数据的消息）。

**动效有两种跑法**（§7「减少动态效果」那条）：默认那次系统「减少动态效果」是关的；带 `reduced` 分支的代码（`motion::motion_enabled()` 为假才走的那几支、`motion_enabled()` 关着才画的元素）平时的用例走不到。动过它们，把全量用例在开关下再跑一遍：

```bash
SS_NSH_TEST_REDUCE_MOTION=1 cargo test -p ss-gui-nsh --locked
```

两次都该全绿（2026-12-21 各 984 条）。开关落在夹具的两处：`desktop_environment()` 把它写进引擎环境（`Environment::reduce_motion`，产品里是平台层从系统读的），`window(content)` 的闭包每轮渲染开头调 `motion::refresh()`（产品里这一下由 `Shell::sync` 做）。无头里看不出动画本身，能断言的是「某个元素在不在」——比如等译文的扫光光带 `translation-sweep-beam` 只在动效开着时画（`pages/my_skills/tests/reader.rs`）。

### 4.2 驱动

- 等：`app.wait_for("id:x")` / `wait_for_gone`。
- 点：`app.press("id:x")`（`right_click`、`hover`、`drag`、`long_press` 要桌面环境）。只打到**可按压**的视图——自己或祖先带 `on_press`；要让一行整行可点，给行一个 `on_press`。反过来不成立：test id 挂在外壳上、`on_press` 挂在里层，按外壳的 id 找不到可按的视图——id 要落在带 `on_press` 的那一层或它的子孙上。
- 系统选择器与系统弹窗在无头里由夹具答：`app.on_open_dialog(..)`、`app.on_save_dialog(..)`、`app.answer_dialog(..)`。
- 打字：`app.type_text("id:input", "a")`、`app.press_keys(&["Enter"])`。输入框不是可按视图（`press("id:input")` 报 no pressable view）；`chrome::field` 的输入框 id 是 `<字段 id>-editor`，读回用 `app.screen().input_text("id:x")?`（`Option<&str>`）。**`press_char` 不往聚焦的输入框里打字**：要证明「键盘焦点在它里面」，`press_key("q")` 之后再读 `input_text`。
- 平台的编辑快捷键（⌘V、⌘A、⌘C）无头引擎不模拟：要「剪贴板里已经贴着」的内容用 `app.set_clipboard(Some(..))` 铺底，复制出去的用 [`test_support::wait_clipboard`](../../gui/nsh/src/test_support.rs) 等；输入框里 ⌘V / ⌘A / ⌘C 的行为只能真机看（§5）。
- 拖动：`app.drag(sel, by, opts)` 是鼠标按在 `sel` 的中心、每帧 10 pt 直线挪 `by`、原地松手；`drag_and_hold` 按住不松、`drop_held` 松。鼠标的拖动滚动容器不接管（手指才会）。**`drag` 自己不发鼠标移动**：被测代码靠鼠标移动报位置的（§4.3 的按下点换算）先 `app.hover(sel)`。
- 窗：`app.window_ids()`、`app.window_state(id)`（`visible` / `focused` / `bounds`）、`app.press_window_close(id)`（关窗键）；弹出窗失焦由「点到主窗上」来造（[`shell/tests_quota.rs`](../../gui/nsh/src/shell/tests_quota.rs)）。
- 滚：`app.scroll("id:scroller", Points(100.0))` 是**每帧 10 pt 的拖动**，几千 pt 要跑很久；一步跳到位用 `app.wheel("id:scroller", point(Points(0.0), Points(n)))`（超出范围夹到头）。
- 量：`app.screen().layout("id:x") -> Result<Option<ViewLayout>>`（`bounds`、`hidden`、`clipped`）；`app.screen().texts()`、`input_text("id:x")`、`count("id:x")`。
- 选择器（`wait_for`、`layout`、`count`）只认**有面积**的元素：只有一个绝对定位孩子的容器宽高是 0，找不着；要断言的宿主自己得有面积（铺满一层，`Shell::band_above`）。藏起来的元素（`visibility:hidden`）整个从布局树里消失，`layout` 回 `None`；被窗口边裁掉一半的也算上屏，要钉「整件落在窗口里」得断言它的底边（`ViewLayout::clipped` 和 `bounds` 的下沿）。
- 报错里的 `on screen` 只列可按的 `test id` 和屏上文字，普通视图的 `test id` 不在里面。
- 键盘：`app.press_key("tab")` / `press_keys(&[..])` 发什么键都行。**Enter / Space 按的是焦点控件**（nsh-core `input.rs` 的 `presses_focused_control`）：焦点控件要接 `Press`（带 `on_press`）且不在编辑态才按得下去；焦点在输入框里时 Enter 只动输入框。
- **Tab 的停靠点**（nsh-testing `headless/keyboard.rs` 的 `tabs_to_views` + `Screen::tab_stops`）：输入框、接按压的视图（除非 `focusable(false)`）、`focusable(true)` 的视图。菜单项接按压，所以也是停靠点：菜单开着时焦点在触发器上按 Tab 就走进菜单项（引擎把弹层内容排在它的锚点后面，`chrome::dropdown`，§3.4）。2026-12-21 记在这里的「菜单项不是停靠点、Tab 走进下拉菜单走不通」是错的——当时指针点开菜单后焦点还留在原来的地方（nsh 的指针按下不动键盘焦点），Tab 是从别处出发的；现在触发器按下即得焦点（§4.3），从它出发就进得去（`chrome/menu_tests.rs`、设置页 `tab_walks_the_menu_items_and_a_pick_returns_the_focus_to_the_trigger`）。只有不接按压、只画不点的菜单项才不是停靠点。
- **Tab 每挪一步引擎自动把新焦点滚进视野**（`keyboard.rs` 的 `reveal_focus_delta`）：折叠线下的行不用先手动滚，Tab 数到它就带进工作台（设置页 `keyboard_reveals_a_mirror_below_the_fold_before_selecting_it`）。
- Tab 的站数跟着布局走，照无头引擎的停靠点序列数死（临时 `#[test]` 加环境变量探针逐站钉出来再写死进用例）；布局变了这条会红——和 Kit 的 `tabs(..)` 数步同一个脆弱度。
- 选择器必须带前缀：`id:`、`text:`、`label:`、`role:`、`view:`；正则写 `text:/name:a /`。不带前缀的裸字会被当成别的前缀报错。

### 4.3 坑（都踩过）

- **测试函数返回 `Result<(), String>`**，驱动的错误用 `?` 交出去。
- **连着打字丢了字，先查视图是不是套在别的渲染函数里**：`type_text("id:input", "abc")` 一步连打三个字都应该落下（每个字都让整页重画一轮）。丢了，多半是这个输入框所在的视图套在别的渲染函数里（§2.2 第 5 条），页面一重画它就整个重来。真机上的连续打字另核对（§5）。
- **页面内部状态在引擎线程上**：测试线程读不到页面里的 `Rc` 和 thread-local。要核对「发过什么事件」就在夹具里 `events::subscribe_shell_event` / 渲染里 `POST.send(..)`，测试线程 `Post::next(&receiver, "..")`。
- **主题切换后屏上会排着旧的画面消息**：等「主题换了之后的那一帧」用 `Post::next_matching`。
- **`run_for` 要手动时钟**：用 `wait_for` 等条件，别数帧。
- 跑测试的 shell 里**不要带 `http_proxy` / `https_proxy`**（`ss-mcp-hub` 的路由用例会假红）：

  ```sh
  cargo check --offline -p ss-gui-nsh --all-targets
  env -u http_proxy -u https_proxy -u HTTP_PROXY -u HTTPS_PROXY -u all_proxy -u ALL_PROXY \
    cargo test --offline -p ss-gui-nsh
  cargo clippy --offline -p ss-gui-nsh --all-targets
  ```

- **nsh 的任务不随句柄 drop 而取消**：`Spawned` 只有显式 `cancel` 才停。重新排程后旧任务还会醒来，让它自己发现过期——每次重排把代数加一，旧任务醒来比对代数（`notice_band.rs` 的 `epoch`；不这样做，撤销倒计时的残留任务会在「× 关闭」之后醒来，把刚排下的退场任务取消掉）。
- **任务被轮到时不在更新轮里**：这时 `notify` 或写一个信号会**同步**跑一轮更新（连渲染一起），撞上任务自己还持有的页面借用。页面的 `Cx` 入口已经包在更新轮里（§2.2 第 9 条）；不经 `Cx` 的裸信号写入没有这层保护，在任务里只改状态，`notify` 与信号写在 `cx.update` 之外（`notice_band.rs` 模块说明）。
- **一个测试一个 `Post` 静态**：`Post::open` 换掉通道的发送端。两个测试并行跑、共用一个静态，后开的会把前一个的消息截走——单独跑绿、整套跑红（`page/tests.rs` 的 `DONE` 和 `INSIDE`）。
- **「按了没反应、桥没收到」别当成夹具的限制绕开**：从壳层的原生回调（确认卡的「确定」）起的后台工作曾经就这么断过，绕开的测试把一个真机上同样会发生的缺陷盖住了。先写一条页面模型级的用例钉住（`page/tests.rs` 的 `a_task_started_outside_a_listener_belongs_to_the_page_too`），再查归谁（§2.2 第 7 条）。
- **假桥的读要「派发那一刻冻结」，写要落回共享的那一份**：`worker()` 返回的克隆里把共享快照的内容深拷贝一份当读口，自己仍持共享的 `Arc`——写（toggle、删除、复制）落在共享 `Arc` 上。只冻结 `Arc` 的话，写进了 worker 自己那份、事后补读看不见；不冻结的话，「只认最新一代」的用例就得靠竞速，时序不确定（`pages/skill_cards/fake_bridge.rs` 的 `frozen_worker`）。
- **假桥完成得太快，`Steps` 的探针永远追不上「在飞」的相位**：每步之间引擎都静下来（QUIET 100 ms），一步走完后台工作也做完了。要钉挂起中的状态（乐观 toggle 挂着、安装中），用闸门把那一笔卡住，探到相位再放行（`pages/skill_cards/tests/flows.rs` 的 `gate_first`）。
- **夹具要照壳把根上的东西挂齐**：确认卡画在壳根挂的 [`dialog::layer`](../../gui/nsh/src/dialog.rs) 里（卡的 id 是 `confirm` / `confirm-ok` / `confirm-cancel`），夹具不挂它，按确认按钮的选择器找不到；页面「没激活不读」的开关（装桥后 `defer_snapshots` 之类）也要照 `host.rs` 的 `new` 装，否则 `read_if_dirty` 的门永远不开、快照永远不来。
- **引擎线程上的 panic 不让测试当场失败**：`thread 'nsh-engine' panicked` 之后测试还在跑，败在后面一条不相干的断言上。输出里见到它先查它：`RUST_BACKTRACE=1` 跑那一条，看回溯里是谁借着页面。
- **`press` 报 `is covered: a press there reaches …`**：要按的点被别的视图盖着。多半是控件被挤出了外框，落到了旁边控件的底下（`flex` 行里撑满的输入框把清空按钮顶出了搜索框，`chrome/field.rs` 的 `toolbar_search`）：用 `layout(..)` 量两件东西的 `bounds`。
- **监听器起的东西挂在它绑定的节点名下**：行的节点被整页重画重建时，在行节点名下起的任务、建的动画值会被一并带走。要活过重画的任务和一次性动画值在无 owner 的上下文里建，随表面（窗口）活（`notice_band.rs` 的 `surface_task` / `surface_value`）。
- **`flex_1().min_h(0)` 的滚动容器要放在高度确定的列里**（`chrome::reorder::scroll_body` 这类）：放在按内容定高的地方会塌成 0 高，内容画到容器外面去。无头里只查「上屏」查不出来（被裁掉一半也算上屏），要断言底边在视口里（`gallery.rs` 的 `the_demos_fit_inside_the_window`）；真机上出过底下那排被窗口裁掉一半的事。
- **带拖动应答器的列表别套在别的渲染函数里**：嵌套区域在页面每轮重画时行节点整个重来，拖到一半应答器就没了；并排在页面入口那一层挂（`chrome/reorder/demo.rs`，无头测试 `the_gallery_demo_paints_a_reorderable_list`）。
- **带拖动应答器的行必须是行容器的直接孩子**：行框登记的是「相对父级」的框，行外面再包一层（右键菜单的包装、卡片外头的行视图）登记到的就是 `(0, 0, 卡宽, 卡高)`——所有槽位叠成一处，拖动永远落不进别人的槽位。包装层往里传，让 `draggable` 包在最外层、直接挂在 `scroll_body` / `scroll_grid_body` 的行容器上（账号页 `card::card(.., row)`）。会换行的网格用 `scroll_grid_body`：列数由页面按量到的宽度算，交给 `List::Grid` 的列数要是同一个数（`pages/accounts/content.rs`）。套在某一行的行里的清单（速览窗的组卡套着备选行）另起一个行容器：`chrome::reorder::rows_container(id)` 报自己的框、按容器记自己的页面原点，里层的行声明它当 `rows`——行容器的页面原点按容器各记一份，不然按下点拿外层容器的原点换算，落不进里层的行。引擎问「谁接这次手势」从外往里问，外层行一接里层就轮不到（Kit 里是每行各记一份、里层盖外层）：外层行的按下点落在它套着的里层行上时不接（`reorder.rs` 的 `inside_nested`）；指针没报过位置、说不准按在哪时也一律让给里层（`pages/accounts/tests/wiring.rs` 的 `quota_popover_alternates_drag_inside_their_group_and_the_primary_stays_first`）。
- **应答器事件里的 `location` 是相对按下去的那个视图的**（nsh-core `ResponderEvent`，TS 的 `locationX/Y`），不是相对挂监听的行；`page` 才是页面坐标。拖动的按下点 = `page − 累计位移 − 行容器在页面上的位置`，后者由行容器上的 `on_mouse_move`（`page_position − position`）记下（`chrome/reorder.rs` 的 `ROWS_PAGE`）。拿 `location` 当行里的位置用有两个后果：按在卡片深处、离该子视图顶部不到 34 pt 的位置，看着像落在卡片头里，「只认卡片头」被绕过；抓握点算错，浮起的瞬间卡片横跳。鼠标没报过位置（触摸屏、窗口刚出现在指针底下）时先不判，挪出 6 pt 还没有才退回近似（只对手柄是准的，§7）。
- **无头的 `app.drag` 不派发鼠标移动**：手指落在手柄正中、停一下、一帧 10 pt 挪到头、松开，全程只有触摸事件；`on_mouse_move` 只在 `app.hover(selector)` 里发（nsh-testing `headless/pointer.rs`）。所以无头里拖动的按下点总走上一条说的「近似」那一路（手柄在行顶下 2 pt，估出来的按下点差两三 pt），落点离行容器的上沿不到 3 pt 时就落到可视范围外、整次拖动作废——用例里把落点留出 8 pt 以上（`pages/settings/tests/view.rs` 的 `dragging_a_mirror_grip_reorders_and_saves` 第一次就红在这上面）。真机上指针按下前总先挪过，走的是准的那一路。
- **连按方向键调序，每一键都要等上一键的布局落地**：键盘每一键都从当前布局重新起手，上一键让位之后行还在弹簧途中，马上按下一键算的是挪位前的那一行。用例里两次按键之间等目标行真的到了新的纵坐标（`pages/accounts/tests/rail.rs` 的 `wait_row_y`）。按之前的 Tab 停靠点只数手柄（行不接按压时）；行本身可按时它也算一站。
- **回归用例先对着改坏的代码跑一遍**：钉「从卡片正文起拖不该调序」的两条用例，第一版都是空过的——旧代码确实从正文起了拖，只是松手点落在视口外，序列碰巧没变。临时把修复撤掉（整条撤、只撤一半各跑一次）确认它会红再留下（`chrome/reorder/tests.rs` 的 `a_press_deep_inside_a_header_only_card_never_starts_a_drag`、`pages/accounts/tests/wiring.rs` 的 `a_grid_drag_from_the_header_lands_at_the_end_of_a_short_last_row`）。红的时候读一眼失败信息，红在该红的那条断言上：通知带那两条用例第一次红，其实是夹具没等按钮上屏（`no pressable view matches`）、后来又是要按的按钮被通知带盖住——都是夹具的错，不是要钉的行为；夹具改对以后旧代码才红在「节点号变了」上。
- **`Steps::step` 里改了状态要 `cx.notify()`**：它经 `Cx::update` 跑，不自动重画（§2.2）。直接写 `state` 又忘了 `notify`，接着 `press` 按的还是上一帧的画面（「no pressable view matches」）。
- **量几何之前等它停下来**：弹窗、切视图后的头几帧还在入场 / 还没量完，连着几轮（`wait(16ms)` 之间）读到同一块再断言（`pages/projects/tests.rs` 的 `settled_rect`）。`layout(..)` 的 `bounds` 不含变换（缩放前的框）。
- **「在不在屏上」问 `!hidden && !clipped`，别数节点**：nsh 不裁掉滚出视口的行，它们都在布局树里、只是标了被裁；`count("id:row-999") == 0` 只在那一帧还没排到时成立（`pages/projects/tests.rs` 的 `visible`）。
- **虚拟列表滚完「还是头几行」不是夹具的限制**：行闭包要在 `dynamic` 里读下标（§3.1 的 `uniform_list` 行）。改对之后还要知道：等着回收的空格子**不从布局树里消失**——旧 test id 还在 `layout_nodes()` 里，标了 `hidden`（刚回收的那一帧还没藏，位置在屏外），`screen().count("id:row-0") == 0` 这种断言会红。判「不在屏上」用 `visible(..)`（`test_support::geom`），并且正面断言新行在视口里（`dialogs.rs` 的 `a_scrolled_picker_shows_the_row_it_lands_on`）。
- **虚拟列表行数一变，nsh 按「原来在视口最前面的那一行」的行号锚定**：项目页检索后列表 1000 → 100 行，原来在第 989 的内容成了第 89 行，列表停在底下而不是顶上。回顶的滚动要发给**列表自己**（页面装进壳时建的 `ElementRef`，`scroll_to_offset(..)` 挂在 `list(..)` 上，`pages/projects/view.rs` 的 `scroll_rail_to_top`）；发给外面的滚动容器会被锚定盖掉。句柄不能等第一次要它时再建：`ElementRef` 要等一轮重画才挂到节点上，而 `type_text` 把所有字一轮发完才重画——在处理器里现建的句柄，连着打字的头几个字符发出的滚动命令全没处去（`ProjectsHost::with` 里就建好）。检索回到顶上以后最前面那几行要再搭一轮才在，等它（`pages/projects/tests/layout.rs` 的 `a_long_rail_scrolls_and_filtering_brings_it_back_to_the_top`）。
- **按内容定高、只有上限的滚动区别带 `flex_1`**：`flex_1` 的基准是 0，放进只有 `max_h` 的容器里塌成 0 高；外面包一层只给上限也不行（那一层塌不到内容上，列表会长出面板）。`max_h` 写在滚动区自己身上（`chrome::reorder::drag_scroll(rows, id, gap).max_h(..)`，账号速览窗的分组列表），外层要撑满的才用 `scroll_body`。
- **贴底的滚动区在视口变矮时跟着底走**：上面进来一条提示把视口压矮，贴底的滚动偏移自己变大，视口还原它不回来。量「滚动位置没动」的用例滚到中间，别滚到底。
- **「不接点击」别用 `app.press(sel).is_err()` 探**：无头引擎只要求按点落得到它或它的哪个祖先耳朵上，弹窗卡片兜住了整张卡的点击，被禁用的按钮照样「按成功了」。用 `test_support::geom::takes_presses`（按下去打到的是不是它自己：`screen().press_target(sel)` 对 `screen().id(sel)`）；探不到的是空格子（屏幕模型照样说它可按）。Kit 里「点了取消弹窗不收」的那种（按钮还接点击、门在页面方法里）照旧按一下再断言状态（`dialogs.rs` 的 `a_failed_save_keeps_the_draft`）。
- **骨架屏的门按真实时间走**（`delayed_flag`：连续激活满 `APPEAR_MS` 才亮，数据到了再留 `HOLD_MS`）：`app.wait(..)` 拨的是虚拟时钟，等不来；`std::thread::sleep(APPEAR_MS + 80)` 之后 `wait_for`（`pages/skill_cards/tests/layout.rs` 的 `the_loading_skeleton_is_six_card_sized_blocks`）。
- **建了忘挂**：骨架卡的壳 `view()` 建好、里面的灰条也建好，就是没 `.child(..)` 到容器上——屏上什么都不出，用例报 `not on screen`。占位块整体不出，先数它是不是真的挂上了。
- **一条用例一个计数器**：两条用例共用一个 `static` 计数、各自开头清零，并行时一条把另一条的读数清掉——单跑绿、整套偶发红（`repo_avatar.rs` 的 `ONCE_CALLS` / `OUTSIDE_CALLS`）。
- **`visibility:hidden` 的元素在无头布局里整个消失**：`layout(..)` 回 `None`，不是 `hidden: true`；判「藏起来了」写 `layout(sel)?.is_none_or(\|l\| l.hidden)`（`shell/tests.rs` 的 `obscured`）。
- **`#[component]` 的 props 类型写成不带泛型参数的裸路径，会被当成同名的 derive 宏**：报的是 `cannot find macro`，不是类型错误。自定义的 props 类型带一个泛型参数（`Factory<T>`，§4.5）。
- **自定义 `Props` 的 `PartialEq::eq` 按身份比，别恒等**：引擎挂载时拿它判断要不要把根给的 props 换上去，恒为 `true` 的实现让根一直停在 `Props::initial()`——用例照常在跑，根那份闭包一次都没调（`Arc::ptr_eq`，§4.5）。
- **没激活的页面不在布局树里**：壳把它整个摘掉（状态、输入框里的字都留着，换回去还在），`layout(..)` 回 `None`、`wait_for_gone` 立刻成立。钉「留着状态」要换到别的页再换回来读（`shell/tests_pages.rs` 的 `inactive_pages_keep_their_state_while_hidden`）。
- **只在引擎线程上读得到的量，写成不接点击的小标签再等它**：全应用的主题是引擎线程上的信号，测试线程读不到——在夹具根上挂一个跟着它重画的小标签，等 `text:theme:dark` 换成 `text:theme:paper`。标签要有面积（给 `w` / `h`，`pointer_events(BoxNone)`）：没有角色的视图 `label` 是空的，没尺寸的绝对定位探针不排文字（`shell/tests_pages.rs` 的 `theme_probe`）。
- **交给系统的动作不真做，但有记录**：点链接、开网页在无头里不打开，`app.screen().opened_urls()` 记着 `Command::OpenUrl` 的地址（品牌标那条用例）。
- **等一段带省略号的文字别用 `shows("前缀")`**：`shows("Authorizing")` 配不上「Authorizing…」（U+2026），读它的 `label()` 整段比（`pages/my_skills/tests/sidebar_github.rs` 的 `wait_label`）。
- **页面的夹具里改了窗口大小，要等它重排**：`set_viewport` 只把请求排进去，页面自己不会重画。接着让页面重画一轮（`steps.step(.., |_, cx| cx.notify())`），再用 `app.wait_until(.., |screen| ..)` 读屏等顶栏的宽读回新宽度；只 `wait(16ms)` 再 `layout(..)`，读到的还是旧画面（`pages/marketplace/tests/view.rs` 的 `the_page_bar_records_its_height_when_it_wraps`）。
- **写死的词条键要在册**：`t` / `mt` / `ms` / `st` 查不到就把键名原样画到屏上，页面画得再对也看不出来（账号页一次查出 13 处）。`i18n::keys_test`（`i18n_keys_test.rs`）扫源码钉着这条：查词调用的第二个参数是字面量时，它必须在某张词表里有一行。键是拼出来的它管不到——那种写法要在这条用例之外读 `label()` 核对。
- **顶栏会折行的页面自己量高**：不经 `toolbar::page_bar` 的顶栏（账号页、市场页）在根上挂 `on_layout`，量到多高写进页面的 `bar_height`（变了才 `notify`），壳的通知带和浮层才贴着折行后的下沿；`window_drag(true)` 与右上角窗口按钮的让位（`page_bar_right_inset`）也要自己写（`pages/accounts/view.rs` 的 `acct-top-drag`、`pages/marketplace/view/toolbar.rs` 的 `page_bar`）。
- **`nsh_base::popover()` 的「里面」只认它自己 trigger 槽的根**：弹层挂在触发器**旁边**（不包住它）的时候，按触发器先报「点外面」、紧接着页面自己的开关又把菜单翻开——看着像「按不动」，其实是关、开各走了一回。要弹层和触发器各管各的，用引擎的 `overlay().anchor_content(&句柄)`：句柄挂在包住触发器的那层上，没有 trigger 槽时锚点那一支就算「里面」（nsh-core `overlay` 的 `outside_node`）。trigger 槽也不是白用的：组件每轮重画，槽里的触发器每开一次整个重来，节点身份和键盘焦点都保不住（`chrome/mod.rs` 的 `menu_at`，§3.4）。
- **指针按下不挪键盘焦点**：引擎的约定（应答器里没有焦点这回事，`ElementRef::focus` 的说明也写着「指针的按下把键盘焦点留在原地」）。Kit 的按钮按下即得焦点（gpui-base `Button` 默认 `focusable`），所以 Kit 用例里「点一下某个钮、再 Tab」的次序在 nsh 里 Tab 从原来有焦点的那个地方起步，没走到想按的控件。只有下拉的触发器在 `menu_at` 里照 Kit 接了焦点（§3.4）；别的控件写这类用例，从窗口头 Tab 过去，或者用把焦点交出来的入口（⌘F、`/`）。
- **别拿 `on_scroll` 报来的尺寸当滚动的闸门**：程序滚动（`ElementRef::scroll_to`）由滚动容器自己收在范围里；先等 `on_scroll` 报了内容高再放行，整套并行跑时事件晚到一步，滚不动（单独跑绿）。偏移照 nsh 的记法：0 在顶上、往下滚是正数（Kit 的 `ScrollHandle` 是负数）（`chrome/reorder.rs` 的 `scroll_with`）。
- **拖动进行到哪一步，测试线程读不到**：`chrome::reorder` 的状态在引擎线程的 thread-local 里，测试线程读到的是 `None`。屏上看得到的只有落位线 `id:drag-hint`（只在跟手那一段出现）；`drag_and_hold` + `drop_held` 把按下和松手分开，「按住的时候按 Esc」这类用例靠它们钉（`chrome/reorder/tests.rs` 的 `escape_while_dragging_cancels_and_the_later_release_commits_nothing`）。`rect(..)` 读的是布局框、不含变换，被拖的行浮起跟手的位置量不到。
- **`press` 报 `matches N pressable views`：同一个 id 画了两遍**，不是夹具的问题。两份都接事件，一次操作两条路都走。账号速览窗的右键菜单曾经在面板里又画了一份（Kit 的速览窗菜单开在按下点），这个报错把它翻了出来（`pages/accounts/tests/view.rs` 的 `quota_popover_notice_strip_follows_the_restart_strip`）。
- **夹具里的名字要和页面对得上**：技能页的 agent 筛选条按**显示名**对卡片 `agent_links`（照 Kit 的 `skill_in_scope`）。`AgentProfileRecord { id, display_name }` 里 `display_name: format!("Agent {id}")` 配不上链接里的名字，筛选条点了像没反应——先拿一条「不筛的时候两张卡都在」垫底，再逐枚点（`pages/my_skills/tests/toolbar.rs` 的 `the_agent_filter_strip_narrows_the_cards_on_press`）。
- **拖动滚动的位移别钉成恰好多少**：`app.drag` 走多少由引擎每一帧走掉的步数定，慢的引擎上会少一步。账号页「拖着正文滚面板」那条在 macOS 上每回都是 68 pt，在 linux/amd64 容器里单跑必现 58.29 pt（少的 9.71 恰好是 68 的七分之一），先后三台机器各自全绿、谁也没见过它红。钉的是「滚了、组没挪位」就写区间（`pages/accounts/tests/wiring.rs` 的 `dragging_the_quota_body_scrolls_the_panel_without_moving_groups`），要么用相对量（滚过一格、到底、没动）。2026-12-22 实测。
- **`screen().view_style(selector)` 读的是选择器落到的那一个视图自己的样式，颜色是打包好的 `0xRRGGBBAA`**：和主题色比要先 `nsh_core::Rgba::from(hsla).to_packed().0`；外头包了一层只定大小位置的容器时，test id 要打在带样式的那一层上，打在外壳上读到的是全零的边框。投影在公开的 `ViewStyle` 里读不到（`shell/tests_pages.rs` 的 `the_open_settings_dialog_follows_a_theme_change`）。主题色是引擎线程上的信号，测试线程读不到，比对用的期望值按枚举算（`Token::X.color(ThemeMode::Paper)`），别去读信号。
- Kit 的 `#[gpui_kit::test]` 用例（`TestAppContext`、`cx.open_window`、`w.find(..)`）整套不适用：按上面的夹具重写；只量得到几何的断言改成 `layout(..)`，量不到的（投影、原生控件观感、输入法）改到真机画廊核对（§5）。

### 4.4 测一整页：`Steps`

页面状态在引擎线程上（`Rc`、`RefCell`、thread-local），测试线程读不到。测一整页时夹具的根组件带着一个 [`Steps`](../../gui/nsh/src/test_support.rs)（`WithSteps` 是它过 `Props` 的壳），在组件体里挂到页面上；此后测试线程每走一步，排着的步骤就在页面上跑一遍。点击、打字、等屏上的东西照常走无头驱动（§4.2）。样子照 [`pages/projects/tests.rs`](../../gui/nsh/src/pages/projects/tests.rs)：

```rust
#[component]
fn Harness(props: WithSteps<ProjectsPage>) -> impl IntoElement {
    let steps = props.0;
    let page = Cx::live(ProjectsPage::default());
    steps.listen(&page);                      // 此后测试线程每送一次宿主事件，排着的步骤各在页面上跑一遍
    let host = ProjectsHost::with(page);      // 页面交给壳的那一面：单测装假桥（ProjectsHost::with）
    test_support::window(move || {
        view().flex().flex_col().size_full().child(host.view()).child(host.layer_view()).into_element()
    })
}
fn open(steps: &Arc<Steps<ProjectsPage>>) -> Headless {
    test_support::desktop(Root::new::<Harness>(move || WithSteps(steps.clone())))
}

// 测试里：
let (steps, mut app) = opened()?;                                   // 装假桥、激活页面、等注册表读回来
app.press("id:switch-codex")?;                                      // 点击走无头驱动
steps.step(&mut app, |page, _cx| assert!(page.state().dirty));      // 读页面里的字段（`&mut P` 和句柄都交给它）
steps.until(&mut app, "the copy probe finished", |page| {           // 等后台任务回来
    (!page.state().copy_loading).then_some(())
});
```

- `steps.step(&mut app, |page, cx| ..)` 返回步骤的返回值（要 `Send`）；断言写在步骤里也行——在引擎线程上炸了，`step` 带着原文失败。`steps.until(.., what, |page| ready.then_some(..))` 反复走一步直到条件成立（最多 5 秒）。
- 不用定时器轮询：无头驱动每一步都要等引擎静下来（QUIET 100 ms），轮询会把每条用例拖慢几十倍。
- 步骤只抓 `Send` 的东西：假桥的闸门、记调用的日志。后台工作由页面的假桥顶上——`ProjectsBridge` 的测试实现（`pages/projects/fake_bridge.rs`），每次读可以由闸门卡住、按测试的节奏放行；它在 worker 上做的每一步都断言没落回页面的线程。
- 流程（后台任务的来回、页面里留下的编辑）写进 `tests/flows.rs`，画出来的东西（骨架、列表、详情、弹窗、Esc）写进 `tests/view.rs`；不碰界面的单测留在各自的文件里。

### 4.5 测壳带着真页面

壳自己的用例（`shell/tests.rs`）拿假页面钉壳的规矩（页面常驻而壳重画不带着重画页面、按键路由、弹窗层的排布）。跨页的流程——换到别的页再回来留着什么、侧栏里归某一页的那一块、一页的弹窗盖住侧栏、Esc 先关谁——要壳带着真页面跑，样子照 [`shell/tests_pages.rs`](../../gui/nsh/src/shell/tests_pages.rs)：

- **页面表经 props 送进根组件**：`SlotsHarness` 在组件体里 `build(prefs, pages)` 建 `Cx<Shell>`、`Shell::wire` 接上引擎，树照 `mount` 同款挂、外面再包一层 `size_full`。props 类型是自定义的 `Factory<T>`（一扇在引擎线程上造页面表的闭包）：`Clone` 克隆 `Arc`，`PartialEq` 按 `Arc::ptr_eq` 比（§4.3），`Props::initial()` 给 [`pages::test_hosts()`](../../gui/nsh/src/pages/mod.rs)。
- **各页给壳的夹具是它 `tests.rs` 里的 `fake_host()`**：不装桥、带着固定内容的一页（没有后台读数来冲掉它），产品入口装的跨页订阅照装——壳里的用例要经事件走到这一页。要装假桥的另给 `fake_host_with_..`（`pages/my_skills/tests.rs` 的 `fake_host_with_github`）。
- **换某一页的夹具**：`open_arranged(|pages| replace(pages, PageId::Accounts, accounts::tests::fake_host_with_agents(30)))`；`arrange` 在引擎线程上调，要 `Send + Sync`。
- **页面内部的状态读不到**（`Steps` 抓的是一页，这里页面是壳建的）：断言屏上的东西，或者读桥的记录（`Recording` 的调用日志留在测试线程上）。钉状态的用例回到各页自己的 `tests/`。
- **换页**：`enter(&mut app, "nav-projects", "projects")` 按侧栏导航、等那一页的容器上屏；`id:page-container-<页面>` 是壳给每页的容器。
- **被弹窗盖住**：`covered(&mut app, sel)` 就是 `press(sel)` 报错。这是 `takes_presses` 不适用的场合——屏幕模型只问「按压落到它自己没有」，不问上面有没有东西盖着；无头驱动的 `press` 和真手指一样落在画在上面的那一层。
- **小窗口**：壳的窗口开了之后 `app.set_viewport(Size::new(Points(960.0), Points(600.0)))?`。
- **托盘、速览窗、再次启动的回调经「产品入口那一个」找壳**（`shell::shell()`）：它们手上没有壳。产品入口由 `mount` 登记；夹具不跑 `mount`（那会装真桥、读真的数据目录），要 `shell::adopt(shell)` 自己登记，否则这些回调静默落空（`shell/tests_quota.rs` 的 `build`）。

## 5. 只能上真机看的东西

无头测试量得出几何，量不出原生输入框的观感、投影和输入法。调试构建里带一个画廊：

```sh
SKILLSTAR_DATA_DIR=/tmp/skillstar-nsh SKILLSTAR_GUI_GALLERY=1 \
  cargo run -p ss-gui-nsh --example desktop
# 要用电脑操作接口（computer-use）读无障碍树、在窗口里按、打字：先把可执行文件拼进一个临时的 .app 包再起。
# 接口只肯绑定有 bundle id 的应用，cargo run 出来的裸可执行文件绑不上。
APP=/tmp/ss-nsh-gallery.app; mkdir -p "$APP/Contents/MacOS"
cp "$PWD/target/debug/examples/desktop" "$APP/Contents/MacOS/desktop"   # 真拷贝：软链的话进程的可执行路径落在包外，LaunchServices 认不出 bundle id
codesign --force -s - "$APP"; /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$APP"
# 自己写一份 Contents/Info.plist：CFBundleExecutable=desktop、CFBundleIdentifier 随便一个。
SKILLSTAR_DATA_DIR=/tmp/skillstar-nsh SKILLSTAR_GUI_GALLERY=1 "$APP/Contents/MacOS/desktop"
# 调试构建里带一个口子：SKILLSTAR_GUI_AT=x,y 把主窗 / 画廊窗开在这个屏幕坐标上（主屏左上角起算、y 向下，
# 同 nsh 的 WindowPosition::At）。副屏空着的时候把窗摆过去，不压主屏上别人正在用的窗口。
```

- 数据目录指向临时目录，和正在运行的 SkillStar 互不相干（单实例锁也在那个目录下）。要看产品入口带着真实数据的样子（§5 第 19 条），把 `~/.skillstar` **拷贝**一份指向过去，同时让这一个实例出不了网：它的 `config/proxy.json` 指向本机一个只收不应的黑洞端口，再给进程 `http_proxy` / `https_proxy` / `all_proxy` 同一个地址——远程 HTTP 都走 `ss_core::infra::http_client`，这样令牌保活、额度刷新、翻译、市场刷新都只会报失败，不会真拿凭据去换令牌；`HOME` 和 `SKILLSTAR_TOOL_SYNC_HOME` 另指一个临时目录。看完把那份数据拷贝删掉（账号、密钥都在里面）。要看很长账号名、读不出读数这类夹具才有的形状，照一条真记录的样子另写一份 `secrets/accounts/records/<uuid>.json`（加密的两栏留空、`requiresReauth: true`），再把索引 `secrets/accounts/accounts.json` 删掉让它重建；直接改索引不行——字段不全它就判索引读不出来，转头从记录重建，改动白做。 断网更彻底的做法是 2026-12-22 下午用的：整个进程套在 `/usr/bin/sandbox-exec -f <profile>` 里起，profile 只有「其余放行、拒收发网络」四行（`(version 1)`、`(allow default)`、`(deny network-outbound (remote ip "*:*"))`、`(deny network-inbound (local ip "*:*"))`）——不依赖「远程 HTTP 都走 `ss_core::infra::http_client`」这一句，哪个模块自己发了请求也出不去。日志里各家的额度读取、令牌保活都报 `provider temporarily unavailable` 是对的（读数停在拷贝那一刻的快照上）；令牌换不了，也就不会写回钥匙串。
- 加 `SKILLSTAR_GUI_BACKGROUND=1`：不激活应用、不抢键盘焦点。这时**从 `LSUIElement=true` 的那个包起**：后台模式下应用的激活策略是「禁止」，普通包里声明的窗口在 macOS 27.2 上不出屏（画廊窗因为是 `LSUIElement` 包照常出），日志里什么也不报。要核对 Dock、托盘和激活策略，得从普通包正常起（会激活、抢焦点，只在没人用机器时做）。普通包加后台模式也能起：窗口照常出屏（排在别的窗口后面），适合有人在用机器时做不抢焦点的核对（下面「电脑操作接口」那一条）。**后台模式的实例在引擎看来一直在前台**：macOS 平台层把后台键窗也算作 `is_key`，`focused` 恒为真。靠「主窗不在前台就停」收住的任务（星空，§2.5 第 7 条）在这种实例里照走，「停住」和「不在前台时的占用」只能在普通包正常起的实例上量。
- 电脑操作接口（computer-use）对这种实例能做什么，2026-12-22 实测：**附属进程**（`LSUIElement` 包，或后台模式的实例）按 pid 绑定后只读得到无障碍树、按得动带动作的元素，指针和键盘一律被拒，接口自带的截图也拿不到 nsh 窗口的像素，`listApps()` 里也找不到它。**普通包 + 后台模式**起的实例可以按元素下标发按压（`click(index, { strategy: "event" })`，左右键都行）、`setValue`、`typeText`，都不动真的指针、不抢焦点，窗口被别的窗口盖着也照常；键盘快捷键（`pressKey`）要应用在最前面才肯发；`scroll` 发出去窗口不滚、事件去了哪里不知道，有人在用机器时别用；拖动（`drag`）走前台那一路，同样只在没人用时做。下拉菜单、右键菜单这些应用内菜单的**行不在无障碍树里**，只能按触发器、看截图。按元素下标按下去的点是这个元素的中心，被盖住的元素（比如弹窗遮罩）按不到。**绑定主窗时带上窗口号**（`getApp({ pid, window_id })`）：壳还养着一扇藏着不出的速览窗，不带窗口号时观察范围会落到它上面（`elements()` 回空、按压落不到主窗）。接口的 `list_windows` 这类输出里带着各窗口的文字预览，真实账号的邮箱就在里面——别原样打印，也别贴进记录。
- 画廊在 [`gallery.rs`](../../gui/nsh/src/gallery.rs)（`#[cfg(debug_assertions)]`），跟着 `chrome/` 长：新搬一件跨页控件就往里摆一件，并给它留一条无头测试（`the_gallery_paints_every_control`）；演示件一栏和页面视图并排挂在入口那一层（带触摸应答器的不能嵌进页面的渲染函数）。**动效也往里摆**：页面里的加载动效（占位骨架）比连拍的间隔还快就过去了，限速的网络又造不出来，摆在画廊里才拍得到——2026-12-22 补了占位骨架和等译文的扫光图标两件。无头里只验得出在不在，动起来的样子对那一块按屏幕区域连拍再逐帧算：一帧 60–130 ms，骨架每秒 20 帧、光带每秒 30 帧都分辨得出；深色下骨架的条比卡片底还暗，量条的亮度而不是整张卡的。
- 截图：`screencapture -x -o -l<窗口号> <文件>` 按窗口号截 nsh 的窗口在 macOS 27.2 上是好的（画的是当下那一帧，窗口被盖着也行；早先在这台机器上报过 `could not create image from window`，2026-12-22 用 nsh 0.10.1 再试是好的），窗口号用 `CGWindowListCopyWindowInfo` 按 pid 查（没上屏的窗也在 `.optionAll` 里）；`-R<x,y,w,h>`（四个数写成逗号隔开的**一个**参数）按屏幕上的一块截，窗口得在最前面；`-D 2` 截第二块屏。电脑操作接口自带的截图对 nsh 窗口拿不到像素。**连拍几张（起后 1 秒、3 秒、8 秒）再下结论**：只看起后一秒那一张，分不清画的是新进程的内容还是上一帧。看动效的中间帧就按窗口号能拍多快拍多快（这台机器上一帧 150–180 ms），帧的时刻记文件时间；点击是从另一个进程发的、一轮要 5–10 秒才到，连拍得开到十几秒再点。别用「逐帧差值」找变化（被盖住的窗口里星空照走，差值满屏都是），拼成对照图看。**按窗口号截的图不带背景虚化**：遮罩后面的字清清楚楚。要判断遮罩的虚化、浮层的投影这些靠背后像素的东西，用 `-R` 按屏幕上的一块截（窗口得没被盖着），窗口里的点换算到截图像素是「（窗口在截取区域里的偏移 + 窗口内坐标）× 屏幕缩放」。
- **前台核对先过一道岗，四样都读了再动**（要应用在最前面的那些：键盘快捷键、`pressKey`、`drag`、点 Dock 与红绿灯）。都是只读的：① 空闲秒数 `ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {print int($NF/1000000000); exit}'`；② 前台应用 `lsappinfo info -only name "$(lsappinfo front)"`；③ 在跑的自动化 `ps -axo pid,lstart,command | /usr/bin/grep -E 'SkyComputerUseClient|Computer Use|Chrome for Testing|cua-driver'`；④ 屏上的窗口（`CGWindowListCopyWindowInfo` 的 `.optionOnScreenOnly`）跟要摆过去的矩形有没有重叠。空闲秒数很小、前台是别的应用在干活、有自动化进程、矩形压着别人的窗口——任何一条成立就等，隔一阵再看。**自己发出去的那一下会把空闲秒数清零**：按过键、拖过之后这个数只说明「刚才有人动过」，说明不了是谁；岗要在每一段操作之前过，不是过一次管一整轮。`ioreg` 的 `HIDIdleTime` 本来就只说明人有没有碰键鼠，别的 agent 会话的电脑操作（computer-use）和带界面的浏览器自动化照样在屏幕上干活。2026-12-22 下午那一轮做到一半，岗上报了别的会话在用屏幕，就收了：杀掉实例、删掉数据拷贝，余下的挪到下一次。
- **别把带真实账号的界面截进记录、写进剪贴板**：账号页的截图只在「隐藏邮箱与名称」开着的时候出；`list_windows` / `get_app_state` / `elements()` 的原始输出里有邮箱，看之前先把 `@` 前后的字打掉。2026-12-22 下午有一张账号页的截图没先开这个开关就出了（画面里是两个真实邮箱）——只留在当天的会话里，没进任何文档；之后凡是账号页在画面里，先开开关再拍。剪贴板同理：别在带真实数据的实例里按 ⌘C / ⌘V、别点「复制账号标识」，也别在真实账号的行上点「切换」「删除」。

上真机要核对的几件事（搬页面时逐项过）：

1. 输入框：原生 `NSTextField` / `NSTextView` 画在画布上，外观来自样式；边框、底色、占位颜色、字号都要看一眼。
2. 连续打字不丢焦点、不丢字（每次 `on_change` 都整页重画）；中文输入法组字不被重画打断（nsh 的实现：组字途中的值等组字结束才落地）。
3. 点输入框外面会不会让它失焦（Kit 里失焦会落定；nsh 的 macOS 实现是原生控件的失焦语义）——页面的落定时机按实测定。
4. 投影、遮罩虚化、浮层层级（无头引擎不画这些）。
5. 窗口拖动区里的输入框和按钮照常响应。
6. 拖动手感（抓握、浮起跟手、让位、弹簧落位）——无头驱动只量得出调序的结果。 **2026-12-22 前台**：按在账号卡标题上起拖、拖过几行、松手，顺序提交是对的，跟手也对；看出的是落位那一下的毛病（第 31 条），修了之后的手感还要再拖一次。
7. 星空：主窗大小下每帧重录几百个圆、每秒 20 帧，看 CPU 占用；浅色主题、主窗不在前台时任务停住。
8. 托盘：菜单栏图标的模样（模板图跟着菜单栏文字色）、菜单的词条、主键点图标、全局快捷键 `alt+shift+q` 被别的应用占了时的退路。
9. Dock 图标：开着后台运行关主窗，图标收走、⌘Tab 不列；从托盘带回主窗，图标放回。「Dock 图标」开关关着时从头就不进 Dock。 **2026-12-22 前台查出差错**：关主窗之后该跟着做的那一下没做（图标没收走、应用也没藏），日志里是 `Dock icon: the app can only hide on the main thread` / `the activation policy can only change on the main thread`——藏应用、切激活策略跑在引擎线程上（§2.5 第 8 条）。已经改成挪到主线程；挪过去这一跳无头里验不了，改后还没在真机上再看。**启动时图标格就该是品牌图**（裸可执行文件不该是通用 exec 图）：2026-12-27 查出 `./dev.sh` 起来是 exec 图——设图标排在 nsh `run_app` 切激活策略之前，新建的格子不取它（[errors.md](../errors.md) 2026-12-27）；已改成排到主队列，真机上核对过。
10. 通知带在设置弹窗之上的层叠：位置和工作区里那一份一样，按钮点得动，点弹窗的遮罩照常关弹窗。
11. 拖动的抓握点：按在卡片头靠右处（标题上）起拖，浮起的瞬间卡片不横跳；按在卡片正文上不起拖（鼠标路径；触摸屏上按正文靠近其顶部的位置会起拖，是已知的近似，§4.3）。
12. 输入框里的平台编辑快捷键（⌘V、⌘A、⌘C）；⌘F、设置弹窗里的 `/`、导入弹窗一开，键盘就在输入框里。 **2026-12-22 前台**：⌘A、⌘F、设置弹窗里的 `/` 都落到输入框里；键盘在输入框里的时候按 Esc 收弹窗。⌘C / ⌘V 没按——会把真实账号的标识写进用户的剪贴板。
13. 托盘额度速览窗：贴着菜单栏图标的落位、点主窗失焦收起、Esc 与关窗键（⌘W）都收、图标被系统收进折叠区（macOS 27 的菜单栏）时的落位。菜单栏上的状态项电脑操作接口够不着，所以调试构建带着 Kit 壳同一个调试口：`SKILLSTAR_UI_PAGE=quota_popover`，启动后主窗画过第一帧速览窗自己开出来（落位同全局快捷键：主屏右上角；额度入口关着时什么都不做）。实现是 [`shell/quota.rs`](../../gui/nsh/src/shell/quota.rs) 的 `open_quota_window_at_start`，`shell::mount` 在调试构建里按环境变量调它；无头用例两条在 `shell/tests_quota.rs`。 **2026-12-22 前台**：⌘⇧U 开得出，贴着菜单栏图标，面板 340×468 pt；Esc 与失焦收起没核。**⌘W 收不了**——应用菜单的「关闭窗口」是平台 `Close` 角色，对没有关闭按钮的弹出窗什么都不做，已改成壳自己处理（§2.5 第 10 条 ⑤），改后还要再看一眼。
14. 技能导入停到后台还在跑时按 ⌘Q（或装更新重启）：先出「中断进行中的任务」确认卡，确认后导入收掉、应用退出；取消确认卡的话导入还在。无头只钉到宿主把这件活报成任务、确认后收掉导入（`pages/my_skills/tests/import_publish.rs` 的 `a_parked_import_is_a_cancellable_job_for_the_shell`），确认卡到真退的这一段只有真机看得出。
15. 授权登录进行中退出（⌘Q）：添加弹窗收掉、登录取消（为它起的官方 CLI 子进程跟着退，不留到应用外面）。
16. 一条提示出现 / 消失时，排在它后面的不动（§2.2 第 4 条那一类修复的真机观感）：账号页滚到中间，让一条刷新失败的错误条出现（或勾一张卡让多选条出现）再收走，列表的滚动位置不变；导入弹窗里勾上带审计结果的技能，技能列表不回顶，正在筛选框里打的字不断；通知带着的时候换一条带「撤销」的，键盘停在「关闭」上的焦点不跳到「撤销」上。无头只钉到节点号不变，真机看的是滚动位置、焦点和输入法合成的实际表现。
17. 项目页的列表（虚拟列表）滚到中间再检索：回到顶上，最前面那几行当场就在；长列表滚动流畅。
18. 托盘额度速览窗里分组多时，分组列表在面板里滚（有高度上限），不长出面板；刷新失败的反馈条进来再收走，列表的滚动位置不变。 **2026-12-22 前台**：五个分组在封顶的滚动区里，面板不长出（340×468 pt）。反馈条进来时底栏被挤出面板是另一个毛病，见第 20 条。
19. 产品入口起来后的第一帧：账号页的智能体名册不是空的（侧栏有智能体、账号卡按偏好排）——页面夹具都走 `with(page)`，`new()` 里少了东西无头用例看不出（§2.4）。
20. 托盘速览窗顶栏的「分享长截图」：按钮转一下，弹「不支持」的提示条，提示条到时自己走，速览窗不被钉住（§7 的降级；真机上确认用户看到的是一句话而不是一个转不完的圈）。 **2026-12-22 前台查出差错**：说明条出来了，但画的是出错那一套、永远不走（连拍 14 秒，从按下去那一下起到收尾一直是带着条的那一态），列表也不给它让位。已改：说明条用 Accent 色 + `info` 图标、2.6 秒后自己收（Kit 里到时自己收是有的，画成出错也是 Kit 的样子——「说明」这一种色调是 nsh 多出来的，要不要和 Kit 一致由用户定；复制账号标识的那条原先也永远不走，改成和 Kit 一样到时自己收），列表让位、底栏不动（`pages/accounts/tests/flows.rs` 的 `popover_notices_explain_and_clear_themselves`、`tests/view.rs` 的 `a_feedback_strip_shrinks_the_full_popover_list_and_keeps_the_footer_in`）；改后的样子还要再看一眼。
21. 账号卡标题过长时中间省略：首尾各留一半、不拆组合字符（`EllipsizeMode::Middle` 在 macOS 文本引擎上的实际切法无头引擎看不出）；网格卡头部图标与账号名间距 5 pt。
22. 额度读数的等宽数字：倒计时牌一位一位变的时候数字不左右晃（`tabular_nums` 在 macOS 文本引擎上生不生效）。
23. 技能阅读器的译文行：换渐变底、点线、划线、波浪线几种样式，看真机上的画法；样式菜单里的样本。
24. 动效（无头里只验得出元素在不在，§4.1）：设置页存储、MCP 调用页、卡组页和市场页的占位骨架明暗脉动（2 秒一轮）；阅读器「翻译中」的骨架条呼吸（1.2 秒一轮）；等译文时翻译图标上的光带每秒从左到右扫一次（阅读器、详情抽屉、市场详情三处），译文到了光带停、页面重画时光带不跳回开头；MCP 多选胶囊出现时从下方 14 pt 淡入升起，多选取消再选会重播；回顶按钮出现时同样入场。然后在「系统设置 → 辅助功能 → 显示器」里打开「减少动态效果」再来一遍：以上全部静止、过渡直接到位（侧栏高亮框、设置里的分段胶囊、弹窗遮罩后的星空），光带不画、骨架不闪、扫光的图标只剩压暗的字形；关掉开关后恢复。Windows 与 Linux 的平台层不读这个开关，那两个系统上不做这一项。

25. 速览窗顶栏的「需关注」胶囊点下去，主窗里那张卡落位：网格 / 列表 / 紧凑三种视图都滚进视口，落位那一下不闪、落完不再跳；同一张卡连点两次照旧落；先检索再点，胶囊指的那张卡不在结果里时不乱滚（无头只量得出落位后的纵坐标，`pages/accounts/tests/layout.rs`）。 **2026-12-22 前台**：胶囊点下去主窗被带到前面，那张卡落在视口里（只看了落完的样子，落位的中间帧没拍）；先检索再点的那一半没做。
26. 侧栏的 agent 栏：图标 + 名称 + 账号数的整行，选中框滑到当前行，收起只剩图标（名称进悬停气泡）；抓手柄拖动调序时选中框跟着被拖的行走、松手弹回；Tab 到手柄按 ⌥↑ / ⌥↓ 调序。滑动框靠位移，无头引擎的布局读不到位移，只钉了槽位的算法。
27. 同一屏上几个行容器时的拖动：账号列表里把一张卡拖到侧栏 agent 栏的高度以下照样落得下；页内速览面板开着时主窗列表的拖动和面板里的拖动互不干扰；设置页加速源的抓手柄拖动调序并保存。
28. 右键菜单的落点（§3.4 的 `chrome::point_menu_at`，2026-12-22 改到和 Kit 一致）：在账号行的中间按右键，菜单的左上角落在指针尖上；贴着窗底右键时菜单翻到指针上方（Kit 的应用内菜单只往上挪，系统菜单也是往上翻的）；贴着右沿时菜单往左收、离窗沿 4；按在行上别处（展开钮、切换钮）菜单收掉、那一下照常按得到；托盘速览窗里右键分组和备选行同理。无头量得出落点和收起（`chrome/menu_tests.rs`、账号页 `the_context_menu_opens_where_the_row_was_right_clicked`），指针尖和菜单角的观感、翻上去时压不压住指针要看真机。
29. 会滑的两样东西换了选中项之后真的在动：设置弹窗左侧的选中框滑到当前分区那一行（`pages::settings::view::nav`，槽位在 `sections::nav_box_offset`），设置里文字滑块的胶囊滑到选中的槽位（`view::controls::text_slider`）。两处在 Kit 里都是 `motion::Glide`，搬的时候漏成了不动的——框钉在第一行、胶囊直接落位——Kit 的用例只钉初始位置，无头引擎又读不到位移，2026-12-22 上真机才看出来。以后凡是 Kit 里带 `Glide` 或 `with_animation` 的元素，搬完都要在真机上换一次选中项看它动不动。
30. 设置弹窗开着的时候换主题：卡片的底色、细边、投影和右上角的关闭按钮当场换成新主题那一套，不用关掉重开。设置弹窗只在开合时重建、开着的时候不重画，里面读一次就写死颜色的话，换了主题还停在旧的上。2026-12-22 真机上查出过：弹窗里切到浅色，关闭按钮和卡片四周还是深色那一套，关掉重开才对。改法见 §2.5 第 2 条，钉住的是 `shell/tests_pages.rs` 的 `the_open_settings_dialog_follows_a_theme_change`（`view_style` 读关闭按钮的底色和边框色，§4.3）。
31. 松手落位那一下被拖的行不跳。2026-12-22 前台拖账号卡看出来：顺序对了，被拖的那张卡落位时先跳开一截、再滑回槽位（拖动中跟手是对的，错的只有顺序提交之后的那一帧）。根因是拖动状态里的「行框登记册」：顺序刚提交、新布局还没量的那一帧，册子里还是按旧顺序排的框，渲染时拿旧框加新顺序的位移。修法见 §7「拖动调序」（那一帧按新顺序重排出来的框算，`Motion::relaid_of`），钉住的是 [`chrome/reorder/tests.rs`](../../gui/nsh/src/chrome/reorder/tests.rs) 的 `the_dragged_row_lifts_beside_the_hand_from_its_real_frame`、`rows_glide_from_where_they_were_released_to_their_new_slots`，和 [`pages/accounts/tests/wiring.rs`](../../gui/nsh/src/pages/accounts/tests/wiring.rs) 里落在账号列表上的两条（`a_wide_list_row_lifts_beside_the_hand_not_a_half_width_further`、`a_grid_row_glide_starts_from_frames_that_match_the_measured_layout`）。修了之后还要在真机上再拖一次。
32. Antigravity 的智能体图标（唯一用了滤镜和遮罩的一张，§5 日志表）：账号页、侧栏 agent 栏、MCP 页里画出来带着光晕，和 Kit 的一个样；启动日志里不再有 `svg: a filter is not drawn` / `a mask is not drawn`。2026-12-22 下午改成走栅格化的 PNG（`assets/agents/antigravity.png`），无头里只钉了尺寸和路由，画出来的样子还没在真机上看过。

2026-12-20 在真机画廊里核对过的：输入框的观感和占位、连打三个字不丢、中文直接输入、多行换行、密钥打码、清空按钮、动作按钮、通知带（钉住、带撤销、到时自己走）、真鼠标拖着调序；系统自动更正关掉之后打字原样落下。当时还没核对：输入法组字（上面第 1 条的后半）、提示条、下拉菜单，和壳本身（第 6–10 条、第 11–28 条）——到 2026-12-22 的进度见下一段。

2026-12-22 在产品入口上核对过的（隔离实例带着真实数据的拷贝、断网，做法见本节开头）：第 4 条（遮罩的虚化和弹窗的投影：按屏幕区域截的图里，弹窗四周的字是虚的、卡片带投影，浅色、深色各看了一张；压暗的深浅另见下一段），第 7 条（1286×800、深色主题下星空占一个核的一成半到两成；切到浅色停住，0.3–0.8%、连拍两帧逐像素相同。后一半「主窗不在前台就停」后台实例上量不了——见本节开头「后台模式」那一条——下午在前台实例上对了：托盘速览窗开着、主窗不是键窗的时候，主窗连拍两帧逐像素相同），第 10 条，第 12 条（⌘A、⌘F、设置弹窗里的 `/`；键盘在输入框里的时候按 Esc 收弹窗。⌘C / ⌘V 没按——会把真实账号的标识写进用户的剪贴板），第 16 条里不滚动的那一半，第 19 条，第 21 条（网格卡头部图标与账号名间距 5 pt；很长的账号名首尾各留一半、中间省略，在 macOS 的文本引擎上切在字符边界上），第 22 条（倒计时牌跳分钟时别的字形一格没动），第 24 条里设置选中框的滑动（文字滑块的胶囊修好了、落在选中的槽位上，滑动的中间帧没单独拍），第 24 条里的骨架脉动（画廊里，深色：2 秒一轮，条的不透明度 1 → 0.5 → 1，量到的亮度两头和按这个幅度混出来的一致）和等译文那枚图标的扫光（画廊里：字形压暗、光带带着渐变尾迹每秒从左到右扫一次；连拍当中按一下让整页重画，光带的周期不乱、不跳回开头），第 26 条里收起的那一半，第 28 条里的落点和「按在别处菜单收掉、那一下照常按得到」，画廊里的下拉菜单和普通通知带；同一天上午查出并修了第 29、30 条。下午屏幕空出来一段，把实例摆到前台（副屏，岗的做法见本节开头）做完了要键盘的那些：第 7 条的后一半、第 12 条、第 13 条里开窗和落位、第 18 条（五个分组在封顶的滚动区里，面板 340×468 pt、不长出）、第 20 条里按下去之后出了什么、第 25 条（胶囊点下去主窗被带到前面、那张卡落在视口里；只看了落完的样子，落位的中间帧没拍），和账号卡的拖动调序本身（按在标题上起拖、拖过几行、松手后顺序提交，都是通的）。这一段查出四处差错，都修了、都钉了无头用例，**修后的样子都还要在真机上再看一眼**：第 9 条（关主窗之后 Dock 图标不收、应用不藏——藏应用和切激活策略跑在引擎线程上，§2.5 第 8 条），第 13 条（⌘W 收不了速览窗——平台 `Close` 角色对没有关闭按钮的弹出窗什么都不做，§2.5 第 10 条 ⑤），第 20 条（说明条画成出错的样子、永远不走，列表不让位），和新的第 31 条（松手落位时被拖的行先跳开再滑回来）；下午稍晚又把 Antigravity 图标改成走栅格化的 PNG（第 32 条，引擎不画它用的滤镜和遮罩）。**还没核对**：第 1 条后半的输入法组字，第 8 条（托盘图标、菜单词条、主键点图标——菜单栏上的状态项电脑操作接口够不着），第 11 条的另一半（按在卡片正文上不起拖），第 13 条里 Esc 与点主窗失焦收起，第 14、15 条（⌘Q 的两条流程），第 16 条里滚动的那一半，第 17 条，第 23 条，第 24 条里的阅读器「翻译中」骨架条、MCP 多选胶囊和回顶按钮的入场（要滚动、勾选才出得来），这几样动效在浅色主题下的样子，和「减少动态效果」（不改用户的系统设置，要等用户自己开着的时候看），第 26 条里的拖动和键盘，第 27 条，第 28 条里贴窗底上翻、贴右沿左收和速览窗里的那一份。

遮罩压暗的深浅也还没定论：按屏幕区域截的图里，浅色主题下弹窗之外是一整片均匀的灰（比页面的底色暗得多），看不出虚化之后的页面结构；分不清是后台模式的实例取不到背后的像素，还是遮罩真的比 Kit 深（Kit 浅色是 0.18 的压暗加 20 pt 虚化，`gui/kit/src/dialog.rs`）。深色主题下同一块地方几乎是纯色，同样看不出。要在普通包正常起的实例上，对着同一张页面对一眼 Kit 壳才知道。

真机日志里见过的几行（无头测试里一条都不出现）：

| 日志 | 根因 | 落点 |
| --- | --- | --- |
| `image failed: unsupported image source asset:/@ss-gui-nsh/…` | nsh 的 `asset!` 只给地址，地址由 nsh CLI 的 `run` / `package` 解析，Cargo 编出来的产品里没人解析 | 图片一律 `include_bytes!` 编进来交 `data:` URI（§3.1 的 `img(src)` 一行；守卫测试盯着） |
| `svg: a filter is not drawn` / `a mask is not drawn` | nsh 的 SVG 渲染器不画滤镜和遮罩，画出来是另一张图（品牌标会变成一颗实心星球） | 用了滤镜或遮罩的图交栅格化的 PNG。品牌标是 `assets/brand/skillstar.png`。智能体图标里唯一带滤镜和遮罩的 Antigravity（11 个滤镜、1 个遮罩）2026-12-22 上午带着真实数据起产品入口时每次启动还报 11 条滤镜、1 条遮罩（账号页上画 11 次，形状照旧、滤镜那几层不画）；下午起改交 `assets/agents/antigravity.png`（[`agent_icons.rs`](../../gui/nsh/src/agent_icons.rs) 的 `agent_icon_png`：和 Kit 一样用 resvg 从同一份 SVG 栅格化，128 px 见方；`cargo test -p ss-gui-nsh --lib bless_rasterized_agent_icons -- --ignored` 重出），这条日志应当不再出现——改后还没在真机上看过（第 32 条） |
| `RegisterEventHotKey: -9878` | 全局快捷键 `alt+shift+q` 被别的应用占了（本机真实的 SkillStar 正在用） | 退路见第 8 条；隔离实例和真实例并存时一定有这一行 |
| `Dock icon: the app can only hide on the main thread` / `Dock icon: the activation policy can only change on the main thread` | 藏应用、切激活策略的那几下跑在引擎线程上，不在 macOS 的主线程（§2.5 第 8 条）。2026-12-22 真机上关主窗之后 Dock 图标不收、应用不藏，日志里就是这几行 | 三个 AppKit 入口都经 [`shell/background.rs`](../../gui/nsh/src/shell/background.rs) 的 `on_main_thread` 挪到主线程 |
| `a signal was written in an effect` ×2（画廊；带真实数据的壳上 ×10；只在调试构建） | 壳启动时同步区在 effect 里发布了几样壳的状态（§2.2 第 3 条的做法） | nsh 每个信号只报一遍；不是故障，照旧 |
| 例子起的壳报「有新版本 0.3.4」 | 例子原先把这个 crate 自己的占位版本号（0.1.0）当产品版本传给壳 | `examples/desktop.rs` 读仓库根 `Cargo.toml` 的 `[package] version` |

## 6. 搬一个模块的步骤

1. **先分类**：文件碰不碰框架？不碰的原样搬，只改 `use`；碰的按 §2 重写视图。
2. **纯逻辑的单测照搬**（`Cx::detached`），先让它们绿——它们钉着行为。
3. **写视图**：渲染函数拿 `&P`；取色在渲染里 `Token::X.color(mode)`；监听器用 `cx.listener`；跨页控件只调 `chrome/`、`toolbar` 的出口，不在页面里另写提示条、投影、进度条、拖动。
4. **给它留无头测试**：至少一条「点了之后屏上变了什么」；几何类的用 `layout(..)`。
5. **过门禁**：§4.3 的三条命令；`bash scripts/internal/check_file_size.sh`；生产代码不 `unwrap` / `expect` / `panic`，`#[allow]` 带理由（根 `Cargo.toml` 的 clippy 配置在管）。
6. **上真机**（§5）：涉及的控件摆进画廊看一眼。
7. **文档**：行为或 UX 变了，改 `docs/features/<域>/README.md`；目录、归属、依赖方向变了，改 `docs/boundaries.md`；根因不直观的故障记 `docs/errors.md`。

### 6.1 搬一整页

照 [`pages/projects/`](../../gui/nsh/src/pages/projects) 的样子：

1. **不碰框架的文件原样搬**：`bridge.rs`、`state.rs`、`model.rs`、`flow.rs`、`dialogs.rs`、`strings.rs`、`real_bridge.rs`。只改 `use` 路径；它们的 `#[test]` 原样留下、先让它们绿。Kit 的 `#[gpui_kit::test]` 用例删掉，要留的行为改写进第 5 步的无头用例。
2. **页面状态结构**（`view.rs`）：Kit 的 `ProjectsPage` 那组字段，加上壳要的 `locale`、`bar_height`、`focus_search`，和 `bridge: Option<Rc<dyn ProjectsBridge>>`。`type PageCx = Cx<ProjectsPage>`。Kit 里带 `cx: &mut App` / `Context<Self>` 的方法改成 `cx: &PageCx`：`cx.notify()` 原样；后台任务 `cx.background_spawn(..)` 换成 `domain_task::run(cx, work, apply)`（`view/jobs.rs`、`real_data.rs`）。Kit 里靠 `entity.update(cx, |this, cx| ..)` 回头改页面的地方，`apply` 的两个参数就是 `&mut P` 和 `&Cx<P>`。
3. **视图按页面模型重写**：渲染入口 `root(page: &P, cx, ..) -> AnyElement`，页面私有的块各一个文件（`detail.rs`、`agent_item.rs`、`pending_plan.rs`、`view/jobs.rs` 这类按职责拆）。文字、提示条、投影、弹窗、输入框只用 `chrome/`、`toolbar` 的出口。弹窗是页面状态里的一个枚举，画在 `dialog_view.rs` 的 `layer(page, cx)` 里。
4. **交给壳的那一面**（`host.rs`）：实现 `PageHost`——`view()` 用 `view_mut`（取走只管一轮的 `focus_search`；有落位请求的页面还在这里作废对不上行的那一条，`AccountsPage::settle_reveal`）、`layer_view()` 画弹窗、`modal()` 在弹窗开着时报 `Modal::Window`、`key("escape", ..)` 兜底、`changes()` 给失效信号；到 [`pages::hosts()`](../../gui/nsh/src/pages/mod.rs) 登记。壳里只有产品入口用的 `ProjectsHost::new()` 装真实的项目域桥；单测用 `ProjectsHost::with(page)` 装假桥。
5. **测试**（`tests.rs` + `tests/flows.rs` + `tests/view.rs`，§4.4）：流程用例钉「后台任务回来时只认自己那一代的结果、期间的编辑留得住」；视图用例至少钉骨架 → 列表和详情 → 检索 → 每种弹窗（打开、校验、提交、取消、Esc）。
6. **还没人调的项挂放行**，理由写当时的事实，只有三种：第一个调用方是还没搬的页面（「<Kit 的哪个文件是第一个调用方>；那页搬过来之前还没有人调」——那一页搬完当天就得回来处理，不能留着）；从 Kit 原样搬来、只有单测在用的（「只有单测在用」）；Kit 里同样无人调的（「Kit 同形（Kit 的 <文件> 里同样无人调）；原样搬来保持与 Kit 一致」）。搬完一页审一次（见下）。
7. **过门禁**：§4.3 的三条命令、`bash scripts/internal/check_file_size.sh`。

审放行的做法（搬完一页，或隔几页做一次）：不让编译器逐轮续报，一次列全——`cargo rustc --offline -p ss-gui-nsh --lib --message-format=short -- --force-warn dead_code` 列出产品构建里真没人用的项，再加 `--profile test` 跑一遍列出单测构建里的；`gui/nsh/src` 里每一条 `#[allow(dead_code, ..)]` 对回这两份清单：两边都报 = 谁都不用（Kit 同形）；只有产品构建报 = 单测在用；两边都不报 = 放行已经空了，摘掉。摘完跑 `cargo clippy --offline -p ss-gui-nsh --all-targets` 确认 0 警告。对清单时留意：一条告警里合并报了几个项（报点在组里第一个项上，按告警里的名字对）；「变体从未构造」报在枚举的花括号那一行，放行挂在枚举头上；清单里的行号是跑清单那一刻的——跑完清单到对完之前别改文件（摘过一行，后面的全错位；2026-12-21 因此误摘了 8 条，靠复跑编译器才找回来）。空放行不只是没用，它盖得住产品入口的缺口：2026-12-21 全库这样审了一遍，215 条里 23 条是空的，顺带查出三处缺口（账号页的宿主没装 `initial_state()`，技能页的宿主没把停到后台的导汇报成任务，退出时没人取消还在进行的授权登录，`errors.md`）。现在 187 条 = 125 条只有单测在用 + 59 条谁都不用（逐个对过 Kit，Kit 里同样无人调）+ 3 条在平台门后面，没有空放行。

对账收尾时再做一次文件级清点：`gui/kit/tests` 下每个文件（子目录里的子文件、并行会话后来新加的都算）都要在某一份对账表里有去处；只记了「已合回」、没有逐条表的页按**内容**对，不看用例名（nsh 的用例常常改名）——对的时候读断言里按的是哪个 id，别照 id 在测试里出现的次数推。2026-12-21 这样核卡组页的 29 条时查出一处：抽屉页脚的分享按钮接了线，却只有挂载断言、没有用例按它（补在 [`pages/skill_cards/tests/view.rs`](../../gui/nsh/src/pages/skill_cards/tests/view.rs)）。

## 7. 已知的取舍

- **拖动调序**：全应用只有账号页那一套抓握拖动（AGENTS.md 红线），已经按 `docs/features/frontend/README.md#拖动排序` 的约定在 nsh 上重做（`chrome/reorder.rs`：触摸应答器认出拖动，驱动层和 Kit 不同，手感约定不变）。跟手时按 Esc 取消（行回原位、不提交）：壳把它接在 Esc 路由的最前面（`shell/workspace.rs` 的 `menu_key` 调 `chrome::reorder::cancel_drag`，托盘速览窗里的拖动也走这条），取消之后到松手为止的移动、抬手都不再驱动它（`chrome/reorder/tests.rs`）。速览窗里按住组卡的额度正文拖是滚面板、不挪组（组卡只认头那 34 pt 起拖；`reorder.rs` 的 `scroll_with`，照 Kit `scroll_body` 的做法），组卡里的备选行各自是一个行容器，拖备选行只调组内的先后（`pages/accounts/tests/wiring.rs` 的 `dragging_the_quota_body_scrolls_the_panel_without_moving_groups`、`quota_popover_alternates_drag_inside_their_group_and_the_primary_stays_first`）。触摸屏上「只认卡片头」是近似的：没有鼠标移动报行容器的位置，按下点退回「相对按下去的那个视图」的位置，按在卡片深处、离子视图顶部不到 34 pt 的位置会起拖（§4.3）。 行在渲染时问 `Motion` 要位移，**位移按最近一次布局量出来的行框算**（行框登记册 [`chrome/reorder/registry.rs`](../../gui/nsh/src/chrome/reorder/registry.rs)：每次布局各容器把自己的框和行的框报上来），不拿这一轮渲染里元素自己的框——渲染先于布局，那一轮元素还没有框；也别为了拿到框去改树的结构。顺序刚提交、新布局还没量的那一帧是例外：册子里还是按旧顺序排的框，照它算就是「新位置 + 旧位移」，被拖的行先跳开再滑回来（2026-12-22 前台拖账号卡看出来，§5 第 31 条）；那一帧按新顺序重排出来的框算（`Motion::relaid_of`），行容器量完新布局就收掉。钉着的是 `chrome/reorder/tests.rs` 的两条数值用例。
- **托盘的额度速览窗**（点菜单栏 / 通知区图标弹出的那扇窗）接上了（[`shell/quota.rs`](../../gui/nsh/src/shell/quota.rs)、`pages/accounts/quota_popover.rs`、`shell/tests_quota.rs` 的 9 条无头用例）：Kit 养一扇常驻的原生窗，先建好藏着；nsh 的窗口是声明出来的，开着才建（§2.5 第 10 条）。Kit 的两段平台判定（`tray_popover_blur_closes`、`tray_popover_presentation_takes_focus`）在 nsh 里是 `WindowKind::Popup` 的平台规矩，没有搬；「展开后 15 秒对一次账」的冷却没搬（Kit 里也没有调用方）。页内的速览面板（`QuotaPopoverPanel`）在 nsh 里只有「托盘那扇窗复用页面自己的面板」这一种形态，Kit 里独立挂载、自带桥的那一种到不了（面板的 `page: None` 走不到，`bridge` 恒为 `None`）。真机上的落位、失焦和关窗键还欠着复核（§5 第 13 条）。
- **额度长截图分享是降级的**：Kit 把额度分组画进一扇隐藏窗、读回像素拼成长图，写进剪贴板，macOS 上再开系统分享菜单。nsh 0.11.0 没有读回像素的接口（`nsh-core` / `nsh-engine` / `nsh-testing` 里都没有帧捕获或出图的入口；窗口本身用 `screencapture -l` 另起一个进程截得到，§5，但那要用户给录屏权限，不是应用自己读得回像素），所以 nsh 里点「分享长截图」照 Kit 的状态机转一下，然后弹「当前平台暂不支持」的说明条（[`quota_popover_view.rs`](../../gui/nsh/src/pages/accounts/quota_popover_view.rs) 的 `share_long_shot`，状态机在 [`quota_long_shot.rs`](../../gui/nsh/src/quota_long_shot.rs)）：Accent 色 + `info` 图标，2.6 秒后自己收（Kit 的通知条同样到时自己收）。Kit 把这一条画成出错的样子，「说明」是 nsh 多出来的一种色调（[`NoticeTone`](../../gui/nsh/src/pages/accounts/quota_popover_view.rs)）——做不了不是出错、重试也没用；要不要和 Kit 一致由用户定。2026-12-22 真机上查出来 nsh 这一条原先永远不走、列表也不给它让位（底栏被挤出面板），已改。这是 nsh 相对 Kit 目前唯一一处明知搬不了而少掉的用户功能（另有两处是搬漏的，见下面「对账台账」那一条），切入口前要让用户知道；nsh 给出像素读回的接口之后按 Kit 的流程补。
- **说「nsh 没有」之前先查引擎**（2026-12-21 切入口前把全库的「和 Kit 的差别」注释逐条核了一遍）：有四处搬的时候当成框架没有而降了级，其实 nsh 0.10.1 都有，已经补齐——账号卡标题的中间省略（`text_overflow(EllipsizeMode::Middle)`，原来用尾部 `truncate` 顶替）和网格卡头部的 5 pt 间距（`pages/accounts/card.rs`）；窄列表的 `crowded` 一档（行区宽度由 `card_shell::measured` 量，原来没量；产品里最小的窗 960 宽时行区已有 862，这一档在 Kit 里同样到不了，照搬只为同形）；额度读数的等宽数字（`tabular_nums()`，对应 Kit 的 `tnum`，`chrome/usage_meter.rs`）；阅读器译文行的渐变底、点 / 划 / 波浪下划线（`bg_linear`、`text_decoration_*`、只描底边的零高小条，`pages/my_skills/reader_host_view.rs` 的 `styled_line`）。查的办法是读 `nsh-core` 的 `StyleKey` 清单（`style.rs` 里那张表）和 `element/style.rs` 的构造方法，别凭印象。同一天第二轮又核了动效，五处搬的时候画成了静态的，也都补上：设置页存储、MCP 调用页、卡组页的占位骨架和阅读器「翻译中」的骨架条（Kit 的 `0.75 + 0.25·cos`，统一走 `motion::pulse(ms)`：引擎的 `Pulse` 预设配 easeInOutSine）；等译文的那枚图标（`icons::translation`：字形压暗、光带每秒扫一次，阅读器、详情抽屉、市场详情三处共用，详情抽屉顺带从 11 pt 改回 Kit 的 14 pt）；MCP 多选胶囊的入场（`motion::Entrance`）。后两样的句柄放进页面状态（`icons::Sweep`、`motion::Entrance`，页面在组件体里建，同 `scroll_top::BoardScroll`）——§2.2 说渲染函数不建句柄，指的就是这个：`.animation(KeyframeAnimation)` 这种挂在元素上的样式归引擎管，页面里直接用；要自己排关键帧的（扫光的位移、入场的淡入 + 升起）才需要一只长命的 `AnimatedValue`。这些在无头里只验得出「元素在不在、尺寸对不对」，动起来的样子在 §5 第 24 条。2026-12-22 上真机又查出同一个路数漏掉的两处（§5 第 29 条）：设置弹窗左侧的选中框和设置里文字滑块的胶囊，在 Kit 里都走 `motion::Glide`，nsh 里一个钉在第一行不动、一个直接落位——过渡没接上，引擎的 `transition_transform` 本来就够用；两边的用例都只钉了静态位置，所以一直是绿的。
- **对账台账里的「有意不搬」不能当结论用**（2026-12-21 切入口前重核台账时查出的）：页面是子代理并行搬的，每页留了一份把 Kit 用例分成「已覆盖 / 本轮补上 / 只有真机看得出来 / 有意不搬」的台账。账号页台账 12 条「有意不搬」里核出来两条是错的：① 速览窗「需关注」把那张卡滚进视口，理由写的是「nsh 列表非虚拟化，无 `scroll_to_index` 引擎口」——nsh 有 `ElementRef::reveal` / `scroll_to_index`，整条行为其实是缺的（已补，§3.1 的落位一行）；② 侧栏 agent 栏三条的理由是「nsh 的 rail 是壳侧栏槽位的 56 px 紧凑形态、无拖动」——那是搬成了简化版，不是 Kit 的形态：Kit 是图标 + 名称 + 实时账号数的整行、收起只剩图标、抓手柄调序、键盘调序（已按 Kit 补齐，[`pages/accounts/rail.rs`](../../gui/nsh/src/pages/accounts/rail.rs)、`pages/accounts/tests/rail.rs`）。两处都是用户看得见的功能；页面级用例全绿、台账写着「有意不搬」，所以一直没人发现。另有一处台账没记的：设置页加速源的拖动列表没有行容器，拖动的裁剪框是别的页面留下的（已补，§3.1 的拖动行一行）。教训两条：**「有意不搬」的每一条都要对着 Kit 源码和引擎源码重核一遍**——理由是搬的人写的，而搬的人恰恰是当时没找到办法的那一个；**「nsh 没有 X」要指名到模块和符号**（引擎里查不到那个接口才叫没有），写不出符号的不算理由。重核的做法是从 Kit 的测试和源码出发说清「用户看到什么」，再去 nsh 找对应物和钉它的用例；从台账出发核理由，核出来的还是台账。
- **系统的「减少动态效果」分两层听**：CSS 过渡、`.animation(..)` 的关键帧和 `AnimatedValue` 上的动效由引擎按环境里的 `reduce_motion` 自己停掉（nsh-core `transition.rs` 的 `restyle` 不过渡、不起关键帧；`AnimatedValue` 的动效直接落到终点），应用不用管。手写的动效问 `motion::motion_enabled()`（[`motion.rs`](../../gui/nsh/src/motion.rs)）：通知带的进出与扫光、拖动调序的跟手与落位、回顶按钮的入场、星空、转圈图标、更新圆点、各处骨架脉动、扫光光带。这一位是引擎线程上的 thread-local，由 `Shell::sync` 每轮开头 `motion::refresh()` 从环境抄进来——读环境必须正跑在引擎的组件或任务里，别处调会 panic，所以不在 `motion_enabled()` 里直接读（夹具里由 `test_support::window` 抄，§4.1）。搬过来的时候这些分支都在，只是 `motion_enabled()` 恒为真、没人抄；2026-12-21 接上并钉住（`motion::tests`）。macOS 的平台层从辅助功能读这个开关（`nsh-platform-macos` 的 `system.rs`），Windows 与 Linux 的平台层只读不设，那两个系统上恒为「不减少」。
- **账号右键菜单是应用内菜单**：Kit 在 macOS / Windows 上先试原生系统菜单（开在按下点），nsh 没有那条原生路，统一走 `chrome::point_menu_at`，同样开在按下点（`pages/accounts/account_context_menu_view.rs`）；差别只在菜单是应用自己画的那一张（圆角、材质、字号同别的应用内菜单），不是系统的。
- **可及性是近似的**：Kit 给胶囊、开关挂的 `Role::Button` / `Role::Switch`，nsh 用 `AccessibilityState` 近似（签到胶囊的 `selected` 当 toggled）；下拉弹层不圈焦点（§3.4：焦点进得去也出得来，收起后回触发器，`shell/tests_pages.rs` 照 Kit 的次序钉着）。应用内菜单（下拉、右键菜单）的行不在无障碍树里，读屏读不到菜单项（Kit 的菜单项是列表行；2026-12-22 真机确认，画廊的下拉和账号页的右键菜单都这样）。
- **侧栏的 GitHub 入口没登录时开技能页的登录弹层**：Kit 的侧栏自己发起设备授权、把验证码写在入口上，等待授权期间再点一下替它轮询一次；nsh 的入口归技能页（`PageHost::sidebar_entry`），没登录或已过期就开这一页的登录弹层，设备授权由它发起，入口的阶段文字经 `GitHubFlowChanged` 跟着走（`pages/my_skills/sidebar_github_view.rs`、`github_entry_actions.rs`）。
- **Markdown 里译名的零段距**：Kit 的译文段落间距压到零；nsh 的文本排版没有按视图配段距的旋钮，块间距是引擎写死的。只有这一处对不齐，搬到阅读器时在画廊里核对观感（`chrome/markdown.rs`）。
- **进度条**：额度窗口统一由一个控件画（条 → 线 → 牌），搬账号页时先立这个控件再接数据。
- **整窗确认卡只有一种**（警告形态）：和 Kit 一致，页面里别的弹窗都是页面自己的 `chrome::modal`。
- **⌘F 只聚焦市场页的搜索框**：照 Kit——`gui/kit/src/shell/workspace.rs` 的 `menu_key` 只认 `PageId::Marketplace`，别的页的 `focus_search` 在 Kit 里也是没人调的死线。nsh 的壳一度把这一条整个漏了（各页的 `focus_search` 标记置了没人读），已补回并钉住（`shell/tests_pages.rs` 的 `find_puts_the_keyboard_in_the_marketplace_search_box`）。要不要让每一页的搜索框都吃 ⌘F 是产品决定，迁移不擅自扩。
- **账号页工具栏的额度速览入口只在独立视图里**：照 Kit 的 `bus.is_none()`——页面带着「挂在壳里」的标记（`AccountsPage::in_shell`），壳里不画这一枚，走托盘图标和 ⌘⇧U（`pages/accounts/toolbar.rs`、`shell/tests_quota.rs` 的 `in_the_shell_the_accounts_toolbar_leaves_the_quota_entry_to_the_tray`）。
- **Kit 在迁移期间继续在变**：每一页对账的是对账那一天的 Kit。切产品入口（阶段⑥）之前，按 `git log --since=<对账日> -- gui/kit/src gui/kit/tests` 把之后的改动再过一遍（2026-12-21 这样核过账号页的空态：Kit 0.3.4 把它改成撑满内容面板居中，nsh 已经是同一个形状）。 Kit 工作树里没提交的在制品同样算：2026-12-21 核过当时未提交的两项——账号的「从其它工具导入」（D-143）和浮层材质（`material.rs`，nsh 的弹窗材质收在 `chrome::modal_card` 一处）——实现、词条（两边各 766 个键）和用例都对上了，缺的两条动作级用例（桥没接凭据池时明说、导入中途关弹窗）补在 `pages/accounts/actions/batch_import.rs`。在制品还会变，提交之后照提交再对一遍。没提交的改动 git 不留历史，判断它在上次核对之后动没动看两样：`git log --since=<上次核对日> -- gui/kit` 有没有新提交；工作树里 `gui/kit` 下改动的和未跟踪的文件（`git diff --name-only -- gui/kit`、`git ls-files --others --exclude-standard -- gui/kit`）的修改时间有没有晚于上次核对。动过就把 `git diff -- gui/kit` 逐行归到已经搬过来的那几项里（词条比集合和原文，材质比数值），归不上的才是要搬的新东西。

## 8. 切换产品入口（阶段⑥）与删除 Kit（阶段⑦）

> **已完成（2026-12-23）**：阶段⑥（切换 `src/main.rs` 入口与依赖）与阶段⑦（删除 `gui/kit/`、移除 `gpui-kit` 等 7 个专属依赖、收窄 `deny.toml` 与 CI 系统库、更新全部现行文档）已一次落地完成。以下清单保留作历史记录。

两步都动主树的产品入口，做之前要用户点头：并行会话还在往 `gui/kit` 里落功能的时候，入口一换，下一次构建和发版流水线出来的就是还没上过真机的 nsh 界面。

### 8.1 阶段⑥：切产品入口

2026-12-21 在隔离拷贝里（`/tmp/ss-nsh-entry6`，主树没动）照下面五处改过一遍：`ss-bin` 的 clippy 零告警，根 `tests/` 的 6 条集成用例过，脚本守卫全绿；Windows 视图用 `cargo tree --locked -p ss-bin --target x86_64-pc-windows-msvc` 核过解析（`ss-bin → ss-gui-nsh → nsh-platform-windows`）；Linux 上 `ss-bin` 两边都不带界面依赖。同一天傍晚又对着当天的树核过一遍：五处的原文全部恰好命中，预演之后没有漂移。

1. [`src/main.rs`](../../src/main.rs)：`launch_gui()` 改调 `ss_gui_nsh::run(PRODUCT_VERSION)`（[`startup::run`](../../gui/nsh/src/startup.rs) 与 Kit 的签名相同），模块注释和 Linux 分支的提示里不再写 GPUI Kit。
2. 根 [`Cargo.toml`](../../Cargo.toml)：`ss-bin` 在 macOS / Windows 上的界面依赖 `ss-gui-kit` 换成 `ss-gui-nsh`。`gui/kit` 仍是 workspace 成员，`Cargo.lock` 不变。
3. [`check_workspace_deps.py`](../../scripts/internal/check_workspace_deps.py) 的 `ALLOWED["ss-bin"]` 同样换名，[`test_workspace_deps.py`](../../scripts/internal/test_workspace_deps.py) 里那条夹具边跟着改。
4. [`boundaries.md`](../boundaries.md)：依赖图里 `bin --> kit` 换成 `bin --> nsh`（`check_dep_graph_doc.sh` 盯着）；「GUI 壳」一节、项目树里 `src/main.rs` 那一行和 crate 表里 `ss-bin` / `ss-gui-kit` / `ss-gui-nsh` 三行改成「nsh 是产品界面、Kit 留着只为对照」；[`AGENTS.md`](../../AGENTS.md)「应用框架」、[`architecture.md`](../architecture.md)、D-144 同一变更序列里改。
5. [`tests/host_bundle_build.rs`](../../tests/host_bundle_build.rs) 这一步不动：它钉的是「只有两套界面 crate、没有第三套」，并存期间照旧成立。

同一次变更里要手写的文字。2026-12-21 傍晚量过：15 份文档里有 206 行点名 `gui/kit`，其中 178 行是纯路径指针——180 个不同的路径里 140 个在 `gui/nsh` 下同路径存在、14 个挪了位置——照路径换；另有 31 处指向 Kit 特有的实现文件和 `gui/kit/tests/` 的集成测试，连同 67 行点名 GPUI Kit / `ss-gui-kit` /「Kit」的（两部分有重叠），要逐句改写。只换路径不够：会留下「`gui/nsh`（基于 GPUI Kit，crate `ss-gui-kit`）」这样的半真句子。

- [`AGENTS.md`](../../AGENTS.md)：开头的三句、「应用框架」四条、架构红线里点名的两处、三个链接（额度窗口在 [`chrome/usage_meter.rs`](../../gui/nsh/src/chrome/usage_meter.rs) 的 `window_meter`；拖动、排序几何同路径）。
- [`boundaries.md`](../boundaries.md)：项目树两行、crate 表三行；「GUI 壳」一节改成只讲 nsh（并存的几条规则删掉）；图后面各段的路径换到 nsh，托盘与常驻弹窗那几句说的是 Kit 特有的实现（`tray/resident.rs`、`shell/tray_glue.rs`），按 [`shell/tray.rs`](../../gui/nsh/src/shell/tray.rs) 和 [`shell/quota.rs`](../../gui/nsh/src/shell/quota.rs) 重写。
- [`architecture.md`](../architecture.md)：入口那一句和图里的节点之外，托盘与全局快捷键、额度速览窗、后台运行、主线程这几段写的都是 Kit 的做法（`tray-icon` / `global-hotkey` 句柄、预建的常驻原生窗、GPUI 线程），要按 nsh 的形状改：平台入口走 `nsh-core` 的桌面入口，窗口声明出来、开着才建（§2.5 第 10 条）。
- [`README.md`](../../README.md)：徽标、特性里的一句、测试命令改 `cargo test -p ss-gui-nsh --locked`。
- 域 crate 里把「桌面界面」写成 `ss-gui-kit` 的四条注释（`crates/ss-app/src/channel_ops.rs`、`crates/ss-app/src/project_skill_approval.rs`、`crates/ss-core/src/infra/logging.rs`、`crates/ss-core/src/config/network_doctor.rs`）改成 `ss-gui-nsh`。
- 不进提交的本机文件：发版技能 `.agents/skills/ss-release/scripts/gates.sh` 的 `13-gui-test-clean-home` 测的是 `ss-gui-kit`，产品换成 nsh 之后改成 `ss-gui-nsh`。
- [`decisions.md`](../decisions.md) 与 [`errors.md`](../errors.md) 里指向 `gui/kit` 的是历史记录（写的是当时的文件），不改。

切之前的门：Kit 在对账日之后的改动过一遍（§7 末条）；§5 的清单上过一遍真机，没核到的条目点名写进切入口那一次的说明（2026-12-22 的进度在 §5 末尾：要键盘、要速览窗的那些下午在前台做完了；还欠着第 8、14、15、17、23、26–28 条里要滚动、拖动、⌘Q、托盘的那些和「减少动态效果」，另有修完待复看的——第 6、9、13、20 条和第 31、32 条）；CI 没编过的代码在真实的 Linux 里跑一遍（`errors.md` 2026-12-21「本机 clippy 零告警、Linux CI 会红」——本机的 clippy 和翻 `cfg` 判定的镜像配方都看不见只在 Linux 上报的 lint。2026-12-21 在 linux/amd64（CI 的平台）和 linux/arm64 容器里各跑过：`ss-gui-nsh` 各 976 条全过，比 macOS 少的两条是 `app_icon` 里只在 macOS 编的用例；clippy 零告警。2026-12-22 切入口前在 linux/amd64 上对着当天的树又跑了一遍：补上设置选中框的位移之后 1018 条全过——中间红过一条，是把拖动滚动的位移钉死的用例在慢引擎上少走一步（§4.3 末尾），不是产品的缺陷——集成四个目标与例子都过、clippy 零告警；同一天中午带着第 30 条的修复、随后又带着画廊的两件动效演示各跑一遍，都是 1019 条全过，其余照旧；同一天下午带着第 31 条、速览窗说明条、⌘W 和封顶卡片里滚动区让位的修复、Antigravity 图标的栅格化（§3.1）又跑了一遍：linux/amd64 上 1031 条全过、集成四个目标与例子都过；macOS 上默认动效、减少动效各 1033 条全过，两边各忽略 1 条（栅格图标的 bless）。**这一段里这天下午之前写的「clippy 零告警」都是只看退出码记下的，带不带警告无从知道**：不带 `-- -D warnings` 时有警告也回 0——这天下午头两轮就有 3 条警告（一条多余的闭包、两条测试里的 `Iterator::last`）被当成了零告警，数输出里的 `warning:` 才看见。作数的是修完之后带 `-D warnings` 的这一轮：Linux 与 macOS 都零告警。之后本节的门一律带 `-- -D warnings`，或者数输出里的 `warning:` 行）。切之后跑 `cargo test --workspace --locked`——Kit 的用例照旧跑，只是不再是产品入口。

### 8.2 阶段⑦：删除 Kit

- 删 `gui/kit/`；根 `Cargo.toml` 去掉 `gpui-kit` 和 workspace 成员 `gui/kit`；`Cargo.lock` 用 `cargo metadata --offline` 刷新（2026-12-21 从 1007 个包收到 537 个）。共享版本表 `[workspace.dependencies]` 里只被 Kit 用的六个也要一并摘掉：`global-hotkey`、`tray-icon`、`block2`、`raw-window-handle`、`windows`、`image`——留着的话 cargo 报 `unused_workspace_dependencies`，clippy 棘轮守卫按清单警告计数，直接红。
- 产品这一侧引用 Kit 资产的三处改到 `gui/nsh/assets/brand/`（nsh 自己带着同一份，四个品牌文件逐字节相同）：`build.rs` 的 `WINDOWS_ICON`、`scripts/release/macos-dmg.sh` 的 `ICON`、`scripts/release/windows-installer.ps1` 的图标路径；`tests/host_bundle_build.rs` 两处路径同改，`desktop_build_has_a_single_rust_gui` 改成只剩 `ss-gui-nsh`（「迁移期间并存」那段注释一并改）。
- 守卫：`check_page_imports.py` 的 `PAGES` 改到 `gui/nsh/src/pages`、GPUI Kit 那一半整个删（`test_page_imports.py` 的夹具同改）；`check_dep_graph_doc.sh` 里按目录名推 crate 名的注释；`test_ci_scope.py` 夹具里的 `gui/kit/src/shell.rs`；`deny.toml` 见下一条。
- `deny.toml`：五条未维护 crate 的忽略项——`paste`（RUSTSEC-2024-0436）、`ttf-parser`（2026-0192）、`zvariant`（2026-0370）、`zbus_names`（2026-0371）、`zvariant_derive`（2026-0372）——对应的 crate 已经不在 `Cargo.lock` 里，删（cargo-deny 对匹配不到的忽略项报 `advisory-not-detected`，2026-12-21 本地跑恰好这五条）；许可表里的 `NCSA` 不再被遇到、`0BSD` 不再需要，一并收回；`bincode`（RUSTSEC-2025-0141）还由 `nsh-base` 的 `highlight` 特性经 `syntect` 拉着，忽略项留着、理由改写成这条链；文件头的记录补一条。
- `gui/nsh` 里二十处注释指着 `gui/kit/...` 的路径（「从 … 搬来」「行为以 … 为准」）：来历照写，路径改成「Kit 的 `x.rs`」，不留指向已删文件的路径；[`gui/nsh/Cargo.toml`](../../gui/nsh/Cargo.toml) 里「as `ss-gui-kit` declares them」那句同改。
- `ci.yml`：文件头第 3 条「Failure lessons」和「Install Linux build dependencies」一步写的都是 GPUI 的 X11 后端要的系统库（xcb、xkbcommon-x11、vulkan），删 Kit 后按实际链接结果收——收成 `pkg-config`、`build-essential`、`libssl-dev` 三个（`release.yml` 的 Linux 腿同改；动过 release workflow 和 `scripts/release/`，打 tag 之前先空跑一次 Release）。
- 域 crate 注释里点名 `ss-gui-kit` 的四处改名：`ss-app/src/channel_ops.rs`、`ss-app/src/project_skill_approval.rs`、`ss-core/src/config/network_doctor.rs`、`ss-core/src/infra/logging.rs`。
- 文档里指向 `gui/kit` 的链接和「产品界面是 `gui/kit`」的说法：`AGENTS.md`、`README.md`、`boundaries.md`、`architecture.md`、`decisions.md`、`errors.md`、`storage-layout.md`、`features/` 下 accounts / agents / frontend / marketplace / mcp-router / mcp / platform / project-skills-mcp / skills 九份 README、`tech-docs/oauth-credential-keepalive.md`，和本手册里「Kit 的写法 → nsh 的写法」的对照表（迁完之后留作来历还是删，到时定）。
- 门禁：`cargo check --workspace --locked`、`cargo test --workspace --locked`、clippy 基线、Linux 视图（`errors.md` 的镜像配方）、Windows 视图（`cargo tree`）。

2026-12-21 傍晚在隔离拷贝里把这一节整个排练过一遍（拷贝先刷新到当天的主树、打完阶段⑥）。手册原先没写到、排练里补上的是四件：共享版本表那六个依赖、`deny.toml` 的七条、两个 workflow 的系统库、nsh 注释里的 Kit 路径。量到的结果：macOS 上 `cargo clippy --workspace --all-targets` 零诊断，`cargo test --workspace --locked` 27 个测试二进制 3167 条全过，十二个守卫脚本全过；`x86_64-pc-windows-msvc` 与 `x86_64-unknown-linux-gnu` 两个目标 `cargo tree --locked` 都解析得出，任何目标的图里都没有 gpui；linux/amd64 上只装 `pkg-config`、`build-essential`、`libssl-dev`（外加 GitHub 运行器本来就有的 git）的容器里，整个工作区的测试二进制都编过，3156 条全过（比 macOS 少的是只在 macOS 编的用例）、clippy 零诊断——Linux 图里没有任何 X11 / Wayland / Vulkan / 字体的 crate，`ci.yml` 和 `release.yml` 那串库可以收。两种只在本地容器里出现的假红，别当成回归：镜像里没有 git 时，带 git 夹具的用例全红；以 root 跑时，「写入被拒 / 清理失败」那一类靠只读目录制造失败的用例会红（root 不受权限位约束），容器加 `--cap-drop=DAC_OVERRIDE --cap-drop=DAC_READ_SEARCH` 就对。这一段和上面 12-21 隔离拷贝那几轮的「零诊断」「零告警」也是按退出码记的，阶段⑥、⑦ 真做时按 `-- -D warnings` 重读一遍（§8.1）。

## 9. 升 nsh 版本

- 版本钉在一处：根 `Cargo.toml` 的 `[workspace.dependencies]` 里六条（`nsh-core`、`nsh-base`、`nsh-platform-macos`、`nsh-platform-windows`、`nsh-engine`、`nsh-testing`），跟本机 `nsh --version` 走（[D-144](../decisions.md#d-144桌面界面从-gpui-kit-迁往-native-shellnsh的纯-rust-形态)）；`nsh-macros`、`nsh-platform-apple` 是它们带进来的，不单写。升到一个新的正式版：六条一起改，`Cargo.lock` 只随之变化，本文开头的版本号同改；然后按 §8.1 的门重跑（两边 clippy 都带 `-- -D warnings`），§5 的清单再上一遍真机——引擎换了一次构建，上次真机验过的不自动算数。
- **`main` 和正式版是两条线**：发版在 `release/0.x` 分支上做（从上一个 tag 起把修复挑过去，v0.10.1 是 `v0.10.0` 之上的一个提交），`main` 一直往前走，上面 crate 的版本号停在工作版本（2026-12-22 是 0.10.0）；nightly 是它每晚的构建，crates.io 上没有它的 crate。要用 `main` 只能改成 git 依赖（`nsh-* = { git = "https://github.com/longbridge/nsh", rev = "…" }`，`deny.toml` 的 `allow-git` 要放行这个源）——那是换依赖来源的决定，不是升版本。本机的 `nsh` 是多个仓库共用的一份，`nsh upgrade` 之前先看别的项目钉在哪。
- **想先知道下一个版本要改什么**：在隔离拷贝里对着 `main` 编一遍，主树和全局 CLI 都不碰。
  1. 浅克隆 nightly：`git clone --depth 1 --branch nightly https://github.com/longbridge/nsh <目录>`，在克隆里跑 `cargo metadata --no-deps` 拿到每个 `nsh-*` 的目录。
  2. 工作树拷一份（不带 `.git` / `target`），在拷贝的根 `Cargo.toml` 末尾加 `[patch.crates-io]`，每个 `nsh-*` 一行指向克隆里的目录。
  3. **两个坑，不踩的话补丁静默失效、编的还是 crates.io 上的旧版**：`main` 的版本号不满足项目的要求，要把拷贝里六条依赖的版本要求改成 `main` 的号；拷来的 `Cargo.lock` 锁着已发布的版本，cargo 不会自己换到补丁上，要 `cargo update -p` 这几个包。换没换上看输出——`patch … was not used in the crate graph` 点名了这几个包，就是没换上。
  4. `cargo check -p ss-gui-nsh --all-targets` 报什么就改什么；改完跑 `cargo test -p ss-gui-nsh` 和 clippy。

2026-12-22 对着 nightly `d596c3c`（`v0.10.0` 之后 722 个提交）这样量过一遍，**只有一处要改**：文件选择器换了 API。0.10.1 的 `OpenDialog::files()` / `OpenDialog::folders()` 加 `pick_paths(dialog)` 在 `main` 上没有了，换成 `prelude` 里的 `file_dialog()`，回来的是 `Result<Option<PathBuf>, String>`（取消是 `Ok(None)`；「多个」和取第一个那一层没有了）。[`chrome/picker.rs`](../../gui/nsh/src/chrome/picker.rs) 的 `pick_with_prompt` 从建选择器起改成：

```rust
let dialog = match prompt {
    Some(prompt) => file_dialog().title(prompt),
    None => file_dialog(),
};
cx.spawn_with(|cx| async move {
    let picked = if directory {
        dialog.open_folder().await
    } else {
        dialog.open_file().await
    };
    // 取消什么都不做。
    let path = match picked {
        Ok(Some(path)) => path,
        Ok(None) => return,
        Err(error) => return toast(error, ToastTone::Error),
    };
    // 系统选择器可能晚于窗口关闭才返回：页面还在就把路径交给它。
    cx.update(|page| apply(page, path.to_string_lossy().into_owned(), &cx));
    cx.notify();
});
```

导入相应从 `nsh_core::{file_dialog::OpenDialog, prelude::*}` 收成 `nsh_core::prelude::*`。在拷贝里这样改完：检查零错误、`ss-gui-nsh` 1033 条全过（1 条忽略）、clippy `-D warnings` 零告警，和 0.10.1 上一样。选择器本身无头测不到，升上去之后要在真机上开一次（选文件、选文件夹、带标题的、取消）。`main` 上本文绕开的几处限制都还在，升上去修法不用动：SVG 的滤镜和遮罩仍不画（`nsh-core/src/svg/drawing.rs` 的两条告警）、`flex_shrink` 默认仍是 `0.0`、菜单的「关闭」角色仍是 `performClose:`、仍没有读回像素的接口。

2026-12-23 已正式升级适配至 `nsh 0.11.0`：六条 `nsh-*` 依赖钉版升至 `=0.11.0`，两处文件选择器（`gui/nsh/ext/skillstar-native/src/chrome/picker.rs` 与 `gui/nsh/ext/skillstar-native/src/nshm_api/projects.rs`）迁至 `file_dialog()`，`gui/nsh/ext/skillstar-native/src/nshm_api/settings.rs` 中的 `nshVersion` 更新为 `0.11.0`。0.11.0 新增的 `<Window capture={false}>` 是防截屏而非应用内像素读回，长截图降级策略不变。
