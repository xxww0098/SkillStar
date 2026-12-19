# SkillStar 项目边界

状态：active

本文件是项目树、目录所有权、依赖方向与跨层接缝的单一事实来源。运行时数据流和技术选择见 [architecture.md](./architecture.md)。

## 项目树

```text
SkillStar/
├── src/main.rs                  # package ss-bin（产出二进制 skillstar）：MCP、askpass、CLI、GUI（委派 GPUI Kit 壳 ss-gui-kit）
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
├── gui/kit/                    # 唯一 GUI：GPUI Kit 壳（crate ss-gui-kit，D-137）；界面已归一到 Rust
├── docs/                        # 架构边界、关键决策与领域功能活文档
│   └── tech-docs/               # 技术文档（入口与文档引用树：docs/tech-docs/readme.md）
├── scripts/release/             # 三平台安装包的打包脚本（macOS .dmg、Windows Inno Setup、Linux deb/rpm）和把空跑产物挂到 Release 上的脚本；release.yml 调用，本机也能手跑
├── scripts/internal/            # CI 棘轮、一致性检查和 CI 快路径的判定
└── Cargo.toml / Cargo.lock / deny.toml
                                  # 根 Cargo.toml 同时是 workspace 与 package ss-bin（二进制 skillstar）；唯一 lockfile、cargo-deny 配置
```

GUI 栈是 GPUI Kit（根 `Cargo.toml` 的 `gpui-kit = "1.0.0"`），阅读器通过 Kit 的 `syntect` 特性为 Markdown 代码块着色。仓库不携带任何 vendored crate。CI 与发布经同一 [工具链安装动作](../.github/actions/setup-toolchain/action.yml) 从根 manifest 校验 Rust 版本。

## Workspace crate 所有权

| Crate | 拥有 | 不拥有 |
| --- | --- | --- |
| `ss-core` | 路径、文件操作原语（不含技能部署语义）、旧数据根迁移、共享错误和配置、HTTP client（`probe_http_client` / `probe_http_client_no_redirect`）、翻译引擎与缓存、共享 `Skill` 契约 | 任一产品域的业务流程；SQLite 连接池（`db_pool` 已删除） |
| `ss-git` | Git 子进程 transport（认证材料、代理、取消、进度、脱敏）、临时目录浅克隆与 ref/folder tree-hash 等操作级 Git 辅助、repo history | 依赖 content/lock/channels 的 GitHub 仓库管理（`gh_manager` 留在 `ss-skills::git`） |
| `ss-accounts` | 账号列表与在役身份通过 `list_with_live` 同时提供。账号工作台全能力：`Account` 记录与 AES-256-GCM 加密存储、OAuth 登录与令牌刷新（`pub(crate) mod oauth`）、每家 agent 额度抓取与快照模型（`pub(crate) mod usage`）、每日签到（`checkin`，按账号显式开启）、花掉一张重置卡（`reset_card`，用户确认后才发，首批 Codex 与 ZCode；签到、花卡与刷新共用的令牌换新在 `live_tokens`）、切号写回（`switch`，含切换后用户点了才做的一键重启客户端 `switch::client_restart`）、客户端实况对账（`reconcile`）与账号的凭据种类（`credential`：OAuth 令牌或 API key，记在账号记录上，[D-136](./decisions.md#d-136账号的凭据种类记在账号记录上)）；唯一对 UI 暴露的 facade（只出 `AccountView`，凭据不出 crate） | Agent 注册表定义（以 `ss-skills` id 字符串传递）、共享频道/GitHub 身份、UI 布局 |
| `ss-marketplace` | SQLite 快照（`rusqlite` 短连接/WAL）、FTS、技能市场远程拉取与公开仓库安装前安全审计 | 技能安装实现（仅保留历史表迁移兼容） |
| `ss-skills` | skills CLI 语义安装核心（[D-081](./decisions.md#d-081技能安装锁与更新整体同步-vercel-labsskills删除自研管线)：`skill_lock` 锁、`fetch` 临时浅克隆、`installer` canonical 复制、同名异源 `<name>-<owner>` 自动并存与同源折叠、`materialize` 名字换算（含非 ASCII 回退）/受限复制/暂存交换原语（[D-094](./decisions.md#d-094技能物化统一为校验暂存交换原语部署所有权由链接目标或部署标记证明)）、`update` 按来源分组拉取与自动迁移运行期依赖目录的覆盖式重装/后台自动更新用例、`update_check` 上游 tree SHA 检测与同仓新增技能扫描（`update_api` 支持 ETag 条件请求缓存、限流冷却、有界并发）、`library` 统一技能管理树（`data/skills/library.json`）、`backup` 滚动备份与恢复（`data/skills/backups/`）、`runtime_ignore` 统一运行期依赖产物排除与携带、`install_baseline` 安装内容基线、`repo_favorites` 本机仓库收藏、`installed_skill` 读侧）、bundle、本地创作、`GitSkillFacade`、GitHub 仓库管理（`git::gh_manager` 编排 + `git::gh_rest` 发布 REST）、项目 manifest 与副本维护（`projects`）、deployment（`deployment::ownership` 与 `deployment::shared_coord` 是部署所有权、全局/单 Agent Link/Copy 模式、`CopyModified` 回流/备份覆盖、`~/.agents/skills` 引用计数协调与 Windows junction 防护的唯一实现）；SKILL.md frontmatter 解析、name 回写与诊断（`validation`）、安装门禁、`update_api`；`skill_mutation` 变更门禁接缝与 `channel_registry`；Agent spec/registry/custom profile 与部署模式偏好存储（`agents`）；GitHub App 认证（`github_auth`）；本机团队智能（`team`）；单域部署/链接用例（`workflows`）；存储健康检查与修复（`health`） | Marketplace 搜索、Usage、共享频道远程编排（在 `ss-channels`） |
| `ss-channels` | 组织私有共享频道全编排：GitHub 频道创建（`SharedChannelFacade`）与已有仓库注册（`ExistingChannelRegistrationFacade`）、不可变 Release 预览与发布（`ChannelPublicationFacade`）、成员与邀请（`ChannelMembershipFacade`）、订阅安装与受保护自动/手动升级（`ChannelSubscriptionFacade` / `ChannelSubscriptionUpdater`）、单 Skill 历史回滚、移除转本地副本（`ChannelRemovedSkillHandler`），以及纯本地只读 marketplace 导出（私有模块 `plugin_market_format`，[D-104](./decisions.md#d-104claude-code-插件市场格式收回-ss-skills-私有模块)）；通过 `ss-skills::channel_registry`（并重导出）与 `ss-skills::materialize` 操作本地存储 | 通用技能安装锁/变更策略默认实现（留在 `ss-skills::channel_registry`）、GUI 定时唤醒（`ss-app::channel_wake`）或独立用户 ACL |
| `ss-mcp` | 本机项目技能 MCP stdio 服务（`serve` / `serve_with` / `is_mcp_serve` / `is_mcp_invocation`，独占 `rmcp`）、Grok `2025-11-25` 兼容网关、form elicitation 确认、计划生成/批准/回执（`plan` / `approval` / `apply` / `inspect` / `ranker` / `recommend`），以及 CLI `mcp approve` 执行入口（`run_approve`） | 市场快照初始化、跨域 CLI 分派（仅在 `ss-app` 提供 `mcp` 子命令壳）、外部 MCP 客户端管理与内置商店（在 `ss-mcp-hub`） |
| `ss-mcp-hub` | 外部 MCP Server 全生命周期管理（`data/mcp/library.json`、`runtime/locks/mcp/library.lock`、`data/mcp/backups/`）、内置 MCP 客户端探测、多格式编码与项目片段、三层无损入侵编辑（JSON/JSONC span 保留与注释/尾逗号保护、TOML 表区间保留、YAML/DSH patch 区块保留、BOM/CRLF/symlink/hardlink/滚动备份、字段级所有权合并、仅改台账条目；分层目标 DSH 按 [D-123](./decisions.md#d-123dsh-目标对齐-deepseek-harness-的-patch-分层纳管按服务名接管) 只写家目录层并接管其它层的同名行）、Agent 已有 MCP 发现/无损纳管/有备份移除、粘贴解析、`tools/list` 连通性探测与工具禁用、内置 MCP 商店（精选列表、离线 `market_servers.json` 快照与经 `probe_http_client` 访问的在线 Registry 搜索），以及 MCP 环回路由器与调用监控（`router`：仅 `127.0.0.1` 的 Streamable HTTP 端点、`<server>__<tool>` 命名空间、按服务懒启动/闲置回收、自指环回与网页 Origin 守卫；`calls`：`data/mcp/calls.jsonl` 两代滚动日志与 24h/7d/30d 活动聚合，见 [D-124](./decisions.md#d-124mcp-环回路由器与调用监控)） | 本机项目技能 `rmcp` stdio 服务（在 `ss-mcp`）、Skill 部署/账号存储、GUI 布局 |
| `ss-app` | 需要多个域协作的 use case（含 `channel_ops` 共享频道读写/发布/成员/订阅编排与 `project_skill_approval` 项目技能计划查询/批准桥接）、CLI 解析（含 `cli::update` 先检查后应用、`cli::backups` 历史快照管理、`cli::doctor` 存储健康与纳管、`cli::channel` 完整频道子命令、`cli::mcp_approve` 转发 `ss_mcp::run_approve` 与 `cli::mcp_hub` 外部 MCP 管理命令）、进程启动（迁移 + 旧 hub 链接修复 + 市场快照接线）和 GUI 存活期间的周期唤醒（`channel_wake` 频道自动升级、`skill_wake` 通用技能自动更新、`release_check_wake` 应用版本检查、`checkin_wake` 账号自动签到、`token_keeper_wake` 登录凭证保活、`mcp_router` 环回 MCP 路由器守护；生产频道 facade 由 `channel_facade` 统一构造） | 窗口对象、`rmcp` 与 MCP stdio 协议（在 `ss-mcp`）、单域账号/额度/登录（在 `ss-accounts`）、单域技能部署用例；不拥有健康计划或纳管计划，只调用 `ss-skills` 的对应 facade |
| `ss-gui-kit` | `gui/kit` 的 GPUI Kit 桌面界面（D-137，产品入口 `ss-bin` 调它的 `run`）：自包含 Rust 界面 crate，直接调 `ss-*` 域 facade | 域逻辑 |
| `ss-bin` | 根 package（`src/main.rs`，产出唯一产品二进制 `skillstar`）的进程分派：先 `ss_mcp::serve()`，再 `ss_git` askpass，再 `ss_app` CLI，其余委派 `ss_gui_kit::run`（D-137） | 域逻辑、窗口实现 |

## GUI 壳（GPUI Kit）

[排序几何](../gui/kit/src/drag_order.rs)统一计算列表与网格的落点和位移。[拖动控件](../gui/kit/src/chrome/reorder.rs)处理手势、预览和回弹，页面以业务标识更新和保存顺序。

项目页的[首次注册表读取](../gui/kit/src/pages/projects/real_data.rs)与[后台操作](../gui/kit/src/pages/projects/view/jobs.rs)共用项目域桥。

桌面界面是 `gui/kit`（crate `ss-gui-kit`，D-137）：自包含 GPUI Kit 界面 crate，直接调 `ss-*` 域 facade。产品入口是根 `src/main.rs` 的 `ss_gui_kit::run`（`ss-bin` 的 `ss-gui-kit` 依赖）。

仓库头像的 HTTP 请求与磁盘缓存归 `ss-marketplace::remote`，界面仅按可见区域加载和显示。界面将阻塞式域调用交给 `gui/kit/src/domain_task.rs`，结果只回到发起调用的存活页面。侧栏和关于页复用 [icons.rs](../gui/kit/src/icons.rs) 中的品牌图标缓存。桌面与安装包图标共用 [品牌目录](../gui/kit/assets/brand/)，不在应用包里运行时的 Dock 图标由 [app_icon.rs](../gui/kit/src/app_icon.rs)在启动时、以及每次 Dock 重建图标格（切回 `Regular`）之后从同一张图设上，智能体图标与额度底纹分别放在同级的 `agents` 和 `usage_backdrops`。[桌面托盘与全局快捷键](../gui/kit/src/tray.rs)管理[常驻弹窗](../gui/kit/src/tray/resident.rs)；壳与托盘之间的接线（显示主窗、刷新、按 Dock 图标开关和主窗是否收在后台来同步托盘）在 [shell/tray_glue.rs](../gui/kit/src/shell/tray_glue.rs)。窗口显隐及定位由 [AppKit](../gui/kit/src/tray/macos.rs) 和 [Win32](../gui/kit/src/tray/windows.rs) 适配，macOS 的鼠标监听回调用 block2 封装。[账号右键菜单](../gui/kit/src/pages/accounts/account_context_menu_view.rs)管理工作台与额度窗共用的[系统菜单适配](../gui/kit/src/pages/accounts/account_context_menu_view/native.rs)。额度窗的[面板测高和原生窗口尺寸同步](../gui/kit/src/pages/accounts/quota_popover_view/layout.rs)、[备选列表](../gui/kit/src/pages/accounts/quota_popover_view/alternates.rs)、[长截图](../gui/kit/src/pages/accounts/quota_popover_view/shot.rs)和 [macOS 系统分享](../gui/kit/src/pages/accounts/quota_popover_view/share_macos.rs)归账号页面所有，后者只通过 GPUI 窗口句柄访问自己的 AppKit 视图。[任务进度](../gui/kit/src/shell/progress.rs)只在壳层读取页面任务，macOS 用 AppKit 渲染 Dock，Windows 从主窗口句柄更新任务栏。平台适配仅由 GUI crate 引用，账号数据与面板交互仍归账号页。额度长图与设置背景在应用内使用 GPUI 的帧读取 API（当前版本需启用 `test-support`，不启用 `driver`）。

```text
gui/
├── kit/               # crate ss-gui-kit：shell / 页面 / 控件 / 主题 / 事件 / 状态
│   ├── src/pages/marketplace/skeleton.rs  # 市场和发布者详情共用的加载占位网格
│   ├── src/pages/<页面>/view/  # 页面私有的工具栏、内容和详情等视图，跨页经事件总线协作
│   ├── src/pages/my_skills/channels_workspace_view/  # 共享频道的技能行、冲突选项和对话框
│   └── src/chrome/    # 跨页共用的交互控件与行内提示，编辑状态归窗口，业务字段归页面
└── theme.json         # 调色板（gui/kit/src/theme.rs 的 include_str!）
```

[焦点管理](../gui/kit/src/chrome/focus.rs)负责弹窗和工具栏菜单的键盘焦点进入与归还。菜单的展开状态和选中值仍归各页。

账号页的额度呈现归 [usage_section_view](../gui/kit/src/pages/accounts/usage_section_view.rs)，无读数时的提示和操作保留在该模块内部。账号和额度数据仍由 `ss-accounts` 提供。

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
  kit["ss-gui-kit"]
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
  kit --> accounts
  kit --> app
  kit --> core
  kit --> market
  kit --> mcphub
  kit --> skills
  bin --> app
  bin --> git
  bin --> mcp
  bin --> kit
```

禁止：

- `ss-core` 依赖任一产品域。
- `skills ↔ marketplace`、域 crate → `ss-bin` / `ss-gui-kit`。
- 壳或 CLI 为绕过边界而直接拼装跨域事务。
- leaf crate 用 default feature 隐式决定最终二进制的重 feature；由 `ss-bin` 显式选择。

依赖方向由 `Cargo.toml` 和 `scripts/internal/check_workspace_deps.sh` 共同看门；本文件不维护依赖版本。
Cargo 的依赖锁归仓库根所有。门禁通过 metadata 找到 workspace 成员并检查嵌套锁文件。图中的箭头表示正常依赖，`ss-mcp` 另在测试中使用 `ss-git`。

## 壳与进程边界

- 页面之间不互相 import。[页面检查](../scripts/internal/check_page_imports.py)与孤儿模块检查共用 [Rust 词法处理](../scripts/internal/rust_tokens.py)，扫描页面里的显式 Rust 路径和分组导入。类型检查由工作区的 Cargo 测试完成。跨页事件定义在 [events.rs](../gui/kit/src/events.rs)，由 [ShellView](../gui/kit/src/shell.rs) 协调路由和浮层。
- 公共文案在 [i18n_data.rs](../gui/kit/src/i18n_data.rs)，页内专用词条由对应页面维护。`en` 与 `zh-CN` 两套字典同步更新。
- `ss-skills::fetch` 的私有 `fetch/cache.rs` 管理普通导入的持久缓存与互斥，`fetch::clear_import_cache` 向存储维护暴露清理入口；完整快照仍用临时 checkout。
- [账号添加弹窗](../gui/kit/src/pages/accounts/add_dialog_view.rs)负责方式选择和表单，子模块 [waiting](../gui/kit/src/pages/accounts/add_dialog_view/waiting.rs)显示配对码、授权链接和回调入口。启动、等待和取消登录由 [actions/add.rs](../gui/kit/src/pages/accounts/actions/add.rs) 处理。
- [卡组编辑器](../gui/kit/src/pages/skill_cards/view/editor.rs)管理草稿载入与保存，[导入和分享](../gui/kit/src/pages/skill_cards/view/transfer.rs)调度各次任务。壳负责工作区遮罩与跨页请求。卡组快照通过 ss-skills 的 `installed_skill::AgentLinkReader` 批量读取成员链接，同一次扫描共用智能体档案和部署记录。
- 设置页的[智能体操作](../gui/kit/src/pages/settings/actions/agents.rs)负责目录级的读取、写入与刷新，部署和暂停恢复规则由 ss-skills 维护。
- 设置页的存储概览和路径抽屉在 [storage.rs](../gui/kit/src/pages/settings/view/storage.rs)，[维护区域](../gui/kit/src/pages/settings/view/storage/maintenance.rs)承载健康检查、目录与快照备份。设置页通过 [SettingsBridge](../gui/kit/src/pages/settings/bridge.rs) 读写 GUI 偏好、代理、镜像和更新设置。镜像域负责归一化待写值，并在写入成功后重置同一根目录的健康记录。Settings 可以组合各域的公开设置入口，但不复制域逻辑。GitHub 设备授权、凭据和网络状态机仍由 `ss-skills::github_auth` 拥有。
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
| `GUI → 域` | `gui/kit`（`ss-gui-kit`）直接调 `ss-*` 域 facade，不经 IPC | `gui/kit/src/` |
| 进程入口 | `ss-bin`（二进制 `skillstar`）先判断 `ss_mcp::is_mcp_serve`，再 askpass，再 CLI，其余进入 `ss_gui_kit::run` | `src/main.rs`、`gui/kit/` |
| 进程启动 | CLI 与 GUI 共用迁移和市场快照接线；MCP serve 不调用 | `crates/ss-app/src/bootstrap.rs` |
| 跨域事务 | 放入 `ss-app`，由窄 facade 组合 | `crates/ss-app/src/` |
| 频道所有权接缝 | 持久化注册表、`ChannelInstallAuthority`、schema 与默认变更守卫在 `ss-skills::channel_registry`，远程编排/发布/升级/回滚/导出在 `ss-channels` | `crates/ss-skills/src/channel_registry/`、`crates/ss-channels/src/` |
| 技能自动更新 | 偏好归 `ss-core` config，检查与应用归 `ss-skills` facade，周期唤醒归 `ss-app`；壳只读写偏好 | `crates/ss-app/src/skill_wake.rs` |
| 账号自动签到 | 判读、领取、留档与按账号的开关归 `ss-accounts::checkin`（账号域里会改上游日常状态的两种请求之一，[D-129](./decisions.md#d-129自动签到按账号显式开启只打上游自己的签到接口)），周期唤醒归 `ss-app::checkin_wake`；壳不按客户端 id 分支，只读 `AccountView` 上的签到行 | `crates/ss-accounts/src/checkin/`、`crates/ss-app/src/checkin_wake.rs` |
| 登录凭证保活 | 到期判定、15 分钟提前量、每 agent 3 个预算、15 分钟失败退避与刷新后的同会话回写（same_session）归 `ss-accounts::token_keeper`（与 `service::prepare_tokens` 共用 token 闸门，不读额度），周期唤醒归 `ss-app::token_keeper_wake`；壳不自己计时 | `crates/ss-accounts/src/token_keeper.rs`、`crates/ss-app/src/token_keeper_wake.rs` |
| 花掉一张重置卡 | 编排（续令牌、回绝不重读、花掉后重读）、各家接口与判读归 `ss-accounts::reset_card`（账号域里会改上游日常状态的另一种请求，[D-135](./decisions.md#d-135重置卡可以在账号页花掉一张只打官方客户端自己的那一个接口确认之后才发)）；只在用户点了并确认之后发，没有唤醒、没有定时；壳只读 `AccountView.supports_reset_card`，入口是卡上的「N 张」读数（`reset_card.rs` / `reset_card_actions.rs`），确认卡与花卡落地复用账号页现有的共享确认卡与唯一写口 | `crates/ss-accounts/src/reset_card/`、`gui/kit/src/pages/accounts/reset_card.rs`、`gui/kit/src/pages/accounts/reset_card_actions.rs` |
| 项目复制同步与恢复 | `ss-skills::projects` 的私有 upkeep 模块在同一锁快照读取 manifest、规则与部署状态，刷新副本及清理跟踪记录；`gui/kit/src/pages/projects/` 展示状态、重试和路径重关联 | `crates/ss-skills/src/projects/upkeep.rs`、`crates/ss-skills/src/projects/refresh.rs`、`gui/kit/src/pages/projects/` |
| 应用版本检查与应用内升级 | 检测归 `ss-core::infra::release_check`；安装包的后台下载、校验、暂存与换包脚本归 `ss-core::infra::release_update`（[D-138](./decisions.md#d-138应用更新在后台静默下载用户点了才安装并重启)）；周期唤醒归 `ss-app`（每次唤醒都续传下载）；产品版本由根 `Cargo.toml` 的 `[package]`（`ss-bin`）传入；壳的「安装并重启」与下载完的提示条在 `gui/kit/src/shell/update.rs`，关于页的升级卡在 `pages/settings/view/about.rs` | `crates/ss-core/src/infra/release_check.rs`、`crates/ss-core/src/infra/release_update/`、`gui/kit/src/shell/update.rs` |
| 项目技能 MCP | 本机 stdio 服务、项目技能推荐、批准编排与 CLI `mcp approve` 入口在 `ss-mcp`（`ss_mcp::serve` / `run_approve`）；桌面 `Projects` 页经 `ss_app::project_skill_approval`（`pending_project_skill_plan` / `approve_project_skill_plan`）与 `projects/real_bridge.rs` 展示待批准计划并触发批准。工具参数在 `ss_mcp::protocol`，不接收批准字段。`rmcp` 只加入 `ss-mcp` | `crates/ss-mcp/src/`、`crates/ss-app/src/project_skill_approval.rs`、`gui/kit/src/pages/projects/pending_plan.rs` |
| 外部 MCP 管理 | 外部 MCP Server 无损管理、多格式配置同步、客户端适配与内置 MCP 商店在 `ss-mcp-hub`，不依赖 `rmcp` 与 `ss-skills` | `crates/ss-mcp-hub/src/`、`docs/features/mcp/README.md` |
| MCP 路由与调用监控 | 环回路由器在 `ss-mcp-hub::router`，调用日志与活动视图在 `ss-mcp-hub::calls`，开关/端口在 `ss-core::config::mcp_router`，GUI 守护在 `ss-app::mcp_router`，前台入口在 `skillstar mcp route`；同步层只在开关与服务 `route` 同时成立时写路由器端点，SSE 与 `claude-desktop` 永远直连（D-124） | `crates/ss-mcp-hub/src/{router,calls}/`、`crates/ss-app/src/mcp_router.rs`、`docs/features/mcp-router/README.md` |
| 网络 | 经统一 HTTP client，读取 proxy 配置 | `crates/ss-core/src/infra/http_client.rs` |

## 新代码放置决策

1. 只影响一个现有域：先放该 crate/feature 的私有 module。
2. 多域业务事务：放 `ss-app`，不要制造反向依赖。
3. 仅界面展示：放 `gui/kit/src/pages/` 对应页面目录；第二个页面复用、且能独立命名时抽到 `gui/kit/src/chrome/`。
4. 仅进程分派，不含域逻辑：放仓库根 `src/main.rs`（package `ss-bin`）。
5. 真正跨域且无业务语义的基础能力：才考虑 `ss-core`。
6. 只有变更节奏、依赖集合或 deletion test 证明独立编译单元有收益时，才晋升为新 crate。
7. 外部技术规范（如 Agent Skills frontmatter）若满足 D-002，可成为产品无关协议叶子；不得把产品编排塞进该叶子。

## 变化触发器

新增、移动、删除顶层目录、workspace member、GUI 壳目录（`gui/kit`）或公开接缝时，必须先更新本文件，并同步更新 [architecture.md](./architecture.md) 中受影响的数据流。
