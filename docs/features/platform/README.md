# Platform、Storage 与发布

状态：active

本文件维护跨功能平台服务：路径/存储、日志、GitHub mirror、后台生命周期、CI 和发布检查。全局运行不变量见 [../../architecture.md](../../architecture.md)。

## 路径、存储和 HTTP

- 数据根、hub 根和配置路径统一由 `ss-core` resolver 产生；UI 使用后端返回的 resolved path。覆盖 `SKILLSTAR_DATA_DIR` 时所有派生路径一起迁走。
- Storage overview 扫描 hub/cache/config 时不跟随 symlink/junction target，避免递归和 Windows 卡死。
- Storage overview、cache cleanup 与 force-delete 的跨域维护流程由 `ss-app::storage_maintenance` 拥有；GUI 只调度并展示结果。
- `SKILLSTAR_DATA_DIR`、`SKILLSTAR_HUB_DIR` 覆盖适用于所有调用方。
- 短探测走 `probe_http_client`。上游流式生成走同一代理指纹的流式客户端，见 [运行架构](../../architecture.md#网络)。都读 `config/proxy.json`。

## 日志

- 控制台订阅由 `ss-core::infra::logging` 独占：`skillstar` 的 GUI 路径调用 `init()`，MCP stdio 进程调用 `init_stderr()`。入口不得再各自拼装 `tracing-subscriber`。
- 人类可读格式为单行：本地时间（毫秒，暗色）、按级别着色并对齐的 level、暗色 target、消息与结构化字段。stdout 非终端、`NO_COLOR` 或重定向时自动关闭 ANSI；`CLICOLOR_FORCE` 可强制开启。
- `RUST_LOG` 覆盖过滤级别（桌面默认 `info`，MCP 默认 `error`）；`SKILLSTAR_LOG_JSON=1` 切换为结构化 JSON，供日志采集使用。
- MCP stdio 的 stdout 仍只承载 JSON-RPC；其诊断只写 stderr 且不着色。

## GitHub Mirror

- 配置写入 `~/.skillstar/config/github_mirror.json`，preset、校验、GitHub 族 URL rewrite、raw 文件连通性探测和 circuit breaker 由 core config module 拥有。健康状态写入 `~/.skillstar/state/github_mirror_health.json`（可重建，不是用户配置）。
- 匿名公开流量改写 GitHub 族 origin：`github.com`、`raw.githubusercontent.com`、`codeload.github.com`、`objects.githubusercontent.com`、`gist.github.com`。通过每条 Git 子进程的 `-c url.*.insteadOf` 注入；永不修改用户全局 `.gitconfig`。`api.github.com` 只在**无 Authorization** 的 HTTP 路径上经加速源包装。
- 加速源候选链按用户在 Settings 里排的顺序回退（`config.order`，首位为选中源）；连续两次传输失败打开 20 分钟熔断，熔断只把开路源从链中跳过，不改变其余源的相对顺序；全部开路则 fail-open。保存新配置重置 circuit；test 命令 GET 一个公开 raw 文件，而不是 HEAD 加速源根。
- Settings 的加速源列表按拖动排序，手感即[界面的拖动排序约定](../frontend/README.md#拖动排序)；松手按落点写入 `order` 并保存，点一行仍是把它选到首位。清单以 [`builtin_presets()`](../../../crates/ss-core/src/config/github_mirror.rs) 为准。内置源下架后，旧配置里的这个 id 在读取时丢弃，其余保持相对顺序；它原来排首位时，用户顺序里的下一位接任首选。
- SOCKS5 出网使用 `socks5h`（远端 DNS）。新建代理配置带国内 LLM 默认 bypass，已有 `proxy.json` 不自动改写。
- Settings 网络诊断探测代理、直连 GitHub、各加速源和 skills.sh。
- 没有应用内更新器：版本检查只提示不下载，也不再生成 `latest.json`。加速源不得用来下载安装包。见 [Updater 与发布](#updater-与发布)。

## 窗口、Tray 与后台运行

- 主窗口关闭行为受 `gui_prefs.json` 的 `background_run`（「设置 → 常规」的「后台运行」开关，默认关闭）控制：`gui/nsh.json` 的 `window.closeOnPress: false` 先把关闭事件转给应用，`gui/src/shell/residentWindow.ts` 接到 `closePress` 后，当 `background_run` 开启时仅 `hide()` 主窗口保活，`run_app` 事件循环、桥接、域运行时和下面的周期唤醒均继续运行，且同一窗口恢复时界面状态不重建（D-115）；当 `background_run` 关闭时则调用 `requestAppQuit()` 走退出确认流程结束应用。`gui/nsh.json` 同时声明 `window.restoreBounds: true`、`window.minSize: { width: 960, height: 600 }`（并由 `gui/host/src/lib.rs` 注入宿主），主窗在两种主题下均使用不透明背景。
- **状态栏 / 托盘额度下拉窗与常驻入口**：默认开启 `gui_prefs.json` 的 `tray_quota_enabled`（可在「设置 → 常规」切换）。启用时，macOS 右上角菜单栏与 Windows 通知区托盘统一通过 `Tray.set` 常驻图标（macOS 使用无底板单色系统模板矢量图标 `assets/tray-icon.svg` 自动跟随系统菜单栏明暗文字色渲染，仅显示图标、不附带百分比数值；Windows 使用应用 `.ico` 图标），并注册系统级全局快捷键 `GlobalShortcut`（`alt+shift+q`，macOS `⌥⇧Q` / Windows `Alt+Shift+Q`）一键呼出或收起面板：应用启动后先装载本地快照、对账在役状态并静默预热无边框透明弹出窗 `<Window id="quota-popover" kind="popup" frame="none" transparent backdrop="none" shadow>`（常驻保活，失焦或按 `Escape` 时仅调用 `WindowRef.hide()` 隐藏而非销毁重建，规避新建窗口首帧 250ms 等待；透明窗保留面板四角的轮廓，内部配色跟随[应用主题](../frontend/README.md#色彩系统与排版)，并由系统按透明轮廓绘制阴影，`taskbar: false`，与主窗口账号页共用 `QuotaPopoverPanel` 与同一份 `AccountsState` 信号；macOS 展开期间由 `gui/native/src/popover_dismiss.rs` 监听点击窗外自动收起），随后自动静默补刷过期配额并运行全 Agent 错峰自动轮询（默认 5 分钟周期，显式关闭写 `null` 保留）；当应用从后台/失焦重新切回前台（`lifecycle() === "active"`）时，自动再次对账客户端在役凭据并静默补刷过期配额；左键点击图标（或按 ⌥⇧Q）先按 `TrayClickEvent.bounds` 与当前显示器 `visibleBounds` 零延迟 `setBounds` + 呈现 `QuotaPopoverPanel`（`presentTrayQuotaPopover()`：应用已在最前才 `focus()`，否则只 `show()`——`focus()` 会让 AppKit 为给面板键盘而激活整个应用，把主窗口一并带到前台；即「只展开菜单，不激活应用」），再于下一帧异步触发在役对账与过期配额补刷；右键点击打开原生菜单（「显示 SkillStar」「打开账号工作台」「刷新全部配额」「退出 SkillStar」）。若关闭 `tray_quota_enabled`，同时注销全局快捷键并卸载预热弹出窗，macOS 移除状态栏图标（仅靠点击 Dock 图标恢复主窗口：nsh 0.7 把这次点击报成 `Application` 的 `reopen`，`residentWindow.ts` 对主窗口 `focus()`，宿主不再自行把窗口带到前台），Windows 退回仅含「显示 / 退出」的基础常驻托盘（辅以 `"singleInstance": true`：二次启动同样先到 `reopen`，由同一处理把隐藏窗口聚焦回来）。
- **原生应用菜单与任务栏进度（`shell/desktopShell.ts`）**：桌面端（`nsh/desktop` `isAvailable`）挂载响应式 `Menu.setApplicationMenu`，提供标准编辑角色（Undo/Redo/Cut/Copy/Paste/SelectAll）、页面快速跳转（`⌘/Ctrl+1..6` 与 `⌘/Ctrl+,`）、额度速览窗（`⇧⌘U` / `Ctrl+Shift+U`）、侧栏折叠（`⌘/Ctrl+B`）与深浅主题切换（`⇧⌘L` / `Ctrl+Shift+L`）；同时将 `jobBoard` 活跃后台长任务实时映射为 `WindowRef.set({ progress })`（Dock 图标与 Windows 任务栏进度条）。菜单「退出」/ `⌘Q`（Windows 用托盘菜单；隐藏标题栏后不显示窗口菜单栏，快捷键仍生效）才结束进程。
- 窗口在 macOS 和 Windows 都是沉浸式：两个宿主都用 `nsh.json` 的 `titleBar: { style: hidden, height: 44 }`，平台把窗口控件画在应用上方。macOS 红绿灯在左上，左侧栏顶部保留 36pt 留白；Windows 的三个 caption 按钮（46pt 一个）在右上，两处页面工具栏带按 `titleBar().right` 把右内边距推到按钮左侧（`gui/src/shell/caption.ts` 的 `trafficLightLane` / `bandPadRight`），左侧留白在 Windows 归零。窗口边框仍是系统的，可以拖动边缘改变大小；拖动窗口走 `desktop={{ windowDrag: true }}` 区域。
- GUI 进程存活期间通过 `ss-app` 运行四路周期唤醒——频道到期自动升级（`channel_wake`）、通用技能自动更新（`skill_wake`，是否开启由 Settings 的「技能更新」偏好决定）、应用版本检查（`release_check_wake`，24 小时至多一次）和账号自动签到（`checkin_wake`，每 60 秒问一次账号域，只有打开了自动签到、且上一份答案已过期的账号才会被问；见 [Accounts](../accounts/README.md#签到每日签到)）。
- 确认类弹窗与警示浮层统一经 `gui/src/chrome/dialog.tsx` 与 `gui/src/chrome/alerts.tsx` 渲染，必须提供「取消」与对应语义动作按钮（卸载/删除/移除用 `danger`，其余提交用 `accent` 主动作）。

## CI

- `.github/workflows/ci.yml` 在 Linux 和 macOS 运行 `cargo test --workspace --locked`。Linux 额外运行结构棘轮和 cargo-deny。
- `.github/workflows/windows-ci.yml` 运行同一套 workspace Rust 测试，包含 `skillstar`。
- 只有 `Cargo.lock`。不要恢复 `bun.lock` 或 `package-lock.json`。
- workflow 顶部 `Failure lessons` 记录真实路径沙箱与构建教训。修改 workflow 前先阅读。
- 结构棘轮采用 shrink-only baseline：历史债告警，新债失败。看门脚本是 workspace 依赖、文件大小、错误字符串、孤儿模块和依赖图文档。
- 快路径（[D-134](../../decisions.md)）：往 main 的 push 只改了没有任何门读的文件时，跳过编译、测试和 lint 那几步，运行照样以 `success` 结束（Release 的门要的就是它）。三个条件同时成立才走：是往 main 的 push；本 workflow 最近一次成功运行的提交是本次提交的祖先（被这次 push 取消的那次不算，所以叠在没检查过的产品改动上的文档提交照样全量）；两者之间只改了 `docs/`、`*.md`、`.github/workflows/release.yml`，或只有 `scripts/release/` 变了（这时 Linux 另跑读它的那一个测试，`asset_templates_match_the_packaging_scripts`）。读清单和文档的结构守卫每次都跑，它们只靠 runner 上现成的工具（缺的工具链 rustup 会按需补上），所以快路径上不装工具链、nsh 和 Cargo 缓存；页面导入守卫靠 `nsh check` 取文件图，跟产品门一起跳过。在干净的 runner 上实测：只改文档 59 秒出绿，只改打包脚本 1 分 45 秒。判定在 `scripts/internal/ci_scope.sh`，用例在同目录的 `test_ci_scope.py`；PR、手动触发和别的分支没有快路径。
- nsh 的桥构建在工作区的 `target/` 里（工具链动作设 `CARGO_TARGET_DIR`），桥的依赖随 rust-cache 一起存取，编过一次就不再编：Linux 运行器上这一步的构建从 374 秒降到 193 秒。工作区自己的 crate 每次照编，缓存不留它们。这个设置排在恢复缓存之前：rust-cache 的键算进了以 `CARGO` 开头的环境变量，键已存在就不会重写，挪动构建目录之后键得变一次，新快照才存得进去；键变化的那一轮每个任务都从冷的起。

## Updater 与发布

- 没有 updater endpoint，也没有签名私钥；不设自动更新器，也不生成 `latest.json`。
- 版本检查是 check-only（D-103）：域逻辑在 `ss-core::infra::release_check`，经匿名 GitHub 链路请求 `api.github.com` 的 `/releases/latest`，与产品版本（根 `Cargo.toml` `[package]` 的 `CARGO_PKG_VERSION`，由 `skillstar` 二进制启动时传入 GUI）做严格 `MAJOR.MINOR.PATCH` 比较。解析不了的 tag、草稿和预发布一律不当作可升级版本。比当前新时，记录里留下发布标题、说明摘录、发布时间，以及和本机系统对应的那一个安装包地址。结果持久化到 `state/app/release_check.json`；GUI 每小时评估一次、24 小时至多实际检查一次，共享 GitHub API 冷却（`state/skills/github_api_cooldown.json`，与技能更新检查同一份）期间跳过。设置 → 关于 可手动检查；有新版本时在版本卡下方给出升级说明，用系统浏览器打开本机对应的安装包，没有对应包时打开 Releases 页。安装包按文件名找（`release_asset_name`，清单是 `RELEASE_ASSETS`，与 `scripts/release/` 里的文件名模板由测试钉在一起）；安装由用户自己完成，应用不下载、不安装。
- `v*` tag 触发 `.github/workflows/release.yml`，只上传三个系统的安装包，不上传裸二进制（[D-133](../../decisions.md)）：macOS 的 Apple Silicon 与 Intel 各一个 `.dmg`、Windows x64 的 Inno Setup 安装器（`-setup.exe`）、Linux x64 的 `.deb` 与 `.rpm`（这条腿只有 CLI）。不发其它平台。
- 打包脚本在 `scripts/release/`，一个系统一个脚本，workflow 只是调用它们。安装包都不签名（仓库没有证书）。Windows 的 `skillstar.exe` 由根 `build.rs` 嵌入图标和版本信息，`windows-installer.ps1` 打包前核对；嵌入不了时 `build.rs` 只告警。
- 改过打包脚本或 workflow 先空跑再打 tag：在 main 上手动触发 Release（`publish` 不勾），安装包挂到那次 workflow run 上，不进 Release。产物保留 14 天。
- tag 打在空跑过的那个提交上时，Release 不再构建：`reuse-dry-run` 找同一提交上成功的手动运行，四份 `installers-*` 产物齐全、没过期，下载后按种类和版本核对，挂到草稿上，四条构建腿跳过。找不到可用的空跑（没空跑过、产物不全或过期、之后又推了提交）就照旧在 tag 上构建；`reuse-dry-run` 不为这个判红。逻辑在 [`scripts/release/reuse-dry-run.sh`](../../../scripts/release/reuse-dry-run.sh)，不带 `--upload` 可以在本机对一次真实的空跑试到核对为止；带 `--upload` 要有一个当靶子的草稿 Release（`gh release create <临时 tag> --draft`），用完删掉。
- GitHub `/releases/latest` 只看到已发布 release。draft 上传完成后由维护者人工发布；发布后客户端最迟 24 小时内（或手动检查时）发现新版本，但只提示，不自动下载。

发布前：

1. 产品版本改两处并保持一致：根 `Cargo.toml` 的 `[package] version` 和 `gui/nsh.json` 的 `version`（`prepare-release` 核对 tag 与这两处）。`gui/native/src/lib.rs` 的 `root_version_came_from_the_repository_root` 把这个版本号钉在断言里，一起改，否则测试红。
2. 动过 `scripts/release/` 或 release workflow 的，push 到 main 后先空跑一次（`workflow_dispatch`，不勾 `publish`），等四条腿的 `installers-*` 产物都在。空跑成不成看产物，不看绿勾：腿被跳过的空跑也是绿的（[release.yml](../../../.github/workflows/release.yml) 的 `Failure lessons` 第 11 条）。
3. 等 `ci.yml` 和 `windows-ci.yml` 在要打 tag 的提交上全绿。
4. 打 `vX.Y.Z` tag，打在第 2 步空跑过的那个提交上（Release 直接用空跑的安装包，几分钟；没有可用的空跑才等四条构建腿）。
5. 检查五个安装包（两个 `.dmg`、`-setup.exe`、`.deb`、`.rpm`）都在、版本对，再发布 draft。

## 验证

```bash
cargo check --workspace --locked
cargo test --workspace --locked
```
