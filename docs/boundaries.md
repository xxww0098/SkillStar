# SkillStar 项目边界

状态：active

本文件是项目树、目录所有权、依赖方向与跨层接缝的单一事实来源。运行时数据流和技术选择见 [architecture.md](./architecture.md)。

## 项目树

```text
SkillStar/
├── src/main.rs                  # package ss-bin（产出二进制 skillstar）：MCP、askpass、CLI、GUI（委派 nsh 壳 ss-gui-nsh）
├── .cargo/config.toml           # 无 rustflags（Apple link flag 会破坏 panic 展开，见 errors.md 2026-11-15）
├── .claude/                     # 项目级 Claude 配置与本地 skill 入口
├── .github/workflows/           # 跨平台 CI 与发布
├── crates/
│   ├── ss-core/          # 共享契约、配置与基础设施
│   ├── ss-git/           # Git transport/ops/tree/history 叶子
│   ├── ss-accounts/      # 账号能力：OAuth 登录/令牌、额度抓取、签到、加密存储、切号写回与对账（唯一对 UI 的 facade）
│   ├── ss-marketplace/   # 本地技能市场快照与 FTS
│   ├── ss-skills/        # 技能生命周期、频道所有权注册表（channel_registry）、项目部署与 Agent profile
│   ├── ss-channels/      # 组织私有共享频道：GitHub REST、发布、订阅、升级、回滚与 marketplace 导出
│   ├── ss-mcp/           # 本机项目技能 MCP stdio 服务（rmcp）与 CLI 批准入口
│   ├── ss-mcp-hub/       # 外部 MCP Server 无损管理、内置商店、客户端配置同步、环回路由器与调用监控
│   └── ss-app/           # 跨域 use case、CLI 解析、进程启动与周期唤醒
├── gui/nsh/                    # 产品界面：TSX UI DSL 薄宿主（crate ss-gui-nsh，D-145）
│   ├── nsh.json                # nsh 应用描述：dependencies.ss-gui-nshm、theme；.nsh/ 与 gen/ 为生成物，不进提交
│   ├── App.tsx                 # TSX 根入口（双窗口 main + quota-popover）
│   ├── host/                   # 薄桌面宿主：AppSource::Bundle 内嵌 gen/bundle.js 并注册 nsh_base + skillstar-native
│   ├── src/                    # TSX 壳、服务、跨页 chrome/ 与纯 TSX 页面（pages/projects/）
│   └── ext/skillstar-native/   # Rust nshm 扩展 crate ss-gui-nshm（lib skillstar_native）
├── docs/                        # 架构边界、关键决策与领域功能活文档
│   └── tech-docs/               # 技术文档（入口与文档引用树：docs/tech-docs/readme.md）
├── scripts/release/             # 三平台安装包的打包脚本（macOS .dmg、Windows Inno Setup、Linux deb/rpm）和把空跑产物挂到 Release 上的脚本；release.yml 调用，本机也能手跑
├── scripts/internal/            # CI 棘轮、一致性检查和 CI 快路径的判定
└── Cargo.toml / Cargo.lock / deny.toml
                                  # 根 Cargo.toml 同时是 workspace 与 package ss-bin（二进制 skillstar）；唯一 lockfile、cargo-deny 配置
```

GUI 栈是 Native Shell（nsh）的 TSX UI DSL + Rust `nshm` 扩展范式（`gui/nsh` 薄宿主 `ss-gui-nsh` + `gui/nsh/ext/skillstar-native` 扩展 `ss-gui-nshm`，[D-145](./decisions.md#d-145桌面界面升级为-nsh-首推的-tsx-ui-dsl--rust-nshm-扩展范式)）：`nsh-core`、`nsh-base`、`nsh-engine`、`nsh-testing` 与各平台的 `nsh-platform-*` 都在根 `[workspace.dependencies]`，版本钉在项目所用的 `nsh` CLI 版本上，升级 CLI 时一起升。阅读器通过 `nsh-base` 的 `highlight` 特性为 Markdown 代码块着色。`nsh-engine` 只开 `js-core`、`nsh-testing` 关闭默认特性，避免拉入未发布依赖与 `rsa`。仓库不携带任何 vendored crate。CI 与发布经同一 [工具链安装动作](../.github/actions/setup-toolchain/action.yml) 从根 manifest 校验 Rust 与 `nsh` 版本。

## Workspace crate 所有权

| Crate | 拥有 | 不拥有 |
| --- | --- | --- |
| `ss-core` | 路径、文件操作原语（不含技能部署语义）、旧数据根迁移、共享错误和配置、HTTP client（`probe_http_client` / `probe_http_client_no_redirect`）、翻译引擎与缓存、共享 `Skill` 契约 | 任一产品域的业务流程；SQLite 连接池（`db_pool` 已删除） |
| `ss-git` | Git 子进程 transport（认证材料、代理、取消、进度、脱敏）、临时目录浅克隆与 ref/folder tree-hash 等操作级 Git 辅助、repo history | 依赖 content/lock/channels 的 GitHub 仓库管理（`gh_manager` 留在 `ss-skills::git`） |
| `ss-accounts` | 账号列表与在役身份通过 `list_with_live` 同时提供。账号工作台全能力：`Account` 记录与 AES-256-GCM 加密存储、OAuth 登录与令牌刷新（`pub(crate) mod oauth`）、每家 agent 额度抓取与快照模型（`pub(crate) mod usage`）、每日签到（`checkin`，按账号显式开启）、花掉一张重置卡（`reset_card`，用户确认后才发，首批 Codex 与 ZCode；签到、花卡与刷新共用的令牌换新在 `live_tokens`）、切号写回（`switch`，含切换后用户点了才做的一键重启客户端 `switch::client_restart`）、客户端实况对账（`reconcile`）、账号的凭据种类（`credential`：OAuth 令牌或 API key，记在账号记录上，[D-136](./decisions.md#d-136账号的凭据种类记在账号记录上)）与第三方凭据池的只读导入（`pool`：CLIProxyAPI 的 auth-dir、sub2api 的导出文件，[D-143](./decisions.md#d-143账号可以从第三方凭据池只读导入cli-proxyapi-sub2api)）；唯一对 UI 暴露的 facade（只出 `AccountView`，以及凭据池清单里不带令牌的 `PoolCandidate`，凭据不出 crate） | Agent 注册表定义（以 `ss-skills` id 字符串传递）、共享频道/GitHub 身份、UI 布局 |
| `ss-marketplace` | SQLite 快照（`rusqlite` 短连接/WAL）、FTS、技能市场远程拉取与公开仓库安装前安全审计 | 技能安装实现（仅保留历史表迁移兼容） |
| `ss-skills` | skills CLI 语义安装核心（[D-081](./decisions.md#d-081技能安装锁与更新整体同步-vercel-labsskills删除自研管线)：`skill_lock` 锁、`fetch` 临时浅克隆、`installer` canonical 复制、同名异源 `<name>-<owner>` 自动并存与同源折叠、`materialize` 名字换算（含非 ASCII 回退）/受限复制/暂存交换原语（[D-094](./decisions.md#d-094技能物化统一为校验暂存交换原语部署所有权由链接目标或部署标记证明)）、`update` 按来源分组拉取与自动迁移运行期依赖目录的覆盖式重装/后台自动更新用例、`update_check` 上游 tree SHA 检测与同仓新增技能扫描（`update_api` 支持 ETag 条件请求缓存、限流冷却、有界并发）、`library` 统一技能管理树（`data/skills/library.json`）、`backup` 滚动备份与恢复（`data/skills/backups/`）、`runtime_ignore` 统一运行期依赖产物排除与携带、`install_baseline` 安装内容基线、`repo_favorites` 本机仓库收藏、`installed_skill` 读侧）、bundle、本地创作、`GitSkillFacade`、GitHub 仓库管理（`git::gh_manager` 编排 + `git::gh_rest` 发布 REST）、项目 manifest 与副本维护（`projects`）、deployment（`deployment::ownership` 与 `deployment::shared_coord` 是部署所有权、全局/单 Agent Link/Copy 模式、`CopyModified` 回流/备份覆盖、`~/.agents/skills` 引用计数协调与 Windows junction 防护的唯一实现）；SKILL.md frontmatter 解析、name 回写与诊断（`validation`）、安装门禁、`update_api`；`skill_mutation` 变更门禁接缝与 `channel_registry`；Agent spec/registry/custom profile 与部署模式偏好存储（`agents`）；GitHub App 认证（`github_auth`）；本机团队智能（`team`）；单域部署/链接用例（`workflows`）；存储健康检查与修复（`health`） | Marketplace 搜索、Usage、共享频道远程编排（在 `ss-channels`） |
| `ss-channels` | 组织私有共享频道全编排：GitHub 频道创建（`SharedChannelFacade`）与已有仓库注册（`ExistingChannelRegistrationFacade`）、不可变 Release 预览与发布（`ChannelPublicationFacade`）、成员与邀请（`ChannelMembershipFacade`）、订阅安装与受保护自动/手动升级（`ChannelSubscriptionFacade` / `ChannelSubscriptionUpdater`）、单 Skill 历史回滚、移除转本地副本（`ChannelRemovedSkillHandler`），以及纯本地只读 marketplace 导出（私有模块 `plugin_market_format`，[D-104](./decisions.md#d-104claude-code-插件市场格式收回-ss-skills-私有模块)）；通过 `ss-skills::channel_registry`（并重导出）与 `ss-skills::materialize` 操作本地存储 | 通用技能安装锁/变更策略默认实现（留在 `ss-skills::channel_registry`）、GUI 定时唤醒（`ss-app::channel_wake`）或独立用户 ACL |
| `ss-mcp` | 本机项目技能 MCP stdio 服务（`serve` / `serve_with` / `is_mcp_serve` / `is_mcp_invocation`，独占 `rmcp`）、Grok `2025-11-25` 兼容网关、form elicitation 确认、计划生成/批准/回执（`plan` / `approval` / `apply` / `inspect` / `ranker` / `recommend`），以及 CLI `mcp approve` 执行入口（`run_approve`） | 市场快照初始化、跨域 CLI 分派（仅在 `ss-app` 提供 `mcp` 子命令壳）、外部 MCP 客户端管理与内置商店（在 `ss-mcp-hub`） |
| `ss-mcp-hub` | 外部 MCP Server 全生命周期管理（`data/mcp/library.json`、`runtime/locks/mcp/library.lock`、`data/mcp/backups/`）、内置 MCP 客户端探测、多格式编码与项目片段、三层无损入侵编辑（JSON/JSONC span 保留与注释/尾逗号保护、TOML 表区间保留、YAML/DSH patch 区块保留、BOM/CRLF/symlink/hardlink/滚动备份、字段级所有权合并、仅改台账条目；分层目标 DSH 按 [D-123](./decisions.md#d-123dsh-目标对齐-deepseek-harness-的-patch-分层纳管按服务名接管) 只写家目录层并接管其它层的同名行）、Agent 已有 MCP 发现/无损纳管/有备份移除、粘贴解析、`tools/list` 连通性探测与工具禁用、内置 MCP 商店（精选列表、离线 `market_servers.json` 快照与经 `probe_http_client` 访问的在线 Registry 搜索），以及 MCP 环回路由器与调用监控（`router`：仅 `127.0.0.1` 的 Streamable HTTP 端点、`<server>__<tool>` 命名空间、按服务懒启动/闲置回收、自指环回与网页 Origin 守卫；`calls`：`data/mcp/calls.jsonl` 两代滚动日志与 24h/7d/30d 活动聚合，见 [D-124](./decisions.md#d-124mcp-环回路由器与调用监控)） | 本机项目技能 `rmcp` stdio 服务（在 `ss-mcp`）、Skill 部署/账号存储、GUI 布局 |
| `ss-app` | 需要多个域协作的 use case（含 `channel_ops` 共享频道读写/发布/成员/订阅编排与 `project_skill_approval` 项目技能计划查询/批准桥接）、CLI 解析（含 `cli::update` 先检查后应用、`cli::backups` 历史快照管理、`cli::doctor` 存储健康与纳管、`cli::channel` 完整频道子命令、`cli::mcp_approve` 转发 `ss_mcp::run_approve` 与 `cli::mcp_hub` 外部 MCP 管理命令）、进程启动（迁移 + 旧 hub 链接修复 + 市场快照接线）和 GUI 存活期间的周期唤醒（`channel_wake` 频道自动升级、`skill_wake` 通用技能自动更新、`release_check_wake` 应用版本检查、`checkin_wake` 账号自动签到、`token_keeper_wake` 登录凭证保活、`mcp_router` 环回 MCP 路由器守护；生产频道 facade 由 `channel_facade` 统一构造） | 窗口对象、`rmcp` 与 MCP stdio 协议（在 `ss-mcp`）、单域账号/额度/登录（在 `ss-accounts`）、单域技能部署用例；不拥有健康计划或纳管计划，只调用 `ss-skills` 的对应 facade |
| `ss-gui-nshm` | `gui/nsh/ext/skillstar-native` 的 Rust `nshm` 扩展（库 `skillstar_native`，D-145）：导出 `#[native_module("skillstar-native")]`，直接调 `ss-*` 域 facade，提供 `Runtime`/`Platform`/`BrandAssets`/`DragOrder`/`ShellBridge`/`ProjectsDomain`/`SettingsDomain` 与 `SkyBackdrop`/`UsageMeter`/`MarkdownView` 等原生组件及尚未迁入 TSX 的页面宿主 | 域逻辑、桌面窗口平台后端（`nsh-platform-*`） |
| `ss-gui-nsh` | `gui/nsh` 的薄桌面宿主（D-145，产品入口 `ss-bin` 调它的 `run`）：`build.rs` 打包 `gui/nsh/gen/bundle.js`，运行时以 `AppSource::Bundle` 加载 TSX 应用并注册 `nsh_base::registry()` 与 `skillstar_native::registry()` | 域逻辑、直接调用单域 crate（须经 `ss-gui-nshm`） |
| `ss-bin` | 根 package（`src/main.rs`，产出唯一产品二进制 `skillstar`）的进程分派：先 `ss_mcp::serve()`，再 `ss_git` askpass，再 `ss_app` CLI，其余委派 `ss_gui_nsh::run`（D-145） | 域逻辑、窗口实现 |

## GUI 壳（Native Shell / nsh）

产品桌面界面采用 Native Shell（nsh）官方首推的 **TSX UI DSL + Rust `nshm` 扩展**范式（[D-145](./decisions.md#d-145桌面界面升级为-nsh-首推的-tsx-ui-dsl--rust-nshm-扩展范式)）：薄桌面宿主 `gui/nsh`（crate `ss-gui-nsh`）内嵌编译后的 TSX bundle 并注册 `nsh_base` 与 `skillstar-native`（crate `ss-gui-nshm`，位于 `gui/nsh/ext/skillstar-native/`）。

- **目录约定**：TSX 层位于 `gui/nsh/`（`App.tsx` 双窗口入口、`src/services/`、`src/shell/`、`src/chrome/`、`src/pages/projects/`）；Rust `nshm` 层位于 `gui/nsh/ext/skillstar-native/src/`（`nshm_api/{mod,runtime,components,shell_bridge,projects,settings}.rs` 导出模块与原生组件，其余页面宿主与基础件复用原 `shell/`、`pages/`、`chrome/`）。Rust 与 TSX 页面目录之间均禁止互相 import；跨页事件走 `src/services/events.ts` 与 `ext/skillstar-native/src/events.rs`。`nsh.json` 声明 `dependencies.ss-gui-nshm` 与 `theme`，`.nsh/` 和 `gen/` 为生成物、不进提交、不是 workspace 成员。
- **平台入口**：窗口、菜单、托盘、全局快捷键与系统选择器走 `nsh/desktop` 与 `nsh_core`；nsh 没有入口的才直接调平台 API，只许在 [shell/background.rs](../gui/nsh/ext/skillstar-native/src/shell/background.rs) 和 [app_icon.rs](../gui/nsh/ext/skillstar-native/src/app_icon.rs) 里，别处不 `use objc2`。
- **启动与窗口**：TSX 根 `gui/nsh/App.tsx` 声明 `main` 与 `quota-popover` 双窗口，薄宿主入口在 [host/lib.rs](../gui/nsh/host/lib.rs) 与 [host/startup.rs](../gui/nsh/host/startup.rs)（`AppSource::Bundle` 加载 `gen/bundle.js`），Rust 幂等启动在 [runtime_boot.rs](../gui/nsh/ext/skillstar-native/src/runtime_boot.rs)。
- **跨页基础件**：TSX `gui/nsh/src/chrome/` 提供 `WorkspacePane`、`PageBar`、`Modal`、`Controls`、`UsageMeterView`；底层与重计算组件在 `ext/skillstar-native/src/nshm_api/components.rs`（`SkyBackdrop`、`UsageMeter`、`MarkdownView`、`GallerySurface`）和 [usage_meter.rs](../gui/nsh/ext/skillstar-native/src/chrome/usage_meter.rs)、[reorder.rs](../gui/nsh/ext/skillstar-native/src/chrome/reorder.rs)、[drag_order.rs](../gui/nsh/ext/skillstar-native/src/drag_order.rs)。
- **品牌资产**：桌面与安装包图标共用 [品牌目录](../gui/nsh/assets/brand/)，由 `BrandAssets` / `app_icon.rs` / `embedded_image.rs` 编码为 `data:` URI。

```text
gui/
├── nsh/                          # crate ss-gui-nsh：薄宿主 + TSX 应用根
│   ├── nsh.json                  # dependencies.ss-gui-nshm 与 theme（不含 root/rust）
│   ├── App.tsx                   # 双窗口 TSX 入口（main + quota-popover）
│   ├── host/                     # lib.rs / startup.rs / platform.rs（AppSource::Bundle）
│   ├── assets/                   # brand / agents / usage_backdrops / icons
│   ├── src/
│   │   ├── services/             # layout / theme / i18n / events
│   │   ├── shell/                # Shell / Sidebar / Workspace / CaptionGutters / QuotaWindow / desktopWiring
│   │   ├── chrome/               # 跨页 TSX 组件（WorkspacePane / PageBar / Modal / Controls / UsageMeterView）
│   │   └── pages/projects/       # 纯 TSX 项目页（经 ProjectsDomain 调 Rust）
│   └── ext/skillstar-native/     # crate ss-gui-nshm（lib skillstar_native）：nshm_api 与既有页面宿主
└── theme.json                    # 调色板（TSX 与 Rust 共用）
```

## 当前功能的域划分

按数据所有权和事务内聚性划分，不按页面数量建 crate。Skills（`ss-skills`）拥有技能安装、更新、部署、项目 manifest、Agent 注册表与频道所有权注册表（`channel_registry`）；组织私有共享频道的远程编排、发布与订阅升级独立在 `ss-channels`（消费 `ss-skills::channel_registry` 接缝）。Accounts（`ss-accounts`）统一承载 OAuth 登录与刷新（`oauth`）、额度抓取（`usage`）、每日签到（`checkin`）、加密存储（`store`）与切号对账（`switch` / `reconcile`），内部按 `agents` 单表驱动维护受管清单（以 `ss_accounts::Agent::supported()` 为准），对外统一暴露 `AccountView` 与顶层 facade；仅管理账号而无技能同步目标的客户端可以不进入 Skills 注册表。本机项目技能 MCP 服务独立在 `ss-mcp`（隔离 `rmcp` 与早期 stdio 启动路径）；外部 MCP Server 的无损配置同步、客户端适配、内置商店、环回 MCP 路由器与调用监控独立在 `ss-mcp-hub`（独占 TOML/JSONC/YAML/DSH span 级无损编辑器与 `data/mcp/` 账本，不介入项目技能 stdio 热路径）；路由器由 `ss-app` 在 GUI 进程内守护或经 `skillstar mcp route` 前台运行。

市场快照所需的安装状态回调与产品数据根由 `ss-app::bootstrap` 接线。桌面宿主与独立运行的桥共用该入口。Marketplace 保留独立 SQLite 快照/FTS 生命周期；Git 保留传输依赖与取消/认证边界。SKILL.md 解析留在技能域的私有模块，通过 `validation` 暴露统一接口（D-099）。`ss-app` 只组合真正跨域的流程、CLI 入口与后台唤醒，不为单域操作增加转发层。`ss-app → ss-accounts` 这条边承载账号域的后台唤醒：`checkin_wake` 到点调用 `ss-accounts::run_due_check_ins`（与 `skill_wake` 调 `ss-skills` 同形），`token_keeper_wake` 按自适应节奏（有尝试（含失败）后 60 秒，无事 10 分钟）调 `ss-accounts::run_due_token_refreshes`（刷新成功且客户端同会话时回写，见 D-142）；签到怎么做、哪些账号该换凭证，全在账号域。

## 允许的依赖方向

当前 Cargo 依赖形成以下单向图：

```mermaid
flowchart LR
  core["ss-core"]
  git["ss-git"]
  accounts["ss-accounts"]
  market["ss-marketplace"]
  skills["ss-skills"]
  channels["ss-channels"]
  mcp["ss-mcp"]
  mcphub["ss-mcp-hub"]
  app["ss-app"]
  nshm["ss-gui-nshm"]
  nsh["ss-gui-nsh"]
  bin["ss-bin"]

  git --> core
  accounts --> core
  market --> core
  skills --> core
  skills --> git
  channels --> core
  channels --> git
  channels --> skills
  mcp --> core
  mcp --> skills
  mcphub --> core
  app --> core
  app --> git
  app --> skills
  app --> channels
  app --> mcp
  app --> mcphub
  app --> market
  app --> accounts
  nshm --> accounts
  nshm --> app
  nshm --> core
  nshm --> market
  nshm --> mcphub
  nshm --> skills
  nsh --> app
  nsh --> core
  nsh --> nshm
  bin --> app
  bin --> git
  bin --> mcp
  bin --> nsh
```

禁止：

- `ss-core` 依赖任一产品域。
- `skills ↔ marketplace`、域 crate → `ss-bin` / `ss-gui-nsh` / `ss-gui-nshm`。
- `ss-gui-nsh` 绕过 `ss-gui-nshm` 直接依赖单域 crate。
- 壳或 CLI 为绕过边界而直接拼装跨域事务。
- leaf crate 用 default feature 隐式决定最终二进制的重 feature；由 `ss-bin` 显式选择。

依赖方向由 `Cargo.toml` 和 `scripts/internal/check_workspace_deps.sh` 共同看门；本文件不维护依赖版本。
Cargo 的依赖锁归仓库根所有。门禁通过 metadata 找到 workspace 成员并检查嵌套锁文件。图中的箭头表示正常依赖，`ss-mcp` 另在测试中使用 `ss-git`。

## 壳与进程边界

- 页面之间不互相 import。[页面检查](../scripts/internal/check_page_imports.py)同时检查 Rust（`gui/nsh/ext/skillstar-native/src/pages/`）与 TSX（`gui/nsh/src/pages/`）页面目录；Rust 检查与孤儿模块检查共用 [Rust 词法处理](../scripts/internal/rust_tokens.py)。跨页事件定义在 [events.rs](../gui/nsh/ext/skillstar-native/src/events.rs) 与 [events.ts](../gui/nsh/src/services/events.ts)，由 [Shell.tsx](../gui/nsh/src/shell/Shell.tsx) 与 `shell_bridge.rs` 协调路由和浮层。
- 公共文案在 [i18n_data.rs](../gui/nsh/ext/skillstar-native/src/i18n_data.rs)（TSX 壳文案在 [i18n.ts](../gui/nsh/src/services/i18n.ts)），页内专用词条由对应页面维护。`en` 与 `zh-CN` 两套字典同步更新。
- `ss-skills::fetch` 的私有 `fetch/cache.rs` 管理普通导入的持久缓存与互斥，`fetch::clear_import_cache` 向存储维护暴露清理入口；完整快照仍用临时 checkout。
- [账号添加弹窗](../gui/nsh/ext/skillstar-native/src/pages/accounts/add_dialog_view.rs)负责方式选择和表单，子模块 [oauth](../gui/nsh/ext/skillstar-native/src/pages/accounts/add_dialog_view/oauth.rs)显示配对码、授权链接和回调入口，子模块 [batch](../gui/nsh/ext/skillstar-native/src/pages/accounts/add_dialog_view/batch.rs)是跨客户端的「从其它工具导入」页签（两个凭据池各一块输入与清单）。启动、等待和取消登录由 [actions/add.rs](../gui/nsh/ext/skillstar-native/src/pages/accounts/actions/add.rs) 处理，扫描凭据池与逐个导入由 [actions/batch_import.rs](../gui/nsh/ext/skillstar-native/src/pages/accounts/actions/batch_import.rs) 处理（清单、勾选与进度在 `add_flow.rs` 的 `BatchImportState`）。
- [卡组编辑器](../gui/nsh/ext/skillstar-native/src/pages/skill_cards/view/editor.rs)管理草稿载入与保存，[导入和分享](../gui/nsh/ext/skillstar-native/src/pages/skill_cards/view/transfer.rs)调度各次任务。壳负责工作区遮罩与跨页请求。卡组快照通过 ss-skills 的 `installed_skill::AgentLinkReader` 批量读取成员链接，同一次扫描共用智能体档案和部署记录。
- 设置页的[智能体操作](../gui/nsh/ext/skillstar-native/src/pages/settings/actions/agents.rs)负责目录级的读取、写入与刷新，部署和暂停恢复规则由 ss-skills 维护。
- 设置页的存储概览和路径抽屉在 [storage.rs](../gui/nsh/ext/skillstar-native/src/pages/settings/view/storage.rs)，[维护区域](../gui/nsh/ext/skillstar-native/src/pages/settings/view/storage/maintenance.rs)承载健康检查、目录与快照备份。设置页通过 [SettingsBridge](../gui/nsh/ext/skillstar-native/src/pages/settings/bridge.rs) 读写 GUI 偏好、代理、镜像和更新设置。镜像域负责归一化待写值，并在写入成功后重置同一根目录的健康记录。Settings 可以组合各域的公开设置入口，但不复制域逻辑。GitHub 设备授权、凭据和网络状态机仍由 `ss-skills::github_auth` 拥有。
- 本机 Agent 已装技能的纳管计划由 `ss-skills::local_skill` 的私有 `intake` 模块拥有；`repair` 只把 `repair_installations` 委托给该计划。`doctor --fix` 与设置里的修复按钮不调用它。`doctor --adopt` 与设置存储页的预览/纳管调用它。存储维护的显式 `repair_skills` 只跑这条纳管计划，断链清理留在 `clean_broken_skills`；GUI 只展示逐项结果。
- `ss-skills::git_skill` 是扫描、安装、更新检查和升级的展示无关入口；`ss-git::transport` 独占远程 Git 子进程的认证、代理、取消、进度和脱敏策略，仓库内容获取统一走 `ss-skills::fetch`（行为见 [Skills](./features/skills/README.md#安装与更新)）。`ss-skills::git::gh_manager` 因耦合 content/共享频道安装器留在 skills，`skills::git` 对 `ss-git` 仅 re-export。发布链路的 GitHub REST 独占在 `skills::git::gh_rest`（App 凭据 + `probe_http_client`），`gh_manager` 只做编排；发布的 clone/pull/push 必须经 `ss-git::transport` 的 operation session，本地 init/add/commit 才允许裸子进程。CLI 与 GUI 不得另起带网络的 Git 命令。
- `ss-channels` 独占共享频道 GitHub REST 编排、权限投影、版本化 descriptor、本地登记、成员/邀请 facade、已有仓库 registration session、不可变 release manifest/publish session，以及版本化 subscription store、精确发布安装、逐 Skill 频道升级事务、按频道自动升级到期/暂停策略和 marketplace 导出编排（格式 schema 与目录写出在 `ss-channels` 私有模块 `plugin_market_format`，[D-104](./decisions.md#d-104claude-code-插件市场格式收回-ss-skills-私有模块)）；仓库库存、发布快照和订阅内容扫描只能经注入的操作级 Git scanner/installer/updater 接缝，生产 REST gateway 必须使用 `probe_http_client`。成员与 invitation 不得另建持久 ACL，订阅选择、自动升级偏好和升级结果不得写入 GitHub。本地只读状态与偏好直接访问 `ss-skills::channel_registry`（由 `ss-channels` 重导出）的 subscription registry，不得被登录状态阻断。应用进程内的周期唤醒属于 `ss-app` 的 `channel_wake`，由 GUI 进程启动，不得复制成壳内计时器。完整共享频道管理操作同时覆盖 CLI（`skillstar channel`）与 GUI「我的技能 → 频道」工作区（经 `ss-app::channel_ops` 与 `RealChannelsBridge`暴露）。
- 通用技能自动更新偏好由 `ss-core::config::skill_updates` 拥有（Settings 只读写它），检查与应用用例在 `ss-skills::update`，GUI 存活期间的周期唤醒在 `ss-app::skill_wake`；壳不自己计时，也不复制更新事务。
- 通用技能 mutation gate 保留窄查询接口，默认使用域内 `ss_skills::channel_registry::policy::ChannelAwarePolicy` 查询订阅注册表；无需 GUI/CLI 注册，直接调用技能域也不能绕过频道所有权保护。测试直接验证生产默认策略；不再公开可替换的全局策略注册口。
- 顶层模式只有 Skills 与 Accounts 两个（见 [D-085](./decisions.md)）：Usage 与 OAuth 已并入 `ss-accounts`，账号增删改切与消费展示都只在 Accounts 出现。
- MCP serve（`ss_mcp::serve`）不得调用 `ss_app::bootstrap::prepare_process`。市场快照初始化不属于 stdio 握手。

## 关键接缝

| 接缝 | 规则 | 证据入口 |
| --- | --- | --- |
| `GUI → 域` | TSX 经 `skillstar-native`（`ss-gui-nshm`）直接调 `ss-*` 域 facade，不经外部 IPC；薄宿主 `ss-gui-nsh` 仅依赖 `ss-gui-nshm` / `ss-app` / `ss-core` | `gui/nsh/src/`、`gui/nsh/ext/skillstar-native/src/nshm_api/` |
| 进程入口 | `ss-bin`（二进制 `skillstar`）先判断 `ss_mcp::is_mcp_serve`，再 askpass，再 CLI，其余进入 `ss_gui_nsh::run`（加载 `gen/bundle.js`） | `src/main.rs`、`gui/nsh/host/` |
| 进程启动 | CLI 与 GUI 共用迁移和市场快照接线；MCP serve 不调用 | `crates/ss-app/src/bootstrap.rs` |
| 跨域事务 | 放入 `ss-app`，由窄 facade 组合 | `crates/ss-app/src/` |
| 频道所有权接缝 | 持久化注册表、`ChannelInstallAuthority`、schema 与默认变更守卫在 `ss-skills::channel_registry`，远程编排/发布/升级/回滚/导出在 `ss-channels` | `crates/ss-skills/src/channel_registry/`、`crates/ss-channels/src/` |
| 技能自动更新 | 偏好归 `ss-core` config，检查与应用归 `ss-skills` facade，周期唤醒归 `ss-app`；壳只读写偏好 | `crates/ss-app/src/skill_wake.rs` |
| 账号自动签到 | 判读、领取、留档与按账号的开关归 `ss-accounts::checkin`（账号域里会改上游日常状态的两种请求之一，[D-129](./decisions.md#d-129自动签到按账号显式开启只打上游自己的签到接口)），周期唤醒归 `ss-app::checkin_wake`；壳不按客户端 id 分支，只读 `AccountView` 上的签到行 | `crates/ss-accounts/src/checkin/`、`crates/ss-app/src/checkin_wake.rs` |
| 登录凭证保活 | 到期判定、15 分钟提前量、每 agent 3 个预算、15 分钟失败退避与刷新后的同会话回写（same_session）归 `ss-accounts::token_keeper`（与 `service::prepare_tokens` 共用 token 闸门，不读额度），周期唤醒归 `ss-app::token_keeper_wake`；壳不自己计时 | `crates/ss-accounts/src/token_keeper.rs`、`crates/ss-app/src/token_keeper_wake.rs` |
| 花掉一张重置卡 | 编排（续令牌、回绝不重读、花掉后重读）、各家接口与判读归 `ss-accounts::reset_card`（账号域里会改上游日常状态的另一种请求，[D-135](./decisions.md#d-135重置卡可以在账号页花掉一张只打官方客户端自己的那一个接口确认之后才发)）；只在用户点了并确认之后发，没有唤醒、没有定时；壳只读 `AccountView.supports_reset_card`，入口是卡上的「N 张」读数（`reset_card.rs` / `reset_card_actions.rs`），确认卡与花卡落地复用账号页现有的共享确认卡与唯一写口 | `crates/ss-accounts/src/reset_card/`、`gui/nsh/ext/skillstar-native/src/pages/accounts/reset_card.rs`、`gui/nsh/ext/skillstar-native/src/pages/accounts/reset_card_actions.rs` |
| 项目复制同步与恢复 | `ss-skills::projects` 的私有 upkeep 模块在同一锁快照读取 manifest、规则与部署状态，刷新副本及清理跟踪记录；纯 TSX `gui/nsh/src/pages/projects/` 经 `ProjectsDomain`（`gui/nsh/ext/skillstar-native/src/nshm_api/projects.rs`）展示状态、重试和路径重关联 | `crates/ss-skills/src/projects/upkeep.rs`、`crates/ss-skills/src/projects/refresh.rs`、`gui/nsh/src/pages/projects/` |
| 应用版本检查与应用内升级 | 检测归 `ss-core::infra::release_check`；安装包的后台下载、校验、暂存与换包脚本归 `ss-core::infra::release_update`（[D-138](./decisions.md#d-138应用更新在后台静默下载用户点了才安装并重启)）；周期唤醒归 `ss-app`（每次唤醒都续传下载）；产品版本由根 `Cargo.toml` 的 `[package]`（`ss-bin`）传入；壳的「安装并重启」与下载完的提示条在 `gui/nsh/ext/skillstar-native/src/shell/update.rs`，关于页的升级卡在 `pages/settings/view/about.rs` | `crates/ss-core/src/infra/release_check.rs`、`crates/ss-core/src/infra/release_update/`、`gui/nsh/ext/skillstar-native/src/shell/update.rs` |
| 项目技能 MCP | 本机 stdio 服务、项目技能推荐、批准编排与 CLI `mcp approve` 入口在 `ss-mcp`（`ss_mcp::serve` / `run_approve`）；桌面 `Projects` 页经 `ss_app::project_skill_approval`（`pending_project_skill_plan` / `approve_project_skill_plan`）、`projects/real_bridge.rs` 与 `nshm_api/projects.rs` 展示待批准计划并触发批准。工具参数在 `ss_mcp::protocol`，不接收批准字段。`rmcp` 只加入 `ss-mcp` | `crates/ss-mcp/src/`、`crates/ss-app/src/project_skill_approval.rs`、`gui/nsh/ext/skillstar-native/src/pages/projects/pending_plan.rs` |
| 外部 MCP 管理 | 外部 MCP Server 无损管理、多格式配置同步、客户端适配与内置 MCP 商店在 `ss-mcp-hub`，不依赖 `rmcp` 与 `ss-skills` | `crates/ss-mcp-hub/src/`、`docs/features/mcp/README.md` |
| MCP 路由与调用监控 | 环回路由器在 `ss-mcp-hub::router`，调用日志与活动视图在 `ss-mcp-hub::calls`，开关/端口在 `ss-core::config::mcp_router`，GUI 守护在 `ss-app::mcp_router`，前台入口在 `skillstar mcp route`；同步层只在开关与服务 `route` 同时成立时写路由器端点，SSE 与 `claude-desktop` 永远直连（D-124） | `crates/ss-mcp-hub/src/{router,calls}/`、`crates/ss-app/src/mcp_router.rs`、`docs/features/mcp-router/README.md` |
| 网络 | 经统一 HTTP client，读取 proxy 配置 | `crates/ss-core/src/infra/http_client.rs` |

## 新代码放置决策

1. 只影响一个现有域：先放该 crate/feature 的私有 module。
2. 多域业务事务：放 `ss-app`，不要制造反向依赖。
3. 仅界面展示：放 `gui/nsh/src/pages/` 对应页面目录；第二个页面复用、且能独立命名时抽到 `gui/nsh/src/chrome/`。
4. 仅进程分派，不含域逻辑：放仓库根 `src/main.rs`（package `ss-bin`）。
5. 真正跨域且无业务语义的基础能力：才考虑 `ss-core`。
6. 只有变更节奏、依赖集合或 deletion test 证明独立编译单元有收益时，才晋升为新 crate。
7. 外部技术规范（如 Agent Skills frontmatter）若满足 D-002，可成为产品无关协议叶子；不得把产品编排塞进该叶子。

## 变化触发器

新增、移动、删除顶层目录、workspace member、GUI 壳目录（`gui/nsh`）或公开接缝时，必须先更新本文件，并同步更新 [architecture.md](./architecture.md) 中受影响的数据流。
