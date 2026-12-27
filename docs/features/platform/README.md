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
- 加速源不碰安装包：版本检查照旧直连 GitHub，应用内升级的安装包也由应用直接从 GitHub 下载，GitHub 族 URL 改写不作用于它；也不再生成 `latest.json`。见 [Updater 与发布](#updater-与发布)。

## 窗口、Tray 与后台运行

- 「设置 → 常规 → 后台运行」默认关闭。关闭主窗时按退出流程处理。打开此偏好后，关闭主窗藏到后台、保留后台任务：macOS 隐藏整个应用（系统把键盘交还给用户原来的应用）并把 Dock 图标收走——隐藏本身不动 Dock 图标，图标是另切到 `Accessory` 才没的，此后不占 Dock、`⌘Tab` 不列——其他桌面平台最小化窗口。主窗回到屏上时 Dock 图标一并回来：再次启动、托盘菜单的「显示 SkillStar」、额度窗里跳进工作台、带任务的退出确认都先放回图标再激活；用 ⌘H 手动隐藏不收图标，点 Dock 图标即可取消隐藏。应用藏着时呼出额度窗只弹额度窗、不带回主窗：应用级隐藏之后，把本应用的任何窗口置前都会被系统取消隐藏、带回隐藏时在屏的窗口，所以置前额度窗之前先把主窗摘出带回名单，额度窗收起后再把应用藏回去；用 ⌘H 手动隐藏应用后呼出额度窗同理（[errors.md](../../errors.md)）。再次启动同一数据目录下的应用可唤醒主窗。
- 退出应用前若仍有可取消的后台任务，主窗会要求确认。关闭主窗和菜单中的退出命令共用这项检查。明确选择退出时不受后台运行开关影响。
- 右键点击托盘图标可以显示主窗、打开账号工作台、刷新所有智能体的账号配额或退出 SkillStar。菜单跟随界面语言，没有账号时禁用刷新。关闭额度入口后，Windows 与此刻没有 Dock 图标的 macOS 保留图标与显示主窗、退出两个命令（左键直接显示主窗）；macOS 没有 Dock 图标有两种情形：关掉了 Dock 图标开关，或开着后台运行、主窗收在后台，后一种在主窗回到屏上、图标放回时再撤掉菜单栏图标。若也撤掉图标，桌面上就没有任何打开主窗或退出的入口。
- 「设置 → 常规」可切换托盘额度入口，默认开启。点击 macOS 菜单栏或 Windows 托盘图标、按 Alt+Shift+Q 可切换独立额度窗。点窗外或按 Esc 收起，自动刷新菜单展开时第一次 Esc 先收起菜单。macOS 后台唤起只把额度窗置前：保留当前应用的键盘焦点，也不带回主窗，见[额度下拉窗](../accounts/README.md#全局额度下拉窗状态栏--托盘)。如果系统快捷键已被占用或无法注册，应用记录原因，启动时不弹出警告。托盘和应用内快捷键仍可使用。分享长截图时保留当前分组的展开状态，强制脱敏，省略工具栏和通知，仅在用户触发后写入剪贴板。
- 应用内组合键见[界面](../frontend/README.md#壳)。
- 主窗标题栏和窗口控件由 [nsh 壳窗口入口](../../../gui/nsh/ext/skillstar-native/src/shell/windows.rs) 配置。
- Dock 图标：在 `SkillStar.app` 里沿用包里的 ICNS。不在应用包里运行时（`./dev.sh`、`cargo run` 起的裸可执行文件），把同一张品牌图设为应用图标（[app_icon.rs](../../../gui/nsh/ext/skillstar-native/src/app_icon.rs)），Dock 里不再是通用的 exec 图标。设的时机在激活策略定下之后：裸进程一上来不进 Dock，策略切到 `Regular` 的那一刻 Dock 才建图标格，新建的格子不取之前设的图。启动时这一刀是 nsh 的 `run_app` 落下的，所以入口把设图标排到主队列上，等事件循环转起第一圈再设；Dock 之后每次重建图标格（切回 `Regular`：主窗从后台带回、运行时打开「Dock 图标」开关）后当场再设一次，否则又是 exec 图。名字仍是可执行文件名 `skillstar`。
- 「设置 → 常规 → Dock 图标」只在 macOS 出现，默认开启。关掉后 SkillStar 始终不进 Dock 与 ⌘Tab（主窗口打开时也不进），只在菜单栏留图标，当场生效，重启后保持（`gui_prefs.json` 的 `dock_icon`，缺键按开启读）。开着时主窗在屏上才进 Dock：后台运行把主窗收起后切到 `Accessory`，收起状态是 `desktopWiring.ts` 的 `dockStowed`，经 `Platform.applyDockPolicy` 交给 [shell/background.rs](../../../gui/nsh/ext/skillstar-native/src/shell/background.rs)；带回主窗的入口（`desktopWiring.ts` 的 `revealMain`、带任务的退出确认、主窗被激活）统一先放回；系统的「显示全部」取消了隐藏却没有激活时，图标等到点进主窗才放回，其间菜单栏图标照留。开关切的是激活策略：启动时就按已存的偏好定下，Dock 里不会先闪一下图标；启动仍然打开主窗口，之后从菜单栏图标的右键菜单「显示 SkillStar」或再次启动应用找回它。
- GUI 进程存活期间通过 `ss-app` 运行四路周期唤醒——频道到期自动升级（`channel_wake`）、通用技能自动更新（`skill_wake`，是否开启由 Settings 的「技能更新」偏好决定）、应用版本检查（`release_check_wake`，启动 5 秒后查一次，运行期间每小时查一次，每 5 分钟醒一次看是否到点，每次都接着下载或续传已发现的更新，见 [Updater 与发布](#updater-与发布)）和账号自动签到（`checkin_wake`，每 60 秒问一次账号域，只有打开了自动签到、且上一份答案已过期的账号才会被问；见 [Accounts](../accounts/README.md#签到每日签到)）。
- 模态窗口拦截底层工作区的输入，关闭后保留原页面。

## CI

- `.github/workflows/ci.yml` 在 Linux 和 macOS 运行 `cargo test --workspace --locked`。Linux 额外运行结构棘轮和 cargo-deny。
- `.github/workflows/windows-ci.yml` 运行同一套 workspace Rust 测试，包含 `skillstar`。
- 只有 `Cargo.lock`。不要恢复 `bun.lock` 或 `package-lock.json`。
- workflow 顶部 `Failure lessons` 记录真实路径沙箱与构建教训。修改 workflow 前先阅读。
- 结构棘轮采用 shrink-only baseline：历史债告警，新债失败。看门脚本是 workspace 依赖、文件大小、错误字符串、孤儿模块和依赖图文档。
- 快路径（[D-134](../../decisions.md)）：往 main 的 push 只改了没有任何门读的文件时，跳过编译、测试和 lint 那几步，运行照样以 `success` 结束（Release 的门要的就是它）。三个条件同时成立才走：是往 main 的 push；本 workflow 最近一次成功运行的提交是本次提交的祖先（被这次 push 取消的那次不算，所以叠在没检查过的产品改动上的文档提交照样全量）；两者之间只改了 `docs/`、`*.md`、`.github/workflows/release.yml`，或只有 `scripts/release/` 变了（这时 Linux 另跑读它的那一个测试，`asset_templates_match_the_packaging_scripts`）。读清单和文档的结构守卫每次都跑，它们只靠 runner 上现成的工具（缺的工具链 rustup 会按需补上），所以快路径跳过完整工具链安装和 Cargo 缓存恢复。判定在 `scripts/internal/ci_scope.sh`，用例在同目录的 `test_ci_scope.py`；PR、手动触发和别的分支没有快路径。
- nsh 界面无头测试随 workspace 执行。单独验证界面可运行 `cargo test -p ss-gui-nsh --locked`。

## Updater 与发布

- 没有 updater endpoint，也没有签名私钥，不生成 `latest.json`。应用内升级以 GitHub Release 的资产为准：完整性靠 Release 给每个资产登记的大小与 SHA-256 摘要核对，不另设清单（[D-138](../../decisions.md)）。
- 版本检查沿用 check-only 的那一半（D-103）：域逻辑在 `ss-core::infra::release_check`，经匿名 GitHub 链路请求 `api.github.com` 的 `/releases/latest`，与产品版本（根 `Cargo.toml` `[package]` 的 `CARGO_PKG_VERSION`，由 `skillstar` 二进制启动时传入 GUI）做严格 `MAJOR.MINOR.PATCH` 比较。解析不了的 tag、草稿和预发布一律不当作可升级版本。比当前新时，记录里留下发布标题、说明摘录、发布时间，以及和本机系统对应的那一个安装包的地址、字节数和 SHA-256 摘要（GitHub 资产的 `size` 与 `digest`；`digest` 只在是 `sha256:` 加 64 位十六进制时保留，否则留空、只按字节数核对）。结果持久化到 `state/app/release_check.json`，每写一次盘就通知一次（`release_check::subscribe`），开着的关于页跟着重读，不用重进页面；手动检查进行中时不碰。检查的节奏（[D-140](../../decisions.md#d-140版本检查每次启动都查运行期间每小时查)）：每次启动 5 秒后查一次，只被两件事挡住——匿名额度的冷却，和上一份答案不到 1 分钟（更新器装完立刻重启、崩溃循环）；运行期间每小时查一次，失败后 10 分钟再试，匿名额度花光时等它恢复再查（下一条），后台每 5 分钟评估一次是否到点。手动检查不受这条节奏限制。安装包按文件名找（`release_asset_name`，清单是 `RELEASE_ASSETS`，与 `scripts/release/` 里的文件名模板由测试钉在一起）。
- 版本检查和技能更新检查共用本机出口 IP 的匿名 GitHub 额度（每小时 60 次，规则见 [架构](../../architecture.md#网络)）。额度花光时版本检查回 `RateLimited`：不覆盖上一份记录（它可能还在供着下载），关于页的胶囊写「稍后自动重试」，下面一行写几点恢复，到点后台自动再查。只有应答自己说是限额（`x-ratelimit-remaining: 0`、429、带 `Retry-After` 或正文写明 rate limit 的 403）才算额度花光，冷却到 GitHub 给的 `reset` 为止，不是固定一小时；别的 403 是普通的检查失败，原因里带 GitHub 自己的说明。
- 应用内升级（[D-138](../../decisions.md)）：检查到本机能装的新版本后，安装包在后台静默下载，不打开浏览器。域逻辑在 `ss-core::infra::release_update`：周期唤醒和手动检查之后都问一次「有没有下好的更新」，没有就从 GitHub 下载安装包（跟随 302 到 release-assets），支持断点续传（`Range`），下完按记录里的字节数和摘要核对，不过就整包重来。安装包落在 `cache/app-updates/`，记录落在 `state/app/release_update.json`；重启后读到已下好的包，不再下载。一次失败后按 1 小时起、逐次翻倍、上限 24 小时的退避再试，关于页的「重试下载」和手动检查不等退避。新版本不再可装（检查说已是最新、没有本机的包）时，暂存的包和记录一并清掉。能这样升级的只有从 `.app` 里运行的 macOS（Gatekeeper 的转置副本不算）和 Windows；裸可执行文件（`./dev.sh`、`cargo run`）和 Linux 没有可以替换的安装，关于页照旧给打开发布页的链接。用户的代理配置（`proxy.json`）对下载照常生效。
- 安装由用户点「安装并重启」触发（关于页的按钮，或下载完成那次提示条上的同一个动作），不自动安装：域层先复核暂存的安装包（字节数和摘要），再把它展开到正在运行的那份旁边核对——macOS 挂载镜像，读 `SkillStar.app` 的版本号与记录比对，再 `codesign --verify --strict --deep`；Windows 直接运行 Inno Setup 安装器。然后启动一个脱离应用的脚本并退出，脚本等这个进程退出后再换包、拉起新版本：macOS 把旧的 `.app` 挪开、把新的挪进原位、删掉旧的再 `open`；Windows 静默运行安装器（`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`）后再启动。脚本、日志和挂载点在 `runtime/app-update/<pid>/`。退出之后换包失败时，脚本把原来的应用拉回来，并把原因写进 `runtime/app-update/<pid>/install-failed`：下次启动的提示条说明原因，安装包还在，可以重试。
- `v*` tag 触发 `.github/workflows/release.yml`，只上传三个系统的安装包，不上传裸二进制（[D-133](../../decisions.md)）：macOS 的 Apple Silicon 与 Intel 各一个 `.dmg`、Windows x64 的 Inno Setup 安装器（`-setup.exe`）、Linux x64 的 `.deb` 与 `.rpm`（这条腿只有 CLI）。不发其它平台。
- 打包脚本在 `scripts/release/`，一个系统一个脚本，workflow 只是调用它们。安装包都不签名（仓库没有证书）。macOS 应用包从品牌目录的 `skillstar.png` 生成 ICNS，Windows 安装器和程序共用同目录的 `skillstar.ico`。Windows 的 `skillstar.exe` 由根 `build.rs` 嵌入图标和版本信息，`windows-installer.ps1` 打包前核对；嵌入不了时 `build.rs` 只告警。
- 改过打包脚本或 workflow 先空跑再打 tag：在 main 上手动触发 Release（`publish` 不勾），安装包挂到那次 workflow run 上，不进 Release。产物保留 14 天。
- tag 打在空跑过的那个提交上时，Release 不再构建：`reuse-dry-run` 找同一提交上成功的手动运行，四份 `installers-*` 产物齐全、没过期，下载后按种类和版本核对，挂到草稿上，四条构建腿跳过。找不到可用的空跑（没空跑过、产物不全或过期、之后又推了提交）就照旧在 tag 上构建；`reuse-dry-run` 不为这个判红。逻辑在 [`scripts/release/reuse-dry-run.sh`](../../../scripts/release/reuse-dry-run.sh)，不带 `--upload` 可以在本机对一次真实的空跑试到核对为止；带 `--upload` 要有一个当靶子的草稿 Release（`gh release create <临时 tag> --draft`），用完删掉。
- GitHub `/releases/latest` 只看到已发布 release。draft 上传完成后由维护者人工发布；发布后客户端最迟一小时（下次启动时更快，或手动检查时）发现新版本，随后在后台下载安装包，下载完在提示条上给「安装并重启」。安装始终等用户点了才做。

发布前：

1. 产品版本只改根 `Cargo.toml` 的 `[package].version`，用 `cargo metadata --offline` 同步 `Cargo.lock`。`prepare-release` 将 tag 与根版本核对。
2. 动过 `scripts/release/` 或 release workflow 的，push 到 main 后先空跑一次（`workflow_dispatch`，不勾 `publish`），等四条腿的 `installers-*` 产物都在。空跑成不成看产物，不看绿勾：腿被跳过的空跑也是绿的（[release.yml](../../../.github/workflows/release.yml) 的 `Failure lessons` 第 11 条）。
3. 等 `ci.yml` 和 `windows-ci.yml` 在要打 tag 的提交上全绿。
4. 打 `vX.Y.Z` tag，打在第 2 步空跑过的那个提交上（Release 直接用空跑的安装包，几分钟；没有可用的空跑才等四条构建腿）。
5. 检查五个安装包（两个 `.dmg`、`-setup.exe`、`.deb`、`.rpm`）都在、版本对，再发布 draft。

## 验证

```bash
cargo check --workspace --locked
cargo test --workspace --locked
```
