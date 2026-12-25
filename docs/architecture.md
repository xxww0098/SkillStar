# SkillStar 运行架构

状态：active

本文件描述运行拓扑、数据所有权、持久化和必须保持的不变量。目录职责与依赖方向见 [boundaries.md](./boundaries.md)。

## 交付面与组合根

SkillStar 有一个产品二进制 `skillstar`（由仓库根 package `ss-bin` 产出，入口 `src/main.rs`）。进程先判断 `ss_mcp::is_mcp_serve` 并直接进入 `ss_mcp::serve()`（在 askpass 和市场快照初始化之前返回），再处理非 MCP 调用的 Git askpass，再把已知 CLI 子命令交给 `ss_app::cli::run`，其余启动 Native Shell（nsh）桌面宿主 `ss_gui_nsh::run`（D-145：`AppSource::Bundle` 内嵌编译好的 TSX bundle `gui/nsh/gen/bundle.js`，并注册 `nsh_base::registry()` 与 `skillstar_native::registry()`）。`ss-gui-nshm` 直接调 `ss-*` 域 facade，没有外部 IPC 或 HTTP 桥。GUI 初始化日志、调用 `ss_app::bootstrap::prepare_process`，并在应用生命周期内保持 Tokio 运行时，传入产品版本启动 `spawn_gui_background`。冷启动的市场和发布者快照在后台读取。

```mermaid
flowchart LR
  BIN["ss-bin (skillstar)"] --> MCP["ss-mcp::serve()"]
  BIN --> ASKPASS["ss-git askpass"]
  BIN --> CLI["ss-app CLI"]
  BIN --> NSH["ss-gui-nsh::run (TSX bundle host)"]
  NSH --> NSHM["ss-gui-nshm (skillstar-native)"]
  NSHM --> APP["ss-app use cases"]
  NSHM --> DOMAIN["domain crate facades"]
  CLI --> APP
  CLI --> DOMAIN
  MCP --> DOMAIN
  APP --> DOMAIN
  DOMAIN --> INFRA["ss-core infrastructure"]
  DOMAIN --> DATA["~/.skillstar + Agent config files"]
  DOMAIN --> NET["Git / HTTP"]
  AGENTS["Agent MCP clients"] --> ROUTER["ss-mcp-hub::router (127.0.0.1)"]
  ROUTER --> DOMAIN
  ROUTER --> NET
```

GUI 不绕过域 facade 去碰业务文件或网络。GUI 和 CLI 复用同一域实现；表现层只负责输入输出差异。

外部 MCP 的「路由器」是 `ss-mcp-hub::router` 在本机环回地址上的一个 Streamable HTTP 端点（`127.0.0.1:<port>/mcp/<agent>`）：被路由的 Agent 配置只指向它，由它按 `<server>__<tool>` 转发到服务自己的 stdio 进程或远程端点，并把每次 `tools/call` 写进调用日志（[MCP 路由与调用监控](./features/mcp-router/README.md)、[D-124](./decisions.md#d-124mcp-环回路由器与调用监控)）。它由 GUI 进程的后台任务（`ss_app::mcp_router`）或 `skillstar mcp route` 前台进程托管，开关默认关闭。

SKILL.md frontmatter 解析、诊断与安装门禁统一归技能域；发现、安装和打包复用 `ss-skills::validation` 接口。解析实现保持私有模块，不另设规范解析 crate（D-099）。

## 技术选择的事实源

版本不在文档硬编码：

- 所有 workspace 成员从根 `Cargo.toml` 继承 edition、MSRV、许可证、lint 和已注册的共享依赖版本。成员保留所需 features 与平台条件，根 `Cargo.lock` 固定实际版本。CI 以 TOML 解析每个成员和目标平台的声明。
- 产品版本：根 `Cargo.toml`（package `ss-bin`）的 `[package] version`，由二进制传给 CLI 和 GUI。
- 依赖审查：根 `deny.toml`。
- CI 和发布：`.github/workflows/`。

当前实现使用 Native Shell（nsh，TSX UI DSL + Rust `nshm` 扩展范式，D-145）、Rust/Tokio、SQLite（`rusqlite`）、JSON/TOML 配置、gitoxide/git 子进程，以及 HTTPS 传输。精确版本只从 manifest 读取。

托盘与全局快捷键通过 `nsh-core` 的桌面入口注册（`shell/tray.rs`），偏好关闭或壳退出时撤销。账号右键菜单统一使用应用内菜单（`pages/accounts/account_context_menu_view.rs`）。进入智能体设置时，后台先读取注册表和部署偏好，再按启用的全局目录去重读取托管状态。展开行会重新读取，共享目录的行共用最新结果和写入状态。写入使同一目录尚未返回的查询失效。关于页的工具探测和手动版本检查独立执行，均由设置页在后台发起；检查到新版本的同时在后台开始下载安装包，关于页的升级卡跟随下载状态（[D-138](./decisions.md#d-138应用更新在后台静默下载用户点了才安装并重启)），检查记录跟随后台每次写盘的结果（[D-140](./decisions.md#d-140版本检查每次启动都查运行期间每小时查)）。项目页首次激活时通过后台任务读取注册表。项目选择、副本检查和待批计划分别校验请求序号，切换项目后不接收旧项目的回包，保存或修改登记信息时也会使未完成的选择请求失效。

账号页在后台调用 `ss_accounts::list_with_live`，用同一次本机登录状态读取生成首屏账号列表与各客户端的在役身份。智能体顺序和选中状态由界面保留，迟到的对账结果不能改写切号或导入已确认的身份。托盘额度速览窗是声明式窗口（`shell/quota.rs`）：开着才创建，`WindowKind::Popup` 失焦即收，打开时按图标位置与屏幕边界定位、高度跟随内容。长截图状态机保留在 `quota_long_shot.rs`，因 nsh 0.11.0 暂无像素读回接口，点分享显示「当前平台暂不支持」说明条。

## 数据所有权

默认数据根为 `~/.skillstar/`，可通过环境变量覆盖。路径解析必须来自 `ss-core`，调用方不能自行拼接另一个“默认路径”。顶层目录分类（config/data/secrets/cache/state/runtime/logs）、落位判定与旧位置迁移映射的唯一事实源是 [storage-layout.md](./storage-layout.md)。

| 数据 | 默认位置 | 所有者 |
| --- | --- | --- |
| 顶层目录分类（config/data/secrets/cache/state/runtime/logs） | 按数据用途分组，规则见 [storage-layout.md](./storage-layout.md) | `ss-core` + 对应域 |
| 市场快照 SQLite（可重建缓存） | `~/.skillstar/cache/marketplace/` | `ss-marketplace` |
| 已安装技能规范副本（含本地创作） | `~/.skillstar/data/skills/installed/<name>`（唯一实体目录；取消 `local/` 软链双跳；`SKILLSTAR_DATA_DIR` 重植数据根时一起搬走） | `ss-skills::materialize` 写入，`installer`、本地创作、更新和频道升级调用它（[D-100](./decisions.md#d-100已安装技能的规范副本放在-skillstar-数据根)、[D-113](./decisions.md#d-113skillstar-v4-目录树收敛统一技能管理树部署协调与版本保护升级)） |
| 统一技能管理清单 | `~/.skillstar/data/skills/library.json` | `ss-skills::library`；统一管理 `origin`、重命名并存原名 `called`、纯净基线 `baselineHash`、`desiredAgents` 期望集合、实际部署台账 `appliedTargets` 与 `localId` |
| 技能滚动备份快照 | `~/.skillstar/data/skills/backups/<timestamp>-<reason>/` | `ss-skills::backup`；卸载、覆盖本地修改、Copy 冲突处理前先归档，保留最近 25 批并排除运行期依赖产物 |
| Skill 安装锁（`.skill-lock.json` v3） | `~/.skillstar/data/skills/.skill-lock.json` | `ss-skills::skill_lock`。保持与外部 skills CLI 互通；读侧对过新、损坏和过旧都展示为空且不改文件；写侧对过新或损坏先备份再拒绝，对旧 schema 备份后重写（[D-094](./decisions.md#d-094技能物化统一为校验暂存交换原语部署所有权由链接目标或部署标记证明)） |
| 安装锁文件锁 | `~/.skillstar/runtime/locks/skills/skill-lock.lock` | `ss-skills::skill_lock`；只串行化锁文件与管理清单的读改写 |
| 技能事务锁 | `~/.skillstar/runtime/locks/skills/update.lock` | `ss-skills::skill_update`。安装、更新、频道升级和发布的网络在锁外；修复计划按锁重装时在已持有的锁内拉取（[D-098](./decisions.md#d-098技能生命周期不变量)） |
| 本地 Skill 长期身份 sidecar | `~/.skillstar/data/skills/installed/<name>/.skillstar/identity.json`（历史遗留：`data/skills/local/<name>/` 启动迁移消除双跳） | `ss-skills::local_identity`；`.skillstar` 与运行产物目录不进入内容 hash |
| 旧安装模型残留清理标记 | `~/.skillstar/state/agents-migration-done` | `ss-skills::legacy_cleanup`；首次启动幂等清理旧 `~/.skillstar/hub/{skills,repos}` 与指向旧 hub 的链接 |
| Project 技能 manifest | `~/.skillstar/data/projects/`（由旧 `state/projects/` 启动无损迁入） | `ss-skills`；共享项目路径只记录一个 Agent owner |
| 技能 update 可用状态与同仓发现 | `~/.skillstar/state/skill_updates.json`（由 `skill_update_states.json` 迁入） | `ss-skills::update_state` 唯一所有者；保存每技能 `update_available/upstream_change/checked_at/beside_skills` 投影 |
| 技能安装内容基线 | 已并入 `~/.skillstar/data/skills/library.json`（`baselineHash`，向下兼容读取旧 `install_baselines.json`） | `ss-skills::install_baseline`；排除运行产物后的内容 hash，供自动更新与手动修改备份判断 |
| 本机仓库收藏与导入历史 | `~/.skillstar/data/skills/favorites.json` 与 `~/.skillstar/data/skills/repo_history.json` | `ss-skills::repo_favorites` 与 `ss-git::repo_history` |
| GitHub 匿名额度读数与 ETag 缓存 | `~/.skillstar/state/skills/github_api_cooldown.json` 与 `~/.skillstar/cache/github-trees/` | 读数由 `ss-core::infra::github_http` 从直连 `api.github.com` 的应答里记（`github_api_cooldown`），技能更新检查与版本检查共用同一份额度（见[网络](#网络)）；ETag 缓存属于 `ss-skills::update_api`，只省流量，304 同样计入额度 |
| 应用更新的暂存安装包与记录 | `~/.skillstar/cache/app-updates/<资产名>` 与 `~/.skillstar/state/app/release_update.json`；版本检查记录 `state/app/release_check.json`；换包脚本、日志与挂载点 `runtime/app-update/<pid>/` | `ss-core::infra::release_update`：下载、按 Release 登记的字节数与 SHA-256 摘要校验、暂存、换包脚本。安装包只在记录说本机能装、且比运行中的版本新时留着，新版本不再可装就清掉；换包只在用户点了「安装并重启」之后、在这个进程退出之后发生（[D-138](./decisions.md#d-138应用更新在后台静默下载用户点了才安装并重启)） |
| 本机团队智能（learnings / usage / recall / friction） | `~/.skillstar/state/team.json` | `ss-skills::team`；schema v1，未来版本 fail-closed。不是已删除的 `learning/` 教程树 |
| Agent profile、部署模式偏好与临时技能恢复 journal；可消费的技能部署 | `~/.skillstar/config/profiles.toml`；Agent 用户级目录或项目内 `.agents/skills`/专属目录 | `ss-skills::agents` 持有启用状态、全局默认及逐 Agent `symlink \| copy` 模式与恢复 journal；`deployment::shared_coord` 协调 `~/.agents/skills` 引用计数与双加载去重；Windows 下 `antigravity` / `crush` 禁用 junction 回退直转 Copy |
| 账号记录与登录令牌（令牌字段加密，整体按秘密保护） | `~/.skillstar/secrets/accounts/accounts.json`（索引）+ `secrets/accounts/records/<id>.json`（单条记录）；写锁在 `runtime/locks/accounts/storage.lock` | `ss-accounts`：记录、加密存储、切号写回、对账 |
| 账号的凭据种类（OAuth 令牌 / API key） | 不单独落盘：随账号记录存在 `records/<id>.json` 的 `credential_kind` 字段，索引 `accounts.json` 的条目里也有同一格；这个字段出现之前的记录读作 `oauth` | `ss-accounts` 内部私有 `credential` 模块（[D-136](./decisions.md#d-136账号的凭据种类记在账号记录上)）；API key 存在令牌字段的位置上，同样加密 |
| 额度快照 | 不单独落盘：随账号记录存在 `records/<id>.json` 的 `usage` 字段 | `ss-accounts` 内部私有 `usage` 模块负责读取与建模，持久化同归 `ss-accounts` |
| 每日签到的答案与自动签到开关 | 不单独落盘：随账号记录存在 `records/<id>.json` 的 `check_in` 与 `auto_check_in` 字段 | `ss-accounts` 内部私有 `checkin` 模块；GUI 存活期间由 `ss-app::checkin_wake` 到点调用（[D-129](./decisions.md#d-129自动签到按账号显式开启只打上游自己的签到接口)） |
| OAuth pending 登录会话 | 进程内存，重启即失效 | `ss-accounts` 内部私有 `oauth` 模块；每路登录一个 id |
| 客户端凭据写回（切号） | 直接写各客户端自己的凭据位置（`auth.json` / `.credentials.json` / `state.vscdb` 等；Antigravity 在 macOS 写系统钥匙串、在 Windows 写 Credential Manager）。WorkBuddy 的登录文件在它开着凭据保护时是自己主密钥封的信封：主密钥从用户自己装的客户端程序里读，SkillStar 不落盘、不内置任何版本的密钥（[D-130](./decisions.md#d-130workbuddy-的凭据保护信封用客户端自己的主密钥解切号照它的形状写回)）；两边共用一套会话时，刷新会把新令牌交还给客户端 | `ss-accounts::switch`（可回滚写-回读校验，各家落点见 [Accounts](./features/accounts/README.md)） |
| GitHub 用户登录凭据 | `~/.skillstar/secrets/github/auth.json`（Unix `0600`） | `ss-skills::github_auth`；普通配置只保存非敏感共享频道状态 |
| 共享频道注册、订阅与锁 | `~/.skillstar/data/channels/{shared_channels,subscriptions}.json` 与 `runtime/locks/channels/`（由旧 `config/` 无损迁入） | `ss-skills::channel_registry` 拥有持久化 store 与所有权查询接缝（由 `ss-channels` 重导出并执行订阅/升级/发布/回滚编排）；只保存 repository ID、release target、所选 Skill、安装 baseline/provenance、逐 Skill 历史 pin、按频道自动升级偏好与最近逐项结果，不保存 GitHub 凭据 |
| 外部 MCP 服务库与账本、备份及互斥锁 | `~/.skillstar/data/mcp/library.json`、`~/.skillstar/data/mcp/backups/` 与 `~/.skillstar/runtime/locks/mcp/library.lock` | `ss-mcp-hub` 拥有（[D-118](./decisions.md#d-118外部-mcp-管理域拆分到-ss-mcp-hub实施三层无损入侵并与-magpie-对齐-35-个-mcp-agent)、[D-122](./decisions.md#d-122移除-gemini-cli-mcp-支持)）：持久化规范服务定义、`disabledTools`、逐 Agent 覆盖、已纳管/应用台账（`applied` / `tools_off`）、滚动备份与受支持客户端配置文件的跨进程同步 |
| MCP 路由器开关与端口 | `~/.skillstar/config/mcp_router.json` | `ss-core::config::mcp_router` 持久化；`ss-mcp-hub::router` 读取（默认关闭），`ss-app::mcp_router` 在 GUI 进程内守护，`skillstar mcp route` 前台运行；同步层按它决定写路由器端点还是直连 |
| MCP 调用日志 | `~/.skillstar/data/mcp/calls.jsonl`（滚动到 `calls.1.jsonl`，最多两代） | `ss-mcp-hub::calls`：只记录经过路由器的 `tools/call`（Agent、服务、工具、耗时、成败与错误消息，不保留参数）；写失败不影响调用 |
| 项目技能计划、批准和回执 | `~/.skillstar/state/project-skill-plans/`、`project-skill-approvals/`、`project-skill-receipts/` | `ss-mcp`（`ss-mcp::plan` / `approval` / `apply`）。项目写入的跨进程锁是 `state/project-write.lock`，所有者是 `ss-skills::projects::write_lock` |
| 技能描述与 SKILL.md 译文 | `cache/translations/entries.json`；偏好 `config/translation.json`；大模型密钥 `secrets/translation/api_key`（Unix `0600`） | `ss-core::translation`。大模型翻译不再从 Accounts 读取账户密钥，而在「设置 → 翻译」手动配置端点（`llm_base_url`，默认 `https://api.openai.com/v1`）、手填 API Key（落盘至 `secrets/translation/api_key`，读取时只回显脱敏摘要）与模型 ID（支持手填或点拉取请求 `{base}/models`）；旧配置残留的 `llm_account_id` / `llm_account_catalog` 读取时忽略、下次保存即消失。翻译不读账号库，账号里的 OAuth 令牌不能给翻译用（[D-126](./decisions.md#d-126翻译大模型只用手填接口与密钥不接账号-oauth)）。描述和 `SKILL.md` 各有一个开关，默认开（新装不改设置即翻译）；My Skills（含选择栏批量翻译描述）与 Marketplace 在对应开关打开时读缓存并排队翻译缺失项，关掉开关仍留着缓存，再打开直接用。机翻、大模型翻译和模型列表都走 `probe_http_client`。密钥不进缓存键 |

敏感凭证不得明文写入普通配置；账号密钥由 `ss-accounts` 使用本地 AES-256-GCM 加密存储（仅 Antigravity 按客户端要求写回 macOS 系统钥匙串或 Windows Credential Manager，见 [D-114](./decisions.md#d-114antigravity-切号在-macos-写入系统钥匙串)），翻译大模型密钥独立写入 `secrets/translation/api_key`、不从 Accounts 读取，具体行为见 [Accounts](./features/accounts/README.md)。

## 核心不变量

### 进程入口

- MCP serve（`ss_mcp::serve()`）在 askpass 和市场快照初始化之前返回。它不调用 `ss_app::bootstrap::prepare_process`。
- Windows release 保持 `windows` subsystem，不调用 `AllocConsole`。MCP 继承父进程已经重定向的管道。
- 顶级 CLI 命令与别名由 `ss-app::cli::Cli` 的 Clap 声明定义。进程分派查询同一声明，帮助与版本标志进入 CLI，显式 `gui` 进入桌面。
- 未知参数落入 Native Shell（nsh）GUI（`ss_gui_nsh::run`），这样系统启动器仍能打开应用（其它平台打印原因并提示使用 CLI）。深链注册本身没有移植。
- 「后台运行」由 `gui_prefs.json` 的 `background_run` 控制。macOS 上后台运行用应用级隐藏（`NSApp.hide`）并切激活策略收走 Dock 图标；Dock 图标由同一份文件的 `dock_icon` 决定：关 = 一直是 `Accessory`；开 = 主窗在屏上时 `Regular`，后台运行把主窗收起后切到 `Accessory`，带回主窗的入口统一先放回。启动时在开主窗之前按开关定下。状态机与 AppKit 主线程调度都在 [shell/background.rs](../gui/nsh/ext/skillstar-native/src/shell/background.rs)，托盘与速览窗接线在 [desktopWiring.ts](../gui/nsh/src/shell/desktopWiring.ts)、[QuotaWindow.tsx](../gui/nsh/src/shell/QuotaWindow.tsx) 与 [nshm_api/shell_bridge.rs](../gui/nsh/ext/skillstar-native/src/nshm_api/shell_bridge.rs)。

### 文件和部署

- 技能向 Agent/项目部署优先 symlink；平台不允许时回退 junction/copy。全局安装的 canonical source 是 `~/.skillstar/data/skills/installed/<name>` 真实目录副本；全局目录本身就是这个规范根的 Agent 不建链。`~/.agents/skills` 不是规范根。
- 内置 Agent 注册表区分 Home、XDG config、环境变量覆盖、动态 OpenClaw 根和不支持全局目录；空全局路径只能表示项目级 Agent，任何全局部署入口都必须先做能力检查。
- 本机 Agent 不做 PATH、桌面应用或目录存在性探测；profile 默认关闭，Settings 持久化开关是进入所有本机 Agent 投影的唯一激活来源。冻结 IPC 字段 `installed` 仅镜像 `enabled`，不得恢复为探测状态。
- reconciliation 同时处理新增和删除；失败的 staged swap 不得先破坏可用部署。项目复制刷新先完成内容与部署标记的暂存、再交换旧副本；失败保留旧副本。项目同步状态从持久 manifest 与当前磁盘内容推导，不另存一份失败 journal；重试同步不依赖新的上游版本。失效路径的记录清理只改 manifest，项目原文件保留。
- 项目复制检查与部署同时读取规范内容时，先取得技能事务锁，再取得项目锁；等待均有上限。更新分组的拉取与 worker join 不持外层技能锁，只有完成 apply 后的部署协调取得锁，避免跨线程自锁。项目锁复用技能域的可重入文件锁，最后一枚 guard 释放时才解锁，panic 后仍可重试。
- 规范副本经暂存交换写入，不在原目录上覆盖。配置与状态等覆盖写入仍使用临时文件和原子替换。
- 本地扫描、检测等只读动作不得创建用户目录；用户主动导入远程来源允许写入可清理的导入缓存。
- 技能从获取到纳管的规则见 [Skills 生命周期](./features/skills/README.md#生命周期)。普通导入的持久 Git 缓存由 `ss-skills::fetch` 拥有，以仓库/ref 互斥；完整快照仍用临时 checkout。规范副本是独立目录。Agent 与项目侧只触碰 `deployment::ownership` 判定为 SkillStar 拥有的条目。每次扫描或物化均经操作级 Git session，跨请求只复用仓库对象，不保存认证 session。手动更新在上游 tree 变化时覆盖式重装；自动更新按安装基线跳过已改副本。安装来源只在 `skill_lock` 里。
- `skillstar doctor` 与设置存储页的修复、纳管都在 `ss-app` 里调用域计划：健康是 `ss-skills::health`，纳管是 `ss-skills::local_skill::intake`。GUI 存活期间的监测仍由 `skill_wake` 与 `channel_wake` 唤醒，不在壳里另计时。账号的自动签到同理：`checkin_wake` 每 60 秒调一次 `ss_accounts::run_due_check_ins()`，到没到点、怎么领全由账号域按每份答案的 `ask_again_at` 决定（[D-129](./decisions.md#d-129自动签到按账号显式开启只打上游自己的签到接口)）；`ss-app → ss-accounts` 这条依赖边承载账号域的后台唤醒：账号自动签到和登录凭证保活。登录凭证的后台保活由 `token_keeper_wake` 按自适应节奏（有尝试（含失败）后 60 秒，无事 10 分钟）调 `ss_accounts::run_due_token_refreshes()`，只看 `expires_at` 在 15 分钟窗口内的 OAuth 账号；刷新成功且客户端仍持同一会话时由账号域把新令牌写回（[D-141](./decisions.md#d-141oauth-登录凭证保活独立-60-秒-tokenkeeper15-分钟提前量)、[D-142](./decisions.md#d-142tokenkeeper-同会话回写与自适应唤醒)）。
- 判断一个条目是否指向 canonical 副本只有一个实现；symlink 与 Windows junction 必须由同一入口解析。

### 网络

- HTTP 请求（包括短探测与不允许重定向的公开审计查询）统一走 `ss-core::infra::http_client` 的 `probe_http_client` / `probe_http_client_no_redirect`，共享同一份 `proxy.json` 指纹缓存（按 `(fingerprint, timeout)` 缓存，连接超时 10s）。不另读一套代理；SOCKS5 出网使用 `socks5h`（远端 DNS）；bypass 列表进入 client fingerprint。大文件的流式下载（应用更新的安装包）走同一处的 `probe_http_client_streaming`：同一份代理设置与连接预算，但没有总时限，只有一次读停 60s 才算断；它每次调用新建 client，不动上面的缓存。下载与版本检查一样自带 `User-Agent: skillstar/<运行中的版本>`。
- 匿名 GitHub 族 HTTP（raw / codeload / objects / gist / 无凭据的 `api.github.com`）经 `github_http::get_anonymous` 走健康加速源链，失败回直连。带 `Authorization` 的请求禁止进入该入口。
- 匿名 GitHub 额度（[D-139](./decisions.md#d-139匿名-github-额度里技能更新检查给版本检查让路)）：`api.github.com` 对未登录请求按出口 IP 每小时给 60 次，每个请求都计数，回 `304 Not Modified` 的条件请求也一样；本机的技能更新检查和版本检查共用这一份。`github_http` 把每次**直连**应答里的 `x-ratelimit-remaining` / `x-ratelimit-reset` 记进 `state/skills/github_api_cooldown.json`（加速源的应答说的是加速源自己的额度，不读），应答说额度花光时（`x-ratelimit-remaining: 0`、429、带 `Retry-After` 或正文写明 rate limit 的 403）由它当场记下冷却，到 GitHub 给的 `reset` 为止；没有 reset 才按一小时。花光期间两者都不请求 API：技能检查直接走克隆，版本检查回 `RateLimited`、不覆盖上一份记录。额度只剩 10 次（`github_api_cooldown::YIELD_BELOW`）时技能更新检查也让路，把余下的留给版本检查——它一天最多一次请求，而技能检查一轮就要几十次。
- GitHub mirror 影响单次 Git 命令与匿名 HTTP，不修改用户全局 Git 配置；连续失败熔断 20 分钟，保存配置重置；传输失败允许直接 GitHub fallback。
- `ss-skills::github_auth` 的 GitHub App 用户登录使用设备授权流；access/refresh token 只经凭据抽象读写，设备码和已解析身份只保存在进程内。到期时间必须来自 GitHub 响应元数据，登出同时清除本地凭据、待处理授权与内存身份。
- 私有 GitHub 仓库的扫描、克隆、检查和更新由 `ss-git` 的统一 Git operation session 执行。session 在开始时从认证 facade 取得短期 access token，只向规范化的 `github.com` HTTPS 操作注入临时 askpass 环境；它不得持久化凭据，并负责非交互、代理、取消、进度和敏感信息清洗。CLI 与 Native Shell（nsh）界面复用同一域入口。
- 组织私有共享频道的远程编排由 `ss-channels` 拥有（持久化注册表与类型契约在 `ss-skills::channel_registry`）。GitHub 数字 repository ID 是跨重命名稳定身份；本地版本化 registry 只保存非敏感描述符和创建状态。创建前校验 selected-repository 安装及 Administration/Contents write，由 App 用户身份创建仓库；远端创建后必须先持久化 pending，再只读校验 GitHub 自动授予的 App 仓库访问并转 active。GitHub App 用户令牌不得用于修改安装仓库范围。
- 频道订阅是第二次、本地且显式的同意：GitHub invitation 只授予仓库访问，订阅 facade 重新验证最新不可变 Release，Git scanner 固定到 manifest commit 并核对所选 content roots/hashes，之后才通过 staged Skill installer 写入 hub。版本化 subscription store 保存选择、release target 与非敏感 provenance；未知 schema 只能投影为只读摘要。新增 Skill 不自动加入既有选择，订阅写盘失败必须回滚本次新安装。
- 频道升级 facade 默认检查、显式应用，并以订阅 Skill 为隔离事务单元。它从最新已验证 Release 与每项已安装 release hash/provenance 推导频道状态；只把完整内容仍等于 baseline 的 updated Skill 切到目标 commit 的隔离 ref cache。分歧或失败项保留替换前的规范副本（升级前留下的隐藏副本，不重新拉取），成功项独立前进；新增项只通知、removed 项不隐式删除。每项事务复用统一分歧解决、update state、Agent/Project reconciliation 与回滚接缝，最近一次检查结果持久化以支持重启和离线展示。
- 单 Skill 历史回滚也由频道升级 facade 编排：它在同一仓库的已验证 manifest 集合中将当前 provenance/hash 解析为唯一安装 Release，只允许更早且仍包含该 Skill 的精确 target，再复用 staged update transaction 替换文件与部署。回执的复核、订阅写入和失败补偿与批量升级共用一段流程，见 [Skills 生命周期](./features/skills/README.md#频道升级)。成功只更新该 Skill 的安装事实并写入 pin，不倒退频道整体 target；手动与自动批量应用均排除 pin。恢复跟随以一次 subscription store 事务清 pin 并按最新 Release 重建计划，不在该动作中直接替换 Skill。
- 频道 marketplace 导出是纯本地只读管线：从 subscription registry 读取当前选择与安装 baseline，逐 Skill 重新对 canonical 副本做内容 hash 校验（相等才导出，fail-closed），再由 `ss-channels` 私有模块 `plugin_market_format`（[D-104](./decisions.md#d-104claude-code-插件市场格式收回-ss-skills-私有模块)）写出自包含的市场目录（根 `marketplace.json` + 每技能 `plugin.json` + 内容副本）。不经网络、不需要 GitHub 登录；输出目录必须不存在或为空。导出不修改订阅、锁或任何远端状态。
- Release 移除是 manifest 与本地 tracked 集合的差异状态，不是删除指令。频道 facade 保留 Hub 内容、lockfile 与部署，直到用户显式卸载或转为本地副本；前者复用统一卸载清理，后者先以完整内容快照在 `installed/<name>/` 与 `library.json` 建立 local origin 所有权，再解除频道跟踪。Hub/lockfile 先进入可恢复 staging，subscription store 在同一共享 mutation/update transaction 内提交；metadata 失败会恢复 Hub/lockfile 并删除未提交的本地安全副本，metadata 成功后的部署清理失败则保留已解除跟踪事实并报告剩余清理。未处理的 removal tombstone 会跨后续 Release 保留；移除 tracked/known/pin 后，未来同名重加只能进入带最终内容/provenance 校验的显式 staged install 路径。
- GitHub 成员撤销与订阅访问冻结是两端独立、以远端为准的状态机。owner 端只删除 direct collaborator，随后复查 effective permission 并区分完全撤权、继承访问和未确认错误；subscriber 端把远端探测投影为 `active`、`revoked`、`offline`、`recoverable_failure`、`integrity_error`。非 active 状态一律冻结需要远端内容的 mutation 并保留 Hub、lockfile、部署和最近已验证快照；只有 revoked 额外开放逐项转本地/卸载。频道所有权 guard 位于域层通用 mutation 接缝，覆盖扫描/安装、更新、内容、本地收养、bundle/pack、项目导入及卸载，而不是只靠界面隐藏动作。检查在冻结时仍可只读重试，必须在隔离验证 cache 中重新通过 stable repository/organization ID、权限、manifest/tag/commit/path/hash 全链验证才恢复 active。网络/代理状态不得推断为撤权，完整性错误不得被普通重试结果或旧缓存绕过。该 guard 通过域内窄查询接缝实现：`ss-skills::skill_mutation::SkillMutationPolicy`（默认使用域内频道策略）由 `ss-skills::channel_registry::policy::ChannelAwarePolicy` 实现，策略由技能域直接提供默认值，不依赖 GUI/CLI 启动注册。
- 后台检查与受保护自动升级复用上述 facade，不是第二套更新器。`ss-channels` 以注入时间为所有订阅判定一小时检查窗口并持久化结果；只有按频道显式开启的偏好才允许选择并应用安全项。`ss-app::channel_wake` 只负责 GUI 进程存活期间的分钟级唤醒。它不发桌面通知。自动与手动扫描/应用共享 subscription mutation lease，实际文件替换继续共享全局 Skill update transaction lock，因此普通更新器并发移动 checkout 时，自动路径必须在写入前重新检查并暂停该项。
- 通用技能的后台自动更新遵循同一原则，不是第二套更新器（自动模式额外按安装基线跳过本地已修改的技能，[D-095](./decisions.md#d-095更新检测按-tree-逐层解析安装基线保护自动更新频道升级由类型化授权与本地备份承担)）：偏好是 `config/skill_updates.json` 的 `auto_update`（默认手动）和 `interval_minutes`（默认 1 小时，限于固定档位），`ss-app::skill_wake` 只负责 GUI 进程存活期间的分钟级唤醒与上次运行时间，检查与应用分别复用 `ss-skills::update::auto_update_locked_skills` 包装的既有读侧与 `GitSkillFacade::update_skills`；更新投影仍只有 `ss-skills::update_state` 一处。
- 已有仓库注册使用独立的进程内 registration session：session 把扫描预览、数字 repository ID 与确认动作绑定，扫描 generation 让取消结果不能被晚到响应复活，确认先原子 claim，失败才恢复原 session。取消、成功、GitHub 登出或进程退出后 session 失效。仓库库存来自当前 revision 的完整 tracked tree，Skill 目录按 tree 按需物化；扫描复用操作级 Git session 的凭据、代理、进度与取消能力。本地 registration session 只保存非敏感库存预览，不保存 Git 凭据或 checkout 路径。确认时必须重新向 GitHub 校验 ID、组织、私有性、Admin 与 selected-repository 访问，再以 registry 锁原子拒绝重复绑定。
- 频道发布真相位于 GitHub 的不可变 revision tag 与 Release：annotated tag message 是版本化 release manifest，tag 最终指向预览时的精确 commit；普通 branch HEAD 不构成订阅版本。只有可验证的正式 Release 才对订阅者可见，孤立 tag 仅保留 revision、防止进程中断后复用编号。发布扫描使用操作级凭据的隔离 partial clone，不触碰共享 repo cache；预览 session 仅在进程/当前 GitHub 登录生命周期内保存非敏感 commit、Skill hash 和变更集，空闲过期回收，确认前重新校验远端 HEAD、仓库私有/组织身份与用户有效写权限。只有远端 tag ref 和 Release 均成功后才向 UI 返回成功，本地 registry 不提前维护可与远端分叉的 revision 计数。
- 频道成员、有效角色和 open invitations 的运行时真相只位于 GitHub。SkillStar 用当前 GitHub App user identity 调用 collaborator/invitation API，管理动作先按稳定 repository ID 刷新路由并重新验证 Admin；本地不持久化成员、邀请历史或 share code。接受 invitation 是可恢复的跨系统事务：先落非敏感 `awaiting_invitation_acceptance` descriptor，再修改 GitHub，最后转 active；最后落盘失败或 GitHub 响应丢失/5xx 导致结果不确定时保留 marker，后续从当前用户可见私有仓库库存按 repository ID 和远端读权限恢复，不能要求已经被 GitHub 消费的 invitation 再次出现。只有明确远端拒绝才回滚 marker。邀请 inbox 只能依据 GitHub 返回的组织私有仓库 invitation 让用户显式导入，因为 GitHub invitation 没有承载 SkillStar 自定义元数据的字段。
- 认证 Git 操作绕过第三方 GitHub 镜像，防止凭据转发；公开操作可以继续使用镜像回退。`ss-git` 子进程使用当前 SkillStar 代理配置（SOCKS 为 `socks5h`），不读取或修改用户的全局 Git 凭据状态。
- GitHub mirror 改写 GitHub 族 origin（含 raw/codeload/objects/gist），只影响单次 Git 命令，不修改用户全局 Git 配置；传输失败允许直接 GitHub fallback 和熔断。

### 本机项目技能 MCP

- `skillstar mcp serve --stdio` 在 Git askpass 和桌面窗口之前进入 `ss_mcp::serve`。stdout 只有换行分隔的 JSON-RPC。tracing 写 stderr。
- 该进程只广告 `ss_mcp::protocol` 里的项目技能工具。批准不是工具参数。不启用 roots，不提供资源，技能正文不进结果。
- 项目写入先拿技能 update 锁、再拿 `state/project-write.lock`。已经持有项目锁时不再拿 update 锁。
- Windows release 不改 `windows_subsystem`，不调用 `AllocConsole`。父进程接上的管道就是传输。
- 项目技能 MCP 只接受协议 `2026-07-28`。推荐保持 BM25 原序。

### 外部 MCP 无损管理

- `ss-mcp-hub` 独立于 `ss-mcp`，以 [MCP 客户端注册表](../crates/ss-mcp-hub/src/targets/paths_ext.rs) 驱动目标选择、发现与同步。
- 外部配置写入遵循三层无损入侵保证：UTF-8 BOM / CRLF / 缩进 / symlink 目标穿透 / 字节级 JSONC 注释尾逗号与 TOML/YAML/DSH 无关区块保留；条目级仅覆写 `owned` 字段并保留用户扩展字段；账本只删除曾经由 `ss-mcp-hub` 记录写入的条目，从不接触无需求且无账本记录的 Agent 文件；唯一的例外是分层目标（DSH，[D-123](./decisions.md#d-123dsh-目标对齐-deepseek-harness-的-patch-分层纳管按服务名接管)）：一个服务只写家目录层一行，同步时接管其它层里的同名行，因为 DSH 会把两层里的同名服务注册两次。每次修改前写入滚动备份（`data/mcp/backups/`）。
- 内置 MCP 商店优先离线提供精选与嵌入式 `market_servers.json` 快照（不含 magpie 专有网关条目），在线 Registry 搜索、GitHub `pyproject.toml` 与 PyPI 探测经 `probe_http_client` 执行。
- 测试隔离同时设置 `SKILLSTAR_DATA_DIR` 与 `SKILLSTAR_TOOL_SYNC_HOME`，绝不触碰真实 `$HOME`。

### MCP 路由与调用监控

- 路由器只监听 `127.0.0.1`，拒绝带 `Origin` 的请求；它属于 `ss-mcp-hub`，`rmcp` 仍只加入 `ss-mcp`，项目技能 stdio 热路径不经过路由器（[D-124](./decisions.md#d-124mcp-环回路由器与调用监控)）。
- 同步只在「开关打开 + 服务 `route` + 非旧版 SSE + 目标 Agent 支持远程」时把路由器 URL 写进 Agent 配置，并清空该条目的命令、参数、环境变量与请求头；关掉开关或改端口后必须由同一次（或下一次）同步写回直连。SSE 服务始终直连。
- 运行位置决定可用性：GUI 关窗后进程继续（[D-115](./decisions.md#d-115桌面宿主扩到-windows关闭窗口改为应用层隐藏两平台一致的常驻)）时路由器继续服务；进程退出后已路由条目对 Agent 不可用，这是用户可随时关掉开关回退直连的代价。
- 调用日志只包含经过路由器的 `tools/call`；直连服务不产生记录，0 调用不代表没有失败。日志写入失败只丢失该行，不得让调用失败；日志最多保留两代。
- 路由器代理远程服务时同样经 `probe_http_client_for_url` 出网（用户代理配置生效），代理凭据与 MCP 服务自己的请求头不进入 Agent 配置文件。

### 跨进程与凭证事务

- 额度刷新、账号切换与凭据写入按 agent 串行化，并使用 OS 文件锁（`runtime/locks/accounts/`）。
- 账号切换把「索引里的 last_used_at」与「客户端凭据」视作一个可回滚事务：写回失败不移动 last_used_at，并把旧凭据写回。
- 切换后的一键重启客户端（D-131）是一段脱离应用进程的脚本（macOS `osascript`，自成进程组）：它让客户端优雅退出，SkillStar 只在客户端的应用包里一个进程都不剩之后才读回、必要时重写凭据并写下放行标记，脚本再拉起。切号本身不触发它，也不强杀任何客户端。
- 卡片的「当前生效」读客户端实况（reconcile），不是缓存 pin。
- 外部 Agent 配置的测试必须改写到临时 home，不能触碰开发者真实配置。

### 本地优先

- Marketplace 和已安装技能列表优先从本地快照返回；远程刷新是显式的后续动作。
- 市场运行时按数据库路径持有 WAL 连接池，首次迁移成功后共享，失败可重试。GUI 不得另开网络请求绕过快照层。旧市场缓存不逐文件迁移，重建与离线影响见 [存储迁移语义](./storage-layout.md#迁移语义与-v3--v4-映射已实施)。

## 壳运行模型

首次进入卡组页才在后台读取卡组、成员和智能体快照。离开后合并刷新请求，再次进入时读取最新数据。卡组编辑、导入和分享的状态由卡组页实体持有。壳从技能页传入初始成员，无需切页。编辑器的后台请求按草稿序号校验，卡组导入每次分配独立序号。后台任务结束时仅更新自己的状态。

- 壳是 `gui/nsh`（薄宿主 `ss-gui-nsh` + Rust `nshm` 扩展 `ss-gui-nshm`，D-145）。产品入口 `src/main.rs` 调 `ss_gui_nsh::run`，加载 `gui/nsh/gen/bundle.js` 并注册 `nsh_base` 与 `skillstar-native`；TSX 壳在 `gui/nsh/src/shell/`，经 `NativeHostRoot` / `ShellBridge` 与 `PageHost` 协调侧栏与页面路由。
- 壳的元素树只建一次，常驻挂载所有页面视图，跨页事件走 `src/services/events.ts` 与 `ext/skillstar-native/src/events.rs`。同一数据目录的桌面实例由文件锁互斥，后续启动只唤醒主窗，抢锁在启动域服务前完成，CLI 与 MCP 进程不抢桌面锁。薄宿主启动在 `gui/nsh/host/{lib,startup,platform}.rs`，底层状态与单实例锁在 `ext/skillstar-native/src/{runtime_boot,single_instance}.rs`。
- 域调用直接走 `ss-gui-nshm` 调用 `ss-*` 域 facade。长任务进度和取消操作使用 `desktop_shell::Job` 等 Rust 状态，经 `nshm_api/shell_bridge.rs` 汇总同步至 TSX 壳。
- 应用文案在 `gui/nsh/src/services/i18n.ts` 与 `gui/nsh/ext/skillstar-native/src/i18n_data.rs`，`en` 与 `zh-CN` 两套字典同步维护；主题经 `src/services/theme.ts`、`theme.rs` 与 `gui/theme.json` 读取。

## 发布与验证

- Linux、macOS 和 Windows CI 都运行 `cargo test --workspace --locked`。
- tag `v*` 构建并上传三个系统的安装包，不上传裸二进制（[D-133](./decisions.md)）：macOS 的 `.dmg`、Windows 的 Inno Setup 安装器、Linux 的 `.deb` 与 `.rpm`，由 `scripts/release/` 的脚本打包。安装包不签名，也没有应用内更新清单。
- 日常完整门槛见根 [AGENTS.md](../AGENTS.md)；功能级验证见对应 `docs/features/` 文档。

## 变化触发器

修改 composition root、IPC/event 契约、数据位置、凭证边界、网络 fallback、发布拓扑或持久化所有权时，先更新本文件，再更新对应功能文档和测试。
