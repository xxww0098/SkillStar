# Error Log

状态：active

记录根因不直观、容易在后续修改或重构时复发的故障模式与自检方式。每条只留现象、根因、规则和自检；改动清单、变异验证与真机复核的逐轮过程不写进来（git 与测试是它们的出处），被后来的代码推翻的说法就地改掉或连条删掉。

## 2026-12-27 - 扫描频道草稿报「Unable to scan the channel draft with the secure Git session」：`git archive` 把归档结束标记之后的填充放在第二次 `write` 里，读到标记就关管道会把它打死

- Symptom: 扫描共享频道草稿失败，报的是 [`release_scanner.rs`](../crates/ss-channels/src/release_scanner.rs) 的 `scanner_error`，git 的 stderr 是空的、退出状态是信号 13（SIGPIPE）。本机 2026-12-25 22:39 装了 Command Line Tools for Xcode 27.3（Apple Git-157，git 2.54.0）之后出现；`cargo test -p ss-channels --locked --lib release_scanner` 五条全红，同一份代码（v0.4.0）当晚发版前门禁和三端 CI 都是绿的。
- Root cause: `git archive --format=tar` 在归档结束标记（两个 512 字节的零块）之后还要补零到记录大小（10240 字节），这个版本的 git 把填充放在另一次 `write` 里。读端用 `tar::Archive` 逐块读，读到结束标记就把管道丢了：git 的第二次 `write` 落在已关闭的管道上，被 SIGPIPE 杀死；扫描器只看退出状态，于是判扫描失败。看着像时好时坏，其实是确定的：读端按整块读、读到 EOF 才关（Python 的 `tarfile`）就碰不上，每次 512 字节、读到标记就关就必红（2026-12-27 各量了 30 次和 40 次）。
- Fix: 条目读完、结果无误之后，先把 `stdout` 里剩下的填充读到 EOF（上限 `MAX_ARCHIVE_PADDING_BYTES`，超出的留给 git 自己撞在关掉的管道上、照旧按退出状态报错），再放开管道；出错和取消的路径照旧直接终止进程树。别的把子进程的 stdout 接进流式解析的地方同理：收尾前读到 EOF 再关。
- Self-check: `cargo test -p ss-channels --locked --lib release_scanner`。怀疑又是这一条，拿一个每次读 512 字节、读到两个零块就关管道的读端去接 `git archive --format=tar HEAD -- <目录>`，子进程退出状态是 -13（SIGPIPE）就是它。

## 2026-12-27 - 关于页两个纯图标按钮（看发布页、打开数据目录）的图标贴在左边：裸 `view()` 是竖向列，`justify_center()` 管的只是上下

- Symptom: 设置 → 关于里，版本卡右上的「查看发布页」和环境卡末尾的「打开数据目录」这两个 30×30 的纯图标按钮（[`about.rs`](../gui/nsh/ext/skillstar-native/src/pages/settings/view/about.rs) 的 `about_icon_button`），图标上下居中、整体偏左 7 pt。全库定尺寸的图标按钮只有这一处写错，别处都是 `.flex().items_center().justify_center()`。
- Root cause: nsh 的 `Style::default()` 取 React Native 默认值：`display: flex` 加 `flexDirection: column`，不写 `.flex()` 的 `view()` 把子元素**竖着**排。`justify_center()` 是主轴居中，在竖向列上管的是上下；交叉轴（左右）没写 `items_center()` 就按起点排，图标贴左。代码读起来像居中了，也没有用例量过这两个按钮。TSX 的 `<View>` 同理。
- Fix: `about_icon_button` 写齐 `.flex().items_center().justify_center()`；图标套一层尺寸写死的框挂 `<id>-glyph`，用例量它和按钮的中心重合。
- Self-check: `cargo test -p ss-gui-nshm --locked -- about_icon_buttons_center_their_glyphs`（拿掉 `items_center()` 即红：图标中心比按钮中心偏左 7 pt）。新写定尺寸的图标按钮，三个一起写。量图标居不居中别拿 auto 宽的包装层量：按钮若是竖向列，它会被 `align-items: stretch` 拉满、跟着居中，里面的图标却还在左边，是用例的假绿（2026-12-27 实测：30×30 的按钮里，auto 宽的层被量成 28×14、中心与按钮重合，断言照过）。

## 2026-12-27 - `./dev.sh` 起的 SkillStar 在 Dock 里是通用 exec 图：启动时设的应用图标不跟 nsh `run_app` 切激活策略时新建的图标格走

- Symptom: `./dev.sh`（`cargo run`）起的裸可执行文件，Dock 里名字是 `skillstar`、图是通用的 exec 图；安装包里的 `SkillStar.app` 正常。[`app_icon.rs`](../gui/nsh/ext/skillstar-native/src/app_icon.rs) 启动时那一刀明明调了，没有 `Dock icon:` 报错，进程里读 `applicationIconImage` 也是品牌图。
- Root cause: 下面 2026-12-18 那条的坑二在启动时同样成立，只是那一刀换了人落。裸进程一上来是 `Prohibited`，Dock 在激活策略切到 `Regular` 的那一刻才给它建图标格，新建的格子不取之前设的图；nsh 的 `run_app` 进去第一件事就是切策略，而入口把设图标放在调 `run_app` 之前。Kit 时代启动有图标是那一刀的顺序不同，搬进 nsh 时调用点照搬、顺序反了。无头用例和读属性都看不出：读回来一直是品牌图，只有 Dock 画的是另一张。nsh 自己的 `AppOptions::icon` 就是切完策略才设的。
- Fix: 启动那一刀改成排到主队列上（`app_icon::install_when_launched`），等 `run_app` 切完策略、事件循环转起第一圈再设；运行时切回 `Regular` 的（[`background.rs`](../gui/nsh/ext/skillstar-native/src/shell/background.rs) 的 `set_policy`）照旧切完当场再设。在应用包里两处都是空操作。
- Self-check: 裸可执行文件的 Dock 图标只能上真机看 Dock，别读 `applicationIconImage`。怀疑顺序又反了，先找「最后一次切激活策略」和「设图标」的先后，设图标必须在它之后：启动时那一次切在 `run_app` 里面，外面只能排队到它后面，nsh 升级后 `run_app` 头部要是多切一刀，这里会悄悄失效。要单独验机制，拿一个几十行的 AppKit 裸程序两种顺序各跑一次：先 `setApplicationIconImage` 再 `setActivationPolicy(.regular)`，Dock 是 exec 图；反过来是品牌图（macOS 27.2，2026-12-27 实测）。

## 2026-12-26 - 技能详情栏反复按智能体开关时画面闪动、偶发突然滚回顶部：同技能异步重查前清空 `drawer_extras`

- Symptom: 「我的技能」右侧详情栏里反复点击智能体部署开关（总开关「全部」或单个开关）时，画面会闪动一下，偶发整个滚动区突然跳回顶部。
- Root cause: 开关落盘后经 `after_link_change` → `reload_after_import` → `load_skills()` 回调触发 `inspect_drawer`。`actions/recovery.rs` 的 `MySkillsPage::inspect_drawer` 在派发后台 `worker.inspect_drawer` 之前无条件把 `self.drawer_extras` 清成 `DrawerExtrasDto::default()`；在 worker 返回前的空窗期（十余至数十毫秒），`drawer-beside-skills-card` 等区块短暂消失导致下方「智能体部署」向上闪跳、`skill-detail-scroll` 内容高度骤减，若 `nsh-platform-macos` 的 `Phase::Idle` tick 恰好命中空窗期，`rest_at` 会把滚动偏移永久夹回缩小后的上限。
- Fix: 在 `MySkillsPage` 增加 `drawer_extras_skill` 记录当前 `drawer_extras` 的归属技能名；`inspect_drawer` 刷新同一技能时保留旧内容直到新结果落盘，仅在切换技能或收起抽屉时立即清空，且同步假桥分支只在内容变化或出错时 `cx.notify()`。关闭按钮（`detail_track_view.rs`）与卸载收起（`actions.rs`）同步调用 `inspect_drawer` 以取消在途重查并清空；`skill-detail-scroll` 按技能名加 `.key(...)` 以固定同技能对位、切技能自然回到顶部。
- Self-check: `cargo test -p ss-gui-nshm --locked -- my_skills::tests::drawer`（含异步阻塞闸门回归 `master_toggle_keeps_drawer_extras_and_scroll_while_reinspect_is_in_flight`）。

## 2026-12-26 - 翻译出现部分段落「重试」或点重试仍失败：机翻无重试且不失效连接池、fill 跳过缓存命中

- Symptom: SKILL.md 双语阅读器里部分英文段落正常译出，另一些停在「重试」；即使上游接口本身正常，再次点击「重试」也可能继续失败或反复出现。
- Root cause: ① `crates/ss-core/src/translation/engine.rs` 的机翻与大模型请求都是单次请求，遇到连接池旧连接断开、代理抖动、HTTP `429`/`408`/`5xx` 或空响应都不重试，也不调用 `invalidate_probe_http_client()` 清理连接池；机翻走 `GET` query 传原文，长段 UTF-8/Markdown 有 URL 长度风险；大模型路径未用 `probe_http_client_for_url`，回环地址也会被送进代理。② `fill()` 对机翻并发 4 路且不去重，放大限流与连接丢弃；日志只打 `{error}` 丢了底层原因链。③ `parse_gtx` 遇到 `value[0]` 里非字符串的元信息段会直接返回 `None` 报空响应。④ `fill()` 把已命中缓存的条目直接跳过、不放进 `FillReport.done`，并发任务或上一轮落盘后，阅读器会把这些条目当成缺失写入 `reader_failed`，点重试再次命中缓存并再次被跳过。
- Fix: 机翻改 `POST`（query 参数 + form `q`）并启用 `ss-core` 的 `reqwest` `form` feature；机翻与大模型统一经 `probe_http_client_for_url` 与最多 3 次重试（传输/空响应失效连接池，`429` 认 `Retry-After` 限幅退避，`400`/`401`/`403`/`404` 立即失败）；`parse_gtx` 跳过非字符串段；`chunks` 对无空格长中文补标点与硬上限切分；`fill()` 去重、机翻降为 2 路、缓存命中直接带回 `done`、日志用 `{error:#}`、连续 2 批全空熔断；阅读器 `translate_reader` 在发请求前先吸收磁盘缓存命中。
- Self-check: `cargo test -p ss-core --locked -- translation` 与 `cargo test -p ss-gui-nsh --locked reader`（含回环 mock 丢连接 / 429 / 503 / 400 / 401、非字符串 GTX 段、缓存命中不漏报、并发缓存命中免重试回归）。

## 2026-12-24 - TSX 折叠侧栏的按钮重叠，深色工作区的文字变黑

- 侧栏从横排切到纵排后，数字 `flex: 0` 把主轴基准长度设成零，图标仍然绘制。固定高度的纵排按钮用 `flex: "none"`，测试同时量三个点击区的高度和间距。
- TSX 工作区没有原生壳的默认文字色。原生页在 `toolbar::page_root` 绑定主题前景色，另起一层的弹窗在 `chrome::modal_with` 和 `pane_veil` 也要绑定。复测技能、MCP、账号的空态标题以及浅色切换。

## 2026-12-24 - 卡组弹窗覆盖侧栏，重复启动不能唤回主窗口

- 原生面板层通过 `signals::rail_width` 定位，TSX 壳只记录宽度时，原生层会读到零。挂载原生页面时同步发布侧栏宽度，展开和折叠都量弹窗中心。
- 共用数据目录的进程共用同一把锁。第二次启动只写唤醒标记，TSX 宿主也要监听它并唤回主窗。只检查第二个进程成功退出会漏掉这个问题。

## 2026-12-21 - nsh 页面里一条提示出现 / 消失，后面的输入框丢焦点、列表滚回顶上：会来去的兄弟把对位的游标带走了

- Symptom: `gui/nsh` 的页面里，排在输入框、滚动列表**前面**的一条提示出现或消失（同步失败的提醒条、勾选后才出的审计面板、通知带换成一条带动作的），后面的输入框丢了焦点和输入法合成，滚动列表回到顶上，停在「关闭」上的焦点跳到新来的动作按钮上。无头用例里是另一副样子：`type_text` 连打的字丢尾，或者只看得出节点号变了（`screen().id(..)` 前后不同）。页面级的用例原本全绿，是另查项目页「检索后列表停在底下」时才牵出来的。
- Root cause: 整页重画靠 nsh「按位置和类型把新元素对回旧节点」保住输入框和滚动位置，而它的对位规则是：无键的新元素配给**游标之后**第一个同种类、无键、还没用掉的旧兄弟，游标只往后走（`nsh-core` 的 `match_child`）。一个会来去的普通兄弟（`view()`）排在带状态的兄弟前面，它一出现就认走后面的某个 `view()`——有时是带状态的那个自己，有时是排在更后面的底栏；后一种情况游标越过了中间的滚动区，滚动区从自己的位置往后找不到旧节点，照样整块重建。「横幅是视图、列表是滚动容器，种类不同认不走」的判断是错的，读代码审计时最容易这样放过。
- Fix: 会来去的块不参与对位。无状态的（提示条、面板、按钮行）用 `Cx::transient` 包成自己的区域；自己带状态的（可滚动的详情、滚动列表）或者不想动的，给后面带状态的那个兄弟 `.key(..)`。审计命中的各处已按这个修掉（账号页、MCP 页、技能页的频道工作区与导入弹窗、市场页、通知带）。两块互斥换着出的（空态横幅 ↔ 列表）不改：列表重新出现本来就是一个新的滚动容器，Kit 也一样。规则在 [`nsh-porting-guide.md`](./tech-docs/nsh-porting-guide.md) §2.2 第 4 条。
- Self-check: 渲染函数里写 `if cond { root = root.child(view()..) }`、`.children(cond.then(..))` 这类条件挂上的普通兄弟时，看它后面有没有带状态的兄弟（输入框、`scroll()`、`list(..)`、开着菜单的宿主、可聚焦的按钮）；有，就按上面两条之一处理，并写一条无头用例钉住：滚到中间或聚焦 → 改状态让那块出现 / 消失 → 断言带状态那个的节点号没变（`gui/nsh/src/pages/mcp/tests/pairing.rs` 是模板）。nsh 升级后 `gui/nsh/src/page/tests/siblings.rs` 的两条用例红了，先看对位规则是不是变了，再改这里。

## 2026-12-21 - 本机 clippy 零告警、Linux CI 会红：同一个版本的 clippy，有些 lint 只在 Linux 上报

- Symptom: `gui/nsh` 还没进过提交，Linux CI 没编过它。本机 `cargo clippy -p ss-gui-nsh --all-targets` 零告警，照下面 2026-12-08 那条翻 `cfg` 判定的镜像配方跑也是零；在真实的 Linux 容器里跑同一个命令却报 4 条 `redundant redefinition of a binding`（`pages/my_skills/tests/drawer.rs` 的 `let log = log;`）。CI 的 clippy 基线是 0，一提交就红。
- Root cause: `clippy::redundant_locals` 的判定跟目标平台有关。同一个文件、同版本的 clippy-driver（1.100.1）直接喂进去：macOS 的不报，Linux 的报。本机的门禁跑在 macOS 上，看不见这一类；镜像配方翻的只是源码里的 `target_os` 字面量，编译目标仍是 macOS，同样看不见。
- Fix: 删掉那四行多余的重新绑定。
- Self-check: CI 没编过的代码（新 crate、新文件成批进来），或者动过 clippy 基线，提交前在真实的 Linux 里跑一遍，别只信本机和镜像。做法：拷一份不带 `.git` 和 `target` 的工作树；用 `rust` 官方镜像起容器（版本照 `rust-toolchain.toml`；系统库照 `ci.yml` 的 `test-linux` 装），把拷贝挂进去，`~/.cargo/registry` 只读挂进去、`CARGO_HOME` 指到容器里另一个目录并把 `index/` 和 `cache/` 拷过去，`cargo test -p <crate>` 与 `cargo clippy -p <crate> --all-targets --locked` 就都能离线跑；clippy 组件要联网 `rustup component add clippy` 一次。第一次冷编几分钟，之后增量。顺手对一遍两边的用例清单（`-- --list`）：少的应该只有平台门后面的那些。

## 2026-12-21 - nsh 的产品入口少了一段初始化、壳少问了一页的任务、退出时没人收尾：过期的 `dead_code` 放行把缺口盖住了

- Symptom: `gui/nsh` 页面级的无头用例全绿，产品入口跑起来却缺东西——账号页首帧的智能体名册是空的（侧栏没有智能体、账号卡不按偏好排）；技能导入停到后台还在跑时按 ⌘Q 直接退出，不出「中断进行中的任务」确认卡；授权登录进行中退出应用，登录没有被取消。
- Root cause: 页面夹具都走 `X::Host::with(page)` 装假桥，产品入口的 `X::Host::new()` 只有 `mount` 调——`new()` 里少了东西没有用例看得见。搬页时在「等壳接线」的东西上挂了 `#[allow(dead_code)]`，壳接上之后放行没摘：编译器不再报「没人用」，缺口就藏在放行底下（`real_data::initial_state()` 这些函数在产品构建里其实无人调，看着却像「暂时没人用」）。第二处是同一类：Kit 壳的 `cancellable_jobs` 读账号页的刷新任务和技能页的导入两样，nsh 的技能页宿主只答了窗口进度，没答 `jobs()`。第三处同一类：Kit 壳在 `on_app_quit` 里调账号页的 `close_add_dialog`（取消登录），nsh 的 `Shell::exit` 什么都没问页面。
- Fix: 账号页宿主照 Kit 壳的构造补齐（先装 `initial_state()` 再读快照，`warmup` 按 Kit 的判定）；技能页宿主实现 `jobs()` / `cancel_jobs()`；`PageHost` 加 `will_exit()`（默认什么都不做），`Shell::exit` 退出前先叫各页的它，账号页在这里收掉添加弹窗。全库的放行按 [`docs/tech-docs/nsh-porting-guide.md`](./tech-docs/nsh-porting-guide.md) §6.1「审放行的做法」重审一遍，空放行摘掉。
- Self-check: 壳接完一页，对读 Kit 壳的构造函数和它读这一页的每一个方法（`cancellable_jobs`、`menu_key`、`sync_locale`……），nsh 的宿主一项都要答得上。再用 `cargo rustc -p ss-gui-nsh --lib --message-format=short -- --force-warn dead_code` 对一遍放行：产品构建里不报的放行就是空放行，摘掉——摘掉之后编译器报了「没人用」的才是真没人用，报不了的（`pub` 得出 crate 的项）靠对读 Kit。

## 2026-12-21 - nsh 壳的菜单、托盘、确认卡命令「按了没反应」：回调里又借了一次壳

- Symptom: `gui/nsh` 里从原生回调走到壳的命令落空（应用菜单的快捷键、托盘菜单、退出确认卡的按钮）；无头用例不当场失败——引擎线程上炸了，测试接着跑，败在后面一条不相干的断言上，或者干脆绿着。
- Root cause: 壳是 `Cx<Shell>`（`Rc<RefCell<Shell>>`）。这些回调本来就是经 `shell.with(..)` 借着壳跑的；回调里调的全局入口（`shell::show_main`，给再次启动、Dock 点击那种手上没有壳的场合写的）又经 `shell()` 取壳再 `with` 一次——同一线程上重入同一个 `RefCell`，panic 被引擎线程吞成一行日志，命令没做完。同类的另一半：托盘和速览窗的回调经「产品入口那一个」找壳（`shell()`），那一个由产品入口的 `mount` 登记，测试夹具不跑 `mount`，没人登记时回调静默落空。
- Fix: 全局入口只在手上没有壳的场合用。`show_main` 拆成两步：有壳的调用方自己调 `Shell::reveal_main`（把收起期间摘掉的 Dock 图标放回去），再调只动窗的 `show_main_window`。夹具用 `shell::adopt(shell)` 登记产品入口那一个（`shell/tests_quota.rs` 的 `build`）。
- Self-check: 无头输出里出现 `thread 'nsh-engine' panicked`，先查它，别去修后面那条红的断言（`RUST_BACKTRACE=1` 单跑那一条看回溯里是谁借着壳）。从原生回调走到壳的路径每条都要有壳带着真页面的用例（`shell/tests_quota.rs` 的 `application_menu_commands_reach_the_registered_shell`）。新写 `shell::` 下的全局入口函数时先问：调用方此刻是不是正借着壳。

## 2026-12-21 - nsh 抓握拖动：按住卡片正文就能拖走、浮起时卡片横跳——按下点混了两套坐标，还每一步重判

- Symptom: `gui/nsh` 的账号网格里按住额度正文往上挪一点就能把卡拖走（约定是只认卡片头）；按在卡片头靠右处（标题上）起拖，浮起的瞬间卡片横跳一下；网格视图里拖动一度完全不调序。
- Root cause: 三件叠在一起。一，行框登记的是相对父级的框：账号页的卡外面还包着行视图和右键菜单的包装，`draggable` 没包在最外层，登记到的全是 `(0, 0, 卡宽, 卡高)`，所有槽位叠成一处，落点永远在视口外。二，应答器事件（nsh-core `ResponderEvent`）的 `location` 是相对**手指按下去的那个视图**的（TS 的 `locationX/Y`），`page` 才是页面坐标；按下点却按「行框原点 + `location`」算，按在卡片深处的子视图上时 `location` 看着像落在卡片头里，抓握点也跟着错。三，每一步移动都拿此刻的位置重判一次「按在哪儿」，从正文起手挪进卡片头就通过了。
- Fix: 包装层往里传，`draggable` 包在最外层、直接挂在行容器（`scroll_body` / `scroll_grid_body`）上；行容器挂 `on_mouse_move` 记下它在页面上的位置，按下点 = `page − 累计位移 − 行容器的页面原点`，整个手势里不变；鼠标没报过位置（触摸屏）时先不判，挪出起拖距离还没有才退回近似（`gui/nsh/src/chrome/reorder.rs` 的 `press_point`）。
- Self-check: 动过拖动的按下点、行容器的结构或者包在行外面的东西，跑 `chrome/reorder/tests.rs` 的 `a_press_deep_inside_a_header_only_card_never_starts_a_drag` 与 `pages/accounts/tests/wiring.rs` 的 `a_grid_drag_from_the_header_lands_at_the_end_of_a_short_last_row`。新写带拖动的列表，行必须是行容器的直接孩子；凡用应答器事件里的坐标，行里的位置只能从 `page` 换算，`location` 只对贴着行左上角的手柄近似成立。

## 2026-12-18 - 关于页一直「检查更新失败：GitHub API rate-limit cooldown is active」：技能更新检查花光了匿名额度，304 也计数

- Symptom: 0.3.2 及之前，「设置 → 关于」的「检查更新」长时间回 `GitHub API rate-limit cooldown is active`，上一份记录是 `GitHub API rate limit reached`；当天刚发的 0.3.2 一直发现不了，后台也不补查。
- Root cause: 三件事叠在一起。一，`api.github.com` 对未登录请求按出口 IP 每小时给 60 次，每个请求都计数，带 `If-None-Match` 的 `304 Not Modified` 也算——文档原先写「304 不消耗配额」，`cache/github-trees/` 的 ETag 缓存只省流量。二，技能更新检查一轮几十个请求（53 个技能、9 个来源组实测 24 个），每次启动和每个检查间隔各跑一轮，30 分钟的间隔下一小时就是 48～72 个，把额度用光；匿名路径上链路把 403 丢成「传输失败」，技能检查既不认限流也不让路，每一组照打。三，版本检查把任何 403 / 429 都当成限流并写死一小时冷却，而 GitHub 的窗口常常几分钟就重置；失败结果落盘后被当成「24 小时内查过」，后台一小时才醒一次，不再补查。
- Fix: [D-139](./decisions.md#d-139匿名-github-额度里技能更新检查给版本检查让路)。额度读数由 [`github_http.rs`](../crates/ss-core/src/infra/github_http.rs) 从直连应答里统一记（[`github_api_cooldown.rs`](../crates/ss-core/src/infra/github_api_cooldown.rs)），只有应答自己说是限额才算花光、冷却到 GitHub 给的 `reset`；技能检查只剩 10 次时让路；版本检查回 `RateLimited`、不覆盖上一份记录，唤醒改 5 分钟一次，冷却结束自动补查，失败 10 分钟后重试；关于页把这一态写成「稍后自动重试」加几点恢复。
- Self-check: 怀疑额度被花光时先读 `~/.skillstar/state/skills/github_api_cooldown.json`，再打不计额度的 `curl -s https://api.github.com/rate_limit` 看 `resources.core` 的 `remaining` / `reset`。curl 要走和应用同一条出口才作数（TUN、系统代理、`proxy.json` 任一处不同就是两个额度桶），连打几次看 `used` 是否同一个桶。要验 304 是否计数，拿 `cache/github-trees/` 里缓存的 ETag 对同一个 URL 发 `If-None-Match`，比对前后应答的 `x-ratelimit-used`。文档或注释里再出现「304 不消耗配额」「ETag 缓存减少配额消耗」，就地改掉。

## 2026-12-18 - 开了后台运行、关掉主窗，Dock 图标还在：隐藏不动 Dock 图标；摘掉再放回的两个坑

- Symptom: 0.3.1 里打开「后台运行」、点红色关闭按钮，主窗不见了、`⌘Tab` 也不列，Dock 里的图标却一直留着。文档当时写的是「Dock 图标变暗」，macOS 27 上量像素是隐与不隐完全一样。
- Root cause: 后台运行的「藏」是应用级隐藏（`NSApp.hide`），它只管焦点和 `⌘Tab`。Dock 图标由激活策略决定，与隐藏无关；「Dock 图标」开关切的是策略，0.3.1 里只在启动和改开关时动它。
- Fix: 关主窗藏起应用之后另切到 `Accessory`，记在 [`background.rs`](../gui/nsh/ext/skillstar-native/src/shell/background.rs) 的收起状态里（Kit 时是全局 `StowedDockIcon`，nsh 版是 `desktopWiring.ts` 的 `dockStowed`）；把主窗带回屏上的入口（再次启动与 Dock 点击汇合的 `focus_main`、带任务的退出确认、主窗被激活）先放回图标再激活。菜单栏图标留不留按「此刻有没有 Dock 图标」算（`ShellView::dock_icon_shown`）：额度入口关着、图标又被摘掉时，菜单栏图标顶上来当入口，图标放回时再撤。
- 坑一：生产里 `window.root::<ShellView>()` 是空的。GPUI Kit 的 `open_window` 把内容再包一层 `base::Root`，窗口的根是 `Root`，壳在它里面。无头测试的 `mount` 自己写 `Root::new(shell)`，只看得出这一层，按壳找根视图在真机上会静默跳过托盘重算。要 `window.root::<base::Root>()` 再 downcast。
- 坑二：裸可执行文件（`./dev.sh`、`cargo run`）的图标格回来时是通用的 exec 图。启动时 `setApplicationIconImage` 设的图（[app_icon.rs](../gui/nsh/ext/skillstar-native/src/app_icon.rs)）不跟 Dock 重建的图标格走，切回 `Regular` 之后要再设一次；在应用包里那一步是空操作，包里的 ICNS 本来就在。启动时那一次切策略（nsh 的 `run_app`）同样会甩掉它，见 2026-12-27 那条。
- 已知边界: 系统取消隐藏而不激活（「显示全部」）时主窗回到屏上、图标仍摘着，相当于「Dock 图标」开关关着的样子，菜单栏图标留着当入口；点进主窗才放回。
- Self-check: 真机上开后台运行 → 关主窗：Dock 里没有图标；再次启动、托盘菜单「显示 SkillStar」、额度窗里跳进工作台：图标回来且是品牌图；额度入口关着时再做一遍，关窗后菜单栏图标出现、主窗回来后消失。无头测试只钉得住标记的进出与托盘的去留规则（`Tray` 在测试里是 `None`），托盘重算对不对只能上真机。探针里「取消隐藏」「激活」之后隔半秒再读状态，与上一条同理。

## 2026-12-17 - 开了后台运行再关主窗的界面用例，Linux / Windows 的 CI 红在 GPUI 测试窗口的 `not implemented`

- Symptom: [`quit.rs`](../gui/kit/src/shell/quit.rs) 的 `background_run_close_hides_instead_of_quitting` 本机（macOS）绿，Linux CI 的 `cargo test` 红在 `gpui …/platform/test/window.rs` 的 `not implemented`（同一个测试程序 446 过 1 红）；Windows 走的是同一条路。
- Root cause: 开了后台运行关主窗，macOS 走应用级隐藏，别的平台调 `window.minimize_window()`。GPUI 的测试窗口（`platform/test/window.rs`）对 `minimize`、`zoom`、`show_character_palette`、`show_window_menu`、`start_window_move` 不分平台一律 `unimplemented!()`，测试平台的 `hide` 也是。这条用例钉的是 macOS 的隐藏，只在 macOS 上跑过；本机门禁只跑 macOS，两个平台视图一个只查编译、一个只跑 clippy，都不执行别的平台的用例。
- Fix: 用例限定在它验得了的平台（加 `#[cfg(target_os = "macos")]`）。别的平台的关窗路径无头验不了：不为它改生产代码，也不把用例改成绕开 `should_close_main`。
- Self-check: 界面用例会走到最小化窗口、缩放、字符面板、窗口菜单、拖动窗口这几样时，先查 GPUI 测试窗口实现了没有。CI 红在 `platform/test/` 的 `not implemented`、本机却是绿的，就是这一类。

## 2026-12-17 - 开了后台运行后点菜单栏图标，额度窗弹出来时工作台主窗也被带回：`NSApp.hide` 是应用级隐藏，之后任何窗口置前都会被系统取消隐藏

- Symptom: macOS 上打开「后台运行」，关掉主窗（代码调 `NSApp.hide`），再点菜单栏图标或按 ⌥⇧Q：额度下拉窗出现的同时，工作台主窗也回到屏幕上。无头测试驱动不了窗口排序，CI 全绿。和 2026-11-17「展开额度菜单却把主窗口一并带到前台」不是一回事：那条是前台 `focus()` 激活了应用，这条走的是不激活的 `orderFrontRegardless`。
- Root cause: `NSApp.hide` 隐藏的是整个应用，并记下隐藏时在屏的窗口，等取消隐藏时一并放回。之后只要把本应用的**任何一扇**窗口置前，系统就异步取消隐藏，把主窗也带回。它异步生效：置前后立刻读 `NSApp.isHidden` 还是真、主窗 `isVisible` 还是假，过一轮事件循环才翻过来——探针读早了，会得出「只有 `makeKeyAndOrderFront` 才带回主窗」的相反结论。主窗单独 `orderOut` 没有这份名单，之后两种置前都不带回它。
- Fix: 关主窗仍然用应用级隐藏（`cx.hide()`）：焦点交还、`⌘Tab` 不列都靠它；它不动 Dock 图标（macOS 27 上也不变暗），图标是另切到 `Accessory` 才摘掉的，见 2026-12-18 那条。修的是弹额度窗这一步（[`background.rs`](../gui/kit/src/background.rs)、`Tray::present` / `Tray::dismiss`）。应用被隐藏时（后台运行或 ⌘H），置前额度窗之前先把主窗显式 `orderOut`（`stash_hidden_main_window`）：隐藏期间被显式收起的窗口不在带回名单里，系统取消隐藏时主窗不会闪一下。额度窗收起后隔 400 毫秒把应用藏回去（`hide_app_after_popover`），回到隐藏的稳态。不能当场藏：从额度窗跳进工作台（显示主窗、打开账号页、带任务的退出确认）都是先收额度窗、下一步才把主窗带回屏上，而紧跟在 `NSApp.hide` 后面的激活会被系统吃掉——真机上主窗回来了，应用却还是非激活态，键盘留在别的应用里。所以延后一点再看：主窗已经回到屏上，或用户已经切到本应用，就不藏。Dock 图标开关切的是激活策略（`Accessory`），与隐藏无关。
- 走不通的路: 把关主窗改成「只 `orderOut` 主窗，再 `NSApp.deactivate()`」。真机上 `deactivate` 之后应用仍是激活态（`NSApp.isActive` 为真）却没有窗口，键盘焦点悬空，用户原来的应用拿不回焦点；应用也没隐藏，`⌘Tab` 会列出一个没有窗口的 SkillStar。应用级隐藏没有这两个问题，别绕开它。
- Self-check: 真机上：开后台运行 → 关主窗 → 点菜单栏图标，只弹额度窗，键盘焦点仍在原来的应用；收起额度窗后应用回到隐藏；从额度窗跳进工作台，主窗回到屏幕且应用是激活态；⌘H 之后再呼出一次，同样只弹额度窗。无头测试只能钉住决策（`background_run_close_hides_instead_of_quitting`、`tray_icon_stays_without_quotas_only_where_it_is_the_only_way_in`）。用探针核对 AppKit 的隐藏 / 置前 / 激活语义时，每个动作之后隔半秒再读状态：取消隐藏是异步的，`hide` 之后紧跟的激活是否生效也要隔一轮才看得出。

## 2026-12-17 - 给界面 crate 加单元测试，`#[test]` 报 `recursion limit reached while expanding #[test]`

- Symptom: 在 [`chrome/mod.rs`](../gui/kit/src/chrome/mod.rs) 末尾加 `mod tests { use super::*; … }`，里面写再简单的 `#[test]` 也编不过：`cargo test -p ss-gui-kit --locked` 报 `recursion limit reached while expanding `#[test]``，位置指向测试函数本身；删掉这个模块就绿。
- Root cause: 模块顶部的 `use gpui_kit::*` 把 gpui 的 `test` 属性宏（`#[gpui::test]`）一并引进了作用域，`use super::*` 又把它带进 `tests`。按名解析时 glob 引进的宏压过内置的 `#[test]`，于是写下的 `#[test]` 用的是 gpui 的测试宏；它展开出的函数再挂 `#[test]`，在同一个作用域里又解析回 gpui 的宏，一直展开到上限。
- Fix: 测试模块不 glob 父模块，只列用到的名字（`use super::{…};` 加上需要的 `gpui_kit::px` 之类），`#[test]` 落回内置宏。要 GPUI 的测试上下文就显式写 `#[gpui_kit::test]`。`tests/` 下的集成测试没有这层 glob，不受影响。
- Self-check: 见到这条报错，看测试模块能不能顺着 `use super::*` 摸到一个 `use gpui_kit::*` 的祖先：能就是它。把 glob 换成逐个导入后编过，即可确认。

## 2026-12-17 - 从托盘「需关注」定位账号后，末尾那张卡被卡在视口外半截：落位按各行的天然高度算，画完才向最高行看齐

- Symptom: 账号页网格视图没勾选任何账号时（选择栏不出现，视口比常驻时高 54 pt），点额度下拉窗的「需关注」跳到末尾的问题账号，那张卡只露出上半截，下半截在视口外（`attention_opens_the_problem_account_and_dismisses_quota` 断言卡片中心落在 `acct-scroll` 里，红）。视口矮几十 pt 时余量够，一直看不出来。
- Root cause: 落位（[`list.rs`](../gui/kit/src/pages/accounts/view/list.rs) 的 `account_rows`）发 `scroll_to` 的那一轮，网格各行还是各自的天然高度（带重授权条的行比普通行高），gpui 列表据此把目标行摆到视口底；这一轮画完后「行向最高行看齐」（`min_h(tallest)`）才生效，普通行长高，内容整体下移而滚动锚点不动，末行滑出视口。旧逻辑只在下一帧无条件重落一次，那一帧行高还没变；行高变了之后再没有人重落。首帧还有第二个变量：宽度没测到，列数先按默认值算，下一帧才对。
- Fix: 落位记下发出那一轮的列数与行高（`Landing { columns, height }`），每轮渲染先比这两样：变了就按新条件重落并再排一轮，都没变算落定、清掉。落定必须清：否则以后任何一张卡长高都会把列表拉回旧目标，而且「重落 → 通知 → 再渲染」停不下来。换了一组账号、或目标已不在可见集合里，也清。
- Self-check: 定位末尾账号后断言整张卡的角都在 `acct-scroll` 里（不只是中心点），再滚回顶部、把别的卡改高，断言列表还停在顶部（`revealed_account_lands_fully_inside_the_viewport_and_the_landing_settles`）。两个变异各自必红：落位只比列数不比行高，第一步红；落位永不清掉，第二步红且用例死循环挂住。写这类「等下一轮再判断」的逻辑，落定条件就是终止条件。

## 2026-12-16 - GUI 与账号域一起编译后 JSON 顺序变化

单独运行账号测试时，JSON 对象通常按键排序。整个工作区启用 GPUI 依赖的 `serde_json/preserve_order` 后，对象改按插入顺序遍历。依赖原顺序的模型额度、语言回退、Qoder CN 文件输出必须显式排序。用 `cargo test --workspace --locked` 覆盖依赖特性合并后的行为。

## 2026-12-13 - 切到紧凑视图后断言「各行卡片等高」读到中间态：头几帧里最高的那张卡也只有骨架那么高

- Symptom: CI 的 macOS 运行器上，[`accountGrid.test.tsx`](../gui/src/pages/accounts/accountGrid.test.tsx) 的「cards across all rows share the tallest card height…」红在紧凑视图那一段：刚等到 26 号卡和 30 号卡等高，下一条断言却是 `expected 100 to be 114`，而与 26 号卡同一行的 27 号卡已经是 114。本机门禁两遍、Linux CI 都绿，本机怎么跑都复现不了。
- Root cause: 等高靠每行报上来的自然高度取最大值，再用最小高度把各行撑开（[`views.tsx`](../gui/src/pages/accounts/views.tsx) 的 `uniformRowHeight`）。视图刚切过去的头几帧里，所有卡都只有骨架那么高，最高的那张也是；那一刻「两张卡等高」就成立，`waitUntil` 于是返回。随后窗口行挂上来、行高再长，而且是一张卡一张卡地撑开，断言的几次 `app.layout()` 就落在不同的帧上。快的机器上这几帧并成一帧，所以本机看不到。
- Fix: 量布局的用例等布局停下再读数。先等最高的那张卡内容挂齐（`app.waitFor("id:<卡> >> text:<最后一行的文案>")`），再等读数连着几轮都不变（同文件的 `waitLayoutSettled`：`app.wait` 轮询六轮），断言本身不变。`waitUntil` 是每次渲染后重看条件，页面静止后不再求值，所以「连续几次渲染读数不变」不能写进它的条件里。
- Self-check: 断言布局的用例里，等待条件只比较某一次读数（`waitUntil(() => a.height === b.height)`）就是这一条，`expected X to be Y` 的两个数又恰好是矮卡与高卡的高度。本机复现：`/usr/sbin/taskpolicy -b nsh test <文件> --filter "<用例>"` 把测试引擎降到后台优先级（机器上有负载时才够慢）。验证修法：量「等待返回之后的三百毫秒里读数还变不变」，旧的等待在变、新的不变。

## 2026-12-12 - 拖过卡片或侧栏行之后，第一次点「1/N」展开 / 选中没反应：平台已取消那次按下，代码又自己吞了一次点击

- Symptom: 额度下拉窗里把某张 Agent 卡上下拖过改序，松手后再点它标题行右侧的「1/N」展开胶囊，卡片不动、备选抽屉不出来；再点第二下才展开。侧栏 Agent 行拖完再点同一行也一样，第一次不选中。别的卡、别的行不受影响。
- Root cause: `AgentQuotaCard` 与 `RailAgentRow` 各自留了一个 `swallowPress` 布尔，`onPanEnd` 里按 `|translation.y| >= 6` 置真，`onPress` 开头见到它就置回假并 return，想「吞掉拖动松手后那一次 onPress」。但 nsh 的平台层在指针离开按下点超过 `PRESS_SLOP`（10pt）时已经 `cancel_press`，拖动松手根本不产生 `onPress`；这个标记于是留到下一次真正的点击，把那次点击吃掉。
- Fix: 拖动手势只做 `onPanEnd`，点击只做 `onPress`，不在应用层自行记录、补吞按下。[`quotaPopoverParts.tsx`](../gui/src/pages/accounts/quotaPopoverParts.tsx) 的卡片标题行与 [`rail.tsx`](../gui/src/pages/accounts/rail.tsx) 的侧栏行都删掉了 `swallowPress`；两条拖动回归用例在末尾补点同一张卡 / 同一行。
- Self-check: 组件同时挂 `pan` 与 `onPress` 时，先确认平台是否已按 `PRESS_SLOP` 取消按下（nsh 0.9 的 macOS / Windows / Linux 都会），拖动后没有 `onPress` 到达。测试里 `app.drag(...)` 后立刻 `app.press(...)` 同一目标，必须一次就生效；把被测 `onPress` 换成空操作，这条用例应变成「没选中 / 没展开」。

## 2026-12-12 - macOS 上给弹窗遮罩加背景模糊：页面要么被一整块灰板盖住，要么模糊在淡入结束时才出现

- Symptom: 给遮罩写 `backdropFilter: "blur(20px)"`，真机上后方的页面整张不见，只剩一块近不透明的灰板和几点色斑，半径给多少都一样。把模糊和压暗写在同一层、照旧淡入，则淡入的 200 ms 里页面是锐的，淡入一结束模糊才整层出现。两种在无头测试里都看不出来：无头引擎不画背景滤镜。
- Root cause: 两条都出在 nsh 的 macOS 画法（`nsh-platform-macos` 的 `visual.rs`）。① 不带 `maskImage` 的 `backdropFilter` 是 `NSVisualEffectView` 系统材质：AppKit 自己定半径并染色，写的半径不读；带 `maskImage` 才是只留高斯模糊的那条路，按写的半径画、不染色。② 透明度落在视图自己的图层上，而图层透明度不到 1 时系统不画它里面的背景视图，模糊于是只在淡入结束的那一帧出现。
- Fix: 遮罩只有一处（[`chrome/dialog.tsx`](../gui/src/chrome/dialog.tsx) 的 `PromptVeil` 与 `promptVeilStyle`）。虚化层透明度恒为 1，不挂底色、不吃指针；压暗是另一层，淡入写在它身上；macOS 上虚化层带一张全不透明的 `maskImage`。不淡入的遮罩（设置弹窗的 kit `Dialog`）两层合成一个样式。
- Self-check: macOS 上写 `backdropFilter` 先确认带 `maskImage`。要淡入的视图不直接挂 `backdropFilter`，淡入写到另一层上。动过遮罩就在 macOS 宿主上深浅各出一张图（`nsh test --target macos`）。

## 2026-12-12 - ZCode 卡只剩临时套餐那一条额度，基本套餐的 5 小时与周不见了：一个账号有两份订阅，两张额度表却被当成互为回退

- Symptom: 账号领了一份临时的 Start Plan（「ZCODE WEEKEND BUILD」）之后，ZCode 卡上只剩它那一行（`GLM-5.4 … 1d 18h`），GLM Coding Max 的 5 小时与周额度整张不画。重置卡那一行照常读得到（业务令牌是好的），官方客户端里两份订阅各有各的数。
- Root cause: `snapshot_from` 把两条授权通道读回的额度表当成同一样东西的两种来源：余额表（JWT 通道，Start Plan）一有窗口就用它，配额上限（业务通道，Coding Plan）只在余额表为空时补位。官方客户端不是这个模型——Start Plan 与 Coding Plan 是两个 provider、两份订阅，同一个账号可以同时有。那条规则写下时本机账号只有一份订阅，两条通道从没同时带回过内容。
- Fix: 两张表并列，都读到就都画，配额上限在前（[`usage/fetch/zcode_parse.rs`](../crates/ss-accounts/src/usage/fetch/zcode_parse.rs) 的 `snapshot_from`）；余额行按 `entitlement_id` 对上它那份发放，`period: one_time` 的一次性发放记成到期型窗口。契约见 [Usage](./features/usage/README.md) 的 zcode 行。
- Self-check: 卡上缺的那一类额度官方客户端有 → 先只读抓一遍两条通道各自的表（`billing/balance` 与 `quota/limit`），两份都非空就是合成的问题，不是读取的。给一家写「A 读不到才用 B」的回退之前，先在上游或官方客户端里确认 A、B 真是同一样东西的两种来源，而不是同一个账号的两份额度。

## 2026-12-12 - DeepSeek 浏览器登录走完了，换票那一步只说「`auth_exchange: HTTP 422`」：平台在换票上非要 `x-client-platform` 不可

- Symptom: 「添加账号 → OAuth 授权」里浏览器登录、授权、回跳都完成了，卡片上红一条 `login rejected: DeepSeek auth_exchange: HTTP 422`，侧栏账号数还是 0。前一步 `auth_init`、作废的 `auth_cancel`、读资料与读余额不带任何身份头都照常回答，所以看着像授权码或回跳出了问题。
- Root cause: 官方客户端每个平台请求都带五个 `x-client-*` 头，其中 `x-client-platform` 只在 `auth_exchange` 上是必填，缺了就回 422（2026-12-12 实测，逐个去掉试过：另外四个不带也放行）。SkillStar 一个都没带，依据是别的几步不带也回 200——那只是试过的那几步。422 是参数校验失败，正文是 `{"detail":[{"loc":"header.x-client-platform"}]}`，不是 `{code, msg, data}` 信封，报错里于是一个字都没有。取值只认官方客户端报的那三个（`web` / `desktop-win` / `desktop-mac`），自报别的名字同样 422。
- Fix: 登录的三次调用（`auth_init`、`auth_exchange`、`auth_cancel`）都带 `x-client-platform`（[`oauth/agents/deepseek_envelope.rs`](../crates/ss-accounts/src/oauth/agents/deepseek_envelope.rs) 的 `login_headers`）：macOS 报 `desktop-mac`、Windows 报 `desktop-win`、别的系统报 `web`（官方客户端没有桌面平台时报的那个值）。其余四个头照旧不带——不报官方客户端的版本号。参数校验失败点名的字段进报错（`decode` 读 `detail[].loc`，`refused` 接在状态码后面）：以后再撞上同一种失败，报的是 `DeepSeek auth_exchange: HTTP 422: header.x-client-platform`。
- Files: `crates/ss-accounts/src/oauth/agents/deepseek_envelope.rs`、`crates/ss-accounts/src/oauth/agents/deepseek.rs`。
- Self-check: 「这一步不带某个头也回 200」只对试过的那一步成立，别推广到同一条腿的别的步骤——换票要真人授权，最容易漏；接口这一层拿假授权码打一次真实的 `auth_exchange` 就能验（回 `biz_code 1 / INVALID_CODE` 才算过了参数校验）。平台回 422 先看正文有没有 `detail[].loc`，它点名的那一项就是缺的。两份真实回答落在 `crates/ss-accounts/tests/fixtures/deepseek/`（`exchange_without_platform.json`、`exchange_invalid_code.json`），`a_refused_exchange_names_the_field_the_platform_missed` 与 `a_dead_code_is_refused_by_the_business_code` 钉着。平台哪天连 `auth_init` 或 `auth_cancel` 也要这个头，不用改代码：三次调用共用 `login_headers`。

## 2026-12-12 - DeepSeek 的额度读取一直「稍后重试」的 429，或者登录失效却报「读取失败」：网关按 UA 拦脚本，失效写在 2xx 的正文里

- Symptom: 用 `curl` 或 Python 探 `platform.deepseek.com` 一律回 HTTP 429 的 HTML 页（`Error - Request Blocked`），看着像被限流；同一个请求不带 User-Agent 就 200。另一头：令牌作废后，接口可能回 HTTP 200、正文里却是 `{"code":40003,…}`，只看状态码会把它当成「答复认不出」。
- Root cause: 平台前面是华为云 WAF，按 User-Agent 拦脚本：`curl/…`、`Python-urllib/…` 被拦，空 UA、`node`、`SkillStar/0.0.7` 放行（2026-12-12 实测）。回答是两层信封 `{code, msg, data: {biz_code, biz_msg, biz_data}}`，业务码放在正文里；登录失效有两种写法——带令牌的请求回 HTTP 401，或 2xx 里顶层 `code` 为 `40003`——官方客户端两种都当登录失效。没带令牌的请求（登录的几步）遇上它们只是这一次被拒，不牵连任何已存的账号。
- Fix: 登录与额度读取都不设 UA，走共享客户端的默认（[`oauth/agents/deepseek_envelope.rs`](../crates/ss-accounts/src/oauth/agents/deepseek_envelope.rs) 的 `account_headers`）。信封只在一处读（同文件的 `decode` / `data_of`，「这次请求带没带令牌」是它的一个参数）：401 与 `40003` → `AuthRequired`，429 与 5xx → `Transient`，其余 → `Unreadable`。
- Files: `crates/ss-accounts/src/oauth/agents/deepseek_envelope.rs`、`crates/ss-accounts/src/usage/fetch/deepseek.rs`。
- Self-check: 探这个平台别用 `curl` 的默认 UA；回 429 先看正文是不是 HTML——是，就是被网关拦了，不是限流。改分类只改 `data_of`，别在额度读取里另写一张表：`an_expired_login_is_401_or_code_40003_on_a_request_that_carried_the_token` 与 `a_busy_platform_is_transient_and_anything_else_is_a_refusal` 钉着三态。哪天要给 DeepSeek 的请求带上 UA，先拿那个 UA 对着真实平台读一次余额。

## 2026-12-12 - 往 DeepSeek Harness 的凭据文件里只添一段，官方客户端就不认这份文件：空文档一写就得带上 `version: 1`

- Symptom: 机器上 `~/.dsh/.credentials.yaml` 是空的（或只有空白）时切号，只往里写 `records:` 一段；DeepSeek Harness 读它时报「uses the pre-release flat layout」，登录等于没写进去。另一头：整份解析再重新序列化的写法会把设备号、浏览器会话与用户存的 API key 挪位置、换写法。
- Root cause: 官方客户端（`@deepseek-ai/dsh-credentials-local`）把**空**文档当空库、不要求版本号，非空文档却必须标着 `version: 1`，否则拒绝加载；它自己每次写都先给文档盖上这个版本号。文件里还有不属于这一条登录的记录，只认那一条 `deepseek-account-platform/default`。
- Fix: [`switch/deepseek_store.rs`](../crates/ss-accounts/src/switch/deepseek_store.rs) 只做文本级的改动：认得出官方客户端的排版（LF、块式、两格缩进、没有注释与文档标记、`version: 1`）才动，只重写那一条记录所在的行；空文件从头写整份，和文件不存在时一样。写之前用 YAML 解析器把改前、改后各读一遍，核对「除了那一条记录，别处一件没变」，核对不上就不写；认不出的排版、没有版本号的文档一律拒绝，不猜着改。落盘照官方客户端的写锁与原子写（[`switch/deepseek_lock.rs`](../crates/ss-accounts/src/switch/deepseek_lock.rs)）：锁是 `<文件>.lock`，内容是持有者的 pid，最多等 30 秒，持有者的进程已经退出才接管；临时文件一创建就是 0600——官方客户端在非 Windows 上不读同组或其他用户可读的这份文件。
- Files: `crates/ss-accounts/src/switch/deepseek_store.rs`、`crates/ss-accounts/src/switch/deepseek_lock.rs`、`crates/ss-accounts/src/switch/deepseek.rs`。
- Self-check: 动这块前把真机文件的脱敏副本（`crates/ss-accounts/tests/fixtures/deepseek/credentials_redacted.yaml`）当标准：`rendering_replaces_the_one_record_and_leaves_every_other_line_as_it_was` 钉着「只换一行」，`an_empty_file_gets_the_whole_document_the_client_would_write` 钉着空文件写整份。官方客户端升了版、文件的排版变了（缩进、引号、注释），`layouts_the_client_never_wrote_are_refused` 会红在「认不出」上——那是对的：先对着新版的写法核一遍，再放宽 `recognize`。读的一侧不看这些（能读到那一条记录就导入），只有写的一侧这么严。

## 2026-12-12 - OpenCode 卡片有 Go 的三条窗口却没有 Zen 余额：余额端点对 API key 一律回 403

- Symptom: 用粘贴的 API key 添加 OpenCode 账号后，卡片上有 5h / Weekly / Monthly 三条窗口，却没有 Zen 的余额读数，右上角也没有套餐徽标、左下角没有到期日；账号没有标失效，也没有报错。
- Root cause: Zen 的余额端点是 OpenCode Console 网页端的（`{console}/api/billing/status`），官方 CLI 不读它，它也只认在 Console 登录过的会话：对 API key 一律回 403 `{"_tag":"Forbidden"}`（2026-12-12 用本机一枚 service-account key 实测，带不带组织头、两种组织头都一样）。额度读取把这一路当「读不到」而不是失败——不报错、不标重授权，只把被拒的时刻记进 `provider_state.zen_denied_at`，一天内不再多问。订阅状态端点（`{console}/api/go/status`，徽标与到期日读它）同属 Console 自己的这一族，对 API key 同样回 403：额度读取对 API key 干脆不问，key 的卡上这两格就是空的。
- Fix: 读不到就是没有这一格，不拿别的数顶替。要 Zen 的余额、档位与到期日，走设备授权的浏览器登录（OAuth 那一路 2026-12-12 已在真实账号上读到：余额 200、订阅状态 200）。
- Files: `crates/ss-accounts/src/usage/fetch/opencode.rs`、`crates/ss-accounts/src/usage/fetch/opencode_parse.rs`。
- Self-check: 动 OpenCode 的额度读取前先分清两种凭据各读哪些端点：Go 的窗口两种凭据读同一个端点，API key 不带组织头；Console 自己的端点（余额、订阅状态、`/api/user`、`/api/orgs`）只对登录的会话开口，API key 只认 `/api/v2/me`，请求头的名字也不同（网关是 `x-opencode-org-id`，Console 是 `x-org-id`）。余额与订阅状态那两路永远是尽力而为，它们的任何回答都不能让整次读取失败。排查「卡上少一格」：先看账号库索引里这一行的 `usage.error` 与 `credentialKind`——有 `usage unavailable` 才是读失败，`api-key` 的行没有 Zen 余额、徽标与到期日是上游的权限，不是漏做。

## 2026-12-10 - 带刻度滚轮的鼠标滚动「慢」：Chromium 的滑行曲线叠在系统原生的四分之一步长上

- Symptom: 带刻度滚轮的鼠标在所有页面滚动都显得慢：一格只挪一点，还要滑一会儿才停。触控板没有这个感觉。不是掉帧：同一台机器上量快速手势滚动，主线程每帧约 1.8–2.3 ms（`./dev.sh` 的 debug 构建，nsh 的依赖没优化）对 1.2–1.4 ms（依赖优化），都在 120 Hz 的预算内。
- Root cause: 滚动容器都开了 `smoothWheel`，步长却用 nsh 的平台默认值。刻度滚轮按「行」上报：nsh 在 macOS 上一行走 10 pt，与 AppKit 的 `NSScrollView` 一致（实测：同一个一行事件，原生滚 10 pt 并立即到位）；Chromium 对同一个事件走 40 px（`ui/events/cocoa/cocoa_event_utils.h` 的 `kScrollbarPixelsPerCocoaTick`），而 `smoothWheel` 的滑行正是照 Chromium 的曲线做的。曲线按 Chromium 的时长走、距离却只有四分之一：在 macOS 宿主里给技能列表发同一个一行事件，修前单格 10 pt、滑约 200 ms 才停，连滚 12 格只走 120 pt；旁边的浏览器和编辑器一格就是 40。
- Fix: `gui/src/chrome/wheel.ts` 给出 `WHEEL_LINE_HEIGHT`（macOS 40，其他系统 0，即平台默认），每个滚动容器在 `smoothWheel` 旁写 `wheelLineHeight={WHEEL_LINE_HEIGHT}`。触控板手势走系统自己的路径，这两个属性都不读。修后同一个事件单格 40 pt，滑行时长不变，连滚 12 格 480 pt。
- Files: `gui/src/chrome/wheel.ts`，`gui/src/pages/` 下带 `<Scroll>` / `<List>` 的文件。
- Self-check: 新加滚动容器时 `smoothWheel` 与 `wheelLineHeight={WHEEL_LINE_HEIGHT}` 成对写；`grep -rn smoothWheel gui/src --include='*.tsx'` 与 `grep -rn 'wheelLineHeight={WHEEL_LINE_HEIGHT}' gui/src --include='*.tsx'` 条数应相等。别的 nsh 应用在 macOS 上嫌滚轮慢，先看这一对。刻度滚轮的手感要实测：`nsh test` 的 `app.scroll` 是触控板手势（像素、带 phase），不走这条路；从进程外用 `CGEvent.postToPid` 发的刻度事件也不进 nsh 的滚动视图。进得去的是 nsh 测试代理自己的做法：在宿主进程内把一行的 `CGEvent`（`CGEventCreateScrollWheelEvent2`，Line 单位，不带 phase）包成 `NSEvent`，交 `window.sendEvent:`。自己起的开发宿主可以用 `DYLD_INSERT_LIBRARIES` 注入一个小动态库，按时刻表发；宿主照常带 `--background --fps` 起，`nsh test --attach` 轮询 `app.layout` 量位移，一格多少 pt、滑多久都读得出来。帧耗时能量：宿主带 `--fps` 启动，日志一行一秒（`frame` 是主线程每帧毫秒数，`over` 是超出一帧刷新周期的比例），开发宿主在连上 dev server 后把日志转给 `nsh dev -v` 的终端。

## 2026-12-10 - 钩子在链接 worktree 里把宿主仓库的 `GIT_DIR` 传给夹具：`test_ci_scope.py` 把真仓库标成了 bare

- Symptom: 在 `git worktree add` 出来的链接 worktree 里 `git commit`，`pre-commit` 钩子报 `CI fast path ... FAILED`，同时主仓库出事：`git status` 报 `this operation must be run in a work tree`，`.git/config` 多了 `core.bare = true`、`[user]` 被改成 `CI scope <ci-scope@example.invalid>`、多出 `commit.gpgsign = false`，还多出一个叫 `topic` 的分支。链接 worktree 自己也变了样：它的 HEAD 被改指 `topic`，索引被夹具的换掉，原来停在哪条分支上、那条分支就被挪到夹具的提交上（游离 HEAD 的话挪的是 HEAD）。两个工作树里的文件都不会坏。在主工作树里提交没有这个现象。
- Root cause: git 给钩子的环境变量在两种工作树里不一样：主工作树里是相对的 `GIT_INDEX_FILE=.git/index`，没有 `GIT_DIR`；链接 worktree 里是绝对的 `GIT_DIR=<仓库>/.git/worktrees/<名字>` 和绝对的 `GIT_INDEX_FILE`。`test_ci_scope.py` 用 `subprocess.run(["git", …], cwd=临时目录)` 建一次性仓库，没有剥这些变量，夹具的 `git init`、`config`、`add`、`commit`、`checkout -b` 就全落在真仓库上；相对的 `.git/index` 一换目录就失效，所以主工作树里没事。Rust 侧的测试都经 `ss_core::infra::path_env::command_with_path` 跑 git，由它剥掉 `HOST_GIT_ENV_VARS`（见下面 2026-09-02 那条：测试继承 hook 的 `GIT_DIR` 污染真实仓库）。那条规矩只落在了 Rust 里，2026-12-08 新写这个 Python 测试时没带上；`pre-commit` 和 `pre-push` 两个钩子都会跑它。
- Fix: 测试里凡是起 git 子进程的地方都带上 `fixture_env()`，它去掉的七个变量与 Rust 侧的清单相同；跑 `ci_scope.sh` 的那一次也一样。另加一条回归测试：带着指向另一个仓库的 `GIT_DIR` 提交，断言提交落在夹具里、那个仓库原样。
- Files: `scripts/internal/test_ci_scope.py`。
- Self-check: 写「建一次性仓库」的测试，起 git 子进程时剥掉宿主的 git 变量，别让 `cwd` 单独承担隔离。验收别只在普通 shell 里跑，再带着 `GIT_DIR` 跑一遍：拿一个草稿仓库 `git worktree add --detach`，把它的 `.git/worktrees/<名字>` 和其中的 `index` 当 `GIT_DIR`、`GIT_INDEX_FILE` 传给测试，跑完草稿仓库的 `config` 和引用必须原样。回归测试自己的断言也要走剥过变量的环境，否则在钩子里它查的也是别人的仓库。万一又中了，不用动工作树里的文件，照现象逐项改回：`git config --unset core.bare`，`user.name` / `user.email` 改回原值（照最近一次提交的作者），删掉 `commit.gpgsign`，删掉 `topic`；被挪的分支照 `git reflog show <分支>` 挪回去，游离的 `git reset --hard` 回原提交。临时 worktree 改完配置后直接 `git worktree remove --force`。

## 2026-12-10 - nsh 编桥的那一遍不读仓库的锁文件：rmcp-macros 浮到 3.13.0，三个系统同时编不过

- Symptom: 只改了版本号的提交推上 main，`ci.yml`、`windows-ci.yml` 和 Release 空跑的红在同一步（`Check, test, and build nsh GUI` / `Build nsh GUI bundle`）：`crates/ss-mcp/src/protocol.rs` 里 `#[tool_handler(router = self.tool_router)]` 报 ``error[E0425]: cannot find function `reject_cursor` in module `rmcp::handler::server::common```。它前面是一句 `Locking 754 packages to highest Rust … compatible versions`，编的是 `rmcp v3.4.0` 配 `rmcp-macros v3.13.0`。
- Root cause: `nsh check` / `nsh build` 编 Rust 桥分两遍：先按仓库的 `Cargo.lock` `cargo check` 桥（这一遍是绿的），再为统一 feature 生成 `gui/.nsh/rust/hack`（`nsh-app-ss-gui-bridge-hack`）编一遍。第二遍是一次独立的依赖解析（754 个包，仓库锁文件里是 688 个），每个包都取当下最新，与 `Cargo.lock` 无关。根清单把 `rmcp` 钉在 `=3.4.0`，但 rmcp 3.4.0 自己的清单对 `rmcp-macros` 的要求是 `version = "3.4.0"`（即 `^3.4.0`），宏包于是跟着上游走。`rmcp-macros 3.13.0` 在 2026-12-09 22:53（北京时间）发布，它生成的代码调用了 rmcp 3.4.0 里没有的函数。上游发布之后 main 上照样有绿的推送：缓存命中、清单没变的那一轮不重新解析这一遍；第一个动了清单或锁文件的提交才把它翻出来。
- Fix: 根 `Cargo.toml` 的 `[workspace.dependencies]` 加 `rmcp-macros = "=3.4.0"`，开启 rmcp `macros` 特性的 `ss-mcp` 直接依赖它（`workspace = true`）。多出这条要求，不带锁的解析也只能选 3.4.0。仓库锁文件里 `rmcp-macros` 本来就是 3.4.0，带 `--locked` 的构建一个包都没变。
- Files: `Cargo.toml`、`crates/ss-mcp/Cargo.toml`、`Cargo.lock`。
- Self-check: 经 `nsh` 编的桥，依赖版本不受 `Cargo.lock` 约束，钉版本要钉成**直接依赖**，别指望传递依赖的要求或锁文件。动 `rmcp` 或 `rmcp-macros` 的版本时两个一起动。想在本地看那一遍会解析出什么：拷一份不带 `Cargo.lock` 的树，跑 `cargo generate-lockfile --offline`，再 `grep -A1 '^name = "rmcp'`；离线只能看到本机缓存里已有的版本，CI 联网取到的可能更新。红了的日志里认这一句 `Locking … packages`：有它，说明红的是这一遍的解析，不是仓库锁着的依赖。

## 2026-12-09 - 升到 nsh 0.9 后六条界面用例报 `… is covered: a press there reaches …`：它们一直按在用户按不到的地方

- Symptom: 依赖升到 nsh 0.9.0，`nsh test gui` 834 条里红 6 条，都是同一句 `ERR_NSH_TEST_COVERED`；0.8.1 下全绿。报错的按压有三种：点弹层遮罩（`github-sign-in-veil`、`id:import-modal-veil`），按被模态盖住的装置按钮（`host-drop-job`、`host-release-commit`），按被浮层挡住或压在对话框下面的按钮（`notice-close`、`id:pack-cancel`）。
- Root cause: ① 0.8.1 的无头命中判定对「自己监听按压的遮盖物」放行，按压被原样派发给它底下的目标。这几条用例验证的其实是用户做不到的操作：弹层卡片吞掉按压、模态盖住了装置按钮、对话框盖住了 toast。0.9（上游 #5072）改成目标接收指针时一律报遮盖。② 「遮罩 + 全屏居中层 + 卡片」这种弹层（`githubSignInSlot`、`importModalSlot`）里，居中层铺满窗口、`pointerEvents` 是默认值。运行时只把挂了监听的视图当按压目标，点卡片外会落到遮罩上；无头判定不跳过无监听的视图，居中层把整张遮罩盖住，于是遮罩上落在哪儿都报遮盖，报出来的还是居中层的第一个文本（卡片标题）。③ 容器自己处理按压、卡片是它子元素的弹层（`group-editor-veil`）不受这条规则约束：子元素算「够得着」，默认点中心仍落在吞按压的卡片上，不报错，但用例什么也没验证。
- Fix: ① 点遮罩的用例带 `position`，点卡片之外的那块：`app.press("github-sign-in-veil", { position: { x: 8, y: 8 } })`。② 两处弹层的居中层写 `pointerEvents: "box-none"`（运行时等价，无头判定才和运行时一致）。③ 被模态盖住的装置动作走 host 通道：装置 `host.on("harness", …)`，用例 `app.host.send("harness", { action })`，对应的装置按钮删掉。④ 关 toast 放到对话框关闭之后——对话框在 Overlay 层，压着 toast。⑤ 只为收尾、没有断言的按压删掉。⑥ `group-editor-veil` 那条同样改成点卡片之外，让它真的验证提交期间遮罩不关窗。
- Files: `gui/src/pages/my_skills/{githubSignInSlot,importModalSlot}.tsx`、`gui/src/pages/my_skills/{githubSignIn,importModalSlot}.test.tsx`、`gui/src/pages/skill_cards/{createGroup.test.tsx,createGroup.test.host.tsx,skillCardsPage.test.tsx}`、`gui/src/shell/desktopShell.{test,test.host}.tsx`、`gui/src/pages/mcp/mcp.test.tsx`。
- Self-check: 见到 `X is covered: a press there reaches Y`，先看 Y 是谁：是目标的子元素（卡片）就把落点挪到没被盖住的部分；是模态盖住了装置按钮就改走 host 通道；是别的浮层就调顺序。落点挪到哪儿都命中同一段文本时，盖着的是一张没有 testID、铺满屏幕的容器，给它写 `pointerEvents: "box-none"`。改完做一次变异验证：把被测的 `onPress` 换成空操作，用例必须变红——这几条在 0.8.1 下是绿的，却什么都拦不住。

## 2026-12-17 - 图标迁移后 Windows 构建成功却缺少程序图标和版本

根构建脚本在资源嵌入失败时只告警。旧图标路径失效后，`cargo check` 仍然成功，打包时才会因文件缺失或版本校验失败而退出。构建脚本和两端安装脚本共用 GPUI Kit 品牌目录。运行 `cargo test -p ss-bin --test host_bundle_build --locked` 检查引用，再查看 Windows 构建日志中是否出现 `could not embed`。

## 2026-12-17 - Windows 构建找不到托盘的模板图标接口

在 macOS 上编译通过的 `TrayIconBuilder::with_icon_templated` 只存在于 AppKit 后端。`if cfg!(...)` 的两个分支都要通过类型检查。托盘图标的生成与设置均用 `#[cfg]` 分开编译。修改平台代码后还要对照 Windows 目标检查，Linux 镜像不会编译托盘。已配置 MSVC SDK 的 macOS 可用 `cargo xwin check --locked -p ss-gui-kit --target x86_64-pc-windows-msvc`。

## 2026-12-08 - 平台门后面的代码，本机 clippy 看不见：零基线第一次在 Linux 上才遇上它们

- Symptom: 推上去的提交本地门禁全绿，Linux CI 红在 clippy 棘轮：`crates/ss-accounts/src/switch/client_restart.rs` 的 `#[cfg_attr(not(target_os = "macos"), allow(dead_code))]` 报 `allow` attribute without specifying a reason。clippy 在第一个出错的 crate 就停了，照着这一处修完再推，Linux 上还会接着红三次：`gui/native/src/quota_shot.rs` 有三处同样的放行；`workbuddy_build_tests.rs` 顶部有一个只有 macOS-only 测试在用的 `use std::path::Path`，在 Linux 上是 unused import；`gui/host/src/lib.rs` 里桌面宿主专用的八个常量与函数，在 Linux 上全是 dead code（那个平台只剩替身 `run`）。
- Root cause: 这些属性和代码都在平台门后面。`not(target_os = "macos")` 的属性在 macOS 上不生效，只有 macOS 用到的东西在 Linux 上没人用；本地门禁跑在 macOS 上，clippy 对它们视而不见，而整个仓库里跑 clippy 的只有 Linux CI（`ci.yml` 的 `test-linux`）。以前棘轮基线是 153，这些警告一直被基线吞着；D-132 把基线降到 0 时只在 macOS 上量过，Linux 视图下的这些是第一次被数。
- Fix: 四处放行都带上 `reason`（`zcode_store.rs` 里只在别的系统上才生效的那一处一并补上，规则是每个 `allow` 都带）；测试里的 `Path` 改成就地写全路径；`gui/host/src/lib.rs` 顶上加一条只在「既不是 macOS 也不是 Windows」时生效的 `allow(dead_code)`，写明理由。
- Files: `crates/ss-accounts/src/switch/{client_restart.rs,workbuddy_build_tests.rs,zcode_store.rs}`、`gui/native/src/quota_shot.rs`、`gui/host/src/lib.rs`。
- Self-check: 动过平台门后面的代码，或动过 clippy 基线，别拿二十分钟的 CI 去试，在 Linux 视图下本地再跑一遍：拷一份不带 `.git` 和 `target` 的当前工作树（`rsync -a --exclude=target --exclude=.git . /tmp/ss-linux-view/`，改动、删除和新目录一起带过去）；把所有 `.rs` 里的 `target_os = "macos"` 换成一个不存在的系统名、`target_os = "linux"` 换成 `"macos"`（两步要经过一个占位符，连着替换会换回去）；在镜像里跑 `cargo clippy --workspace --all-targets --locked`，依赖走共享缓存，一分钟内出结果（2026-12-17 在 GPUI Kit 的树上 16 秒）。`gui/kit` 里 `#[cfg(target_os = "macos")]` / `"windows"` 后面的托盘、菜单、窗口控件在镜像里和 Linux 上一样不编，只有这些分支才用到的东西会在这里报 dead code；gpui-kit 自己在 Linux 后端上的接口差异镜像看不到。镜像里 `unexpected cfg condition value` 是翻判定带出来的，`unused dependency` 是本机 cargo fork 自己的检查（CI 的日志里没有），这两类不算；其余每一条在 Linux 上都是真的。`cfg(windows)` 门后面的代码没有任何 CI 跑 clippy，这份镜像也看不到；Windows 目标的编译用上面 2026-12-17 那条的 `cargo xwin check`。完事 `rm -rf /tmp/ss-linux-view`。

## 2026-12-08 - Windows 安装器脚本的两处「差一点」：带语言前缀的自定义消息、被补齐空格的版本信息

- Symptom: Release 空跑的 Windows 腿红在 `Package the Windows installer`：`Error on line 85 in windows-installer.iss: Unknown language name "english"`，ISCC 退出码 2。只改掉这一处，脚本还会在最后一步的终检上误报 `the installer says it is 'SkillStar 0.0.4 …', not 'SkillStar 0.0.4'`。
- Root cause: ① `[CustomMessages]` 里写成了 `english.AddToPath=…`。带语言前缀的消息要求 `[Languages]` 里用 `Name:` 登记过这个语言名，而脚本没有 `[Languages]` 段。② Inno Setup 给自己生成的安装器的版本信息字符串补空格，`[System.Diagnostics.FileVersionInfo]` 读回来的 `ProductVersion` 是 `"0.0.4            "`，与版本号原样比较不相等。两处都只有在 Windows 上才看得出来：本机没有 Windows 环境，Docker 里的 Wine 也没能把 Inno Setup 跑通。
- Fix: ① 自定义消息不带语言前缀（对所有语言生效）。② `windows-installer.ps1` 的两处比较都先 `Trim()`。
- Files: `scripts/release/windows-installer.iss`、`scripts/release/windows-installer.ps1`。
- Self-check: 动过这两个文件，别拿三十多分钟的空跑去试语法。推一个临时分支，带一个只在 `windows-latest` 上跑的小 workflow：用系统自带的 `notepad.exe` 当替身直接调 `ISCC.exe`（runner 自带 Inno Setup 6），再把编出来的安装器当 `-Binary` 把真正的脚本跑一遍，一分钟内出结果；完事删掉分支和它的运行。ISCC 的退出码只有 0（成功，有告警也是 0）、1（参数无效）、2（编译失败）。

## 2026-12-08 - 打包脚本在各处的「差一点」：macOS 的 bash 3.2、dpkg-shlibdeps 要 debian/control、Ubuntu 的 rpmbuild 不认 %license、BSD sed 的 q

- Symptom: 给 Release 写三平台安装包脚本（D-133）时连踩四个坑：macOS 上 `declare -A` 直接报 `arm64: unbound variable`；`dpkg-shlibdeps -O -e<二进制>` 退出码 25、屏幕上什么都没有；Ubuntu 自带的 `rpmbuild` 在 `%license` 上报 `File not found: …/usr/share/licenses/skillstar-<版本>/LICENSE`；GNU sed 的 `{s/…;q}` 在 macOS 的 BSD sed 上报 `extra characters at the end of q command`。
- Root cause: ① macOS 的系统 bash 是 3.2，没有关联数组。② `dpkg-shlibdeps` 即使只用 `-O` 打印，也要先读当前目录的 `debian/control`；我把它排在管道里又丢掉了 stderr，只剩退出码。③ Debian/Ubuntu 打包的 rpm 跟 Fedora 的脚本不同：`%license <路径>` 在那里是从构建目录拷文件，而且打包前会对预编译二进制跑 strip 等 brp 脚本。④ BSD sed 不许 `q` 后面再跟 `}`。
- Fix: ① 脚本只写 bash 3.2 认的语法（`case` 代替关联数组）。② 先在临时目录写一份最小的 `debian/control` 再跑，stderr 一起收进变量，失败时原样打印。③ 用各版本通行的 `%doc LICENSE`，并 `%global __os_install_post %{nil}` 关掉发行版的再处理，包里的二进制和构建出来的一致。④ workflow 里读版本号用 `awk`。
- Files: `scripts/release/{macos-dmg.sh,linux-packages.sh}`、`.github/workflows/release.yml`。
- Self-check: 改完脚本先跑到底再提交。macOS：`scripts/release/macos-dmg.sh <二进制> <版本> arm64 <输出目录>`，再把 `.app` 拷出来、用隔离的 `HOME` 启动一次。Linux：`docker run --platform linux/amd64 … ubuntu:22.04`，装 `dpkg-dev rpm binutils xz-utils` 后跑 `linux-packages.sh`，再到干净的 Debian 和 Fedora 容器里各装一次。Windows 的脚本本机跑不了，走 release workflow 的空跑（`publish` 不勾）。

## 2026-12-08 - clippy 的「测试里可以 unwrap」够不到辅助函数和 test-support 模块：按目标实测，再决定豁免放哪

- Symptom: `clippy.toml` 开了 `allow-unwrap-in-tests` / `allow-expect-in-tests`，以为测试全放行；把 `unwrap_used` 调成 `deny` 后，测试模块里的辅助函数、`#[cfg(any(test, feature = "test-support"))]` 模块、`tests/` 与 `benches/` 下的文件照样报错。反过来按文件名判断「是不是测试」也会数错：`deployment/ownership.rs` 里的测试夹具函数被当成生产代码；ohmyrust audit 则把全部 `*_tests.rs` 当成生产代码，报出几千条。
- Root cause: 这几个选项只认 `#[test]` 函数体和带 `#[cfg(test)]` 属性的项。集成测试 crate 整体在 `cfg(test)` 下编译，但没有那个属性可认；`--all-targets` 会把 dev-dependencies 的 feature 并进 lib 目标，`test-support` 模块于是在「非测试」构建里也被编出来。`clippy::unreachable` 没有对应的 `allow-*-in-tests` 选项（写了报 unknown field name）。
- Fix: 生产口径用只编 lib 与 bin 的命令实测，不以文件名为准。豁免放在够得着的位置并带 reason：crate 根 `#![cfg_attr(test, allow(…))]`、`tests/` 与 `benches/` 每个文件顶部 `#![allow(…)]`、`test-support` 模块自己的 `#[allow]`。口径与命令见 [D-132](./decisions.md)。
- Files: `Cargo.toml`、`clippy.toml`、各 crate 的 `src/lib.rs`、`src/main.rs`、`crates/ss-skills/src/{pack_fixture.rs,test_sandbox.rs,deployment/ownership.rs}`。
- Self-check: `cargo clippy --workspace --lib --bins --locked -- -W clippy::unwrap_used -W clippy::expect_used -W clippy::panic -W clippy::unreachable -W clippy::undocumented_unsafe_blocks -W clippy::allow_attributes_without_reason` 应当一条不报；`bash scripts/internal/check_clippy_ratchet.sh` 不超过基线。新测试文件直接报 `deny` 时，先看它是不是没带文件顶部那条 `#![allow]`。

## 2026-12-08 - 测试里改环境变量：一个测试二进制只能有一把环境锁

- Symptom: 给 `unsafe { std::env::set_var(..) }` 补 `// SAFETY:` 时逐处核对「此刻到底持没持锁」，发现 ss-core 的测试二进制里有两把环境锁（`config::test_env_lock` 与 `infra::path_env::tests` 自己的 `ENV_LOCK`），ss-marketplace 也有两把（`remote::tests::env_lock` 与 `snapshot::tests::LOCK`）；`crates/ss-skills/tests/repo_favorites.rs` 改 `SKILLSTAR_DATA_DIR` 时没拿任何锁。并行跑测试时，两组测试可以同时改进程环境。
- Root cause: 锁是模块私有的 `static`，各模块各建一把、互不相认；守卫类型（`XxxSandbox::new()`）有的自己持锁，有的指望调用方先拿，靠约定不靠结构。
- Fix: 每个 crate 一把锁（ss-core / ss-marketplace / ss-skills / ss-git 的 `test_env_lock`，ss-accounts / ss-app / ss-mcp / gui 的 `ENV_LOCK`），模块里的私锁删掉改成转调；守卫把 `MutexGuard` 存成字段，随守卫一起释放。锁的定义处写明它只保证写不重叠。
- Files: `crates/ss-core/src/{config/mod.rs,infra/path_env.rs}`、`crates/ss-marketplace/src/{lib.rs,remote/tests.rs,snapshot/tests/mod.rs}`、`crates/ss-skills/tests/repo_favorites.rs`。
- Self-check: 在一个 crate 的测试代码里搜 `static [A-Z_]*LOCK` 与 `fn \w*env_lock`，出现第二把环境锁就要并掉。新增守卫先存锁字段，不要让调用方记得先拿锁。

## 2026-12-08 - ohmyrust audit 的 SILENT_ERROR_DROP 只认同一行里的少数几个函数名

- Symptom: audit 报 64 处 `let _ =` 并逐个处理完后，测试外还有 163 处 `let _ =` 丢的是 `kill` / `wait` / `join` / `unlock` / `atomic_write` / `.await` 的结果，审计一条没报。另：把豁免写进 `.ohomyrust/project.json` 后 `waived_count` 一直是 0，audit 不报任何错。
- Root cause: 规则是单行正则，函数名白名单只有十来个 IO 函数名，多行调用与 `.await` 认不出；目录名是 `.ohomyrust`（技能名前加一个点），写成多一个字母的 `.ohomyrust` 时脚本读不到文件就当没有豁免。
- Fix: 这条以全量正则 + 人工核对为准，audit 只当入口。处理口径见 [D-132](./decisions.md)：传播、`.ok();` 加理由、或记日志。
- Self-check: 在非测试代码里搜 `let _ =`，命中即按 D-132 处理。改了 `.ohomyrust/project.json` 后看 audit 输出的 `waived_count` 是不是跟着变；一直是 0 先用字节核对目录名。

## 2026-12-08 - Antigravity 卡片报「You do not have a valid license (#3501)」：同一句话盖着两种情况，卡上写的还不是真原因

- Symptom: 几张 Antigravity 卡红着同一句 `usage unavailable: … HTTP 403 … You do not have a valid license of this product… (#3501)`。看着像「账号没有权限」，其实是两种情况共用一句回答：一种是 SkillStar 自己的请求形状错了（纯免费档，上游有额度可读），另一种才是账号侧要先验证（Google 要求）——上游早把原因和验证链接给了，只是没到卡上。
- Root cause: ① [`antigravity_parse.rs`](../crates/ss-accounts/src/usage/fetch/antigravity_parse.rs) 把消费者账号的占位项目 `aicode-consumers` 当成「不是项目」剔掉，额度请求体跟着成了 `{}`。纯免费档不带项目问 `retrieveUserQuotaSummary` 被按「没有 license」拒，带上占位项目就是 200；付费档带不带都 200。「能不能拿来建项」和「要不要写进请求体」是两个问题，当时当成了一个。② `loadCodeAssist` 回答里的 `ineligibleTiers[]`（`reasonCode` / `validationUrl`）从来没读过，一档都没有的账号照常去建项、再问额度。③ `onboard_attempted` 只在读取成功时落盘，建过项之后那次读取失败，下个周期再建一次。
- Fix: ① `response_project` 只认资源项目，`serving_project` 管额度请求体里写谁（`loadCodeAssist` 点名的照带，占位项目也是）。② 一档都没有且带原因时不建项、不问额度，以 `UsageError::ActionRequired` 交回，入口记进 `UsageSnapshot.action`，卡片在错误原因下面画按钮打开链接。③ 新增 `UsageError::Learned`：建项之后失败时把学到的 `provider_state` 随失败交回、先落盘再收场。按变体下结论的地方一律经 `UsageError::cause()` 看被包的那一种。契约见 [Usage](features/usage/README.md) 与 [Accounts](features/accounts/README.md)。
- Self-check: `cargo test -p ss-accounts --locked`（`a_free_account_is_asked_about_the_placeholder_project_and_reads`、`an_ineligible_account_stops_at_load_and_reports_the_step`、`a_step_survives_the_wrapper`）；界面 `nsh test gui/src/pages/accounts/accountGrid.test.tsx`（`a step the provider links to a quota failure reaches the card with it, opens the link, and leaves with it`）。
- 排查同类问题: 一句通用的「没有 license / 没权限」先别下结论，对着同一个账号把 `loadCodeAssist` 的原回答与额度请求并排看：`ineligibleTiers` 有内容是账号侧要先办的事，请求体换一种写法回答就变了的是请求形状问题。抓 fixture 的只读探针只调 `loadCodeAssist` / `retrieveUserQuotaSummary`，不调 `onboardUser`、不拿 refresh token 换令牌。
- 没验证的: 「纯免费档都要带项目」只有 1 个样本；官方客户端在什么条件下建项没核实；按钮只在网格卡片上画，卡上的原因与按钮没在跑着的应用里看过。

## 2026-12-07 - 工具栏来源/排序筛选菜单跑到窗口左上角 `(0, 0)` 盖住红绿灯

- Symptom: 点「我的技能」工具栏的来源筛选、或切换作用域后展开菜单，弹层跑到窗口左上角 `(0, 0)`，盖住 macOS 红绿灯。
- Root cause: ① `PageBar` 在 JSX 表达式里多次读取 `props.titleExtras` / `props.search` / `props.filters`：nsh 把 JSX prop 编译成属性 getter，每次读取都重新求值，生成一套从未挂载的孤立节点树与 `ref` 回调。② `originMenu.tsx` 与 `sortMenu.tsx` 当时把 `menuOpen` 和 `triggerRef` 放成模块级 `signal`，孤立副本写入的 detached `ViewRef` 覆盖了它；`Core::measure(id)` 对不在树中的节点返回 `None`，`overlay_origin` 只能回落到 `(0, 0)`。
- Fix: [`chrome/toolbar.tsx`](../gui/src/chrome/toolbar.tsx) 的 `PageBar` 用 `computed(() => props.x)` 各求值一次，`search` / `filters` 单次 `<If>` 挂载；`menuOpen`、`triggerRef` 收回组件实例内部。
- Self-check: `nsh test gui/src/pages/my_skills/toolbarLayout.test.ts`。规则：接收 JSX / `JSX.Element[]` props 的共用壳组件不得重复读取 getter prop；弹层的 `triggerRef` 与 `menuOpen` 不设成模块级 `signal`。

## 2026-12-07 - 额度下拉窗一点卡片就收起，拖不动顺序

- Symptom: 额度弹出窗的卡片标题上有拖动手柄，按下去窗口立刻淡出收起；侧栏同一份顺序可以拖。展开 / 折叠卡片（尤其改窗高）时也会把整扇窗收起。2026-12-13 复核：补了「按下后 400ms」「展开后 1s」两道 guard 之后，后台唤起的面板仍是鼠标左键一按就消失。
- Root cause: 面板是不激活应用的 `NshPanel`（后台用 `show()`）。在它上面按下时 AppKit 会让它成为 key 再马上辞去，`Window.onFocusChange({ focused: false })` 把这次失焦当成「用户离开」收了面板——这条失焦路径对后台 `show()` 的呈现本来就不该接。之前的 guard 全押在「按在面板里」这个判定上：外点监听对非激活面板的按下不一定收得到本地事件，按下时刻可能根本没记上；`press_guards_blur()` 里「指针是否仍在面板内」的 `pointer_inside()` 又调了 `MainThreadMarker::new()`，而原生同步函数由 JS 线程（`nsh-engine`）调用，永远拿到 `None`、永远返回 `false`。于是失焦照旧收窗。无头测试里的 `app.drag` 走不到 AppKit 的失焦，看不出来。
- Fix: `gui/src/shell/residentWindow.ts` 的 `presentTrayQuotaPopover()` 记下这次呈现有没有拿键盘（`trayPopoverTookFocus()`：macOS 前台 `focus()` 为真，后台 `show()` 为假）；`gui/src/shell/trayQuotaWindow.tsx` 的 `onFocusChange` 只在为真时才把失焦当用户离开，后台呈现的收起交给外点监听与 lifecycle。`gui/native/src/popover_dismiss.rs` 删掉引擎线程上调 `MainThreadMarker::new()` 的「指针是否仍在面板内」判定（它永远为假），`press_guards_blur()` 只剩主线程监听写下的按下时刻，引擎线程读原子量即可。
- Self-check: `cargo test -p ss-gui-bridge --locked popover_dismiss`；`nsh test gui/src/shell/desktopShell.test.tsx`（`trayPopoverPresentationTakesFocus` 的四种组合、`a background tray popover never closes on a focus loss`）。无头测试覆盖不了 `NSEvent` 监听和非激活面板的失焦，真机要把指针停在卡片上展开 / 折叠一次、再按住标题拖一次，并用左键点面板空白、卡片标题与底栏菜单各一次；四种操作都不得收窗，点面板外必须收。不要把 macOS 后台呈现改回 `focus()`，也不要拿掉外点监听。

## 2026-12-07 - 长截图把弹出窗整个撑开又缩回，图里还带着账号身份：截图状态搬进一扇从不显示的后台窗

- Symptom: 点「分享长截图」，用户正看着的弹出窗先被撑到全高、拍完再缩回；没开隐私开关时，长图带着每一家的用户名 / 邮箱。
- Root cause: nsh 没有「视图转图片」的接口，出图只能对某个窗口的 `contentView` 做 `cacheDisplayInRect`；截长布局当时挂在用户正在看的那扇窗上，要拍全就得先把它撑到全高。
- Fix: ① 截图状态搬进一扇按需挂载、从不显示的后台截图窗 `<Window id="quota-shot">`（[`gui/src/shell/trayQuotaShotWindow.tsx`](../gui/src/shell/trayQuotaShotWindow.tsx)）。`hide()` 只是 `orderOut`，视图树照常挂载、布局、绘制，所以隐藏窗拍得到、拍得全。② 这一扇必须在 `ref` 回调里同步 `hide()`：nsh 的新窗口在第二批布局落地时就 `orderFront`（另有 250ms 兜底），不赶在首帧前藏好会闪一块。③ 就绪不能数帧（显示帧只在有窗口在屏时才来）：判据是面板量到的高度与 `WindowRef.state()` 的内容区高度**相等**，写成「不小于」会在内容比窗口初始高度矮时立刻放行。④ 截长模式一律按隐私模式画，不看也不动用户的隐私开关。⑤ 原生按窗口标题认截图窗（`SHOT_WINDOW_TITLE` ↔ `QUOTA_SHOT_WINDOW_TITLE`），找弹出窗当分享锚时排除这个标题。
- Self-check: `nsh test gui/src/shell/quotaLongShot.test.ts`（`the picture waits for the background window to be laid out`）与 `nsh test gui/src/pages/accounts/quotaPopover.test.tsx`（`capture mode hides every account identity, whatever the privacy switch says`）。真机（2026-12-07，`nsh test --target macos` 加临时探针）两种内容连拍 31 轮张张拍全，截图窗从不上屏。无头引擎读得到布局、读不到像素，「画没画出来、有没有上屏」要在真机平台截图确认。
- 没验证的: 真实应用里点按钮走完整条链路（复制到剪贴板、系统分享面板弹出与回报）没在跑着的应用里点过。
- 排查顺序（想让某块界面「只为导出而存在」）: 先问框架有没有视图转图片；没有就另起一扇窗，别动用户正在看的那一扇；再确认「隐藏」在这一层是 `orderOut` 还是拆树——前者拍得到，后者连布局都没有。

## 2026-12-07 - 手抄的「已知答案」把自己写错的 AAD 也钉住了：信封要连认证标签一起，对着对方实现的真实输出比

- Symptom: 照 WorkBuddy 客户端的源码复刻 `sym-v1` 信封（AES-256-GCM），Rust 这边「已知答案」全绿；拿客户端自己的实现对同一输入再封一遍，密文相同、`authTag` 却不同。
- Root cause: AAD 里套件名与算法名带 u32 长度前缀，套件号却是**裸的** u32，我写成了长度前缀；测试里的 AAD 字节是照自己的理解手抄的，同一个错抄了两遍——测试钉住的是「实现 == 我对协议的理解」，只会绿。
- Fix: 测试里的 AAD 照客户端的 `buildAuthenticatedContextAad` 逐字节对写；另加一条由**客户端自己的实现**产出的完整信封做已知答案向量，连 `authTag` 一起比；向量由脚本产出后程序化写进测试，不手抄。
- Self-check: `cargo test -p ss-accounts --locked --lib switch::workbuddy_store`——把套件号改回长度前缀，`an_envelope_matches_the_client_s_own_output_byte_for_byte` 立刻变红。规矩：逆向出来的加密格式，已知答案必须来自对方实现的真实输出，并连认证标签（或 MAC）一起比；手抄的中间值会把自己的理解也钉成「正确」。

## 2026-12-07 - 自动签到接入的三个坑：账号视图的新字段被「唯一写口」当成没变丢掉、同名的 .ts 抢在 .tsx 前面被解析、活动列表里带 CLAIMABLE 的不都是签到

- Symptom: 签到的答案回来了（假桥调用计数在涨、成功通知也发了），卡上的读数却停在「今日未签到」。另两处：`import { CheckInRow } from "./checkIn"` 报 `has no exported member`；Qoder CN 的活动列表里带 `CLAIMABLE` 的被当成今天还没签。
- Root cause: ① 账号状态的唯一写口 `setAccounts` 靠 [`logic.ts`](../gui/src/pages/accounts/logic.ts) 的 `accountViewEqual` 逐列比较决定「变没变」，那张表是写死的：给 `AccountView` 新加的字段不在里面，只换了新字段的落地被整条丢掉。② 页面目录里同时有 `checkIn.ts` 与 `checkIn.tsx` 时，`"./checkIn"` 解析到 `.ts`。③ 签到活动的判别键是 `actionType == "CLAIM_BENEFIT"`；`claimStatus` 与顶层 `claimable` 说的都不是「今天的签到还没领」。
- Fix: ① `accountViewEqual` 补上新列（之后的连签 `streak` 同样补了）。② 逻辑文件改名 [`checkInFlow.ts`](../gui/src/pages/accounts/checkInFlow.ts)，组件留在 `checkIn.tsx`。③ [`checkin/qoder_cn.rs`](../crates/ss-accounts/src/checkin/qoder_cn.rs) 的 `today` 只认 `CLAIM_BENEFIT`，钉在真实列表的 [`campaigns.json`](../crates/ss-accounts/tests/fixtures/qoder-cn/campaigns.json) 上。契约见 [accounts/README.md](features/accounts/README.md#签到每日签到)。
- Self-check: `nsh test gui/src/pages/accounts/checkIn.test.tsx`（`a landed check-in answer counts as a change at the account write gate`）；`cargo test -p ss-accounts --locked -- checkin`。排查同类问题：给 `AccountView` 加了字段、动作也回来了、卡却不动，先看 `accountViewEqual` 认不认这一列；页面组件的 import 报「没有导出的成员」，先看同目录有没有同名的 `.ts`。

## 2026-12-07 - WorkBuddy 签到接入的四个坑：「已签到」的码是 400 + 10001 而不是 1001、设备令牌不是必需的、只拒签到别标成要重新登录、零点后上游还按前一天回答

- Symptom: 照 magpie 与官方客户端 5.12.3 的 `mapCheckinStatus` 接 WorkBuddy 的签到（`1001` 已签 / `1002` 不够格 / `1003` 已结束）全部落空：今天已签的账号再领一次，上游回的是 **HTTP 400 + `{"code":10001,"msg":"今天已签到，请明天再来"}`**，按「被拒」处理就成了每 30 分钟重试一整天。
- Root cause: ① 那三个码是旧版客户端的映射，服务端如今在 `/v2/billing/meter/daily-checkin` 上回另一个码，而且带着信封回 HTTP 400（读信封的 `data_of` 只认 2xx）。② 「只拒签到」与「登录作废」在签到接口上长得一样（都是 401）。③ 上游不说今天的签到到几点为止（`end_time` 是整期活动的结束）；「已签」留到下一个零点会踩 magpie 的 #3326——零点后上游还按前一天回答「已签」。
- Fix: 都在 [`checkin/workbuddy.rs`](../crates/ss-accounts/src/checkin/workbuddy.rs)。① `read_claim` 先认 `code 10001`：不算失败，读成「已签」；其余拒绝才走信封表。② 不造设备令牌（官方客户端自己出不来令牌时也照发；真实账号不带令牌实测状态 200）。③ 签到回 401 时再读一次额度汇总（`summary_readable`）：读得到就只记一次失败并提示去 WorkBuddy 客户端里签，不置 `requires_reauth`。④ `hold_until`：「已签」留到下一个北京时间零点，只用来定何时再问；零点后头半小时里读到的只留到 00:30 整再问一遍。两份真实回答原样落成 `tests/fixtures/workbuddy/checkin_*.json`。契约见 [accounts/README.md](features/accounts/README.md#签到每日签到)。
- Self-check: `cargo test -p ss-accounts --locked --lib checkin`。排查同类问题：签到接口回的码与参照实现写的不一致时以**真实回答**为准，用探针落成 fixture 再写解析；第三方请求被拒时先看是不是只有这个接口拒、登录本身还作不作数。没验证的（领取成功那一帧等）见 [Accounts](features/accounts/README.md) 的「验证」。

## 2026-12-07 - Grok Build 停在登录页，账号卡仍显示「当前」

本机 Grok Build 3.33.23 的访问令牌和缓存邮箱仍在，刷新令牌已缺失。旧版 SkillStar 只要能从镜像读到访问令牌就尝试匹配账号，切换时还会把缺少刷新令牌的记录写成成功。客户端 `isAuthenticated()` 要求两枚令牌都存在。账号页合并对账结果时也会保留旧行的「当前」标记。回归用例见 [Grok Build 本机会话测试](../crates/ss-accounts/src/switch/cursor_tests.rs)，行为约定见[账号切换](./features/accounts/README.md#切号写回)。

## 2026-12-06 - 手抄的 fixture 把根层字段抄错位：解析器钉住了一条真实返回里不存在的回退路径

- Symptom: Kiro 额度解析与测试全绿，fixture 也标着「真机核对」，但 fixture 的根层是 `limits: { nextDateReset, overageConfiguration }`，真实返回的根上是 `nextDateReset` / `overageConfiguration`、`limits` 是空数组。主路径读条目上的字段所以线上没出错，错的是「回退根上 `limits.nextDateReset`」那条分支和钉它的用例。
- Root cause: 抓到真实返回后手抄成 fixture，顺手把两个根层字段归并进了 `limits`；之后回退分支、模块头注释与 Usage 文档三处互相印证，没有人再拿真实返回对一遍。
- Fix: 只读探针重抓真实返回，与 fixture 逐字段比对后校正；回退分支改回根上，猜的到期键（`expiryDate`）删掉，加一条钉 fixture 根层形状的用例。规则一并落进了 [AGENTS.md](../AGENTS.md)：额度的时间只认接口返回，fixture 由真实返回脱敏原样落盘、不手抄。
- Self-check: `cargo test -p ss-accounts --locked --lib kiro_parse`；把 fixture 的 `limits` 改回嵌套对象，`the_fixture_keeps_the_root_the_way_the_reply_shapes_it` 变红。解析器里每条回退路径都问一句「哪一次真实返回里见过这个键」，答不上来的删掉。

## 2026-12-06 - SKILL.md 阅读器把阻断引擎读成可用：computed 创建即求值，早于测试桥的替换

- Symptom: 引擎没配模型或密钥时，阅读器本该在正文顶部显示「请先配置」并且不发起翻译。把 `blocked()` 的读取从普通函数改成模块级 `computed` 之后，提示行不显示，一打开就排了一批翻译。真桥下看不出来，只在注入假桥的无头测试里暴露。
- Root cause: ① nsh 的 `computed` 在创建那一刻就求值一次，不是惰性的，并且只在这一次记下依赖（计数探针验证过）。② [`skillReaderSlot.tsx`](../gui/src/pages/my_skills/skillReaderSlot.tsx) 的 `bridge` 是模块级可换变量：模块加载时是真桥，`SkillReaderHost` 挂载时才换成传入的桥。创建于模块加载的 computed 读到的是真桥的 `blocked()`，之后怎么切阻断都收不到通知。
- Fix: 桥读取一律走普通函数并用 `generation()` 兜底（`blockedNow()`），不做成 computed。确实要记忆化的 `proseNeeds` 先读 `proseSources()` 再碰桥：加载时返回空数组、不触桥。
- Self-check: `nsh test gui/src/pages/my_skills/skillReader.test.tsx` 的三条 `a blocked engine …`；把 `blockedNow` 改回 computed 会以「提示行缺失 + `fill:1`」失败。写任何读桥的派生值之前先问一句：它第一次求值的时候，桥换过了吗。

## 2026-12-06 - 阅读器打开期间发的通知用户看不见：通知带在固定浮层下面

- Symptom: 阅读器里按下翻译、引擎没配好。代码发了一条钉住的错误通知，无头测试断言「通知已发出」通过；可阅读器开着的时候屏幕上什么都没变。
- Root cause: 通知带（[`gui/src/shell/notify.tsx`](../gui/src/shell/notify.tsx) 的 `NoticeBand`）是 `position: "absolute"`、`zIndex: 50`，阅读器浮层是 `position: "fixed"`、`zIndex: 60`：通知确实挂上了，整个落在阅读器卡片的矩形里被盖住（层级是在临时宿主里量的，没在真实 `Shell` 里跑过）。另一个上当的地方：按下后指针停在翻译按钮上，按钮的悬停提示恰好也是这句话。
- Fix（只改了阅读器一侧）: 反馈画在卡片里——`skillReaderSlot.tsx` 的 `ConfigNotice` / `ConfigErrorBanner`，这件事不再发通知。
- 没修的: 通知带本身仍在 fixed 浮层之下，阅读器里的「模型拒绝翻译」通知（`translation-model-rejected`）同样要等阅读器关掉才看得见。要让通知浮在浮层之上，得把通知带也改成 fixed 并给更高的层级，动手前先盘一遍各浮层、菜单和右键菜单的层级。
- Self-check: `nsh test gui/src/pages/my_skills/skillReader.test.tsx` 里两条 `a blocked engine …` 用例断言横幅出现、`fill:0`、`notices:0`。在浮层里加任何通知之前，用 `nsh test --target macos` 截图确认它看得见。

## 2026-12-06 - Kiro 门户登录等不到回调、换票被拒：门户只回跳固定端口，换票认的是浏览器落地的地址

- Symptom: 「Kiro Portal」登录一直等到超时，浏览器停在门户页回不到本机；回调到了的换票也被拒；选 AWS Builder ID 的只看到「回调里没有授权码」。三种表现都是从代码与门户契约推出来的，没在真机上复现过（开发机没装 Kiro）。
- Root cause: 门户腿照 Codex 的环回登录写，四处与门户契约不符。① 监听绑在 OS 随机端口上，而门户只把浏览器送回 Kiro IDE 自己监听的那十个端口（`3128 … 53153`）。② 授权请求的 `redirect_uri` 带了路径，门户要的是 origin。③ 换票的 `redirect_uri` 沿用了授权请求那一个，而认证服务比对的是浏览器**实际落地的地址**——门户在后面追加了 `?login_option=google|github`，环回层当时把回调压成纯查询参数，落地路径已经丢了。④ 门户页选 AWS 系登录方式时回调本来就不带授权码（只带 `issuer_url` + `idc_region`），下一步是换到设备码腿。另有一处独立缺陷：设备码腿轮询 `/token` 的请求体没带注册的 `clientId` / `clientSecret`。
- Fix: [`loopback.rs`](../crates/ss-accounts/src/oauth/loopback.rs) 的回调改成 `LoopbackCallback { path, query }`，新增 `bind_fixed`（只在给定端口里绑，全忙即拒）与 `origin()`；[`kiro.rs`](../crates/ss-accounts/src/oauth/agents/kiro.rs) 的门户腿只绑 `CALLBACK_PORTS`、授权请求报 origin、换票按落地路径 + `login_option` 拼 `redirect_uri`，AWS 系登录方式给出「改选 AWS IdC」的提示；设备码轮询带上注册的 client。对所有环回登录生效的一条：不带授权码的回调照样交给流程，但监听页不再显示「登录成功」。契约见 [accounts/README.md](features/accounts/README.md#kiro-两条登录腿的契约)。
- Self-check: `cargo test -p ss-accounts --locked -- oauth::`。其中「环回层丢掉回调路径」有个盲点：浏览器落在 `/oauth/callback` 上时缺省路径会盖住它，用例要同时落到 `/signin/callback` 才测得出来。排查顺序：登录页跳回来后没动静，先看监听端口在不在对方的回跳清单里；回调到了但换票被拒，把换票用的 `redirect_uri` 与浏览器地址栏逐字对一遍。
- 取证与没验证的: 门户腿的规则取自三份互不相干的实现（cockpit-tools 的 `kiro_oauth.rs`、magpie 的 Kiro 插件、pi-provider-kiro）与 Kiro IDE 回调 URL 的口径。**两条腿都没有做过真实登录。**换票端点对假授权码无论 `redirect_uri` 怎么拼都只回 `Bad request`，「换票要带落地地址与 `login_option`」没有被端点直接证实；设备码轮询缺凭据的后果同样没用真凭据验证（AWS `/token` 的表单与 JSON 两种编码都接受，别把「换成 JSON」当成修法）。

## 2026-12-06 - Qoder CN 接入的五个坑：官方 CLI 有两份凭据存储、bundle 字符串是混淆的、令牌寿命的默认值两家不同、合计比例不是窗口、套餐徽章显示下划线代号

- Symptom: 新接 Qoder CN 时在官方 CLI 的 bundle 里 grep 不到任何端点；只见一份 WASM 加密的凭据，像是「本机导入与切号做不了」；额度信封里的 `totalUsagePercentage` 看着像一条总窗口；真实账号的套餐徽章显示成 `PERSONAL_PROFESSIONAL`。
- Root cause: ① 官方 CLI（`@qodercn-ai/qoderclicn`）的 bundle 把字符串字面量混淆了（base64 再与重复密钥异或），明文 grep 必然落空。② 它有**两条**登录路径、两份存储：主运行时写加密的 `~/.qoder-cn/.auth/user`，内置的「Qoder Sign-in」对话框写**明文**的 `~/.qoder-cn/qoder_oauth_creds.json`。只看到第一份就会得出「做不了」的错误结论。③ 令牌寿命上游不说时，官方 SDK 记 30 天，magpie 插件记 1 天；本仓库只在临近过期时刷新，寿命记长了会把一次本可刷新的过期报成「需要重新登录」。④ `totalUsagePercentage` 把专属积分包也算了进去，是派生值，不是一份额度。⑤ 用量信封里只有套餐代号，档位名在另一个接口（`GET /api/v2/user/plan`）。
- Fix: ① 先生成一份保持字节偏移 1:1 的解码副本，再按偏移回看原文。② 本机导入与切号落在明文那一份上，只读写 `accounts.cn`；加密的那份不碰。③ [`qoder_cn.rs`](../crates/ss-accounts/src/oauth/agents/qoder_cn.rs) 的 `DEFAULT_TOKEN_LIFETIME_SECS` 取短的 1 天。④ 解析只把四个积分池当窗口，合计比例不读。⑤ 套餐代号读作档位名：`personal_standard` → `Free`、`personal_professional`（含试用期）→ `Pro`，表外的代号去前缀后每段首字母大写；不为档位名另发请求。契约见 [usage/README.md](features/usage/README.md) 的 qoder-cn 行与 [accounts/README.md](features/accounts/README.md)。
- Self-check: `cargo test -p ss-accounts --locked -- qoder` 与 `cargo test -p ss-accounts --locked -- switch::paths::tests`。排查同类问题：在厂商的 CLI 里找不到端点，先确认 bundle 的字符串是不是混淆的；以为客户端的凭据只存在加密存储里，先把 bundle 里**所有**写凭据的路径数一遍；徽章上出现下划线代号，先找厂商客户端把它显示成什么。
- 取证: 没有账号时，把官方 CLI 包与现役的 magpie 插件（`@magpie-community/opencode-qoder-auth`，未混淆）下到临时目录只读对照，冲突处以官方 CLI 为准。无凭据探针证实：轮询假 nonce 回 404；额度与 userinfo 不带令牌回 401 `TOKEN_INVALID`；编造的 refresh token 刷新回 400 `DeviceRefreshTokenPrefixInvalid`（刷新令牌以 `drt-` 开头）。2026-12-06 真实账号（Pro）登录与额度读取走通，令牌带 30 天寿命（登录响应给的，缺省的 1 天没用上）。没验证的：刷新、切号写回（本机没装官方 CLI）、团队共享池与专属包——首次真机验证切号请：切一次号后启动官方 CLI。

## 2026-12-06 - WorkBuddy 接入的四个坑：资源包接口有两套请求体、池与资源包不能按数字对、网关只拒空 UA、刷新会轮换 refresh token

- Symptom: 真机上 WorkBuddy 的额度读回来了，但「套餐赠送积分」只有光杆进度条没有时间；夹具测试全绿，改解析器的数字对法没有用。
- Root cause: ① 官方客户端对同一对资源包接口（`get-user-resource-paid-packages` / `-free-packages`）发**两套请求体**：「有效资源包」弹窗那款（`OnlyValidPeriod` + `IsDisplayTotalInfo`）与算「当前套餐」那款。夹具是用后一款抓的，正式代码发的是前一款。② 旧解析按「总量与剩余都相等」找对应的那一份，官方客户端**不按数字对**，按一张固定的「资源包代码 → 积分池」表分组。③ 网关拒的是**不带 `User-Agent`**的请求（403、业务码 10085），`SkillStar/x`、`WorkBuddy/5.5.6` 都放行。④ 刷新**会轮换 refresh token**，旧的作废。
- Fix: ① 请求体换成官方「当前套餐」那两款（[`usage/fetch/workbuddy.rs`](../crates/ss-accounts/src/usage/fetch/workbuddy.rs) 的 `paid_body` / `free_body`）。② 池与时间的配法改成官方代码表（[`workbuddy_parse.rs`](../crates/ss-accounts/src/usage/fetch/workbuddy_parse.rs) 的 `group_codes`）：按期刷新的池取本期最早结束的一份资源包（已用完的也算）；按份到期的池（购买积分、奖励）取**还有余额的**里最早到期的一份，记成到期型窗口（`expiring`）。资源包上的本期起止按**北京时间**读。③ UA 仍按官方客户端自报，注释与文档写实测规则。④ 刷新轮换是切号真正的难点：切号之后两边拿着同一套会话，谁刷新了，另一边手里的就作废；切号写回与令牌联动自 [D-130](decisions.md#d-130workbuddy-的凭据保护信封用客户端自己的主密钥解切号照它的形状写回) 起做了（令牌各用各的，共用的一套才联动）。
- Self-check: `cargo test -p ss-accounts --locked -- workbuddy`。排查同类问题：夹具绿、真机上有一池没时间，先对请求体（夹具是用哪款抓的、正式代码发的是哪款），再看官方客户端是按什么把资源包归到池里的。取证入口：官方客户端 `app.asar` 的 `main/account.js`（`getCurrentPlan` / `fetchUserResources` / `resolveCreditGroupPackageCodes`），解包产物用 Python 扫。没验证的（切号写回、令牌联动、企业账号与国际版）见 [Accounts](features/accounts/README.md) 的「验证」。

## 2026-12-06 - 额度弹出窗「分享长截图」的三个坑：屏幕外的部分拍不到、分享面板会把弹出窗带走、等显示帧把流程挂死

- Symptom: 「分享长截图」拍出来的图只有滚动视口里那一截；或者系统分享面板刚弹出就消失，弹出窗跟着一起收起。
- Root cause: ① 面板常态把卡片列表挂在限高 392pt 的 `<Scroll>` 里；窗口服务器合成的那条截图路只拍得到屏幕内的部分。② `NSSharingServicePicker` 是锚在弹出窗上的另一个窗口，而弹出窗的失焦 / 外点 / `Escape` 收起在分享面板一出现就会触发——锚它的窗口一收，分享面板跟着没。
- Fix: ① 截图前先进截长模式（外层不设 `maxHeight`、列表换成不裁切的普通列），再用 `cacheDisplayInRect:toBitmapImageRep:` 进程内渲染整块 `contentView`（[`gui/native/src/quota_shot.rs`](../gui/native/src/quota_shot.rs)）。截长模式自 2026-12-07 起挂在后台截图窗里（见 2026-12-07「长截图」一条）。代价是背景模糊这类 Core Animation 效果不在图里。② 截图与分享期间用 `trayPopoverPinned` 拦住全部自动收起，委托回报后才放行并收起；截图一拿到就先无条件复制到剪贴板，委托 5 分钟没回报按「面板没弹出来」拒绝。③ 等布局落地不能数显示帧（只在有窗口在屏时才来）：原先按帧数等的 `settle()` 现已不在代码里，就绪判据见 2026-12-07 一条。
- Self-check: `nsh test gui/src/pages/accounts/quotaPopover.test.tsx`（`capture mode lays the whole card list out without a scroll box, then restores it`）；`nsh test gui/src/shell/quotaLongShot.test.ts`（`the long shot lands on the clipboard first, then the share sheet opens`）。没验证的：分享面板里服务列表的实际内容与「选定服务后委托回报 → 收起弹出窗」这一段；Windows / Linux 尚无实现，`QuotaShot.supported()` 为 false 时直接提示暂不支持。

## 2026-12-06 - Antigravity 卡片只有「Claude and GPT models」两行、没有 Gemini 额度：Cloud Code 按 User-Agent 把请求当成旧客户端

- Symptom: Antigravity 卡只有 `Claude and GPT models` 的两行，没有任何 Gemini 窗口，刷新却是成功的；官方客户端同一时刻读到两组四个桶。夹具与解析测试全绿。
- Root cause: `retrieveUserQuotaSummary` 的**内容随请求头 User-Agent 变**：版本旧或解析不出来、又没有较新的 `cl=`，服务端就按旧客户端处理，整个略掉 Gemini 组，只剩 `3p-*`。SkillStar 当时发的是两段式、没有 `cl` 的 `antigravity/2.25.0 darwin/arm64`。降级后的汇总仍非空，`fetchAvailableModels` 兜底不触发。真机 A/B（只换 UA）：版本与 `cl` 给足的写法给全量；旧 UA 与版本号 `1.0.0` 的只给 `3p-*`；UA 为空是 403。
- Fix: [`usage/fetch/antigravity.rs`](../crates/ss-accounts/src/usage/fetch/antigravity.rs) 的 `user_agent()` 改成官方 CLI 的拼法 `antigravity/cli/1.5.25 (aidev_client; os_type=<os>; arch=<arch>; cl=1012564305)`，版本与 `cl` 同时给足；请求头收敛成官方 Go 客户端实际设的三个。桶名归一改成循环剥状态词（`Weekly Limit Remaining` → `Weekly`）。契约见 [usage/README.md](features/usage/README.md)。
- Self-check: `cargo test -p ss-accounts --locked -- antigravity`（`the_user_agent_names_a_current_official_cli_build` 钉死 UA 原文）。排查顺序：少了一整组、又不报错，先 `agy usage --json` 看官方读到几组，再用同一个 token 只换 UA 打一次。服务端规则没有公开承诺：卡片又只剩 `3p-*` 时先抬 UA 的版本与 `cl`（版本看 `agy --version`，`cl` 看本机 `go version -m "$(command -v agy)"` 首行的 `cl/<数字>`）。
- 取证入口与没验证的: 官方 proto 定义嵌在二进制里（`quota_summary.proto`，按 FileDescriptorProto 头扫出来解码），响应是 `groups[].buckets[]`。真机复核走 crate 内临时 `#[ignore]` 探针（`fetch_with_identity`，只读、不写账号库；`provider_state` 里把 `onboard_attempted` 置真，免得探针去建项）。没验证的：顶层 `buckets` 与 `disabled` 桶的含义、`auth_method=` 的取值。

## 2026-12-06 - ZCode 额度卡一直「需要重新登录」：官方 4.x 换了凭据加密与业务令牌，SkillStar 三处都没跟上

- Symptom: 官方 ZCode 升到 4.x 之后，ZCode 卡片额度读不出来（显示需要重新登录）；「从本机导入」报凭据不是 `enc:v1`，粘贴 `credentials.json` 里的值也导入不了；官方客户端自己一切正常。
- Root cause: 三处断点，缺一处卡都回不来。① 4.x 把 `~/.zcode/v2/credentials.json` 改成 `enc:v2:…`——主密钥是随机数，另存在系统钥匙串（service `ZCode Credential Encryption`）或托管密钥（`ZCODE_CREDENTIAL_SECRET`）里；SkillStar 只认 `enc:v1`。② 官方取业务令牌时关联账号那条（`oauth:linked_bigmodel`）优先于登录腿的；登录腿那条早已被上游判过期。③ 额度读取只有业务令牌一条授权通道，一个 401 就把整次读取判成 `AuthRequired`——哪怕 JWT（`zcodejwttoken`）还能读。第四处让它「修了也不自动好」：已被标记的卡片不参与自动刷新（`isEligibleForAutoRefresh`）。
- Fix: ① `switch/zcode_store.rs` 读两代格式：v2 的密钥只读系统钥匙串 / 托管密钥，按 credentials.json 的文件戳在进程内缓存；写入跟随存储当前方案。② `switch/zcode.rs` 与粘贴导入按官方口径取关联账号的业务令牌，切号时清掉上一个会话的关联条目。③ `usage/fetch/zcode.rs` 分 JWT / 业务两条通道：至少一条读回身份即成功。④ `service.rs` 在读取被拒后读官方客户端的会话，同一个账号且另有一套令牌就拿它再读一次，读得回来才落库（`reread_with_the_clients_zcode_session`，先例是 Cursor 的 `heal_cursor_tokens_from_local`）。
- Self-check: `cargo test -p ss-accounts --locked -- zcode`。测试里派生密钥的用例必须占着 `test_support::Sandbox`（v1 候选密钥里有环境变量来的那把，不占环境锁会被并行用例换掉）；系统密钥的缓存按 credentials.json 的路径走，同一路径换假密钥的用例要先改文件戳。取证口径：官方包 `app.asar` 里的 `tokenSetFromSnapshot` / `materialFromSnapshot` 决定令牌怎么取，改口径前先回查；反编译产物用 Python `re.finditer` 扫（ugrep 的上下文正则会炸）。同类「官方升级后导入失效」先看凭据前缀是不是换了版本。
- 没验证的: Windows / Linux 的条目命名、`zai_cn` 登录腿、Linux 上官方用的是 Secret Service 还是内核 keyutils（真机复核只做了 macOS + 官方 4.1.2）。

## 2026-12-06 - 网格/列表切换卡顿：两条视图各自打包，整块卡板销毁重建

- Symptom: 真实窗口里点工具栏的网格 / 列表切换（三个卡板共用的 `BarViewToggle`）明显卡顿；技能越多越明显。
- Root cause: 卡板 `<List>` 的行数据按视图各自打包。切视图把行数与每行槽数一起换掉（56 个技能：网格 21 行 × 3 槽 vs 列表 56 行 × 1 槽），行键与卡槽键全部变化，整块卡板被销毁重建；这笔提交（10–17 ms）正好压在分段滑块 200ms 的滑行上。
- Fix: 卡板行永远按网格列数打包，列表模式把同一行的卡竖排、每槽铺满内容宽（[`chrome/cardShell.tsx`](../gui/src/chrome/cardShell.tsx) 的 `cardBoardColumns` / `cardBoardTrackWidth` / `cardBoardRowStride` / `cardBoardRowStyle`）。切视图只改 `flexDirection`、行高与卡宽，卡节点原地复用；尾行短也留整行高，`<List>` 的均匀行高成立。
- Self-check: `cd gui && nsh test --trace <某个会点切换的测试文件>`，读 `press(id:my-skills-view-list)` 的批：`Create` 为 0，提交 1ms 上下。`virtualGrid.test.tsx` 的「card boards pack rows by grid columns in both views」与 `mySkills.test.tsx` 的「the view switch restyles the same rows」锁住打包与行槽。真实窗口复核：`nsh run gui --target macos --fps -v` 点切换，`drain` 应留在个位数毫秒。

## 2026-12-04 - 页面切换每切一次掉帧：保活页容器的 `zIndex` 切换

- Symptom: 真实窗口里每次切页都在动画起点掉 2–4 帧：`drain` 均值 23.0 ms（最坏 57.6 ms），设置 / 项目这类轻页也一样。
- Root cause: `Shell.tsx` 的八个保活页容器各自写 `zIndex: active() ? 1 : 0`。nsh 的 `zIndex` 是布局键，同时决定原生堆叠顺序：每次切页都让同一个 commit 重排两个数千节点的子树并让平台侧重排原生视图，这笔主线程 apply 就压在动画第一帧上。
- Fix: 页容器不再写 `zIndex`，只保留 `opacity` / `pointerEvents` / 交叉淡入淡出；页面按 DOM 顺序叠放。`Sidebar` 双模式轨道与 `McpScopePane` 是同一写法，也一并改成 DOM 叠放（没有单独做前后对比）。`SliderSegmented` 的 `zIndex` 是常量（0 / 1），不参与切换。
- Self-check: `nsh run gui --target macos --fps -v`，切页时 `tick` 保持 < 2 ms、`drain` 留在个位数毫秒（修前 → 修后：`drain` 均值 23.0 → 1.8 ms）。

## 2026-12-02 - 自定义 Cargo 构建目录时 GUI 打包自锁

GUI 包过期时，外层 Cargo 持有构建目录锁并等待 `gui/host/build.rs`，而 `nsh build` 启动的内层 Cargo 继承 `CARGO_TARGET_DIR` 后等待同一把锁。宿主把内层 Cargo 的产物和中间文件放在自己的 `OUT_DIR/nsh`，同一构建配置可以复用缓存。验证时设置独立的 `CARGO_TARGET_DIR` 并触发一次 GUI 包重建，检查生成的 `bundle.js` 非空。

## 2026-12-01 - Windows 调试版 skillstar 启动即栈溢出，以及空库下发布者页测试竞态

- Symptom: Windows CI 上 `ss-bin --test cli_startup` 全部 3 条用例在子进程主线程崩溃（`thread 'main' has overflowed its stack`）；macOS CI 空 `$HOME` 上 `publisher.test.tsx` 的「两级返回」用例点开仓库行后等 20 秒超时，并发跑真实库读写时可能出现 `error database is locked`。
- Root cause: ① **Windows 默认主线程栈 1 MiB 不够**：调试版 `skillstar` 调用 Clap derive 生成的 `augment_subcommands`，单条调用链叠加上层栈帧即超过 1 MiB；`cargo test -p ss-app` 的测试线程有 2 MiB 栈而掩盖了问题。② **UI 测试直接驱动真实 `App.tsx` + 空库竞态**：旧版 `publisher.test.tsx` 读写真实 `$HOME/.skillstar/marketplace.db` 并触发线上同步；首次预读抓到 `firstRepoSkill = null`，点开仓库行时后台补种才刚写完。
- Fix: ① 永久瘦身 Clap 调试栈帧并加 1 MiB 栈回归门禁：`ChannelCommand` 拆成 `ChannelAdminCommand` 与 `ChannelSubscriptionCommand`，`McpCliCommand` / `McpBackupsCommand` 迁入 `cli/mcp_args.rs`，多参数子命令抽成 `#[derive(Args)]` 结构体；根 `build.rs` 另为 Windows 保留 8 MiB 栈作纵深防御。② 发布者页 UI 测试改走离线内存装置 `publisher.test.host.tsx`（含 `stale -> syncer -> fresh` 延迟补种场景），不再碰真实 `$HOME`。
- Self-check: `cargo test -p ss-app --locked cli_command_tree_fits_within_windows_1mib_stack`、`cargo test -p ss-bin --test cli_startup --locked`、`COLD_HOME="$(mktemp -d)" && CARGO_HOME="$HOME/.cargo" RUSTUP_HOME="$HOME/.rustup" HOME="$COLD_HOME" nsh test gui/src/pages/marketplace/publisher/publisher.test.tsx`（确认 `$COLD_HOME` 不产生 `.skillstar/marketplace.db`）。

## 2026-12-01 — CLI 首次升级遗留待重装记录

旧 CLI 在布局迁移前先写入清理完成标记，v1 安装锁随后才进入旧 hub。第二次清理看见标记就返回，用户的旧技能没有进入待重装列表。GUI 与 CLI 现在共用启动顺序。恢复时先合并可读的安装记录，完成清理后再删除旧锁。真实启动、旧标记和失败重试的自检见 [CLI 启动测试](../tests/cli_startup.rs)。

## 2026-11-27 - 左侧菜单收缩/展开卡顿掉帧：`ViewRef.animateLayout` 传染主面板整棵子树与隐藏保活层重复重排

- Symptom: 点左侧栏折叠 / 展开按钮（`sidebar-collapse`）肉眼明显卡顿掉帧；macOS 120Hz 实测仅单页挂载时点击批 `drain` 达 30–44ms，访问过 5 个保活页后恶化到 73–77ms。
- Root cause: ① **`ViewRef.animateLayout` 传染**：`Shell.tsx` 对 `railLaneRef` / `mainPanelRef` 调 `glideLayout`。在 nsh-core 里它不仅覆盖目标节点的整棵子树，还沿共同祖先把同一 commit 中尺寸变化的兄弟容器及其全部重排子孙拉进 `LayoutAnimation`——macOS 平台对批内每个动画视图首帧执行两遍 `setFrame` + `decor::apply`，之后 200ms 内每帧重做。② **隐藏保活容器用 `left: 0; right: 0` 贴边**：主面板或侧栏改宽时，所有不可见页面仍全部参与 Taffy 重排与文本测量。③ **折叠时节点销毁重建、文本清空重排**，`Menu.setApplicationMenu` 在点击紧邻帧重建整个 `NSApp.mainMenu`。
- Fix: 去掉侧栏折叠时的 `glideLayout`，单帧同步落位；每个保活页容器改用按 `active()` 门控的像素宽（`pageW`），隐藏页冻结上次宽度。侧栏各部件的折叠态与容器宽按 `railMode()` 门控冻结，`SidebarGitHubEntry` 改用 `display: "none"` 保活，标签用 `hideLabels` 纯样式隐藏而不清空文本；`ScopePane` / `McpScopePane` 在隐藏态冻结像素宽；`setApplicationMenu` 合并防抖到 180ms。
- Self-check: `nsh test --trace --filter "collapsing the sidebar preserves" gui/App.test.tsx` 确认 `press(sidebar-collapse)` 批内零 `LayoutAnimation`、零 `Create/Insert/Remove/Delete`，且多页挂载后 `Frame` 数与单页一致。禁止在 `Shell` 侧栏或主面板容器上挂 `ViewRef.animateLayout`，也不要把 `opacity: 0` 保活容器写成随父宽拉扯的 `left: 0; right: 0`。

## 2026-11-25 - DeepSeek Harness 的「移出原配置」提示成功，条目却还在

- Symptom: MCP 页「未纳管 MCP」里对 DeepSeek Harness 的条目点「移出原配置」，弹出「已按账本安全移除」，条目原地不动；同一操作落到同一 Agent 的四个 profile 上结果不同。同一批条目点「无损纳管」不报错，但 DSH 里变成同一个 `serverName` 注册两次（日志 `registry conflict … rolled back`）。未纳管行里的远程服务显示成 `STDIO`。
- Root cause: 都出在 DSH 适配器对「哪几行算这个条目」的认识，不在调用方。① 删除复用了账本撤回的删除器，而判定只看每个 `- insert:` 块的**首行**有没有 `# skillstar` / `# magpie`；magpie 把标记放在块内第二行，于是被判成「不是自己的，不许动」，返回原文，比对字节相同跳过写入，一路 `Ok` 回到界面。② 同一个判定在写路径上：标记在第二行的原行删不掉，原行与新块并存。③ 读侧只把 `http` / `sse` 认成远程，写侧发的是 `transport: http`，而 DSH 自带 schema 的远程只有 `streamable-http` 一个合法值。④ 界面与 CLI 的成功提示只看桥调用有没有抛错。⑤ DSH 把家目录层的 `cordis.patch.yml` 叠在每个 profile 的 patch 之上，同名行在家目录层还有一条时，profile 里那条删了也照旧加载（同源的更大问题在 [D-123](./decisions.md#d-123dsh-目标对齐-deepseek-harness-的-patch-分层纳管按服务名接管) 里处理）。
- Fix: DSH patch 编辑器独立成 `edit/dsh_patch.rs`，按「顶层条目 → `insert` 行」的行跨度定位；标记在条目自身行内任意位置都算，删除精确到行；落盘前重新解析并与预期语义树比对。删除入口带上 `RemovalScope`：`LedgerOwned` 只回收 SkillStar 自己的 `# skillstar` 行，`ByName` 按服务名匹配、不看是谁写的。`remove_unmanaged_server` 对目标的每个文件逐个执行，执行后回读：编辑器拒绝记 `remove_failed`，没有任何拒绝却仍残留记 `remove_found_incomplete`。`streamable-http` 读成 `Http`，远程写入改为 `transport: streamable-http`。GUI 与 CLI 以条目是否还在决定报成功还是失败。
- Self-check: `cargo test -p ss-mcp-hub --locked`——编辑器侧 `dsh_remove_by_name_ignores_where_the_marker_sits`、`dsh_withdrawal_takes_back_only_what_skillstar_wrote`、`dsh_transport_round_trips_streamable_http`；分层侧（`tests/dsh_layers.rs`）`remove_found_clears_dsh_rows_from_every_layer_whatever_wrote_them`。再动 `RemovalScope` 或行匹配时记住：发现（`dsh_extract_servers`）与 `ByName` 删除必须用同一个键，否则「列得出来、删不掉」会换个形式复发。

## 2026-11-25 - 只在 macOS 上跑过的测试在 Windows 上的八种挂法

- Symptom: Windows CI 第一次跑到 `cargo test --workspace`：38 条失败，集中在 `ss-accounts`、`ss-channels`、`ss-skills`、`ss-mcp-hub` 的测试里；macOS / Linux 上同一棵树全绿。修完第一轮还剩 5 条。
- 八种挂法与修法:
  1. **路径按字符串断言**：`s.ends_with(".codex/auth.json")`、`join("home/.grok/auth.json").display().to_string()`。Windows 的分隔符是 `\`。改用 `Path::ends_with` 与 `PathBuf` 相等——按分量比较，`/` 在 Windows 上同样是分隔符。
  2. **手拼 JSON 塞路径**：`format!(r#"{{"dataBaseDir":"{}"}}"#, base.display())`。Windows 路径里的反斜杠是非法的 JSON 转义，配置解析失败后回落到默认值。改用 `serde_json::json!` / `to_string`。
  3. **`File::open` 之后 `set_times` 倒填时间**：`File::open` 不带 `FILE_FLAG_BACKUP_SEMANTICS`，在 Windows 上打不开目录；只读句柄也没有 `FILE_WRITE_ATTRIBUTES`，对普通文件同样被拒。统一走 `test_sandbox::backdate`。
  4. **给 macOS 写的捷径没有平台条件**：`projects/binding.rs` 的 `symlink_pair` 借 `/tmp → /private/tmp` 造一对别名。Windows 上 `canonicalize("/tmp")` 读到的是当前盘上的 `\tmp`，捷径返回不带盘符的路径，被产品正确地拒绝。捷径现在只在 `Path::new("/tmp").is_absolute()` 时生效，Windows 走 junction 分支。
  5. **沙箱靠 `HOME` 重定向，被测代码却问操作系统**：`dirs::download_dir()` / `dirs::home_dir()` 在 Windows 上走「已知文件夹」接口，不看环境变量，用例把导出文件写进了 runner 的真实用户目录。把「导出到指定目录」拆出来（`export_deck_bundle_to`、`default_export_dir`），测试指定沙箱目录。
  6. **非 unix 的降级分支抽掉了用例的前提**：符号链接用例在 Windows 上退化成写一个普通文件，后面的断言却仍按链接写。只属于 unix 的性质用 `#[cfg(unix)]` 限定，平台无关的部分单独一条在所有平台跑。
  7. **对 JSON 文本做路径包含判断**：`stored.contains(alias.to_str())`。清单是 JSON，Windows 路径里的 `\` 被转义成 `\\`。先用 `serde_json::to_string` 得到同样的转义形式再判断。
  8. **同一个夹具的三份拷贝各缺一半**：一份钉了换行却手拼 `file://{规范路径}`（Windows 的规范路径带 `\\?\`，拼出来是废地址），另外两份用了 `local_file_url` 却没钉换行，克隆时 LF 被改写成 CRLF。三份合成一个 `stage_release_origin`，两件事一起做。
- Self-check: 本机复现不了（Docker 虚拟机只有 2 核，跑不动完整测试腿），只有 CI 的 Windows 腿能验证，所以推送前按这八条自查新写的测试；`cargo test --workspace --locked --no-fail-fast` 让一轮 CI 把失败报全。

## 2026-11-25 - Windows 上导入普通本地文件夹、粘贴带盘符路径的命令、以 `file:///C:/…` 为来源都失败

- Symptom: Windows 上扫描一个不含 `.git` 的本地文件夹，报 `Failed to clone 'file:///C:/…' … does not appear to be a git repository`；粘贴 `npx skills add "C:\Users\me\repo" --skill x` 报「仓库格式无效」；以 `local_file_url(临时目录)` 当来源的 20 余条用例报 `Invalid source: Local path does not exist`。macOS / Linux 上同一操作正常。
- Root cause: 两处都只对 POSIX 路径成立。① `ss_git::ops::local_file_url` 把盘符路径写成 `file:///C:/…`（三个斜杠；少一个 git 会把 `C:` 当主机名）。读回这个 URL 的地方却按 `C:/…` 开头判盘符，得到带前导斜杠的 `/C:/…`——在 Windows 上不是绝对路径。这样的读法有两份，第一轮只修了前一处，21 条用例在第二轮才暴露后一处。② `source_resolver::tokenize_shell_words` 在双引号内把任何反斜杠都当转义符吃掉，`"C:\Users\me\repo"` 变成 `C:Usersmerepo`。
- Fix: `file://` URL 到路径输入的还原收拢成 `source_resolver::file_url_to_path_input` 一个函数，两处共用；分词器在双引号内按 POSIX 规则只在 `"`、`\`、`` ` ``、`$` 前当转义，不加引号的词一旦以盘符（`C:`）开头就整词保留反斜杠。
- Self-check: `cargo test -p ss-skills --locked`——`parse_install_input_keeps_windows_path_backslashes` 与 `file_url_path_input_keeps_the_caller_prefixing_rule` 三条腿都跑；`drive_letter_file_url_resolves_to_its_directory` 等在 Windows 腿守住。再写消费 `local_file_url` 产出的代码时走 `file_url_to_path_input`，不要另写一份还原逻辑。

## 2026-11-24 - 开发机上 `nsh test gui` 全绿，空的 `$HOME`（CI）上挂四条：装载尾的后台更新检查把夹具冲掉

- Symptom: 真实 `$HOME` 下 652/653，换成空的 `$HOME` 跑同一棵树挂 4 条（等 `id:skills-scroll` 超时、`calls` 断言 1 实得 2、`skills:12` 超时）。CI 的 runner 正是空库。
- Root cause: ① 空库的技能页走 `EmptyInstalled`，没有 `skills-scroll`（它只在 `CardPane` 里）。② `state.ts` 的 `refresh()` 在 `loading.set(false)` 之后才调 `maybeCheckUpdates()`，读到的已经是刚播种的 hub 夹具。开发机的首装真实装载带 hub 技能，立刻起一次后台检查，`lastUpdateCheckAt` 落定、三十分钟节流窗口打开；空库机从没检查过，于是后台检查放行，`checkUpdates` 的 `finally` 再 `refresh()` 一次——计数用例多数一次，host 夹具被真实快照（空）冲掉。开发机上这次真实检查要走网络，冲掉的时刻晚于用例结束，所以一直没暴露。
- Fix: 按 `detailDrawer.test.host.tsx` 文件头的既有约定隔离：`originMenu` host 置 `busy` hold 挡住后台检查，并用 `setSnapshotLoaderForTest` 让后续 refresh 回到当前名单；计数用例在用例期间置 `busy`；侧栏折叠用例的等待锚点改为空态也有的 `id:my-skills-goto-marketplace`。
- Self-check: `CARGO_HOME="$HOME/.cargo" RUSTUP_HOME="$HOME/.rustup" HOME="$(mktemp -d)" nsh test gui`（真实的 `CARGO_HOME` / `RUSTUP_HOME` 要在覆盖 `HOME` 之前展开）。不要用 `SKILLSTAR_DATA_DIR` / `SKILLSTAR_HUB_DIR` 模拟：原生测试的 `IsolatedDataDir` 不中和 `SKILLSTAR_HUB_DIR`，会得出假失败。新写依赖 `skills` / `loading` 的测试 host，先对照 `detailDrawer.test.host.tsx` 的两道隔离。

## 2026-11-24 - 改了桥的签名，`nsh check gui` 仍按旧声明报 `Expected N arguments`，`nsh test` 的界面用例跑的是旧桥

- Symptom: 改 `gui/native` 的导出签名后，`nsh check gui` 在调用点报参数个数不对，重跑 `nsh check` / `nsh build` / `nsh test` 都不消失；`gui/.nsh/types/skillstar-gui/native.d.ts` 和 `gui/.nsh/rust/description.json` 的修改时间停在旧日期，界面用例对桥的改动没有反应。
- Root cause: nsh 每次带着 `CARGO_TARGET_DIR=<app>/target` 构建 describe 程序和测试运行器，构建完只要 `gui/target/debug/nsh-app-ss-gui-bridge-{describe,test,macos-host}` 存在就直接拿来用。huacnlee/cargo fork 忽略 `CARGO_TARGET_DIR`，产物落在 `gui/.nsh/rust/target`；`gui/target` 里留着 fork 接管之前构建的旧程序，nsh 给旧 describe 程序盖的缓存戳一直不变，声明就被判定为最新。
- Fix: 把 `gui/target/debug` 下三个旧程序改名挪开（`*.stale-20261120`），nsh 改用 `gui/.nsh/rust/target` 下的新程序，声明随即重新生成。
- Self-check: 改桥签名后看 `gui/.nsh/rust/description.json` 的修改时间是否跟着变；不变就查 `ls gui/target/debug/nsh-app-ss-gui-bridge-*`。在 cargo fork 与官方 cargo 之间来回切换之后尤其要看。

## 2026-11-24 - 市场安装完成后卡片停在「安装」，从卡片卸载又卸掉了同名的另一条技能

- Symptom: 市场页给一张卡点「安装」，通知带报「已安装」之后卡片仍是「安装」；变成「卸载」后再点，卸掉的是同名的另一条本地技能，刚装的那条还在。
- Root cause: 规范库里的同名目录已被别的来源占用时，安装器按同名异源并存规则把新技能落成 `<原名>-<来源>`，原名记在 `library.json` 的 `called`。桥的 `install_skill` 返回的是落盘名，读侧 `commitInstall` 拿它去匹配行名，匹配不到就不翻，页面安装后又不重读。卸载方向同理：读侧只传行名，桥按名卸载，删的是占用原名的那条。
- Fix: 读侧（市场页与发布者页各一份）成功后翻被操作的行 `skill.name`，落盘名对应的行一并翻；桥 `Marketplace.uninstall_skill(source, name)` 先用 `ss_marketplace::snapshot::installed_folder_for` 解析落盘目录再卸。解析与「已安装」判定共用同一张索引（`InstalledIndex`）。
- Self-check: `cargo test -p ss-marketplace --locked part9`、`nsh test gui/src/pages/marketplace/installIdentity.test.ts`。改桥的 `install_skill` / `uninstall_skill` 签名或返回值时，两个读侧的 `commitInstall` 要一起看：身份是市场行，落盘名只是结果。

## 2026-11-24 - 市场多个技能同时安装，后点的卡把先点的卡的转圈顶停

- Symptom: 市场页连点两张卡的「安装」，第一张卡按钮上的转圈和阶段句在第二张开始后收起；先发起的那个装完，还会把仍在飞的另一张也解开。
- Root cause: 读侧的忙碌状态是单值 `signal<string | null>`，只装得下一个技能名：第二次 `commitInstall` 直接覆盖，任一 promise 落地又无条件写回 `null`。按项的等待（忙碌 / 刷新中 / 探测中）要以键集合记，单值只适用于整页一次一个的操作（账号的 `refreshingIds`、MCP 的 `probingSet` 是对的写法）。
- Fix: `busy` 改为 `ReadonlySet<string>`，每次整组替换新的 `Set`；开始只加自己，结束只删自己；`commitInstall` 对在飞的技能直接返回。详情列的 `busy` 从「页内有任一在飞」改为「所选技能在飞」。
- Self-check: `nsh test gui/src/pages/marketplace/installBusy.test.tsx`。写「转圈还在」的断言时注意：`IconSpin` 松开后会滑行到一圈结束才收起（最长 `TURN_MS` + `HOLD_MS`），紧跟在松开之后的 `app.shows("id:mk-spin-…")` 对已经被停掉的转圈同样为真；先 `app.wait(TURN_MS + HOLD_MS)` 再断言，并用变异确认用例会红。

## 2026-11-24 - `cargo run` 报 `No such file or directory`：huacnlee/cargo 的 `build.gc` 在 macOS 上把刚链接好的 `./target/debug/skillstar` 当孤儿删掉

- Symptom: `./dev.sh`（`git pull` + `cargo run -p ss-bin --bin skillstar --locked`）在 `Finished` 之后打印 `Cleaned 1 stale build unit … (build.gc)`，随即 `could not execute process target/debug/skillstar` / `No such file or directory`。构建本身全绿；一小时内重跑正常，下一次 GC 放行（每小时至多一次）时又失败。
- Root cause: 本机的 `cargo` 是 `huacnlee/cargo` fork，产物本体在 `~/.cargo/targets/<包>-<hash>/…`，`./target` 里只是副本。macOS 上副本是独立 inode、`nlink == 1`、保留原始构建时刻的 mtime；fork 的 `collect_orphan_outputs` 靠 `nlink == 1` 判「持有它的 build unit 已被回收」，再加上「mtime 早于 `build.gc.max-unused`（默认 1 天）且旁边有 `.d`」就删，并且跑在本次构建的 `link_targets` 之后。于是构建超过 1 天、本次无需重编的产物，会在构建末尾被删。
- Fix: 用户级 `~/.cargo/config.toml` 设 `[build.gc] max-unused = "3650 days"`（机器配置，不在仓库内）。不写进仓库的 `.cargo/config.toml`：官方 cargo 会把它报成 unused config key。
- Self-check: `cargo -Vv` 带 `huacnlee/cargo` 时，确认 `~/.cargo/config.toml` 里有 `[build.gc] max-unused`。`Finished` 后紧跟 `Cleaned N stale build unit(s) ... (build.gc)` 且可执行文件缺失时先查这里，不要去清 `~/.cargo/targets`。

## 2026-11-20 - 导入弹窗点击「继续在后台」触发 `potential infinite loop` 页面崩溃：共享看板命令型写方法自读自写泄漏订阅

- Symptom: 在「我的技能」导入弹窗等待超过 10s 后点击「继续在后台」（`parkImport()`），主内容区立即被 `<ErrorBoundary>` 接管并显示 `potential infinite loop: an effect keeps changing what it reads`。
- Root cause: **命令型写方法未用 `untracked` 读自身信号**。`importModalState.ts` 的模块级 `effect` 在 `importParked()` 为真且处于扫描 / 安装阶段时同步调用 `putJob(...)`；而 `putJob` / `endJob` / `dropJob` 先直接调用 `jobs()`（把 `jobs` 订阅进当前调用者 `effect`），随后立即 `jobs.set(...)` 写入新数组引用，导致该 `effect` 在同一响应式轮次内把自己标脏并无限重跑，触发 nsh 的 runaway 保护。`noticeBoard.ts` 与 `chrome/dialog.tsx` 的命令型写方法是同样写法。
- Fix: 命令型写方法一律用 `untracked(...)` 读取自身状态数组，仅在长度变化时写回；仅对外暴露的读接口保留追踪订阅。`revealParkedImport()` 改用 `untracked` 读 `importModalOpen`，`completed` 分支补上 `importParked.set(false)`。
- Self-check: `nsh test gui/src/pages/my_skills/importModalSlot.test.tsx`、`nsh test gui/src/shell/desktopShell.test.tsx`。所有在 `effect` 中可被调用的共享状态看板命令型写方法，读取自身状态信号时一律包裹 `untracked(...)`。

## 2026-11-19 - 账号后台自动刷新对瞬时错误刷屏霸占、单账号/全冷却停摆，且底层网络错误与系统代理变化被吞掉

- Symptom: 某个账号额度请求连续传输失败时，日志每隔约 50 秒重复同一账号的 `quota read failed; keeping the last snapshot`，且只有无底层细节的 `error sending request for url (...)`；其它健康账号长时间不被轮询；单账号或全员冷却时调度器可能停止唤醒；系统代理变更后复用连接池仍持续报错。
- Root cause: ① **瞬时错误固定 15s 冷却、不记失败尝试时刻**：失败时保留旧快照 `fetched_at`，步进 `Δt > 15s` 时同一失败账号每次 tick 都已出冷却且时间戳最旧，连续霸占 LRU 队首。② **调度器扣除在途账号、全冷却直接停摆**：`scheduleNext` 在 `eligibleCount === 0` 时 `clearTimer()`。③ **吞掉 `Error::source()` 链**：只格式化 `reqwest::Error` 顶层字符串。④ **共享 HTTP 客户端无失效接口**：只按 `ProxyConfig` 指纹缓存，传输失败从不失效重建。
- Fix: `autoRefresh.ts` 引入 `computeBackoffMs`（`transient` 15s 起、`rate_limited` 60s 起，指数退避至 10 分钟），按 `max(lastAttemptedAt, lastRefreshedAt) ?? fetchedAt` 轮转；`scheduleNext` 不再扣除在途账号，全员冷却时定于最早 `cooldownUntil` 唤醒。`ss-core::infra::http_client` 新增 `invalidate_probe_http_client()` 与 `format_error_chain()`，账号侧各读取路径传输失败时调用。
- Self-check: `cargo test -p ss-core --locked -- http_client`、`cargo test -p ss-accounts --locked`、`nsh test gui/src/pages/accounts/accounts.test.tsx`；调度器单测需验证瞬时错误指数退避、失败后让出 LRU 队首，以及单账号 / 全冷却保活不清空定时器。

## 2026-11-18 - 侧栏折叠与深浅主题切换卡顿延迟：定向过渡节流、保活页二次布局级联与滚动条/菜单同步重建

- Symptom: 点击侧栏「折叠 / 展开」（`sidebar-collapse`）与「切换背景样式」（`sidebar-theme`）时明显延迟与掉帧（macOS 实测折叠约 550–590ms、主题切换约 260–370ms，两段跳变）。
- Root cause: ① `ModeSwitcher`（`SliderSegmented`）在折叠时翻转 `vertical` 却仍挂着 `transform` 过渡，使 macOS 平台进入 `defers_batches()`（每帧只应用 4ms 的 `FRAME_BATCHES` 队列）；`BrandRow` / `SkillsNavRow` / `AccountsProviderMenu` / `SegmentPill` 用 `<If>` 反复销毁重建数十个 `<Text>` 节点。② 折叠改变主面板宽后，各保活页在下一帧收到 `onLayout` 写入 `paneWidth`，不仅迫使隐藏页重算重排 `<List>`，还让激活页滞后一帧再算列宽。③ `installScrollbarTheme()` 在 `effect` 内随主题调 `Scrollbar.setTheme()`，每次切主题销毁重建全部滚动条视图；`Menu.setApplicationMenu` 与 prefs 读写、`setThemeMode()` 在点击同一帧同步执行。
- Fix: `SliderSegmented` 仅在同方向切换选中项时启用过渡，方向翻转零帧落位；标签节点用 `display: "none"` 保活。`shell/nav.ts` 测量根宽导出同步 `shellPanelInnerWidth()` 与门控 `createPaneWidth()`：激活页首帧直接拿到新宽度，隐藏页完全跳过 `onLayout` 与 `<List>` 重算。`setThemeMode()` 幂等；滚动条主题改为启动时单次注册（跟随 `setColorScheme` 自动换色）；菜单与 prefs 持久化合并延迟到下一事件循环。
- Self-check: `nsh test --trace` 检查 `press(sidebar-collapse)`（节点数零增减、无 `FRAME_BATCHES` 拖尾）与 `press(sidebar-theme)`（无 `Scrollbar` `Delete` / `Create`）。`SliderSegmented` 禁止在 `vertical` 翻转时触发位移 / 拉伸过渡；保活页 `paneWidth` 一律经 `createPaneWidth` 门控。折叠掉帧的下一轮修法见 2026-11-27 一条。

## 2026-11-18 - 账号页与托盘弹窗卡顿：无虚拟化全树重建、隐藏保活子树空转与高频子进程/读写锁

- Symptom: 账号数量较多（如 50–120 个）时，账号工作台勾选、单卡刷新、切换视图与滚动掉帧卡顿，托盘「全部刷新」甚至冻结主线程数秒；切到别的页面后，后台自动刷新仍持续卡住主交互。
- Root cause: ① **视图抖动与缺虚拟化**：三态视图把全部账号挂在非虚拟化 `<Scroll>` + 内联 `{cond ? ... : ...}` / IIFE / 裸 `.map()` 里——nsh 把普通 JSX 三元和 IIFE 编译为 `insert(parent, () => ...)`，任一被追踪信号更新哪怕条件真假未翻也会整块销毁重建；整表 `load()` / `reconcileLive()` 全量替换数组触发 O(N²) 重建。② **隐藏保活子树空转**：按 `opacity` 保活的 `AccountsPage` 与 `hide()` 保活的额度弹出窗共享同一套响应式运行时与原生布局引擎，隐藏后仍继续订阅共享状态（`IconSpin` 提前注册计时器、`Tray.set` 订阅整份快照、无冷却节流的对账风暴）。③ **同步阻塞**：`encryption_key()` 每次加解密重复派生密钥、`reconcile` 遍历解密全部记录、`vscdb` 只读探测走可写打开、`AgentRefreshLock` 跨约 20s 的额度请求持有，JS 线程同步调 `Settings` facade 写盘。
- Fix: 三态视图迁入 `<List>` 虚拟化与 `<If>` + 键控 `<Each>`，行内用 `computed` + `ReadonlySet` 把单卡 / 勾选更新收敛到单行；状态改原位 DTO 补丁与分批合并刷新。隐藏时用 `pageActive()` / `active` 冻结后台订阅与 `IconSpin`（延后到首次 `spin === true` 才建计时器），`Tray.set` 改为只追踪布尔 `hasAccounts`。Rust 侧缓存 `encryption_key()`、索引里写非敏感的令牌指纹供对账命中免解密、`vscdb::open_read_only`、`AgentRefreshLock` 收窄到令牌刷新与落盘阶段；`Settings` 偏好写入转后台队列线程持久化。
- Self-check: `nsh test --trace gui/src/pages/accounts/accounts.test.tsx` 与 `quotaPopover.test.tsx`，关注 `ops` / `mount items`。列表页组件内禁止用裸 JSX 三元或 `.map()` 包裹重组件子树（改用 `<If>` + `<List>` / `<Each>`）；保活页与隐藏 `<Window>` 必须对共享后台状态做活跃态门控；`ss-accounts` 读路径禁止批量解密所有记录或跨网络 I/O 持写锁。

## 2026-11-18 - 其余页面与公共壳/chrome 首屏膨胀、折叠/切页重建与 JS 线程阻塞

- Symptom: 启动时首屏即挂载全部页面并发起多个桥接加载；侧栏折叠、切页、分段切换、卡片操作及设置 / MCP / 项目页大列表仍触发整子树重建与明显卡顿；`Pulse` / `IconSweep` / `Alert` / `DetailFooter` 在切换主题或数据更新时颜色冻结或数值不跟随；空闲状态下后台仍有常驻计时器唤醒。
- Root cause: ① `Shell.tsx` 启动时一次性渲染全部保活页并触发各页初始读盘；`SettingsColumn` 懒挂分区时未加 `paneWidth() > 0` 守卫，初始 `0` 宽被判为窄屏而首帧全挂；跨页事件总线在非激活页也直接触发重载。② 共用控件（`SliderSegmented`、`SkillsNav`、`Sidebar`、`AgentRail`）在 `.map()` 或 `<If>` 内读取动态状态或直接传值，一变就整组销毁重建；`AgentRail` 与工具栏为每个槽位预建未显示的 `<Tip>`；大列表缺 `<List>` 虚拟化；`translation.ts` 的 `t()` 每次调用做 `.split(".")` 遍历。③ `JobBand` 无任务时仍常驻 1s `setInterval`，`NoticeBand` 对非撤销通知仍常驻 100ms 轮询；`Pulse`、`IconSweep`、`Alert`、`ConfirmCard` 与 `DetailFooter` 在组件体顶层一次性调用 `paletteToken()` / 计数，在 nsh 单次执行模型下滞留旧值。④ JS 线程同步原生阻塞：facade 里同步拉 `git` / `gh` 子进程、全目录扫描、同步写盘。
- Fix: `Shell` 按 `mountedPages` 首次访问懒挂载并保活，各页接入 `pageActive()` 门控；共用控件把动态读移入行内并走键控 `<Each>`，`<Tip>` 改为悬停按需挂载；大列表补齐 `<List>` 虚拟化；`services/translation.ts` 预展平双语字典为 O(1) `Map`；计时器只在有任务时开启，定长通知用单次 `setTimeout`；颜色 / 状态求值移入 JSX 或访问器函数；facade 层把阻塞的盘 / 进程 / 网络工作移入 `blocking(...)`，配置读写加缓存与后台写线程。
- Self-check: `nsh check gui`、`cargo test --workspace --locked`、`nsh test gui`、`bash scripts/internal/check_file_size.sh`。新增页面或列表遵循 `Shell` 懒挂载 + `pageActive()` 门控 + `<List>` / `<Each>` / `<If>`；禁止在组件体顶层求值 `paletteToken()`，或把依赖 `onLayout` 的响应式阈值直接写成 `paneWidth() < THRESHOLD`（必须加 `paneWidth() > 0`）；facade 层禁止在 JS 同步函数或 Tokio worker 中直接执行目录全扫、子进程探测或同步写盘。

## 2026-11-17 - 状态栏 / 托盘额度弹出窗每次点击有约 250ms 明显延迟

- Symptom: 点击 macOS 顶部菜单栏图标时，额度弹出窗需要约 250ms 才显现。
- Root cause: `<Window id="quota-popover">` 当时包在 `<If when={trayPopoverOpen()}>` 内且开着 `closeOnBlur` / `closeOnEscape`，每次收起都彻底销毁原生 `NshPanel` 与已解码的 `<AgentIcon>` 纹理；下次点击触发 `open_window`，被首帧等待门禁（`image::wait_for_frame` + `surface::after(250ms, first_frame)`）阻塞显示。点击回调还在呈现之前同步发起了 `reconcileLive()` 与 `refreshStale()`。
- Fix: 启动后静默预热 `<Window id="quota-popover">` 并立即 `hide()`（250ms `first_frame` 不再自动置顶抢焦点），收起时走 `WindowRef.hide()` 保活而非销毁窗口；点击时先上屏，对账与补刷推到下一帧；面板列表用 `<Each key={(g) => g.agentId}>` 原地保活。上屏用 `show()` 还是 `focus()` 见同日「展开额度菜单」一条。
- Self-check: 高频呼出型辅助 `<Window kind="popup">` 应采用 `hide()` / `focus()` 保活复用，禁止用 `<If>` 或 `closeOnBlur: true` 反复销毁重建原生窗口。

## 2026-11-17 - 展开额度菜单却把主窗口一并带到前台：`focus()` 让 AppKit 为了给面板键盘而激活整个 App

- Symptom: 在别的 App 里点菜单栏图标（或按 ⌥⇧Q）展开额度面板，SkillStar 的主窗口（本来只是压在别的 App 后面）跟着跳到最前面，菜单栏也变成 SkillStar 的。
- Root cause: 面板用 `WindowRef.focus()` 呈现。`focus()` 即使窗口属性是 `activate: false`（AppKit 侧带 `NSNonactivatingPanel` 掩码）仍会 `makeKeyAndOrderFront`；应用不在最前时，AppKit 为了让这个窗口成为 key window 会激活整个应用，激活就把所有可见窗口带到其它 App 前面。`show()` 才是「orderFrontRegardless、不激活、不抢键盘」的那条路。
- Fix: `presentTrayQuotaPopover()` 按「应用是否已在前台」分岔——`focusedWindow() !== null` 用 `focus()`，否则只 `show()`；非 macOS 平台没有全局应用激活副作用，统一 `focus()`。非激活呈现收不到应用级失焦（应用切后台由 lifecycle 收），面板自身按下的那次假失焦由 `trayPopoverTookFocus()` 挡住（见 2026-12-07 一条）；外点收起由 `gui/native/src/popover_dismiss.rs` 在 `trayPopoverOpen()` 为 `true` 期间挂 macOS 全局与本地 `NSEvent` 鼠标按下监听处理。
- Self-check: 真机上在别的 App 里按 ⌥⇧Q，同时采样最前面的 App（`lsappinfo info -only name "$(lsappinfo front)"`，每 0.1s 一次）：面板展开期间最前面的 App 必须仍然是原来那个。无头测试驱动不了窗口激活，这条只能真机验。不要将 macOS 后台唤起改回 `focus()`，也不要移除该外点监听。

## 2026-11-17 - 额度下拉窗的卡片列表被裁掉半张卡、滚轮无处可滚：滚动容器按组数阈值挂载

- Symptom: 状态栏 / 侧栏的全局额度下拉窗里最后一张卡片在底栏上方被切断，指针悬停在卡片上滚轮与触控板都没有反应；换一组账号后同样的面板却能滚。
- Root cause: 内容区用 `groups().length > 3 || 展开备选` 决定挂不挂 `<Scroll>`，其余情况退回裸 `<View>`。组数少但单卡窗口多时内容仍高于视口，外框 `overflow: "hidden"` 直接裁切，没有滚动容器。可滚与否只能由「内容高度 vs 视口高度」决定，不能由数据组数近似。
- Fix: 内容区一律挂 `<Scroll>`；视口框写明确上限 `QUOTA_POPOVER_BODY_MAX_H = 392`（短内容仍收缩到内容高度），面板上限由常量推导 `QUOTA_POPOVER_MAX_H`。回归测试用「单组」「五组长卡片」两种样本断言滚动容器存在、面板贴住上限、列表能拖动。
- Self-check: `nsh test gui/src/pages/accounts/quotaPopover.test.tsx`（`popover body is a scroll box for every group count and never clips the card list`）。判断一个限高列表能不能滚，只看它有没有滚动容器与真实滚动范围，不要用组数 / 行数阈值近似。

## 2026-11-17 - 被 SIGTERM 结束的 Antigravity 2.32.1 之后 `open -a` 拉不起来

- Symptom: 用 `kill -TERM` 让 Antigravity 退出（退出是干净的），随后 `open -a` 与 `open -b` 都返回 0，但客户端要么不出现，要么由 launchd 拉起约 20ms 后以 `termination reported by launchd (0, 0, 0)` 结束；`~/Library/Logs/Antigravity/main.log` 没有新的启动横幅，无崩溃报告。
- Root cause: 未定论。候选：launchd 对同一 bundle 短时间反复拉起的节流、或 sidecar 关闭时序留下的启动前状态。已排除：代码签名与公证、自动更新、端口占用、`SingletonLock` 残留、`DevToolsActivePort`。
- Fix: 这条故障留下的规则是**不要**用 `kill -TERM` / `kill -KILL` 结束 Antigravity；需要重启时用客户端自己的退出（macOS ⌘Q、Windows 关窗口）再打开。[D-131](./decisions.md#d-131切号后给一键重启客户端重启是一段独立脚本修订-d-121) 的「重启客户端」走同一条 AppleScript 优雅退出，同样不强杀。
- 排查顺序: `pgrep -x Antigravity` → `tail ~/Library/Logs/Antigravity/main.log` → `log show --predicate 'process == "launchd" OR process == "runningboardd"'` 找 `termination reported by launchd`。受限宿主里 `open -a` 返回 0 却不启动时，`osascript -e 'tell application "Finder" to open POSIX file "<bundle>"'` 可以救回来（同样的道理：别先杀进程）。点「重启客户端」后客户端没退：`ps -axo pid=,comm= | grep Antigravity.app` 看还剩谁；报「closed, but some of its processes are still running」则是窗口关了、应用包里还有进程没随它退出（写回旧会话的 sidecar `language_server` 最可疑）。退出被系统拒绝时，报错里直接带系统原因（没给「自动化」授权是 `-1743`）。
- 没验证的: 「窗口关了但有进程没退」在 Antigravity 上还没真机见过，只有注入式测试；其余见 [Accounts](features/accounts/README.md) 的「验证」。

## 2026-11-17 - Antigravity 2.x 不建 state.vscdb，切号被误判成「客户端没登录过」

- Symptom: 账号页点「切换」立刻失败，红色提示 `client credential unavailable: Antigravity's state.vscdb is not at …: start Antigravity once, sign in, then switch`，而客户端明明已登录、额度也在正常刷新。
- Root cause: Antigravity 桌面端 2.x 把用户数据目录换成 `~/Library/Application Support/Antigravity`，会话只放系统凭据（macOS 钥匙串 `gemini/antigravity`，sidecar `language_server` 用 go-keyring，回退 `jetski-standalone-oauth-token`），既不创建也不读旧版 IDE 的 `state.vscdb`。切号写入层却把「vscdb 文件存在」当成客户端已登录的前置条件，于是在唯一权威落点就在眼前时直接拒绝。
- Fix: `switch/antigravity.rs` 把 vscdb 投影改成「文件在场才写」，缺它不再失败；提交校验改成系统凭据回读同一 refresh_token（vscdb 在场时两处都校验）。凭据载荷按客户端原载荷合并，保留 `writer_id` / `token.expires_in` 这类客户端自有字段。系统凭据在非沙箱的 macOS（钥匙串）与 Windows（`antigravity_wincred.rs`，Credential Manager）上写；Linux 仍要求旧版 `state.vscdb`。
- Self-check: `cargo test -p ss-accounts --locked -- switch::antigravity`（`a_client_without_a_state_database_switches_through_the_keychain`、`a_switch_keeps_the_fields_the_client_put_in_the_keychain`）。任何「客户端没登录过」类的硬前置，先核对客户端当前版本是否还写那个文件，不要只按旧版布局推断。
- 后续: 客户端只在启动时读凭据，运行中改写不会热加载，它自己刷新令牌时还会写回旧会话。切号本身不动客户端，要重启才生效——D-121 撤销了 D-120 的自动重启，D-131 修订为切号后给「重启客户端」的一键入口。

## 2026-11-17 - 账号页自动刷新写成浏览器式存储：`nsh check gui` 13 条类型错，`nsh build` 却是绿的

- Symptom: `nsh check gui` 报 13 条 `Cannot find name 'localStorage'` / `Cannot find name 'document'`，全部集中在一个新页面文件；同一份代码 `nsh build` 成功、`cargo run` 也能起来，容易误判成「构建没问题」。
- Root cause: nsh 的 JS 环境没有 DOM。`gui/.nsh/tsconfig.json` 的 `lib` 只有 `ES2023` + `ESNext.Disposable`，`globals.d.ts` 开头写明「there is no DOM」。按浏览器习惯用 `localStorage` 存偏好、用 `document.visibilityState` 暂停轮询，在类型层根本不成立。nsh 给的全局是 `setTimeout` / `setInterval` / `queueMicrotask` / `requestAnimationFrame` / `atob` / `btoa` 这些（`window` 是 nsh 自己的桌面窗口 API，不是 DOM 的 `window`）。
- Fix: 跨重启的偏好落 `~/.skillstar/config/gui_prefs.json`（`gui/native/src/facades/settings.rs` 的 `Settings` facade，页面侧接缝 `gui/src/pages/accounts/prefs.ts`）；窗口可见性没有对应 API，也不需要——关闭主窗口只是隐藏，进程与后台唤醒继续（[D-115](./decisions.md)）。
- Files: `gui/src/pages/accounts/autoRefresh.ts`、`gui/src/pages/accounts/prefs.ts`、`gui/native/src/facades/settings.rs`。
- Self-check: 代码里不应出现 `localStorage` 或 `document.`，只有注释可以提到它们（`autoRefresh.ts` / `prefs.ts` 头部的说明就是注释）。**`nsh build` 不跑类型检查**，判断 TS 是否成立只认 `nsh check gui`；两者的分歧本身就是这条故障的信号。

## 2026-11-17 - 卡组 rail 点亮后技能页的 Agent 图标仍全灰

- Symptom: 卡组卡片底栏点亮某个 Agent（成员技能已落盘链接，CLI `skillstar list --json` 能读到 `agents`），切回「技能」页同几张卡的 Agent 图标仍是灰的；只有重启应用才恢复高亮。
- Root cause: Shell 每页只挂载一次（keep-alive），技能页的 `agentLinks` 只在自身 `refresh()` 时重读；卡组卡片的 rail 点击只刷新了卡组页，没有发 `groupsChanged`，技能页于是继续画启动时的快照。卡组详情列的链接任务一直有发这个频道，卡片底栏这条路径漏了。
- Fix: 卡组卡片 rail 任务的收尾（全部成功、部分失败回滚、异常三条路径都走 `finally`）统一发 `groupsChanged`；技能页与卡组页都订阅该频道并重载自己的快照。
- Files: `gui/src/pages/skill_cards/index.tsx`、`gui/src/shell/events.ts`。
- Self-check: `nsh test gui/src/pages/skill_cards/deckRailSync.test.tsx`（去掉这次 publish 会以超时失败）。任何跨页写入后另一页画面不跟随，先查这次写入有没有在 `shell/events.ts` 的频道上通知对方重载，而不是指望切页重挂载。

## 2026-11-16 - 仓库已扫描完成但导入框一直转圈

- Symptom: 仓库扫描或技能安装完成后，导入框仍停在进度界面，例如 `citrolabs/ego-lite` 无法进入技能选择。
- Root cause: 进度泵等待通道断开，却通过取消用的 facade 克隆持有通道发送端，工作线程结束后通道仍保持打开。
- Fix: 只有工作线程持有发送端的强引用；进度 sink 持有弱引用，让工作结束时进度泵退出，同时保留取消句柄。
- Files: `gui/native/src/facades/my_skills_import.rs`。
- Self-check: `cargo test -p ss-gui-bridge --locked progress_channel_closes_after_worker_finishes`；在 nsh 应用中扫描仓库并确认进入技能选择。

## 2026-11-16 - Antigravity 账号刷新缺少 OAuth client secret

- Symptom: 未手工配置 OAuth 客户端时，Antigravity 账号令牌到期后刷新报缺少 client secret。
- Root cause: 默认配置只有客户端 ID 和 secret 占位串，登录和换票都无法使用。
- Fix: 内置公开的桌面客户端配置，自定义客户端 ID 仍需提供对应 secret；保留现有配置覆盖。
- Files: `crates/ss-accounts/src/oauth/agents/antigravity_config.rs`。
- Self-check: `cargo test -p ss-accounts --locked antigravity`。

## 2026-11-16 - Cursor 本地导入拿到 `cursor-safe-storage:v1:` 密文，导致无法解析 user_id 与额度

- Symptom: Cursor 本机导入后卡面显示「当前」和邮箱，但一直提示「暂无额度数据」且缺少套餐档位。
- Root cause: Cursor 3.29+ 默认开启 `cursor.storage.authTokenEncryptionAtRest = true`，将 `state.vscdb` 中的 `cursorAuth/accessToken` 与 `cursorAuth/refreshToken` 写为 `cursor-safe-storage:v1:<base64>` 密文，而镜像键 `cursor.accessToken` 仍为明文 JWT。直接读取密文入库会导致后续解析 JWT `sub` 失败（`Unreadable`），本地导入容忍该错误并把密文存盘。
- Fix: `switch/cursor.rs` 识别 `cursor-safe-storage:v1:` 前缀并回退读取 `cursor.accessToken` 明文镜像、忽略加密 `refreshToken`、禁止将密文写回或粘贴入库；`service.rs` 在 `refresh_with` 前从同身份本机 `state.vscdb` 自动自愈已存密文记录；`usage/fetch/cursor.rs` 对密文直接报 `AuthRequired` 并在解析 Ultra `breakdown.bonus` 时采用 `totalPercentUsed`。
- Files: `crates/ss-accounts/src/{switch/cursor.rs,token_import.rs,service.rs,usage/fetch/cursor.rs}`。
- Self-check: `cargo test -p ss-accounts --locked`；任何从 Electron `state.vscdb` 读凭据的适配层，必须检查字段前缀是否为客户端安全存储密文，禁止未经校验直接把字符串当 JWT/token 落库。

## 2026-11-16 - nsh 横向 Flex 行内文本不省略并重叠穿框：默认 flexShrink 为 0

- Symptom: 账号卡配额长标签（如 `Gemini Models · Weekly Limit`）压盖右侧百分比并冲出右列及卡片外框。
- Root cause: `nsh` 采用 React Native 默认 `flexShrink: 0`，`flexDirection: "row"` 下的 `<Text>` 未设 `flexShrink: 1, minWidth: 0` 时保持固有全宽，导致 `numberOfLines: 1` + `textOverflow: "ellipsis"` 不触发。
- Fix: 横向行内可省略 `<Text>` 一律配齐 `flexShrink: 1, minWidth: 0`，右侧数值配 `flexShrink: 0`，卡片与内框加 `overflow: "hidden"`；超长模型组窗口自动退回单列通栏。
- Files: `gui/src/pages/accounts/{logic,meters,card,views}.tsx`。
- Self-check: `nsh test gui`；任何横向行内本应截断却撑破/压盖右侧兄弟节点的 `<Text>`，优先排查是否漏设 `flexShrink: 1, minWidth: 0` 与外框 `overflow: "hidden"`。

## 2026-11-16 - SKILL.md 阅读器在浅色主题下白底白字：排版表是模块级常量，冻结了深色调色板

- Symptom: 切换到「浅白」（`paper`）主题后打开「查看 SKILL.md…」，正文与代码块仍停留深色值（几乎看不见字），而同卡片标题与标签颜色正常切换。
- Root cause: `paletteToken()` 在**模块导入时刻**求值时只会读到启动主题；把颜色存入模块级常量对象后，切主题重跑 JSX 表达式不会让常量对象重新求值。
- Fix: 将样式对象改为渲染期调用的函数（`readerTypography()` / `translationBase()`）并在 JSX 表达式中读取；`setThemeMode()` 同步调用 `setColorScheme()` 更新引擎调色板。
- Files: `gui/src/pages/my_skills/{readerStyle.ts,skillReaderSlot.tsx}`、`gui/src/services/themeMode.ts`。
- Self-check: `nsh test gui`；任意部件切主题不跟随、必须重启才生效时，优先排查是否把 `paletteToken()` 缓存在了模块顶层常量或组件体顶部一次性求值变量中。

## 2026-11-16 - 来源筛选浮层的仓库名单滚轮滚不动：视口框写了高度却没挂 `<Scroll>`

- Symptom: 浮层列表超过视口高度时底部被截断，指针悬停滚轮无响应。
- Root cause: 外框设置了固定高度与 `overflow: "hidden"`，内部却使用裸 `<View>`，内容溢出即被裁切而无滚动容器。
- Fix: 视口框超过阈值时用 `<Scroll style={{ width: "100%", height: "100%" }}>` 包装内容（少于阈值不挂 `<Scroll>`，高度自适应）。
- Files: `gui/src/pages/my_skills/originMenu.tsx`。
- Self-check: `nsh test gui`；注意 `app.texts()` 不做滚动裁切，断言列表可滚动与底项可点击以实际交互为准。

## 2026-11-15 - nsh 顶栏空白拖不动窗口：windowDrag 只沿父链查找，兄弟拖拽层被遮挡

- Symptom: 隐藏原生标题栏后，顶栏留白、侧栏边缘或工具栏控件间隙拖不动窗口。
- Root cause: 平台拾取命中指针下方最内层可响应节点，并只沿 `parent_view()` 向上查找 `windowDrag`；绝对定位兄弟层会被子面板、外框或全宽横幅遮挡。
- Fix: 将 `desktop={{ windowDrag: true }}` 放在顶栏与侧栏的祖先外框上（`Shell` / `Sidebar` / `PageBar` / `AccountsToolbar`）；覆盖层设 `pointerEvents: "box-none"`；工具栏交互控件容器与无 `onPress` 的禁用控件显式标记 `desktop={{ windowDrag: false }}`。
- Files: `gui/src/shell/{Shell,Sidebar,notify}.tsx`、`gui/src/chrome/{toolbar,segmented}.tsx`、`gui/src/pages/{my_skills,marketplace,accounts}/`。
- Self-check: `nsh test gui`；编译运行二进制后实测拖动顶部边距、侧栏顶部与工具栏间隙。

## 2026-11-15 - 内嵌宿主漏传 nsh.json window 配置：顶部多出原生系统标题栏

- Symptom: 启动二进制时顶部出现一条额外系统标题栏，下方侧栏又空出红绿灯预留高度，形成双重占位。
- Root cause: `nsh build` 不把 `window` 配置写进 `gen/bundle.js`；宿主手工构建 `Bundle` 若漏设 `bundle.main_window`，平台后端按默认标题栏建窗。
- Fix: `gui/host/src/lib.rs` 内嵌 `gui/nsh.json`，通过 `MainWindowOptions::from_json` 注入 `bundle.main_window` 与窗口标题。
- Files: `gui/host/src/lib.rs`、`gui/nsh.json`、`gui/src/shell/Sidebar.tsx`。
- Self-check: `cargo test -p ss-gui-host --locked`。

## 2026-11-15 - 内嵌 bundle 过期：启动即报 Could not find export

- Symptom: TSX 与 `gui/native` 导出变更后，`cargo build/run` 仍内嵌旧 `bundle.js`，启动即报导出缺失。
- Root cause: `host/build.rs` 仅在产物缺失时重建，不会因源文件修改触发重新打包。
- Fix: `gui/host/build.rs` 对 `App.tsx`、`nsh.json`、`theme.json`、`src/`、`native/` 逐一注册 `rerun-if-changed` 并比对 mtime，过期即自动执行 `nsh build`。
- Files: `gui/host/build.rs`、`gui/host/src/lib.rs`。
- Self-check: 修改 `gui/src/` 后执行 `cargo check/build --bin skillstar`，确认自动触发重建并更新 `gui/host/gen/bundle.js` mtime。

## 2026-11-15 - `-no_compact_unwind` 让 panic 无法展开，dev/test 的 panic 隔离静默失效

- Symptom: 在 `.cargo/config.toml` 全局配置 `-Wl,-no_compact_unwind` 消除 `__eh_frame section too large` 告警后，测试进程出现 `fatal runtime error: failed to initiate panic, error 5`（`SIGABRT`），`catch_unwind` 与阻塞线程池 panic 恢复静默失效。
- Root cause: ld64 关闭 compact unwind 后，缺少完整 DWARF FDE 的线程栈帧无法完成 `_Unwind_RaiseException` 第一阶段查找。
- Fix: 移除工作区全局链接参数，仅在根包 `build.rs` 用 `cargo:rustc-link-arg-bin=skillstar=-Wl,-no_compact_unwind` 定向作用于产品主二进制；各测试二进制保留正常栈展开。
- Files: `.cargo/config.toml`、`build.rs`、`Cargo.toml`。
- Self-check: 默认参数跑 `cargo test --workspace --locked`；任何测试因 `error 5` 无法 panic 时先检查 `.cargo/config.toml` 是否被加入了全局链接标志。

## 2026-10-15 - 全部取消链接后技能卡仍显示已链接

- Symptom: 批量取消部署后卡片 Agent 图标仍保持高亮，刷新才消失。
- Root cause: `remove_skill_from_all_agents` 删除链接后未主动失效技能列表缓存，刷新读到旧 `agent_links` 快照。
- Fix: 每次删除循环结束后（包含部分成功后失败分支）强制清列表缓存，且按 `targets_canonical_root` 跳过规范根及外来目录。
- Files: `crates/ss-skills/src/deployment/mod.rs`。
- Self-check: `cargo test -p ss-skills --lib --locked remove_skill_from_all_agents_drops_the_skill_list_cache`。

## 2026-10-14 - 易失数据目录把 CLI 凭据软链进 /tmp，清空即悬空

- Symptom: 开发 / 演示进程把 `SKILLSTAR_DATA_DIR` 设在 `/tmp` 这类易失目录时，写入或切换的全局文件路径落进易失目录，`/tmp` 清理后外部链接悬空。另：macOS 下 `/var` 是 `/private/var` 的软链，不规范化路径前缀会让临时目录判定失配。
- 现状: 这一条原先记的护栏（两侧 `canonicalize` 的 `data_dir_is_volatile()`）和自检用例 `data_dir_volatility` **从未进过仓库**——`crates/ss-core/src/infra/paths.rs` 里没有这段代码，那条 `cargo test` 一个用例都不跑。数据目录落在易失位置时目前没有任何拦截。
- Self-check: 所有临时试验和集成测试应优先使用非 `/tmp` 的持久目录，或同时隔离 `HOME`。

## 2026-10-12 - rmcp 3.5.1 让 project-skills MCP 协议测试整进程 SIGABRT

- Symptom: 升级 `rmcp` 到 3.5.x 后，stdio MCP 测试在 `server_capabilities_omit_roots` 触发整进程 `SIGABRT`。
- Root cause: `rmcp` 3.5.x serve 路径在协议测试接管/关闭 stderr 时触发 EIO 导致 panic 无法输出而 abort；降回 `3.4.0` 后稳定通过。
- Fix: 根 `Cargo.toml` 显式锁定 `rmcp = "=3.4.0"`。
- Files: `Cargo.toml`、`Cargo.lock`、`crates/ss-mcp/`。
- Self-check: `cargo test -p ss-mcp --locked -- --test-threads=1`。
- 2026-11-25 复测（为 cargo-deny 的 RUSTSEC-2026-0457/0461/0462 找修复版本）：`rmcp` 3.11.0 上不再中止，但 `cargo test -p ss-mcp --locked` 连跑 5 次都是 46 过 4 败——elicitation 三条加 `server_capabilities_omit_roots`，elicitation 请求被以 `-32600: server-to-client requests are not allowed on protocol 2026-07-28 or later` 拒绝。钉子因此保留；解钉的前提是审批流不再依赖服务端到客户端请求，而不是只改测试。

## 2026-10-09 - Antigravity 镜像目录旧链接未随规范根迁移，持续告警漂移

- Symptom: 存储从 `~/.agents/skills` 迁入 `~/.skillstar/data/skills/installed`（D-100）后，Antigravity 镜像目录下的旧断链被对账判定为「非 SkillStar 所有」并反复打印警告。
- Root cause: 迁移初期只改写了普通 Agent 全局目录，遗漏了镜像目录列表；对账规则又不敢删除无法确认归属的断链。
- Fix: 启动迁移与镜像对账同时覆盖 `global_mirror_dirs`，将明确指向已迁出旧 `~/.agents/skills/<name>` 的断链识别并替换为新规范目标；真实实体目录仍保护不删。
- Files: `crates/ss-skills/src/storage_migration.rs`、`crates/ss-skills/src/deployment/ownership.rs`。
- Self-check: `cargo test -p ss-skills --lib --locked installed_skill_migration_repoints_mirror_links_left_behind`。

## 2026-10-08 - 账号与额度刷新常见陷阱：毫秒时间戳、客户端私有字段被覆盖与缺设备标识

- Symptom: 接入或刷新多平台凭证时，发生有效期算成五万年永不触发刷新、切号写回抹除客户端扩展 JSON/protobuf 未知字段、或计费接口返回缺少 `X-Device-Mid` 错误。
- Fix & Rules:
  1. 第三方凭据时间戳必须核实秒/毫秒单位（如 Claude Code `expiresAt` 为毫秒），将单位编码进字段名（`expires_at_ms`）并保留单一换算函数（`/ 1_000`）。
  2. 额度刷新若令牌无变化禁止写回客户端文件；写回前比对客户端最新会话并原位保留未知扩展字段；非沙箱环境仅按 [D-072](./decisions.md#d-072密钥纯本地加密-json-存储为主仅对官方硬要求目标定点豁免钥匙串) / [D-114](./decisions.md#d-114antigravity-切号在-macos-写入系统钥匙串) 豁免项操作钥匙串。
- Files: `crates/ss-accounts/`。
- Self-check: `cargo test -p ss-accounts --locked`。

## 2026-10-07 - 物化边界防线：符号链接逃逸、名字路径穿越、损坏安装锁与内容 hash 碰撞

- Summary:
  1. 任何技能目录复制必须经过 `materialize::copy_confined`（检测循环、限制文件数/总字节/深度、禁止软链逃逸来源根），禁止裸用跟随链接的递归复制。
  2. 来自 `SKILL.md` frontmatter 的名称拼路径前必须经过 `materialize::canonical_skill_name` 归一化，禁止直接拼接未清洗字段。
  3. 写 `.skill-lock.json` 必须使用先备份再拒绝损坏/过高版本的写守卫（`skill_lock::load_for_write` / `mutate`），不得将看不懂的高版本锁重置为空。
  4. 目录内容校验必须做长度前缀字节流式哈希（`dir_content_hash`），并在判定无标记旧部署前先排除 `.git` 等特征目录，禁止字符串拼接哈希。
  5. 全部临时 `.skillstar-stage-*` / `.skillstar-backup-*` / `.skillstar-retain-*` 由 `sweep_stale_transients` 持锁清扫，仅清理目标仍在的安全残留。
- Files: `crates/ss-skills/src/{materialize,skill_lock}.rs`、`crates/ss-skills/src/deployment/ownership.rs`。
- Self-check: `cargo test -p ss-skills --locked`。

## 2026-10-07 - 根技能永远「可更新」、嵌套路径技能被误报「上游已移除」

- Symptom: 仓库根技能每次检测均报更新可用；嵌套路径（如 `skills/a/b`）误报上游已删除。
- Root cause: GitHub `git/trees/{ref}` 返回的是 commit SHA 而非根 `tree.sha`；旧 API 遍历又把含 `/` 的子路径直接当未找到处理。
- Fix: 检测先将 ref 解析为 commit 再读取 `tree.sha`，嵌套路径逐层遍历子树，只有父 tree 可读且确实缺少目标目录时才判定移除；API 不可达时回退 Git 克隆检查。
- Files: `crates/ss-skills/src/update_check.rs`。
- Self-check: `cargo test -p ss-skills --locked update_check`。

## 2026-09-02 - 测试继承 hook 的 GIT_DIR 污染真实仓库

- Symptom: Git hook 中运行测试，测试夹具继承了 hook 的 `GIT_DIR`，导致宿主仓库的 `.git/config` 被改写。
- Fix: 所有外部命令（含测试夹具）统一经过 `command_with_path` 剥离 `GIT_DIR` / `GIT_WORK_TREE` / `GIT_INDEX_FILE` / `GIT_COMMON_DIR` 等环境变量。本条原来还有一半——「对非 Git 技能目录跑更新检测时 git 向上找到父级仓库」；那段检测（`check_update_in_session`）已不在代码里，更新检测后来整体改成按锁的 `sourceUrl+ref` 比对（[D-081](./decisions.md)、[D-095](./decisions.md)），只在来源仓库的临时快照里跑 git。
- Files: `crates/ss-core/src/infra/path_env.rs`、`crates/ss-git/src/ops.rs`。
- Self-check: `GIT_DIR=/.git GIT_WORK_TREE=. cargo test -p ss-core --lib path_env`（`command_with_path_strips_host_git_dir_so_fixture_repos_are_not_retargeted`）、`cargo test -p ss-git --locked`。Rust 之外起 git 的测试脚本用不了这个函数，要自己剥同一份变量：`scripts/internal/test_ci_scope.py` 的 `fixture_env()`，回归测试是 `test_the_fixture_ignores_the_repository_of_the_caller`（2026-12-10 在 Python 这一侧又栽过一次，见上面那条）。

## 2026-09-01 - 跨 host 复用 ETag 造成假 304 & SOCKS5 本地 DNS 污染

- Symptom: 切换 GitHub/Marketplace 镜像后返回假 304 导致内容卡旧；启用 `socks5://` 代理时仍受本机 DNS 污染失败。
- Fix: `If-None-Match` 严格绑定签发该 ETag 的 `source_host`；SOCKS5 代理统一规范为 `socks5h://` 远端解析 DNS；匿名镜像连通性探测使用公开 raw URL GET 而非根路径 HEAD。见 [D-023](./decisions.md#d-023拉取多源化与网络加固镜像用户排序回退socks5h-与-etag-绑-host)。
- Files: `crates/ss-core/src/config/{github_mirror,proxy}.rs`、`crates/ss-marketplace/src/remote/`。
- Self-check: `cargo test -p ss-core --locked --lib -- github_mirror proxy`、`cargo test -p ss-marketplace --locked`。

## 2026-08-31 - 跨平台 Git / 进程行为差异（Windows 路径与 CRLF、Linux 进程组取消）

- Summary:
  1. Windows `GIT_CONFIG_GLOBAL` 中 `[url "..."] insteadOf` 不能保留未转义反斜杠，必须经 `local_file_url` 转成 `file:///C:/...`；测试初始化仓库必须钉死 `core.autocrlf=false` 与 `core.eol=lf`，避免将内容校验 digest 算成 CRLF 版本；Windows 环境变量大小写不敏感，校验覆盖须在子进程环境（如 `cmd /C set`）观测。
  2. Linux 终止超时子进程仅当确认 child 自身为进程组长（`process_group(0)`）时才向负 PID 发送信号，防止误杀整条 CI job 进程组。
- Files: `crates/ss-git/src/ops.rs`、`crates/ss-git/src/transport.rs`。
- Self-check: `cargo test -p ss-git --locked --lib`。

## 2026-08-12 - Marketplace degraded 快照自锁、URL 拼接与同步状态一致原则

- Summary:
  1. 拼接 host 与 path 时必须在 `join_url` 两端防御斜杠（`trim_end_matches('/')` + `trim_start_matches('/')`），防止拼成非法域名。
  2. 新鲜度判据（`sync_state` scope）必须与写入 scope 一致，不得用「表内已有行」代替 `last_success_at` 或 `degraded_reason`；降级载荷不得写入完整 TTL，同时在收到非 304 完整载荷时无条件解除 `degraded_reason`（degraded 时不发 ETag）。
  3. 数据库/网络排障速查：
     ```bash
     sqlite3 ~/.skillstar/cache/marketplace/marketplace.db \
       "SELECT scope,last_success_at,last_error,next_refresh_at,degraded_reason,source_host,etag FROM marketplace_sync_state;"
     ```
- Files: `crates/ss-marketplace/src/remote/`、`crates/ss-marketplace/src/snapshot/`。
- Self-check: `cargo test -p ss-marketplace --locked`。

## 2026-08-05 - 稀疏工作树代表性错误与 SKILL.md 符号链接读取边界

- Symptom: 使用部分检出工作树预览私有/大型仓库时漏掉其它路径文件，或恶意仓库利用符号链接诱导发现器读取工作树外文件。
- Fix: 完整仓库扫描清单由 `git ls-tree` 权威产出；发现器对遍历目录树与 `SKILL.md` 本身使用 `symlink_metadata` 拒绝外部符号链接，并强制单文件大小上限（1 MiB）。
- Files: `crates/ss-skills/src/discovery/`。
- Self-check: `cargo test -p ss-skills --locked`。


## 空数据目录打开市场时缺少 Tokio reactor

热缓存只读 SQLite，首次启动却会触发远端播种。单独的 `futures::executor::block_on` 不提供网络和定时器运行环境。GUI 入口持有域运行时，冷启动与发布者读取交给后台任务。回归时使用隔离的空数据目录，纯导航测试不触发真实网络。

## macOS 从终端启动时市场停在首帧

被其他窗口完全遮挡时，系统可能暂停 GPUI 帧回调。此时快照读取已完成，窗口仍显示第一帧的骨架。首次打开主窗后与再次启动一样激活主窗。用隔离环境从终端启动市场，检查无需再次启动或点击窗口就能显示快照。后台刷新和隐藏截图窗口不主动抢焦点。

## 市场缓存冷启动偶发 database is locked

新的 SQLite 文件第一次切换 WAL 需要独占锁。r2d2 默认同时预热到连接上限，多个初始化回调会争抢这把锁，重试期间拖慢首屏。[`create_pool`](../crates/ss-marketplace/src/db.rs) 先预热一个连接，完成切换后按需扩容。复查时用新的临时数据库，确认连接池能同时借满，所有连接都开启 WAL 和外键检查。已有缓存无法稳定复现。

## 2026-12-17 - 滚动后点全选会漏掉浮条下方的一行

GPUI 中绝对定位的浮条可以盖住列表，但绘制顺序不能阻止下层行同时收到点击。点「全选」后，指针下的行会再次切换勾选。给有底色的操作条容器调用 `.occlude()`，保留两侧透明区域的列表交互。用 [MCP 长列表测试](../gui/kit/tests/mcp_wiring/library.rs)先滚动再点击全选，核对筛选前后的成员集合和操作条位置。

### 项目卡片选中时窗口退出

GPUI 的同一个元素只能注册一次 `.hover()`。基础样式和选中分支各注册一次会在首次绘制选中卡片时触发 `hover style already set`。把颜色分支放进同一份悬停样式。[项目列表测试](../gui/kit/tests/projects_page.rs) 必须在点击后再绘制一帧，单看选中状态无法覆盖这个问题。

### 市场打开带 Git 地址的技能时退出

GPUI Kit 注册 `.test_support()` 时会检查当前元素自身的 ID。子链接有 ID，外层容器不会继承。给无 ID 的容器注册测试支持会在真实窗口触发 `test_support requires an existing ElementId`。仅给需要定位的链接注册，详情测试同时传入 Git URL 和来源，并在加载中、加载完成后都绘制窗口。[市场回归测试](../gui/kit/tests/marketplace_page.rs) · [发布者回归测试](../gui/kit/tests/publisher_page.rs)

## 2026-12-17 - 发布者页搜索后从详情安装，卡片仍显示未安装

- 复现方法：在发布者的仓库里打开技能，输入不匹配的检索词，在保留的详情列点安装，再清空检索词。
- 原因：父页面在渲染期把仓库快照写回子页面。GPUI 的观察回调可能在这一步之后才读子页面，此时刚写入的安装状态已被父页面旧值覆盖。
- 修复与自检：选择和安装结果在发生时随事件交给父页面，搜索只改变可见行索引。运行 `cargo test -p ss-gui-kit --locked --test publisher_page repository_search` 验证无匹配项时仍能操作选中技能，恢复列表后安装状态正确。

## 2026-12-17 - 真机验证应用内升级时，关于卡总说「没有当前系统的安装包」

- Symptom: 预置 `state/app/release_check.json`、让隔离实例从本机回环服务器下载安装包来验应用内升级：后台唤醒确实把包下好了（`state/app/release_update.json` 是 ready），提示条也给「安装并重启」，但关于卡走的是「这次发布没有当前系统的安装包」那一支，按钮只有「查看发布说明」。
- Root cause: 关于卡判定「本机有安装包」沿用 `asset_url` 以 `https://` 开头（那是给「用浏览器打开」用的），回环地址是 `http://`；域层的下载与安装不看协议，同一条记录两边判断不一致。真实发布里地址永远是 GitHub 的 https，线上走不到这一步。
- Self-check: 真机验证分两段。下载这一段照常用回环服务器；安装这一段把记录里的地址换成 `https://github.com/…/releases/download/<tag>/<资产名>`，再把已下好的包和 ready 记录直接放进 `cache/app-updates/` 与 `state/app/release_update.json`（域层重启后读到已下好的包，只复核摘要、不再下载）。记录里的版本要比运行中的程序新，否则不当作可装的更新；镜像根上的应用包必须叫 `SkillStar.app`。
