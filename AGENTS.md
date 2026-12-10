# 和我讲中文

# SkillStar — Agent 项目规则

SkillStar 的界面在 `gui`（基于 **`nsh`** 应用框架），域逻辑在 Rust workspace，同一个 `skillstar` 二进制提供 GUI 与 CLI。

设计、实现和界面验证均以 `nsh` 应用为准（`nsh check gui` / `nsh test gui`）；验证前核对运行进程的可执行路径。GPUI 壳已随 D-110 删除。

本文件是 Agent 的唯一规则入口。项目树和依赖见 [docs/boundaries.md](./docs/boundaries.md)，运行架构见 [docs/architecture.md](./docs/architecture.md)，界面视觉与交互见 [docs/features/frontend/README.md](./docs/features/frontend/README.md)。同一事实只写在一个地方。

## 应用框架（nsh）

- **唯一 GUI 与应用框架是 `nsh`**（位于 `gui`，版本由根 `Cargo.toml` 的 `workspace.dependencies.nsh-core` 锁定）。本项目**不使用** React、Tauri、Electron 或已移除的 GPUI（D-110）。
- **三层架构与单向依赖**：
  1. **TSX 视图与状态层（`gui/App.tsx` + `src/`）**：采用 `nsh` 细粒度信号响应式模型（`signal` / `effect` / `<If>` / `<Each>`）构建页面与 `src/chrome/` 共用控件。
  2. **原生桥接层（`gui/native`，crate `ss-gui-bridge`）**：通过 `#[native_module]` 将 `crates/ss-*` 域 facade 暴露给 TSX；除纯同步判定外一律走 blocking 池。
  3. **原生宿主层（`gui/host`，crate `ss-gui-host`）**：桌面 AppView 宿主，macOS AppKit 与 Windows Win32 各一份（`host/build.rs` 监听 `App.tsx`、`src/`、`native/` 变更并在构建时执行 `nsh build` 内嵌产物），由仓库根 `src/main.rs`（package `ss-bin`，产出二进制 `skillstar`）调用 `ss_gui_host::run` 启动。关闭主窗口只隐藏窗口，进程和后台唤醒继续（D-115）。
- **`nsh` 关键开发纪律**：
  - **组件体只执行一次**：`nsh` 无虚拟 DOM 重渲染；严禁在组件函数顶层解构响应式 `props` 或写 `const x = sig()` 做一次性求值，所有信号与动态 `props` 必须放在 **JSX 表达式**或**访问器函数 `() => ...`** 内读取。
  - **Keep-alive 与页面隔离**：`Shell` 对页面单次挂载并按 `display` 切换保活；`src/pages/*` 之间禁止互相 import，跨页跳转与数据失效通知统一走 `src/shell/events.ts`。
  - **主题与零帧交互**：色彩一律经 `paletteToken()` 读取 `gui/theme.json`（`current` 深色 / `paper` 浅色双主题），常规悬停走 `hoverStyle` / `activeStyle` 即时换色，不做颜色弹簧过渡。

## 修改前先确定唯一文档落点

- 目录、crate、所有权或依赖方向：先更新 `docs/boundaries.md`。运行拓扑、数据所有权或技术选择同时更新 `docs/architecture.md`。
- 功能行为或 UX：先更新对应的 `docs/features/<域>/README.md`。
- 长期架构选择：`docs/decisions.md`。
- 根因不直观、可能复发的故障：`docs/errors.md`。
- 用户安装、能力或 CLI 用法：`README.md`。
- 文档与代码同一变更序列完成。

可枚举清单和计数以代码注册表及其测试为准。文档写规则并链接代码。

## 架构红线

- GUI 经 nsh 桥 crate（`gui/native`）调用域 facade。展示层不直接读业务文件或业务网络；除纯判定外的调用一律走 blocking 池。
- 进程分派只放仓库根 `src/main.rs`（package `ss-bin`，产出二进制 `skillstar`）。市场快照接线和频道周期唤醒放 `ss-app`；共享频道远程编排在 `ss-channels`，账号、OAuth 与额度在 `ss-accounts`，本机项目技能 MCP 在 `ss-mcp`，其余域逻辑进入对应 `crates/ss-*`。GUI 宿主在 `gui/host`（`ss-gui-host`）。
- MCP serve（`ss_mcp::serve`）在 askpass 和市场快照初始化之前返回，且不调用 `ss_app::bootstrap::prepare_process`。
- 跨域 use case 进入 `ss-app`。域 crate 不靠反向依赖完成编排。
- 远程 HTTP 走 `ss_core::infra::http_client::probe_http_client`，并遵守用户代理配置。
- 新功能先成为既有内聚 crate 的私有 module 和窄 facade。只有独立变更节奏、依赖集合或 deletion test 证明有收益时才新增 crate。
- 新逻辑放进该 crate 已有的私有 module，不堆进杂项公共出口。
- 页面私有组件默认留在页面目录。第二个页面要复用、且能独立命名时，才抽到 `src/chrome/`。目录以 boundaries 的「GUI 壳（nsh）」为准。
- **额度（usage）展示只复用统一进度条**。一个额度窗口由三要素组成：递减进度条（填充 = 剩余率，在最底层，不论匀速线落在哪都不断开）、匀速进度线（叠在条上的一条 `fg` 竖线，上下各探出条 2px，不切条；位置 = 剩余时间 ÷ 窗口时长，随时间左移，重置后回到右端重新走、不钉在左端）、倒计时牌（条内的小圆角矩形，叠在匀速线之上；重置类窗口读倒计时，到期类窗口读上游给的到期日）。三件都是 [`gui/src/chrome/meter.tsx`](./gui/src/chrome/meter.tsx) 里互相独立的层（`Meter` / `MeterLine` / `MeterBadge`），互不认识，层级按挂载先后 条 → 线 → 牌；账号页经 [`usageMeter.tsx`](./gui/src/pages/accounts/usageMeter.tsx) 的 `WindowMeter` 组合，卡片、列表与托盘额度下拉窗共用这一枚。不在页面里另画进度条，不加落法变体。紧凑读数（紧凑视图卡片、下拉窗备选行的圆点胶囊）是文字读数、不是进度条，不换成整条。
- **拖动调序全应用只有一种**：凡是能拖着调序的地方都是账号页那一套抓握拖动（抓握光标、六点手柄贴左缘悬浮且不占位、悬停淡入、被拖的行浮起跟手、越过的行让位、弹簧落位），不另配上移 / 下移按钮，不做另一种手感。手柄、浮起、弹簧与几何只取 `gui/src/chrome/` 的 [`dragGrip.tsx`](./gui/src/chrome/dragGrip.tsx) 与 [`dragOrder.ts`](./gui/src/chrome/dragOrder.ts)，一维列表直接用 [`listDrag.ts`](./gui/src/chrome/listDrag.ts) 的 `createListDrag`。约定见[界面](./docs/features/frontend/README.md#拖动排序)。
- **新 agent 的额度只补域层解析**（`ss-accounts` 的 `usage::fetch`）：窗口要带 `resets_at`，上游给了起点就带 `starts_at`，匀速线与倒计时才画得出来；没带 `resets_at` 的窗口只有一条光杆进度条。解析器按真实返回写并用 fixture 钉住，不靠猜字段路径；fixture 由真实返回脱敏原样落盘，不手抄。**额度的时间只认接口返回**：到期作废、不会重来的额度窗口标 `expiring`（哪家标由它的解析器按上游语义定，如 Kiro 奖励额度与试用期），到期时刻照抄上游字段，不按兑换时刻加固定天数推算；界面上它的牌是到期日（时钟图标），到期后写「已过期」、匀速线不重新走。契约见 [Usage](./docs/features/usage/README.md)，画法见[界面](./docs/features/frontend/README.md)。

## 安全与实现约束

- 新 Rust 依赖用 `cargo add`。workspace 版本归一化在根 `Cargo.toml`。
- 单个源文件不超过约 1000 行；接近 800 行时按职责拆开。
- 测试不写真实 `$HOME`。tool-sync 测试把 `SKILLSTAR_TOOL_SYNC_HOME` 设到临时目录。
- 数据目录经 `ss-core` 解析。`SKILLSTAR_DATA_DIR`、`SKILLSTAR_HUB_DIR` 等覆盖继续生效。
- `target/` 和 `.codegraph/` 不是项目结构，也不进提交。
- **生产代码不 panic、不静默丢弃失败**：`.unwrap()` / `.expect()` / `panic!()` / `unreachable!()` 不出现在测试之外，`let _ = <可失败调用>` 同样；可丢的失败写 `.ok();` 加理由或记日志。每个 `unsafe` 块上方写 `// SAFETY:`，每个 `#[allow]` 带 `reason`。由根 `Cargo.toml` 的 `[workspace.lints.clippy]` 强制（[D-132](./docs/decisions.md)）；测试的放行写在放行它的位置（`clippy.toml`、crate 根、`tests/` 文件顶部）。
- **平台门后面的代码，在 Linux 视图下过一遍 clippy**。`not(target_os = "macos")` 的放行、只有别的系统才用到的 import，本机（macOS）的 clippy 看不见，而跑 clippy 的只有 Linux CI。动过这类代码或 clippy 基线，先按 [errors.md](./docs/errors.md) 的镜像配方在本地跑一次，别拿 CI 一轮一轮试。

## 常用验证

```bash
nsh check gui
nsh test gui
cargo check --workspace --locked
cargo test --workspace --locked
```

按风险先跑最小相关测试，再跑上面的完整门槛。完整门禁清单以 `.github/workflows/ci.yml` 为准。结构改动再跑：

```bash
bash scripts/internal/check_workspace_deps.sh
bash scripts/internal/check_file_size.sh
bash scripts/internal/check_error_strings.sh
bash scripts/internal/check_dep_graph_doc.sh
```

首次 clone 先装 git hooks，见 [README](./README.md#git-hooks)。修改 workflow 前先读文件顶部的 `Failure lessons`。依赖变化只更新 `Cargo.lock`。

## 发布

- **Release 只发可安装的安装包，不发裸二进制**，只发 Windows、macOS、Linux 三个系统（[D-133](./docs/decisions.md)）：macOS 的 Apple Silicon / Intel 各一个 `.dmg`、Windows x64 的 Inno Setup 安装器、Linux x64 的 `.deb` 与 `.rpm`。不加别的平台，也不把 `skillstar` 可执行文件挂上去。安装包都不签名。
- 打包脚本在 `scripts/release/`，一个系统一个脚本，本机也能手跑；打包逻辑写进脚本，不堆在 workflow 里。
- **只改文档、发布脚本或 release workflow 的提交，CI 走快路径**（[D-134](./docs/decisions.md)）：跳过编译、测试和 lint，一分钟左右出绿，打 tag 不必再等近一小时；读这些文件的守卫照跑。别的改动、PR 和手动触发都是全量。
- **资产名改两处**：脚本里的文件名模板，和 [`release_check.rs`](./crates/ss-core/src/infra/release_check.rs) 的 `RELEASE_ASSETS`（「关于」页的升级卡片按它找本机的安装包）。测试 `asset_templates_match_the_packaging_scripts` 两边不一致就红。
- 发版（细则以 [release.yml](./.github/workflows/release.yml) 顶部的 `Failure lessons` 为准，步骤见 [Platform](./docs/features/platform/README.md#updater-与发布)）：
  1. 版本号改两处：根 `Cargo.toml` 的 `[package].version`、`gui/nsh.json` 的 `version`；`gui/native/src/lib.rs` 里 `root_version_came_from_the_repository_root` 钉着它的字面量，一起改（`Cargo.lock` 用 `cargo metadata --offline` 刷新）。push main。
  2. 动过 `scripts/release/` 或 release workflow 的，先在 main 上手动触发 Release 空跑（`publish` 不勾），等三端安装包都出来。
  3. `ci.yml` 和 `windows-ci.yml` 在要打 tag 的提交上全绿后，再推 `vX.Y.Z` tag。tag 打在空跑过的那个提交上时，Release 直接用空跑的安装包，不再构建（[D-134](./docs/decisions.md)）；之后又推了提交，就重新空跑再打 tag。
  4. Release 先是 draft：五个安装包都在、版本对，再发布。

## 文档索引

| 文档 | 唯一职责 |
| --- | --- |
| [README.md](./README.md) | 面向用户的产品、安装、使用和 CLI |
| [docs/boundaries.md](./docs/boundaries.md) | 项目树、目录所有权、依赖方向和接缝 |
| [docs/architecture.md](./docs/architecture.md) | 运行拓扑、数据所有权、不变量与技术选择 |
| [docs/decisions.md](./docs/decisions.md) | 长期架构决策及其后果 |
| [docs/errors.md](./docs/errors.md) | 可复发故障、根因和自检 |
| [docs/features/](./docs/features/) | 随实现变化的行为、契约和 UX |
| [docs/storage-layout.md](./docs/storage-layout.md) | `~/.skillstar` 存储分类、默认位置与迁移（[D-087](./docs/decisions.md)） |

功能入口：

- [Agents](./docs/features/agents/README.md)
- [界面](./docs/features/frontend/README.md)
- [Skills](./docs/features/skills/README.md)
- [Marketplace](./docs/features/marketplace/README.md)
- [MCP](./docs/features/mcp/README.md)
- [MCP 路由与调用监控](./docs/features/mcp-router/README.md)
- [Project skills MCP](./docs/features/project-skills-mcp/README.md)
- [Accounts](./docs/features/accounts/README.md)
- [Usage](./docs/features/usage/README.md)
- [Team](./docs/features/team/README.md)
- [Platform](./docs/features/platform/README.md)

## Agent skills

### Issue tracker

Issues 和 PRD 在本仓库 GitHub Issues，用 `gh` 操作。见 `docs/agents/issue-tracker.md`。

### Triage labels

五个标签：needs-triage / needs-info / ready-for-agent / ready-for-human / wontfix。见 `docs/agents/triage-labels.md`。

### Domain docs

领域词汇在根目录 `CONTEXT.md`。架构决策在 `docs/decisions.md`。见 `docs/agents/domain.md`。

## 提交规范

英文 Conventional Commits：`type(scope): description`。常用 type：`feat`、`fix`、`docs`、`refactor`、`test`、`chore`。
