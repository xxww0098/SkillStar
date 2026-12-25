# 架构决策记录

状态：active

这里只保留长期有效、持续约束当前代码与目录边界的架构决策。当前目录与依赖见 [boundaries.md](./boundaries.md)，运行拓扑见 [architecture.md](./architecture.md)，具体行为以各功能文档和代码为准。

## D-001：GUI 与 CLI 共享一个二进制和域实现

- 日期：2026-07-10（持续生效）
- 状态：accepted
- 决策：唯一产品二进制由根包 `ss-bin` 产出，入口在 `src/main.rs`。启动按顺序分派 `ss_mcp::serve` → Git askpass 回调 → CLI 子命令（`ss-app`）→ 桌面 GUI（`ss_gui_host::run`）；GUI 与 CLI 调用同一套域 facade 与 `ss-app` use case，不新增第二个产品二进制。
- 后果：`ss-app` 保持 library-only，CLI 与 GUI 共享域不变量，只在展示与交互层各自适配。
- 证据：`Cargo.toml`、`src/main.rs`、`crates/ss-app/src/cli/`、`gui/host/src/lib.rs`。

## D-002：module-first，满足晋升条件后才拆 crate

- 日期：2026-07-10
- 状态：accepted
- 决策：新能力先放入最内聚的现有 crate，以私有 module + 窄 facade 暴露；只有在独立变更节奏、第三方依赖隔离或 deletion test 证明有显著收益时才新建或保留独立 crate（如 `ss-git` 隔离 `gix`、`ss-mcp` 隔离 `rmcp`/`schemars`、`ss-channels` 隔离频道远程发布）。
- 后果：UI 页面切片与 Rust crate 不要求一一对应，避免浅模块与编译扇出。
- 证据：[boundaries.md](./boundaries.md)、`scripts/internal/check_workspace_deps.sh`。

## D-003：表现层保持薄，跨域编排归 `ss-app`

- 日期：2026-07-10（随 D-110 / D-112 更新）
- 状态：accepted
- 决策：TSX 视图与 `gui/native`（`ss-gui-bridge`）只做展示与状态投影；单域逻辑归对应域 crate（`ss-skills` / `ss-accounts` / `ss-marketplace` / `ss-channels`），跨域事务与 CLI 编排下沉 `ss-app`。
- 后果：所有耗时与 IO 调用均走 `nsh` blocking 池，不在视图层直接写业务存储或网络请求。
- 证据：`gui/native/`、`crates/ss-app/`、[boundaries.md](./boundaries.md)。

## D-005：技能部署采用 link-first、copy fallback

- 日期：2026-06-10
- 状态：accepted
- 决策：Agent 部署按 symlink（Windows 视目标 Agent 限制允许 junction）→ 受管 copy 标记部署（`.skillstar-deploy.json`）的能力阶梯执行；对账、刷新与清理必须按实际部署形态分类识别。
- 后果：文档和界面不宣称「纯 symlink」；受管 copy 支持按内容指纹刷新与回流。
- 证据：`crates/ss-skills/src/deployment/`、[Skills 生命周期](./features/skills/README.md#生命周期)。

## D-006：文档按变化速率分层，并保持单一入口

- 日期：2026-07-14
- 状态：accepted
- 决策：`AGENTS.md` 是唯一 Agent 规则入口，`CLAUDE.md` 仅委托；项目树与依赖边界归 [boundaries.md](./boundaries.md)，运行拓扑归 [architecture.md](./architecture.md)，长期选择归本文件，可复发故障归 [errors.md](./errors.md)，功能行为归 `docs/features/`，术语归 `CONTEXT.md`。
- 后果：同一事实只在一个主文档维护，功能删减或结构重构必须在同一变更序列更新对应唯一文档与索引链接。

## D-007：Skill 安装采用 universal project surface 与 Agent path ownership

- 日期：2026-07-14
- 状态：accepted
- 决策：兼容 Agent 在项目内共用 `.agents/skills` surface，专属目录只保留给上游明确要求的 Agent；项目清单（`skills-list.json`）对共享路径选择单一 owner，部署、扫描与清理按规范路径去重。CLI `install` / `add` 对齐 `npx skills` 的来源与 scope 语义。
- 后果：多个 Agent profile 可解析到同一项目路径，所有 sync / scan / cleanup 实现均以路径去重为不变量。
- 证据：`crates/ss-skills/src/agents/`、`crates/ss-skills/src/projects/`、`crates/ss-app/src/cli/`。

## D-008：内置 Agent 以 vercel-labs 注册表为兼容基线，品牌图标统一投影

- 日期：2026-07-14
- 状态：accepted
- 决策：`ss-skills` 的内置 Agent 注册表以 `vercel-labs/skills` 注册表为兼容基线并辅以测试锁定；内置品牌 SVG 统一内嵌于 `gui/assets/agents/`（由 `ss-gui-bridge` 加载并按当前主题单色渲染），自定义 Agent 与未知 ID 回落通用图标；仅项目级 Agent 禁止进入全局安装与部署动作。
- 后果：新增或变更内置 Agent 时需同步更新注册表、兼容别名、SVG 图标与文档。
- 证据：`crates/ss-skills/src/agents/builtin.rs`、`gui/assets/agents/`、`gui/native/`、[Agents 文档](./features/agents/README.md)。

## D-009：本机 Agent 采用纯手动激活，不推断系统安装状态

- 日期：2026-07-14
- 状态：accepted
- 决策：不做本机 Agent 安装嗅探；所有内置 Agent 默认关闭，Settings 中的持久化配置（`profiles.toml`）是本机激活状态的唯一来源，CLI 隐式目标与各页面 Agent rail 仅消费该状态，`AgentProfile.installed` 仅作 `enabled` 镜像。
- 后果：共享 `~/.agents/skills` 目录或卸载残留不会触发误发现与误部署；真实部署或路径异常在动作边界显式报错。
- 证据：`crates/ss-skills/src/agents/`、[Agents 文档](./features/agents/README.md)。

## D-013：私有共享身份采用 GitHub App 设备流与应用私有文件存储

- 日期：2026-08-05
- 状态：accepted
- 决策：GitHub 登录支持 `github.com` Device Flow，获取的凭据保存至应用私有目录 `SKILLSTAR_DATA_DIR/secrets/github/` 下受限文件（Unix `0600`），不写入系统钥匙串，不接入全局 `gh` 登录态或用户粘贴 PAT，所有 HTTP 请求经 `ss_core::infra::http_client::probe_http_client`。
- 后果：应用启动不触发系统钥匙串弹窗；发布构建需配置启用 Device Flow 的 GitHub App client ID。
- 证据：`crates/ss-skills/src/github_auth/`、`crates/ss-core/src/infra/paths.rs`。

## D-014：私有 Git 认证采用操作级 askpass session

- 日期：2026-08-05
- 状态：accepted
- 决策：远程 Git 认证动作创建一次性 operation session，以当前 `skillstar` 可执行文件作为临时 `GIT_ASKPASS`，凭据仅通过子进程专用环境变量传递，不写入 remote URL、Git config、命令行参数、日志或前端状态；带凭据请求强制禁用第三方 GitHub 加速镜像，同时尊重 SkillStar 代理配置，并在 `src/main.rs` 最早阶段分发 askpass 回调。
- 后果：GUI、CLI 与后台任务共享同一套脱敏与认证边界；任何新增私有远端 Git 操作必须经过 session。
- 证据：`src/main.rs`、`crates/ss-git/`、`crates/ss-skills/src/github_auth/`。

## D-015：组织私有共享频道采用 repository ID 与可恢复两阶段绑定

- 日期：2026-08-05
- 状态：accepted
- 决策：组织私有共享频道以 GitHub 数字 `repository ID` 作为稳定身份，owner/name/URL 仅作可刷新路由元数据；创建/绑定分两阶段原子持久化可恢复描述；频道发布以 `channel-vNNNNNN` annotated tag manifest 与同名 Release 为不可变版本边界；订阅远端状态投影为五态（`active` / `revoked` / `offline` / `recoverable_failure` / `integrity_error`），每小时周期检查由 `ss-app::channel_wake` 触发，自动升级仅在显式开启时复用手动作业事务且保留回滚能力。
- 后果：仓库同组织改名不破坏频道身份；权限、成员与访问控制完全由 GitHub 持有，SkillStar 只保留本机消费选择、pin 与版本化基线。
- 证据：`crates/ss-channels/`、`crates/ss-skills/src/channel_registry/`、`crates/ss-app/src/channel_wake.rs`、[Team 与共享频道](./features/team/README.md)。

## D-019：Skill 安装/打包/采用采用 frontmatter 质量门禁

- 日期：2026-08-10（兼容规则由 D-040 / D-048 修订）
- 状态：accepted
- 决策：所有进入技能库的写入路径（仓库安装、目录导入/采用、频道安装等）共用 `ss-skills::validation` frontmatter 解析与阻塞门禁（缺失/损坏 frontmatter、缺少非空字符串 `description`、非法 `name` 均 fail-closed）；本地草稿保存不做阻塞，尖括号字符与超长 `description`（>1024）仅作咨询级兼容性警告而不阻断安装。
- 后果：确保新入库技能对兼容 Agent 可触发且具备完整描述，单个技能校验失败不阻断批量导入中其它有效技能。
- 证据：`crates/ss-skills/src/validation.rs`、[D-099](#d-099skillmd-解析收回-ss-skills-私有模块)。

## D-020：更新检测采用 GitHub API 快速路径，凭据不出 Git session

- 日期：2026-08-10（结合 D-113 新增 ETag 条件请求增强）
- 状态：accepted
- 决策：对 `github.com` 公开或已登录来源，批量更新检查优先通过限流与并发受控的 GitHub Trees API 读取远端 tree SHA 并配合本地 ETag 条件缓存比对，未变化或条件命中不拉包；遇到 403/429 限流写冷却状态并回落至 Git session 拉取检查。
- 后果：大幅降低常规更新巡检的 Git 网络开销；API 降级只影响检测速度而不损失正确性。
- 证据：`crates/ss-skills/src/update_check.rs`、`crates/ss-core/src/infra/github_api_cooldown.rs`。

## D-021：仓库发现对齐生态容器目录深度与 Claude Code 插件清单

- 日期：2026-08-10
- 状态：accepted
- 决策：仓库技能发现扫描标准容器目录（最高 3 层，浅层 `SKILL.md` 遮蔽子目录）并跳过测试/夹具噪音目录；同时读取 `.claude-plugin/marketplace.json` 与 `plugin.json`（只处理合规本地 `./` 相对路径声明，若含 `hooks/` 或 `agents/` 仅提示而不自动执行插件脚本）。
- 后果：兼容单技能仓、分级 catalog 仓与 Claude Code 插件市场仓的技能发现。
- 证据：`crates/ss-skills/src/discovery/`、`crates/ss-skills/src/plugin_manifest.rs`。

## D-023：拉取多源化与网络加固：镜像用户排序回退、SOCKS5H 与 ETag 绑 host

- 日期：2026-08-10（合并 D-050 与 D-088 修订）
- 状态：accepted
- 决策：
  1. GitHub 加速配置按用户显式排序列表（`order`）依次回退，健康跟踪记录连续失败并短暂熔断不可用镜像，全部开路则 fail-open 回声明顺序；仅作用于匿名公开流量，带凭据请求永不绕经加速镜像。
  2. SOCKS5 代理统一以 `socks5h` 在远端解析 DNS；匿名 GitHub 家族 URL（含启用加速时的 Marketplace 包装地址）均按候选链重试。
  3. Marketplace SQLite 快照写入采用内容寻址增量更新与质量防降级门禁，`If-None-Match`（ETag）严格绑定签发它的 `source_host`，避免跨镜像假 304。
- 后果：公开拉取链路在单镜像失效或 DNS 异常环境下具备自动回退与可恢复性；私密凭据与签发完整性边界不变。
- 证据：`crates/ss-core/src/config/{github_mirror,github_health,github_rewrite,proxy}.rs`、`crates/ss-marketplace/src/snapshot/`、[Marketplace 文档](./features/marketplace/README.md)。

## D-024：共享 skills 目录塌缩为部署目标，归属改由链接指向 hub 推导

- 日期：2026-08-12（全局副本位置后续按 [D-100](#d-100已安装技能的规范副本放在-skillstar-数据根) 与 [D-094](#d-094技能物化统一为校验暂存交换原语部署所有权由链接目标或部署标记证明) 演进）
- 状态：accepted（约束项目级共享路径及所有权零状态推导原则）
- 决策：物理磁盘上不存在 per-agent 的独占归属事实；多个 Agent 共用同一项目目录（如 `.agents/skills`）时按物理路径去重为同一部署单元；清理与卸载不得采用「看起来像技能就删」的启发式，只能依据链接目标归属、部署标记（`.skillstar-deploy.json`）或项目 manifest 执行。
- 后果：消除共用目录下的误删与多计数串台；目录内用户自有或外来条目得到结构性保护。
- 证据：`crates/ss-skills/src/deployment/ownership.rs`、`crates/ss-skills/src/projects/`。

## D-030：Deck 自持 Agent 链接，不从成员 Skill 推导

- 日期：2026-08-13
- 状态：accepted
- 决策：`SkillGroup`（卡组/Deck）显式保存用户认领的 `agent_links` 作为预期状态，而不是从当前成员 Skill 的已链接状态反推；当实际成员部署与卡组意图不一致时，以 mixed 状态显式暴露而非静默覆盖。
- 后果：卡组与单技能两级意图清晰分离，全局安装默认部署不会污染新建卡组状态。
- 证据：`crates/ss-skills/src/skill_group.rs`、`crates/ss-skills/src/workflows/`。

## D-031：技能发布链路并入单一 GitHub App 身份，`gh` CLI 退出远程路径

- 日期：2026-08-14
- 状态：accepted
- 决策：技能发布（用户信息、有写权限的个人/组织仓库列表、创建个人仓库与远程推送）全部使用 SkillStar GitHub App 凭据 + `probe_http_client` + askpass Git session，不再调用全局 `gh` CLI 进行远程操作；`gh` 仅保留本地环境探测用途。
- 后果：发布与扫描/更新/频道使用同一套账号身份、代理策略与脱敏边界。
- 证据：`crates/ss-skills/src/git/`、[Skills 文档](./features/skills/README.md)。

## D-032：dev 构建不加 `[profile.dev]` / `build-override` 优化清单，不搬迁 `target/`

- 日期：2026-08-14
- 状态：accepted
- 决策：根 `Cargo.toml` 仅保留 `[profile.release]`，不添加 `[profile.dev]`、`[profile.dev.build-override]` 或按包开启 `opt-level = 3` 的热路径清单，也不强制迁移外置 `target/`。
- 后果：避免 proc-macro 与 `libsqlite3-sys` / `aws-lc-sys` 在 `cargo check` / 冷构建中因优化编译导致构建耗时翻倍劣化。
- 证据：`Cargo.toml`。

## D-043：Agent 技能主开关持久化恢复意图，而不持久化 Agent 归属

- 日期：2026-08-30
- 状态：accepted
- 决策：Settings 中用于暂停/恢复全部已部署技能的主开关在 `profiles.toml` 按物理 Global 目录键记录待恢复的技能名集合（recovery-only journal），当前活动技能仍从磁盘真实重读，禁止将该恢复列表扩张为归属真相源。
- 后果：暂停与恢复跨重启保持精确范围，共享同一目录的 Agent 天然同步状态，源缺失或受保护条目保留待重试状态。
- 证据：`crates/ss-skills/src/agents/profile_storage.rs`、`crates/ss-skills/src/workflows/`。

## D-056：团队智能留在 ss-skills 私有 module

- 日期：2026-09-09
- 状态：accepted
- 决策：本机团队知识检索与摩擦记录作为 `ss-skills::team` 私有模块与窄 facade，语料读取 `ss_core::infra::paths::local_skills_dir()` 下的已安装 `SKILL.md` 及笔记文件，`state/` 下保留检索反馈，CLI 通过 `skillstar team …` 提供服务。
- 后果：语料与技能安装生命周期紧密同编译、共用沙箱契约，不为此单独拆分冗余 crate。
- 证据：`crates/ss-skills/src/team/`、`crates/ss-app/src/cli/team.rs`、[Team 文档](./features/team/README.md)。

## D-065：SkillStar 作为 MCP 服务时不进入外部 MCP catalog

- 日期：2026-09-22（由 D-112 拆入独立 crate `ss-mcp`）
- 状态：accepted
- 决策：SkillStar 向本机编码 Agent 暴露的「项目技能检索与启用」stdio MCP 服务独立位于 `crates/ss-mcp`，入口 `skillstar mcp serve --stdio` 在 askpass 与市场快照初始化之前优先返回，仅向 stdout 输出合法 JSON-RPC，不引入第三方外部 MCP 配置管理或商店快照。
- 后果：MCP 服务冷启动极快、`rmcp` / `schemars` 编译依赖与 GUI 及通用 CLI 解耦。
- 证据：`src/main.rs`、`crates/ss-mcp/`、[Project Skills MCP](./features/project-skills-mcp/README.md)。

## D-071：不做 Antigravity 语言服务唤醒网关

- 日期：2026-09-22
- 状态：accepted
- 决策：拒绝通过本地伪装 TLS 网关发送合成请求来主动消耗或重置账号配额窗口；账号管理与额度刷新严格只读官方或本机额度状态。
- 后果：规避账户风控与协议违规风险，保持 `ss-accounts` 轻量透明。

## D-072：密钥纯本地加密 JSON 存储为主，仅对官方硬要求目标定点豁免钥匙串

- 日期：2026-09-22（结合 D-083 与 [D-114](#d-114antigravity-切号在-macos-写入系统钥匙串) 定点豁免；读取侧的只读豁免见 [D-125](#d-125zcode-的凭据密钥只读系统钥匙串写入跟随存储方案令牌口径以官方客户端为准)）
- 状态：accepted
- 决策：SkillStar 自身保存的账号库与凭据默认全部保存在 `secrets/` 目录下按权限限制的 AES-256-GCM 加密文件，不写入系统钥匙串。唯二的定点例外为官方客户端本身强制依赖系统钥匙串读凭据的场景：macOS 下 Claude Code 的 `Claude Code-credentials`（仅替换 `claudeAiOauth` 键、保留兄弟键）以及 Antigravity 的 `gemini/antigravity` 项（见 D-114），二者均经 `/usr/bin/security` 操作并在 `SKILLSTAR_TOOL_SYNC_HOME` 测试沙箱内严格禁止写入。
- 后果：最大限度减少系统钥匙串弹窗与凭据外溢，同时确保受支持的客户端真实切换生效。
- 证据：`crates/ss-accounts/src/switch/`、[Accounts 文档](./features/accounts/README.md)。

## D-081：技能安装、锁与更新整体同步 vercel-labs/skills，删除自研管线

- 日期：2026-10-04（规范根位置由 [D-100](#d-100已安装技能的规范副本放在-skillstar-数据根) 调整，部署与基线保护由 [D-094](#d-094技能物化统一为校验暂存交换原语部署所有权由链接目标或部署标记证明)/[D-095](#d-095更新检测按-tree-逐层解析安装基线保护自动更新频道升级由类型化授权与本地备份承担)/[D-113](#d-113skillstar-v4-目录树收敛统一技能管理树部署协调与版本保护升级) 增强）
- 状态：accepted
- 决策：技能获取、锁格式与覆盖更新对齐 `vercel-labs/skills`（`npx skills`）语义——按目录优先级去重、以 `.skill-lock.json`（v3）记录 `source/sourceType/sourceUrl/ref/skillPath/skillFolderHash/installedAt/updatedAt`、支持临时克隆或按需稀疏/缓存获取与覆盖重装；废弃早期自定义复杂重排/冲突跳过流水线。
- 后果：锁文件结构简洁且与 `npx skills` 格式互通，同名重装与来源更新语义清晰可预期。
- 证据：`crates/ss-skills/src/{skill_lock,fetch,installer,update}.rs`、[Skills 文档](./features/skills/README.md)。

## D-085：移除独立 Usage 顶层页，账号与额度统一归入 Accounts

- 日期：2026-10-05（随 D-105 / D-108 / D-109 收敛）
- 状态：accepted
- 决策：取消早期的独立消费度量与 Usage 顶层导航页面（以及冗余的本地历史会话费用重算链），将多账号切换与订阅/窗口额度展示统一收敛为 `Accounts` 页面与 `ss-accounts` 单一域。
- 后果：减少双页重叠与维护面，产品聚焦于「技能安装管理 + 多账号切号与配额状态」。
- 证据：`gui/src/pages/accounts/`、`crates/ss-accounts/`、[Accounts 文档](./features/accounts/README.md)。

## D-087：`~/.skillstar` 存储目录按用途分类（已随 D-113 升级至 v4）

- 日期：2026-10-05
- 状态：superseded by [D-113](#d-113skillstar-v4-目录树收敛统一技能管理树部署协调与版本保护升级)
- 决策：确立应用数据根按职责拆分为七个顶层目录的分类法则——`config/`、`data/`、`secrets/`（0700）、`cache/`、`state/`、`runtime/`、`logs/`，且当 `SKILLSTAR_DATA_DIR` / `SKILLSTAR_HUB_DIR` / `SKILLSTAR_TOOL_SYNC_HOME` 测试覆盖生效时保持沙箱隔离。
- 后果：通过路径即可区分敏感凭据、持久资产、可清理缓存与运行锁；完整结构以 [storage-layout.md](./storage-layout.md) 为唯一真相。

## D-090：技能扫描与添加按需获取内容

- 日期：2026-10-06
- 状态：accepted
- 决策：普通 Git 仓库扫描与添加保留 D-081 锁语义，同时使用 Git partial clone（blob filter）与非 cone `sparse-checkout` 按需检出选中的技能目录，避免在大型混合仓库（monorepo）下载无关资源；频道完整性校验仍使用完整 tree 视图以避免混淆。
- 后果：大幅缩短含大量资产仓库的首次扫描和安装等待时间。
- 证据：`crates/ss-skills/src/fetch/`、`crates/ss-git/src/ops.rs`。

## D-092：导入复用本地 Git 缓存并锁定预览提交

- 日期：2026-10-06
- 状态：accepted
- 决策：手动导入与扫描阶段将按需 Git 对象落入可清理缓存并锁定预览提交（commit），确认安装阶段复用已缓存对象直接物化与部署，无需重复网络克隆，用户也可显式刷新以获取上游新提交。
- 后果：预览与确认安装所见即所得，且缓存目录受存储清理控制。
- 证据：`crates/ss-skills/src/fetch/`、`crates/ss-skills/src/git_skill.rs`、[Skills 安装与更新](./features/skills/README.md#安装与更新)。

## D-093：通用技能自动更新是显式开关，偏好归 core config、唤醒归 ss-app

- 日期：2026-10-06（自动写入保护由 [D-095](#d-095更新检测按-tree-逐层解析安装基线保护自动更新频道升级由类型化授权与本地备份承担) 补全）
- 状态：accepted
- 决策：在 `config/skill_updates.json` 持久化通用技能的自动更新开关（默认关闭即手动更新）与检查间隔（15 / 30 / 60 / 360 / 1440 分钟，默认 60），GUI 存活期间由 `ss-app::skill_wake` 周期唤醒执行检查与受保护自动更新；频道技能仍遵循频道自身的自动升级策略。
- 后果：默认不会静默覆盖已装技能；GUI/CLI 共用统一配置文件，进程退出即停止轮询。
- 证据：`crates/ss-core/src/config/skill_updates.rs`、`crates/ss-skills/src/update.rs`、`crates/ss-app/src/skill_wake.rs`。

## D-094：技能物化统一为校验、暂存、交换原语，部署所有权由链接目标或部署标记证明

- 日期：2026-10-06
- 状态：accepted
- 决策：`ss-skills::materialize` 作为唯一写盘原语，固定执行「`canonical_skill_name` 校验 → `copy_confined` 防逃逸/防循环放大受限复制 → 同侧 `.skillstar-*` 暂存与有界备份交换 → 最后写锁」流程，全程持跨进程事务锁并按年龄清扫安全暂存。`deployment::ownership` 严格依据规范链指向或带有效内容指纹的 `.skillstar-deploy.json` 判定部署归属，无法证明所有权的项目/全局目录仅报告不删除。直接共享规范根或落入其内的目录由 `targets_canonical_root` 跳过，绝不对其取消链接。
- 后果：彻底封堵符号链接目录穿越、并发双写截断、误删用户手写同名技能目录以及锁损坏被静默覆写为空等风险。
- 证据：`crates/ss-skills/src/materialize.rs`、`crates/ss-skills/src/deployment/ownership.rs`、`crates/ss-skills/src/skill_lock.rs`。

## D-095：更新检测按 tree 逐层解析，安装基线保护自动更新，频道升级由类型化授权与本地备份承担

- 日期：2026-10-07
- 状态：accepted
- 决策：(1) `update_check` 先解析 ref 对应 commit 再读取 `tree.sha`，深层子路径逐层解析子树，仅确认父 tree 存在且目标缺失时判定移除；(2) `install_baseline`（及 D-113 `library.json`）在安装后记录基准内容指纹，自动更新遇到本地被修改或缺失基线时跳过而不覆盖；(3) 频道写入必须持有类型化的 `ChannelInstallAuthority`（无法伪造跨频道覆写），频道升级在替换前保留 `.skillstar-retain-*` 本地回滚备份，离线亦可即时还原。
- 后果：根技能与多层嵌套技能不再误报，自动更新不会丢失用户局部改动，频道回滚具备强类型与离线原子保障。
- 证据：`crates/ss-skills/src/update_check.rs`、`crates/ss-skills/src/install_baseline.rs`、`crates/ss-channels/`。

## D-096：存储健康检查只修复能证明所有权的条目

- 日期：2026-10-07
- 状态：accepted
- 决策：`ss-skills::health` 与 `skillstar doctor` 严格执行「只读扫描 → 预览计划 → 持锁幂等修复」，仅清理或修复确凿属于 SkillStar 的断链、暂存残留、镜像漂移与损坏指针；对用户自有同名目录、外来链接、过新或损坏的安装锁以及直接读规范根的 Agent 目录一律不动或只作诊断报告。
- 后果：存储修复可预测且支持 `--dry-run` 预览，不发生越权删除。
- 证据：`crates/ss-skills/src/health/`、`crates/ss-app/src/cli/doctor.rs`。

## D-097：本机 Agent 已装技能经可预览的纳管计划进入 SkillStar

- 日期：2026-10-07
- 状态：accepted
- 决策：`local_skill::intake` 与 `skillstar doctor --adopt [--apply]` 为本机已装但未受管的 Agent 技能提供独立的「扫描 → 预览 → 幂等纳管」流程：与规范根内容一致且干净的副本原地改链，全新无冲突目录通过受限复制并入规范根并建立相对链接，含 `.git` 工作区或同名内容冲突只报告跳过。
- 后果：不靠粗暴搬迁毁坏用户现有 Git 工作区，纳管意图清晰可控。
- 证据：`crates/ss-skills/src/local_skill/intake.rs`、`crates/ss-app/src/cli/doctor.rs`。

## D-098：技能生命周期不变量

- 日期：2026-10-07
- 状态：accepted
- 决策：整合 D-094 至 D-097 为系统级红线：每份技能只有一个规范副本；全部写盘必走 `materialize` 校验/暂存/交换；全部清理与删除只动可证明所有权的条目；自动更新不覆写与基线偏离的副本；未受管 Agent 技能只经显式可预览纳管计划入库；网络请求必须在跨进程事务锁之外进行。
- 后果：任何新增入口只要复用既有原语与计划接口即天然继承完整安全边界。
- 证据：[Skills 生命周期](./features/skills/README.md#生命周期)。

## D-099：SKILL.md 解析收回 ss-skills 私有模块

- 日期：2026-10-07
- 状态：accepted
- 决策：由于 `SKILL.md` frontmatter 解析在仓库内仅服务技能域安装与校验，将其收敛为 `ss-skills::validation` 下的私有 `frontmatter` 模块，避免无独立复用价值的零依赖小 crate 增加维护扇出。
- 后果：解析与门禁规则同编译同测，公开面保持紧凑。
- 证据：`crates/ss-skills/src/validation.rs`。

## D-100：已安装技能的规范副本放在 SkillStar 数据根

- 日期：2026-10-07（D-113 进一步消除了 `local/` 二级跳板）
- 状态：accepted
- 决策：SkillStar 管理的全部已安装技能规范副本统一存于 `~/.skillstar/data/skills/installed/<name>`，锁文件位于 `data/skills/.skill-lock.json`；`~/.agents/skills` 恢复为受显式部署开关控制的普通生态共享部署目录，而非装完即自动暴露给直接读共享目录的 Agent。
- 后果：明确区分「装入 SkillStar 技能库」与「激活到特定本机 Agent」两步动作；测试沙箱下可通过 `SKILLSTAR_HUB_DIR` 独立覆盖。
- 证据：`ss_core::infra::paths::agents_skills_root`、`crates/ss-skills/src/storage_migration.rs`。

## D-103：应用版本检查为 check-only，共享 GitHub API 冷却

- 日期：2026-10-08
- 状态：accepted；「应用永不下载或替换二进制」这一句自 2026-12-17 起由 [D-138](#d-138应用更新在后台静默下载用户点了才安装并重启) 修订（安装包后台下载、用户点了才安装）；「共用限流冷却」自 2026-12-18 起由 [D-139](#d-139匿名-github-额度里技能更新检查给版本检查让路) 修订（共用的是匿名额度的读数，技能更新检查给版本检查让路）；「每 24 小时评估一次」自 2026-12-18 起由 [D-140](#d-140版本检查每次启动都查运行期间每小时查) 修订（每次启动检查、运行期间每小时检查）
- 决策：应用发布版为未内置签名的桌面可执行程序，因此版本检查（`ss-core::infra::release_check` + `ss-app::release_check_wake`）严格为 check-only：匿名请求 `/releases/latest` 做 `MAJOR.MINOR.PATCH` 比较，每 24 小时评估一次并与技能更新检查共用 `state/skills/github_api_cooldown.json` 限流冷却；仅在「设置 → 关于」展示新版本、说明摘录，并用系统浏览器打开 Windows / macOS / Linux 里对应当前系统的安装包（没有对应包时打开 Releases 页面）。应用永不下载或替换二进制。
- 后果：避免自动替换未签名二进制的安全风险，同时避免多处后台唤醒抢占匿名 GitHub 配额。
- 证据：`crates/ss-core/src/infra/{release_check,github_api_cooldown}.rs`、`crates/ss-app/src/release_check_wake.rs`。

## D-104：Claude Code 插件市场格式收回 ss-skills 私有模块

- 日期：2026-10-08（D-112 随频道远程逻辑归入 `ss-channels`）
- 状态：accepted
- 决策：Claude Code 插件市场导出格式仅由共享频道 `export-marketplace` 消费，不值得维护单独协议 crate；现保留为 `ss-channels` 下的私有 `plugin_market_format` 模块，不触网亦不反向读取频道注册表。
- 后果：格式演化与导出逻辑在同一编译单元内紧耦合验证。
- 证据：`crates/ss-channels/src/plugin_market_format/`。

## D-108：账号管理重建与 nsh 账号页

- 日期：2026-11-15（整合 D-108 / D-109 核心设计）
- 状态：accepted
- 决策：彻底淘汰历史多家族复杂模型（含独立消耗记账与遗留多开表），以极简索引 + 每账号独立 AES-256-GCM 加密文件重构账号存储，仅向界面暴露脱敏 `AccountView`；UI 在 `gui/src/pages/accounts/` 采用三段式高密度卡片与三态视图，严格遵循 `paletteToken()` 配色与零过渡状态切换，客户端菜单由左侧边栏与账号域注册表统一驱动。
- 后果：账号模型、OAuth、额度窗口刷新与切换适配器彻底脱离历史包袱。
- 证据：`crates/ss-accounts/src/store.rs`、`gui/src/pages/accounts/`、[Accounts 文档](./features/accounts/README.md)。

## D-110：nsh 成为唯一桌面应用框架并下线所有历史原型壳

- 日期：2026-11-15（结合 D-111 / D-116 最终形态）
- 状态：accepted
- 决策：全面统一为 `nsh`桌面应用（TSX 信号层 + `ss-gui-bridge` + `ss-gui-host`），移除早期 WebView 方案、旧即时模式桌面壳以及与新运行时依赖冲突且缺少界面消费者的 SSH 远端同步模块；同时清理 `deny.toml` 冗余忽略项并将前端目录拍平至仓库顶层 `gui/`。
- 后果：全仓库统一为单锁文件、单产品二进制与单一套 GUI 页面实现，日常检查与编译链路收敛为 `nsh check/test gui` 与 `cargo check/test --workspace`。
- 证据：`Cargo.toml`、`gui/nsh.json`、`deny.toml`、`src/main.rs`。

## D-112：按能力域收敛 11 个 `ss-*` workspace 成员

- 日期：2026-11-15
- 状态：accepted
- 决策：将 workspace 收敛为职责正交、依赖单向无环的 11 个 `ss-*` 成员：将登录令牌、额度抓取与账号存储切号合入内聚的 `ss-accounts`；将组织私有频道远程编排拆入 `ss-channels` 并通过 `ss-skills::channel_registry` 保持变更守卫接缝；将本项目技能 stdio MCP 服务拆入 `ss-mcp` 以彻底隔离 `rmcp` 与 `schemars`；统一根二进制（`ss-bin`）、GUI 桥（`ss-gui-bridge`）与 GUI 宿主（`ss-gui-host`）命名并清理零调用死模块。
- 后果：每个边界均有明确所有权，并受 CI 依赖检查脚本强制校验。
- 2026-12-01 落实：市场快照依赖安装技能查询，二者在 `ss-app::bootstrap` 装配。桌面宿主和可独立启动的 nsh 桥都需要这个入口；初始化成功之前，同一路径的并发调用等待同一次装配。
- 证据：`Cargo.toml`、`scripts/internal/check_workspace_deps.sh`、`scripts/internal/check_dep_graph_doc.sh`、[boundaries.md](./boundaries.md)。

## D-113：~/.skillstar v4 目录树收敛、统一技能管理树、部署协调与版本保护升级

- 日期：2026-11-16
- 状态：accepted
- 决策：
  1. 完成 v4 目录树彻底归位：`groups.json`、`favorites.json`、`repo_history.json`、`projects/`、`channels/` 归入 `data/`；跨进程锁统一归 `runtime/locks/`；可重建缓存归 `cache/`；删除遗留旧仓库路径扫描并支持启动无损幂等迁移。
  2. 取消 `data/skills/local/` 软链双跳，所有技能实体统一收归 `data/skills/installed/<name>/`，辅以统一管理账本 `data/skills/library.json` 与滚动备份 `data/skills/backups/`（最多保留 25 批），同时保持 `.skill-lock.json` v3 与外部工具互通。
  3. 增加持久化全局与逐 Agent 部署模式偏好（`symlink | copy`）、`~/.agents/skills` 引用计数防冲突协调（避免双重加载兼容 Agent 重复写入）、以及带 `tree_max_mtime_ms` / `file_count` 的受管修改副本（`SkillStarModifiedCopy`）回流与备份覆写机制。
  4. 通过 `runtime_ignore` 隔离 `node_modules` / `.venv` / `__pycache__` 等运行期产物（更新时自动顺延迁入新版）；支持 CLI 命令串解析与同名异源自动重命名；为 GitHub 更新请求补齐 `cache/github-trees/` ETag 条件复用。
- 后果：存储语义严谨清晰、多 Agent 共用目录零互损、用户对已部署副本的现场微调支持无损回流，误覆盖可从备份回退。
- 证据：[storage-layout.md](./storage-layout.md)、[architecture.md](./architecture.md)、`crates/ss-core/src/infra/{paths,migration}.rs`、`crates/ss-skills/src/{library,backup,runtime_ignore,storage_migration}.rs`。

## D-114：Antigravity 切号在 macOS 写入系统钥匙串

- 日期：2026-11-16
- 状态：accepted
- 决策：对 Antigravity 客户端凭据定点放宽 D-072 限制：macOS 非沙箱环境下写入 `gemini/antigravity` 钥匙串条目（值带 `go-keyring-base64:` 前缀，不加全局宽放 `-A`/`-T`），同步写入 `~/.gemini/jetski-standalone-oauth-token`、按需写入 `antigravity-oauth-token` 与本地 `state.vscdb`，任一环节失败按快照整体回滚；SkillStar 自有账号库仍仅存本地加密 JSON。
- 补充（2.x 客户端）：桌面端 2.x 只读系统凭据，既不创建 `state.vscdb` 也不再整条重写钥匙串载荷。因此 `state.vscdb` 投影降为「文件在场才写」，缺它不构成切换失败；钥匙串写入按客户端原载荷合并（保留 `writer_id` / `token.expires_in` 等客户端自有字段，只覆盖 token 与 `id_token_email`），提交校验以钥匙串回读为准。
- 后果：macOS 切号后客户端状态真实同步且可回到 `LinkedTo`；同时须在设置与文档中明示该系统钥匙串副本在删除账号后不会由应用主动撤销。
- 证据：`crates/ss-accounts/src/switch/antigravity.rs`、[Accounts 文档](./features/accounts/README.md)。

## D-115：桌面宿主扩到 Windows，关闭窗口改为应用层隐藏（两平台一致的常驻）

- 日期：2026-11-16
- 状态：accepted
- 决策：`ss-gui-host` 同时支持 macOS（AppKit）与 Windows（Win32）；`gui/nsh.json` 声明 `closeOnPress: false`，由应用层 `gui/src/shell/residentWindow.ts` 在点关闭按钮时 `hide()` 主窗口实现两平台一致的后台常驻；macOS 通过 Dock 图标重新点击拉起，Windows 通过通知区托盘菜单与 `singleInstance: true` 拉起；顶部沉浸式隐藏标题栏按 `titleBar()` 动态安全区避让两侧红绿灯/Win32 caption 按钮（`gui/src/shell/caption.ts`）。
- 后果：macOS 与 Windows 共享统一壳交互、内嵌多尺寸图标及一致的常驻语义。
- 证据：`gui/host/src/lib.rs`、`gui/src/shell/{residentWindow,caption}.ts`、`gui/nsh.json`、`gui/App.test.tsx`、[Platform 文档](./features/platform/README.md)。

## D-120：Antigravity 切号后优雅重启客户端（macOS / Windows，不强杀）

- 日期：2026-11-17
- 状态：superseded by [D-121](#d-121切号不再自动重启客户端)
- 背景：Antigravity 桌面端只在启动时读凭据（会话在常驻 sidecar `language_server` 的内存里），外部改写钥匙串不热加载，运行中还会把内存里的旧会话写回钥匙串。切号后不重启客户端，用户看到的就还是旧账号。
- 反面实验：用 `kill -TERM` 退出再 `open -a` 拉起（本机 macOS + 2.32.1）会让客户端起不来——新实例约 20ms 就以 `termination reported by launchd (0, 0, 0)` 结束，之后 `open -a` 全失效（签名/公证、自动更新、端口、`SingletonLock` 都已排除，见 [errors.md](./errors.md)）。结论：**强杀这条路不用**。
- 决策：切号校验通过后按平台「请客户端自己退出」再拉起——macOS 用 `osascript` 发 Quit Apple Event（首次要一次性「自动化」授权），Windows 用 `taskkill /PID <pid> /T`（WM_CLOSE，不加 `/F`）；拉起位置先从正在运行的进程问出来（`ps -o comm=` / `Get-Process`），再退到常见路径与 App Paths。退出被拒或客户端不肯退就放弃重启，只把原因作为 `ActivateOutcome.clientRestart.warning` 交给 UI。Linux 没有受支持的桌面端，不处理；测试沙箱不动进程。
- 后果：切换后用户不必自己退出/打开客户端；代价是客户端里正在跑的 agent 任务会中断，且失败时只剩一条提示。Windows 的切号写回本身还没实现（D-114 只覆盖 macOS），重启通路先按平台写好并测过。
- 真机验证（macOS）：`osascript` 退出旧进程 + 拉起新进程成功，`ClientRestart { restarted: true, warning: None }`，新进程稳定存活；受限宿主里 `open -a` 会被拦掉，靠最后一级 Finder 代劳拉起（因此该级保留）。Windows 只有注入式测试。
- 证据：`crates/ss-accounts/src/switch/antigravity_client.rs`（含 8 条注入式测试）、`crates/ss-accounts/src/service.rs`（`restart_client_after_switch`）、[Accounts 文档](./features/accounts/README.md)。该通路已按 [D-121](#d-121切号不再自动重启客户端) 删除；用户点了才做的一键重启自 [D-131](#d-131切号后给一键重启客户端重启是一段独立脚本修订-d-121) 起另有通路。

## D-121：切号不再自动重启客户端（撤销 D-120）

- 日期：2026-11-18
- 状态：accepted（撤销 [D-120](#d-120antigravity-切号后优雅重启客户端macos--windows不强杀)；其中「不探测、不退出、不拉起」一条自 [D-131](#d-131切号后给一键重启客户端重启是一段独立脚本修订-d-121) 起改为「用户点了才做」，自动重启仍然不做）
- 决策：切号只写凭据，不再探测、退出或拉起任何客户端进程。`ActivateOutcome` 去掉 `clientRestart`，账号页 toast 只报「已切换至 <账号名>」。D-120 的整条重启通路连同 `switch/antigravity_client.rs` 与它的 8 条注入式测试一起删除，不保留开关。
- 原因：代管用户桌面进程的代价高于收益——优雅退出会打断客户端里正在跑的任务，macOS 首次切号还要一次性「自动化」授权，受限宿主里 `open -a` 起不来时只剩 Finder 兜底；而重启失败本来就只能退化成一句提示。
- 后果：Antigravity 切号后客户端里仍显示旧账号，直到用户自己重启它；由 [Accounts 文档](./features/accounts/README.md) 明写。切号结论继续由磁盘回读决定，与客户端进程无关。
- 证据：`crates/ss-accounts/src/{lib.rs,service.rs}`（`ActivateOutcome` 无 `clientRestart`，`activate_with` 第 5 步只记 `last_used_at`）、`gui/src/pages/accounts/{state.ts,types.ts}`、[Accounts 文档](./features/accounts/README.md)。

## D-117：Gemini CLI OAuth 客户端配置

- 日期：2026-11-16
- 状态：superseded by [D-119](#d-119移除-gemini-cli-账号支持)
- 决策：Gemini CLI 的浏览器 OAuth 默认使用 Google 在开源 CLI 中公开的安装型客户端配置与 PKCE，保留用户配置覆盖。
- 后果：CLI 不再因缺少手工配置而无法开始 OAuth；其公开客户端配置可能由 Google 轮换，覆盖配置可用于适配。
- 证据：[Google 的 Gemini CLI OAuth 实现](https://github.com/google-gemini/gemini-cli/blob/main/packages/core/src/code_assist/oauth2.ts)、[Google 桌面应用 OAuth 文档](https://developers.google.com/identity/protocols/oauth2/native-app)、[Accounts 文档](./features/accounts/README.md)。

## D-118：外部 MCP 管理域拆分到 `ss-mcp-hub`，实施三层无损入侵并与 magpie 对齐 35 个 MCP Agent

- 日期：2026-11-16（Gemini CLI 于 [D-122](#d-122移除-gemini-cli-mcp-支持) 移除）
- 状态：accepted。客户端范围已调整，当前名单见 [MCP 客户端注册表](../crates/ss-mcp-hub/src/targets/paths_ext.rs)。
- 决策：
  1. 在 `crates/ss-mcp-hub` 独立承载外部 MCP 服务管理、内置商店与内置 MCP Agent 配置同步（原对齐 magpie 的 36 个目标在 D-122 移除 `gemini` 后收敛为 35 个）；保留 `crates/ss-mcp` 独占 `rmcp` 与项目技能 stdio 热路径（`skillstar mcp serve --stdio`），二者不耦合。
  2. 支持的 MCP Agent 以 magpie `targets.go`（`t.MCP != nil`）为基线并排除 `gemini`（Gemini CLI，[D-122](#d-122移除-gemini-cli-mcp-支持)），同时将历史别名 `agy` 统一收敛到 `antigravity`（共用 `~/.gemini/config/mcp_config.json`），排除 magpie 内部代理路由 `claude-magpie-3p` 与全部仅限 Skills 而无 MCP 适配的客户端。
  3. 外部配置编辑统一实施三层无损入侵：byte/span 级文本保留（JSONC 注释与尾逗号、TOML 表区间、YAML/DSH patch 区块、BOM/CRLF/symlink/hardlink/滚动备份）、条目级字段所有权合并（不抹除用户手工附加字段，并阻断覆盖 Zed 扩展 `context_servers` 条目）、账本级所有权追踪（`data/mcp/library.json` 仅修改与回收自身曾写入的条目）。
- 后果：用户已调优的 Agent 配置文件格式与第三方扩展字段在批量开关、暂停与纳管过程中完整保留；在线 MCP 商店复用 `ss-core::infra::http_client::probe_http_client`，离线时自动退化至内置精选与嵌入式快照（已剔除 magpie 专有网关自工具）。
- 证据：`crates/ss-mcp-hub/`、[boundaries.md](./boundaries.md)、[architecture.md](./architecture.md)、[MCP 文档](./features/mcp/README.md)。

## D-119：移除 Gemini CLI 账号支持

- 日期：2026-11-17
- 状态：accepted
- 决策：从账号工作台移除 Gemini CLI 的全部账号能力：`ss_accounts::Agent` 不再有 `GeminiCli` 变体，账号域的登录腿（`oauth/agents/gemini_cli*`）、额度抓取（`usage/fetch/gemini_cli*`）、切号写回与路径（`switch/gemini_cli*`、`switch/paths.rs`）及其测试一并删除；可替换配置项 `SKILLSTAR_GEMINI_CLI_*` 与 `config/gemini_cli_oauth.json` 随之失效。
- 后果：账号工作台只剩 8 家受管客户端；`gemini-cli` 的存量账号记录不留存——`ss_accounts::list()` 在存储锁内删除这些记录文件并重建索引，旧令牌不再躺在新版本读不懂的目录里（`gemini-cli` 客户端自己的 `~/.gemini` 文件不属于 SkillStar，保持原样）。技能分发（`gemini-cli` Agent profile）与 Antigravity（同名 `~/.gemini` 前缀下的另一个产品）均不受影响；MCP 配置目标随后亦已于 [D-122](#d-122移除-gemini-cli-mcp-支持) 移除。
- 证据：`crates/ss-accounts/src/{lib,agents,service}.rs`、`docs/features/accounts/README.md`、`docs/features/usage/README.md`。

## D-122：移除 Gemini CLI MCP 支持

- 日期：2026-11-18
- 状态：accepted（修订 [D-118](#d-118外部-mcp-管理域拆分到-ss-mcp-hub实施三层无损入侵并与-magpie-对齐-35-个-mcp-agent)）
- 决策：从外部 MCP 管理域（`ss-mcp-hub`）、项目级 MCP 配置片段与 GUI MCP 页面移除 Gemini CLI 支持：删除 `McpFormat::Gemini` 编码格式、`builtin_targets` 中的 `gemini` 目标（`~/.gemini/settings.json`）、`canonical_agent_id` 中的 `gemini-cli -> gemini` 别名以及 `PROJECT_TARGET_LIST` 中的 `gemini`（`.gemini/settings.json`）项目片段目标；读取 `data/mcp/library.json` 时清理存量 `gemini` / `gemini-cli` 的期望或台账条目（不改写客户端自己的 `~/.gemini/settings.json`）。
- 后果：内置外部 MCP Agent 收敛为 35 家（24 种 `McpFormat`，10 种项目级配置片段），`gemini` / `gemini-cli` 均视为未知 MCP 目标；`ss-skills` 中的 `gemini-cli` 技能分发 profile 与共享 `~/.gemini` 前缀下的 `antigravity`（`~/.gemini/config/mcp_config.json`）不受影响。
- 证据：`crates/ss-mcp-hub/src/{model,targets/paths,targets/project_targets,formats/json_formats,library/mod}.rs`、[MCP 文档](./features/mcp/README.md)。

## D-123：DSH 目标对齐 DeepSeek Harness 的 patch 分层，纳管按服务名接管

- 日期：2026-11-25
- 状态：accepted
- 背景：DeepSeek Harness 0.2.x 把 patch 分层组合：bundle 层 → 每个 profile 自己的 `$DSH_HOME/profiles/<p>/cordis.patch.yml` → 家目录层 `$DSH_HOME/cordis.patch.yml`（对全部 profile 生效）→ 命令行 overlay。`insert` 只追加不去重，同一个 `serverName` 在两层各有一条就注册两次（DSH 日志 `registry conflict … rolled back`）。`~/.dsh/config.yaml` 在 DSH 0.2.2-rc.5 中没有任何引用。SkillStar 的 `dsh` 目标却把 `config.yaml` 当主路径、往每个 profile 各写一份，既看不到家目录层，纳管时也不接管别的工具写下的同名行（见 [errors.md](./errors.md) 当日条目）。
- 决策：
  1. `dsh` 目标的主路径改为家目录层 `$DSH_HOME/cordis.patch.yml`；`profiles/*/cordis.patch.yml` 与仍存在的 `config.yaml` 列为 `also_paths`，只读、只回收。
  2. 同步只往主路径写一份（`McpFormat::is_layered`、`BuiltInTargetSpec::write_paths`）。主路径写成功后，其它层里同名的 MCP 行一律移除，不管是谁写的；旧版 SkillStar 写在 `config.yaml` 与 profile patch 里的行因此在下一次同步时迁移。
  3. 发现任一层里的 MCP 行，按 `serverName` 去重，家目录层在前。
  4. 接管保留 SkillStar 不建模的东西：行的 `id`（带 `id` 的定向 patch 继续命中）、`disabled` / `inject` / `intercept` / `isolate`、`config` 里七个受管键之外的字段。行由 SkillStar 重新渲染并追加在家目录层末尾，读成 `!!js` 表达式的值原样写回。渲染结果先与「原行换成受管字段」的语义树比对，不一致就拒绝写入。
  5. 账本仍按 Agent 记：写入位置固定为家目录层，不需要按文件记账；撤回时从全部层回收带 `# skillstar` 标记的行，只有这些是 SkillStar 写的。
  6. 已纳管的服务若仍被不是 SkillStar 写的行注册（例如 magpie 启动时写回），快照产出 `managed_row_shadowed` 告警，一次同步即可再次接管。SkillStar 不阻止别的工具写 DSH。
- 后果：每个受管服务在 DSH 只有一行，且自动覆盖之后新建的 profile；不再写 DSH 不读的 `config.yaml`；纳管来自任意一层的行都只留下一条注册。代价与边界：假定 DSH 读取家目录层（依据 0.2.2-rc.5 的应用包），没有这一层的旧版 DSH 看不到受管服务；原先只住在某个 profile patch 里的服务被纳管后对全部 profile 生效；接管把用户原行的文本换成 SkillStar 的渲染，行内注释随之丢失，滚动备份保留原文件；两个工具同时管 DSH 时仍会互相写回，只能靠告警与「同步全部」收敛。
- 证据：`crates/ss-mcp-hub/src/edit/{dsh_patch.rs,dsh_row.rs}`、`crates/ss-mcp-hub/src/{targets/paths_ext.rs,library/sync.rs,library/discover.rs,formats/toml_yaml_formats.rs}`、`crates/ss-mcp-hub/tests/dsh_layers.rs`、[MCP 文档](./features/mcp/README.md)。

## D-124：MCP 环回路由器与调用监控

- 日期：2026-12-06
- 状态：accepted
- 背景：外部 MCP 服务此前只有「每个 Agent 各写一条直连配置」一种形态：密钥头要写进每个客户端文件；stdio 服务由每个客户端各自拉起；没有任何地方能看到某个工具被调用了多少次、失败在哪。magpie 的 `/mcp/magpie/hub/<agent>`（MCP 路由器）与 `usage.MCPActivityOf`（调用活动）证明了另一种形态：Agent 只认识本机一个端点，服务定义与密钥留在管理域，调用经过该端点留下记录。
- 决策：
  1. 路由器落在 `ss-mcp-hub::router`：仅绑 `127.0.0.1` 的 Streamable HTTP 端点（`POST /mcp/<agent>`、`POST /mcp`），只接受 JSON-RPC 的 JSON 应答，`GET`/`DELETE` 返回 405，带 `Origin` 的请求 403；工具按 `<server>__<tool>` 命名，`tools/list` 聚合与 `tools/call` 路由按最长服务名前缀匹配（对齐 magpie `hubNamed`）。
  2. 路由逐服务可选：`McpServer.route`。同步层在「全局开关打开 + `route` + 非 SSE + 目标支持远程」时写 `http://127.0.0.1:<port>/mcp/<agent>`，并清空命令/参数/环境变量/请求头；否则保持直连。开关与端口在 `config/mcp_router.json`（`ss-core::config::mcp_router`），默认关闭。
  3. 会话按服务懒启动：stdio 首次使用才拉起，闲置 15 分钟关闭；远程保留 `mcp-session-id`，会话过期重新初始化一次；服务定义变化即刻换新会话。
  4. 调用监控落在 `ss-mcp-hub::calls`：每次 `tools/call` 追加一行 JSON 到 `data/mcp/calls.jsonl`（8 MiB 滚动，保留两代），聚合为 24h/7d/30d 活动视图（周期桶、P50/P95、前一周期对比、按服务/工具/Agent/失败归组）。只记录工具名、耗时与错误，不保留参数。
  5. 运行位置：GUI 进程经 `ss_app::mcp_router` 守护（跟随配置热切换，关窗后台保活依赖 D-115），终端前台为 `skillstar mcp route`；CLI 的 `mcp calls` 与 GUI「调用监控」页签读同一份日志。
- 后果：开启路由后密钥只存在 `library.json`；Agent 配置从「每家一条」变成「指向本机一个端点」，SSE 服务与 `claude-desktop` 仍直连。路由器的可用性随 SkillStar 进程：进程退出时已路由服务对 Agent 不可用（与 magpie 相同）；用户可随时关掉开关回退直连，一次同步完成。监控只能看到经过路由器的调用，直连服务显示 0 调用不代表没有失败；历史只保留两代日志。
- 证据：`crates/ss-mcp-hub/src/router/`、`crates/ss-mcp-hub/src/calls/`、`crates/ss-mcp-hub/src/library/sync.rs`、`crates/ss-core/src/config/mcp_router.rs`、`crates/ss-app/src/{mcp_router.rs,cli/mcp_router.rs}`、`crates/ss-mcp-hub/tests/router_sync.rs`、[MCP 路由与调用监控](./features/mcp-router/README.md)。

## D-125：ZCode 的凭据密钥只读系统钥匙串，写入跟随存储方案，令牌口径以官方客户端为准

- 日期：2026-12-06
- 状态：accepted
- 背景：官方 ZCode 4.x 把 `~/.zcode/v2/credentials.json` 的加密从 `enc:v1`（密钥由回退材料推出来）换成 `enc:v2`：随机主密钥另存在系统钥匙串（service `ZCode Credential Encryption`，账号 = 文件绝对路径的 SHA-256），或由 `ZCODE_CREDENTIAL_SECRET` 托管。不读钥匙串就读不了本机凭据，本地导入、切号对账与粘贴导入自升级之日起全部失效。同一份文件里，bigmodel 的业务令牌也换了口径：关联账号（`oauth:linked_bigmodel`）那条优先于登录腿的，登录腿那条会被上游判过期。而 SkillStar 存的是自己那份令牌拷贝，ZCode 令牌又没有可走的刷新。
- 决策：
  1. 读取读两代格式。v2 `os` 源的密钥**只读**系统钥匙串（macOS `/usr/bin/security`、Windows Credential Manager、Linux Secret Service），按 credentials.json 的文件戳在进程内缓存，读不到也缓存；v2 `env` 源读托管密钥；v1 仍按官方的候选顺序试。`SKILLSTAR_TOOL_SYNC_HOME` 沙箱内连读也不做。
  2. 写入不创建、不修改钥匙串条目：这份存储已是 v2 且那把密钥读得到，就按 v2 原样写回；否则写官方 4.x 仍认的 v1。D-072 的「不写钥匙串」不变。
  3. 业务令牌的口径以官方客户端为准：读会话与粘贴导入都取关联账号那条；额度读取分 JWT / 业务两条通道各管各的，一条被拒不连累另一条读回的身份。
  4. 读取被拒后的自愈：官方客户端里是同一个账号、却另有一套令牌时，拿它再读一次，读得回来才落库。不为了「可能更新」换掉手里这套。
- 后果：官方升级后 SkillStar 不再掉队，用户不必为了 SkillStar 去改官方客户端的加密配置；官方客户端换了令牌，下一次刷新自己跟上。代价：macOS 上第一次读会弹一次系统钥匙串授权框（与 Antigravity 读取同类）；Windows 与 Linux 的条目命名按官方自带的 keyring 库约定实现，尚未在真实官方客户端上验证；`os` 源的密文换机器或换路径就解不开，粘贴到别处导入会如实报错。已被标记需要重新登录的旧卡片不参与自动刷新，要点一次卡片上的刷新。
- 证据：`crates/ss-accounts/src/switch/{zcode_store.rs,zcode_store_tests.rs,zcode.rs,zcode_tests.rs}`、`crates/ss-accounts/src/usage/fetch/zcode.rs`、`crates/ss-accounts/src/service.rs`、`crates/ss-accounts/src/service_zcode_tests.rs`、[Accounts 文档](./features/accounts/README.md)、[errors.md](./errors.md)。

## D-126：翻译大模型只用手填接口与密钥，不接账号 OAuth

- 日期：2026-12-06
- 状态：accepted
- 背景：大模型翻译曾可绑定 Accounts 工作台里的账号，用该账号的凭据鉴权，`llm_account_id` / `llm_account_catalog` 就是那时留下的配置字段。绑定让两个域纠缠：翻译能否使用取决于某个账号的登录是否仍有效，账号的增删、令牌过期与刷新都会波及翻译。负责人定下的规则是翻译的大模型只能用「接口地址 + 密钥」，不能用账号里的 OAuth。
- 决策：
  1. 大模型翻译与模型列表只接受三样输入：接口地址（`llm_base_url`，OpenAI 兼容的 chat completions 根地址）、手填密钥（`secrets/translation/api_key`）与模型 id。请求的 bearer 只能是这把密钥。
  2. 翻译不读账号库。`ss-core::translation` 不依赖 `ss-accounts`，桥接层也不为翻译查询账号。没有密钥就是未配置：描述与 `SKILL.md` 的翻译入口按「引擎未配置完整」处理（`descriptions_blocked` 与阅读器的 `blocked` 为真），拉取模型返回 `missing_key`，即使账号页里有带有效令牌的账号。
  3. 配置里没有账号绑定字段。旧 `translation.json` 残留的 `llm_account_id` / `llm_account_catalog` 读取时忽略，下次保存即消失。
- 后果：翻译与账号互不影响，删账号、令牌过期、切号都不会改变翻译，账号域的凭据不会流入翻译请求。代价是用户要为翻译单独准备一把密钥，订阅登录不能顺带给翻译用。以后若要让翻译复用订阅额度，须新写一条决定撤销本条，不得在桥接层加账号回退。
- 证据：`crates/ss-core/src/translation/`（`config.rs` 的 `a_legacy_account_binding_never_loads`、`engine.rs` 的 `llm_translation_without_a_key_or_model_is_refused_before_any_request`）、`gui/native/src/facades/{translation.rs,my_skills_reader.rs,settings_updates.rs}` 的 `a_stored_account_*` 测试、[界面](./features/frontend/README.md)、[Accounts](./features/accounts/README.md)。

## D-127：WorkBuddy 的凭据保护信封不解密，切号不写回，账号走官方浏览器外链登录

- 日期：2026-12-06
- 状态：superseded（第 1、2 条，以及第 3 条里「不动客户端自己的登录」和后果里对应的句子，由 [D-130](#d-130workbuddy-的凭据保护信封用客户端自己的主密钥解切号照它的形状写回) 于 2026-12-07 撤销；第 4、5 条继续有效。以下保留当时的记录）
- 背景：WorkBuddy（腾讯，国内版 `www.workbuddy.cn`）桌面客户端把登录存在 `CodeBuddyExtension/Data/Public/auth/workbuddy-desktop.info`。客户端开着「凭据保护」时（本机实测就是开着），`accessToken` / `refreshToken` / 昵称 / 手机号都是 `{"$wbEncrypted":1,"envelope":"…"}`：解开它要客户端安装时生成的主密钥，主密钥又由一把藏在客户端内部、按版本更换的密钥包着。官方客户端另有给插件用的登录腿（`/v2/plugin/auth/state` 发授权链接，浏览器确认后轮询换票），刷新与额度都是公开的 HTTP 接口；刷新会轮换 refresh token（真机核对）。
- 决策：
  1. 不解凭据保护的信封，不提取客户端的构建密钥。本机导入与粘贴导入读到信封如实报错，指引改走浏览器登录或粘贴明文；客户端没开保护时文件是明文，照常只读导入。
  2. 切号不写回。要写出客户端认的文件就得按它的方案加密，而第 1 条不做这件事；往里写明文或别的形状，轻则客户端不认，重则弄坏它已有的登录。`switch::workbuddy::write` 一律拒绝，文件一个字节都不动；要换客户端里的账号，在 WorkBuddy 里登录。
  3. 账号经官方的插件登录腿进来，拿到的是独立的一套会话，不动客户端自己的登录。轮换后的整套令牌经 `RefreshOutcome` / `UsageOutcome` 回传落库。
  4. 额度以 `billing/meter` 的汇总为准，一池积分一个窗口；池与资源包的对应照官方客户端的代码表，不按数字去对。窗口的时间与是不是到期型也照官方：按期刷新的池读「下次刷新时间」，按份到期的池读「最近到期时间」并记成到期型窗口（取法见 [Usage](./features/usage/README.md) 的 workbuddy 行）。
  5. agent id 取 `workbuddy`，只接国内版；国际版不接。
- 后果：用户的凭据保护设置不被绕过，SkillStar 侧不出现能解客户端存储的代码。代价：这一家在账号工作台里只是「多账号的登录与额度看板」——切不了号记在注册表的 `SwitchDispatch.supported`（账号行的 `supports_switch`），界面的四处切换入口对它一律禁用或不出，`activate` 在刷新任何令牌之前就拒绝（2026-12-07 补：此前卡片照样给一枚可点的播放键，点了先白跑一轮刷新再报错）；开了凭据保护的用户用不了本机导入，要走浏览器登录或粘贴；刷新会轮换 refresh token，本机导入复制的是客户端那套会话，两边各自刷新时旧的那把是否随即作废没有验证，所以推荐浏览器登录；窗口时间已对过真实应用读回的三池与官方客户端的显示（2026-12-06）；企业账号没有验证。以后要给这一家做切号，须新写一条决定撤销第 2 条，不得在 `write` 里悄悄放开。
- 证据：`crates/ss-accounts/src/oauth/agents/{workbuddy.rs,workbuddy_tests.rs}`、`crates/ss-accounts/src/switch/{workbuddy.rs,workbuddy_tests.rs,paths.rs}`、`crates/ss-accounts/src/usage/fetch/{workbuddy.rs,workbuddy_parse.rs,workbuddy_tests.rs}`、`crates/ss-accounts/src/{agents.rs,token_import.rs}`、`crates/ss-accounts/tests/fixtures/workbuddy/`、[Accounts](./features/accounts/README.md)、[Usage](./features/usage/README.md)、[errors.md](./errors.md)。

## D-128：Claude Code 的浏览器登录借官方 CLI，不自己讲它的 OAuth

- 日期：2026-12-06
- 状态：accepted
- 背景：账号工作台此前对 Claude Code 只开「本机导入」与「粘贴令牌」，浏览器登录按钮是灰的，理由是「CLI 没有可供第三方驱动的授权端点」。实际上 `claude auth login --claudeai` 自己就是一条完整的登录腿：授权链接、PKCE、本机环回监听与换票都在它里面，不要求终端，浏览器回不到本机时还接受手贴的授权码。与此同时，复刻它的协议是追不上的：2.1.286 到 2.1.337 之间授权与换票的域名就从 `console.anthropic.com` 换到了 `platform.claude.com`，scope 也变了。magpie 也这样走（它仓库里的记录写明，把 Claude 登录改成直接用 `claude /login` 是用户提的）。
- 决策：
  1. 不在 `ss-accounts` 里写 Claude Code 的授权、换票与回调校验。登录腿是跑官方 CLI：在一个只为这次登录建的配置目录里以 `CLAUDE_CONFIG_DIR` 指过去，跑 `claude auth login --claudeai`，读完它存下的登录再把目录清掉。登录这一步里 SkillStar 自己不向 Anthropic 发任何请求；登录之后的额度读取与刷新照旧是原有的实现。
  2. 不动用户的环境。子进程的环境里剥掉会把登录指向别处的变量（用户自己的配置目录、令牌、端点、浏览器）；用户自己的 `~/.claude` 与 `Claude Code-credentials` 条目不读、不写、不删。macOS 上 CLI 把登录存进钥匙串时，条目按 SkillStar 的临时目录命名，`$USER` 由 SkillStar 定，读完即删。
  3. 链接从 CLI 的「浏览器」手里接：`BROWSER` 指成 SkillStar 写的、只把链接记下来的小脚本，拿到的是回到 CLI 自己监听的那条；CLI 印出来的手工登录链接只作后备。
  4. 粘贴交给 CLI 去做（`授权码#state` 写进它的标准输入，或把环回地址发给它的监听）。SkillStar 只在递进去之前核对这次登录的 `state` 与端口，核对不过当场拒绝、登录继续等。为此会话注册表多了一种「原文粘贴 + 同步校验」的门（`PendingLogin::pair_text`），ZCode 的 scheme 粘贴也改走它。
  5. 登录要的 CLI 不在就如实报错并指向另外两条路，不为它内置任何回退的协议实现。`SKILLSTAR_CLAUDE_CLI` 可以指定可执行文件；测试沙箱把它指向一个不存在的文件，测试永远不会拉起开发机上真装的那个（清掉这个变量反而会让登录腿去 PATH 上找真的）。
- 后果：CLI 改协议不再需要 SkillStar 跟着改，登录页与授权流程都是官方客户端自己的。代价与没验证的部分：登录要等 CLI 起来，「开始浏览器授权」会转一会儿，迟到的结果按对话框的打开批次丢弃；CLI 的输出、钥匙串条目命名与粘贴规矩是读 2.1.337 的二进制得来的，CLI 改了就得跟着对。真机只验证到「拿到链接、连上它的监听、取消后清场」；真实账号的端到端登录、CLI 实际存回的 `claudeAiOauth` 有哪些键、Windows 都没有验证。刷新仍打 `console.anthropic.com`，要不要跟 CLI 一起换端点并带 `scope` 没有结论。弹窗的粘贴框对这一家仍是通用的回调地址占位符：按账号页的约定不给客户端加 id 分支，要改得先给 `LoginStart` 加能力字段。
- 证据：`crates/ss-accounts/src/oauth/agents/{claude_code_login.rs,claude_code_cli.rs,claude_code_paste.rs,claude_code_login_tests.rs,claude_code.rs}`、`crates/ss-accounts/src/oauth/{session.rs,mod.rs}`、`crates/ss-accounts/src/switch/{claude_code_store.rs,claude_code_store_tests.rs,claude_code.rs}`、`crates/ss-accounts/src/{agents.rs,test_support.rs}`、`gui/src/pages/accounts/{addFlow.ts,accounts.test.tsx,accounts.test.host.tsx}`、[Accounts](./features/accounts/README.md)；参照 magpie 的 `internal/provider/claude_signin.go`。

## D-129：自动签到按账号显式开启，只打上游自己的签到接口

- 日期：2026-12-07
- 状态：accepted
- 背景：Qoder CN 每天送一份 100 积分的签到（北京时间 10:00 翻页），此前只能去官方客户端里领。magpie 的做法是账号卡上一行「今日已签到 +100」加一枚「自动签到」开关，后台替用户领。SkillStar 的账号域此前对上游只读：[D-071](#d-071不做-antigravity-语言服务唤醒网关) 拒绝的是伪装网关与合成请求，账号管理与额度刷新严格只读官方或本机额度状态。签到是账号域第一个会改上游日常状态的请求，要么不做，要么先说清它与 D-071 的界线。
- 决策：
  1. 签到只打上游自己的签到接口（查活动列表、按活动号领取），不发任何合成流量，不消耗、不重置额度窗口，D-071 拒绝的那条线不动。D-071 的「严格只读」从此只约束额度；签到是它唯一的例外，别的会改上游状态的日常动作要另写决定（第二个例外是 [D-135](#d-135重置卡可以在账号页花掉一张只打官方客户端自己的那一个接口确认之后才发)：花掉一张重置卡）。
  2. 按账号显式开启，默认关（`Account.auto_check_in`）。不设全局总开关，也不替用户做「都开着」的决定：领到的东西进的是用户在上游的账号。打开时立刻签一次；关掉只清位，上一次的答案留在卡上。
  3. 「今天」以上游的活动为准（`startAt` / `endAt`），不自己翻日历——Qoder 是 10:00 翻页，不是午夜。留档只有一份 `CheckInState`，带 `ask_again_at`（这份答案到什么时候不再作数）；后台唤醒只看它，没到点不发请求。上游直接回答今日状态的（WorkBuddy 的 `today_checked_in`）同样以它为准；它不说今天几点结束，那份答案留到下一个北京时间零点——只用来定何时再问，不是替上游判今天。零点后上游可能还按前一天回答，头半小时里读到的「已签」只留到 00:30 再问一次。
  4. 调度放 Rust 唤醒（`ss-app::checkin_wake`，60 秒一拍），不在壳里另计时；主窗口只隐藏时照跑（[D-115](#d-115桌面宿主扩到-windows关闭窗口改为应用层隐藏两平台一致的常驻)）。为此新增 `ss-app → ss-accounts` 这条依赖边：它与 `skill_wake` 调 `ss-skills` 同形，只为一件事存在，签到怎么做、哪些账号开着全在账号域。
  5. 上游说登录作废（401）就置 `requires_reauth`，自动签到不再碰这个账号；403 与其它拒绝只记一次失败，不置 `requires_reauth`（与额度刷新同一口径）。签到被 401、而同一份凭据还读得到额度（WorkBuddy：只有签到不认第三方的请求，官方客户端的签到带设备令牌）也一样只记一次失败，并说清去官方客户端里签——登录没坏，标成要重新登录是误报。
  6. 自动签到的结果不出通知，卡上那一行在该账号下一次刷新或回到账号页时更新；用户手动按的那一下才有提示。
  7. 首批接 Qoder CN，第二家是 Workbuddy（2026-12-07）。能力是 `AgentSpec` 上的一格（`check_in: Option<CheckInDispatch>`），别家以后填表接入，页面不按客户端 id 分支。
- 后果：用户的账号多了一件每天自己会发生的事，所以它必须是 opt-in 的，而且只碰签到接口。代价与没验证的部分：领取接口（`POST …/me/campaigns/{campaignId}/claim`）只有 magpie 的实现为据，真实回答没抓到过，成功帧按 magpie 的形状解析（`status == "CLAIMED"`，可能包在 `data` 里）；活动列表是真实回答（2026-12-06，已签状态），fixture 原样脱敏落盘。第一次真机领取就是它的验证，回答形状有出入就按真实返回改解析并补 fixture。WorkBuddy 的签到（2026-12-07）真机验证到状态接口与「已签到」时的领取回答——后者是 HTTP 400 + `code 10001`，官方客户端与 magpie 里写的 `1001` 是旧版口的码，照它判会把「已签到」当成失败重试一整天；它的领取成功那一帧同样没抓到过。电脑睡眠错过了，醒来后一分钟内补签。这版没有签到时间设置、桌面通知与 CLI 入口。连签天数只在上游报了的时候写（WorkBuddy 状态回答的 `streak_days`，随「已签」的答案留在 `CheckInState.streak`）：不在本机从签到记录里累加——签到多半发生在官方客户端或别的工具里，本机的记录数不出真实的连签；上游没数、或数的是 0，读数后面什么都不接。
- 证据：`crates/ss-accounts/src/checkin/{mod.rs,qoder_cn.rs,qoder_cn_tests.rs,workbuddy.rs,workbuddy_tests.rs,mod_tests.rs}`、`crates/ss-accounts/tests/fixtures/{qoder-cn/campaigns.json,workbuddy/checkin_status.json,workbuddy/checkin_already_claimed.json}`、`crates/ss-accounts/src/{agents.rs,lib.rs,record.rs,store.rs}`、`crates/ss-app/src/{checkin_wake.rs,bootstrap.rs}`、`gui/native/src/facades/accounts.rs`、`gui/src/pages/accounts/{checkIn.tsx,checkInFlow.ts,checkIn.test.tsx,checkIn.test.host.tsx}`、[Accounts](./features/accounts/README.md)、[boundaries](./boundaries.md)；参照 magpie 的 `internal/provider/{qoder_checkin.go,workbuddy_checkin.go}`。

## D-130：WorkBuddy 的凭据保护信封用客户端自己的主密钥解，切号照它的形状写回

- 日期：2026-12-07
- 状态：accepted（撤销 [D-127](#d-127workbuddy-的凭据保护信封不解密切号不写回账号走官方浏览器外链登录) 的第 1、2 条）
- 背景：D-127 把 WorkBuddy 定成「只读看板」——信封不解、切号不写回，理由是不抠客户端的构建密钥。负责人要的是真正能切（2026-12-07：「要做做真正的能切好」）。对着本机 WorkBuddy 5.12.3（macOS arm64）的源码、程序与登录文件取证（只读），弄清了三件事：
  1. 信封是 AES-256-GCM（`sym-v1`），密钥是一把主密钥的 SHA-256。主密钥不在任何配置或钥匙串里：它是一段编译进 `Electron Framework` 的密钥包，客户端启动时用一段固定的解码循环现场解出来。所以解信封**不需要抠出任何常量**——按指令的形状在用户自己装的程序里找到那段循环，照它自己的寄存器与立即数把同一份密钥包解一遍就行。程序换了版本，读到的就是新版本的密钥；SkillStar 里不出现任何版本的真实主密钥或密钥包。
  2. 客户端的登录是一个文件 `auth/workbuddy-desktop.info`：`{auth, account, accounts, allAccounts}`。`account` 是当前账号的资料，来自客户端登录后向 `/v2/plugin/accounts` 取的那一份（`accounts` 是其中开了插件的，`allAccounts` 是全部）。写入走一个目录锁 `.<文件名>.workbuddy.lock`（等 2 秒、50 毫秒一试、10 秒没动算过期）；它自己登出时留下 `<文件名>.logged-out`。受保护字段里读到明文它照样认，并会自己封好再写回；它还监听登录目录，外部改了文件会应用（后两条读的是源码，没在运行中的客户端上验证）。
  3. 刷新即轮换 refresh token（D-127 时已核对）。切号之后两边拿着同一套会话，谁刷新了，另一边手里的就作废——这才是切号真正的难点，不是加密。
- 决策：
  1. **主密钥从用户自己装的客户端程序里读**（[`switch/workbuddy_build.rs`](../crates/ss-accounts/src/switch/workbuddy_build.rs)）。按 AArch64 指令的形状认出解码循环，寄存器分配、轮数、密钥包的地址与长度都从指令里读，不写死常量；按程序文件的戳记结果，升级才重读。只认得出 arm64 的 macOS 程序；别的平台，或形状变了（换架构、换混淆方式），就读不到——不猜，不硬解，仓库里不放任何版本的真实密钥。
  2. **读**（[`switch/workbuddy_store.rs`](../crates/ss-accounts/src/switch/workbuddy_store.rs)、[`workbuddy.rs`](../crates/ss-accounts/src/switch/workbuddy.rs)）：读得到主密钥就开信封，本机导入、粘贴导入、对账照常。实现与客户端自己的输出逐字节对过（已知答案向量由客户端的实现在同一输入上产出）。读不到主密钥时导入如实报错、指向浏览器登录，不交出半个登录；对账只拿文件里明文写的 uid 给「当前」做记号，没有名字也没有指纹。
  3. **写**：切号照客户端自己登录后的形状写登录文件。账号资料来自读额度时顺手带回来的那一份（`provider_state.clientProfile`，只在还没有能用的资料时才问一次 `/v2/plugin/accounts`；问不到，切号就拒绝并说先刷新额度，文件一个字节不动）。受保护字段能封就封：读得到主密钥、并且这份文件现在就是它封的（或还没有文件）就写信封；读不到、或文件现在是明文，就写明文——客户端读到明文会自己封好。走客户端同一把写锁，原子写入、`0600`，写完读回核对，换了登录就撤掉它的登出标记；写完核对不上，把原文件与标记一起放回去。
  4. **令牌各用各的，共用的一套才联动**。记录自己的令牌能用时就只用自己的，不去动客户端的会话。两种情况联动：SkillStar 刷新之后，客户端文件里若正是被换掉的那把 refresh token，就把新令牌交还给它（挂在注册表的刷新上，每条刷新 WorkBuddy 令牌的路径都从这里过）；记录自己的刷新被拒、而客户端在服务同一个账号时，拿它文件里的那一套顶上——能用就直接用，要刷新就刷它那一把。交还不上只记日志（新令牌在 SkillStar 这边已经生效，客户端下一次刷新会被拒、要重新登录）。
  5. WorkBuddy 能切号：注册表的 `SwitchDispatch.supported` 记回 `true`。这一位与它派生出的界面入口留作机制（域里一律拒绝的动作，界面上不留可点的入口），现在没有记 `false` 的 agent。
- 后果：macOS arm64 上 WorkBuddy 与其余几家一样能切、能导入、能对账；本机真实的登录文件（开着凭据保护）已用从本机程序读出的主密钥只读解开核对过（2026-12-07）。代价与没验证的部分：
  - 读不读得到主密钥取决于客户端程序的样子。它换平台、换架构或换了混淆方式，这一家就退回去：信封解不开（导入报错、对账只剩 uid），切号只写明文——客户端认明文并自己封好，所以切号仍成立，只是 SkillStar 这边读不回它的令牌与指纹。Windows 与 Intel Mac 的客户端程序是另一种指令形状，没有做识别，也**未验证**。
  - 客户端开着时点切换，它会不会把外部写入的登录应用到当前会话，是读源码得出的，**没有在运行中的客户端上验证**；没应用的话要重启客户端才换账号（切号本身不动客户端进程，D-121；WorkBuddy 的桌面端还没有登记 [D-131](#d-131切号后给一键重启客户端重启是一段独立脚本修订-d-121) 的一键重启，要先取证它是不是只在启动时读凭据）。
  - 两边共用一套会话时，客户端正在刷新的同一刻 SkillStar 也去刷新，后到的那个会被拒。SkillStar 这一侧下一次读会拿客户端文件里的新令牌顶上并自行恢复，但那一次的读会失败，记录短暂标成需要重新授权。
  - 从客户端导入、或切换之后，两边共用一套会话是常态；交还失败时客户端要重新登录。这条链路的每一步都有测试，但没有在真实的一对客户端与 SkillStar 上跑过。
  - 客户端升级后若读不出主密钥，报错里带上「认不出这一版 WorkBuddy 的凭据保护」与程序路径；真机只读探针 `cargo test -p ss-accounts --locked --lib the_real_login_file_opens -- --ignored --nocapture` 一次验掉读密钥与开信封两段。
- 证据：`crates/ss-accounts/src/switch/{workbuddy.rs,workbuddy_tests.rs,workbuddy_build.rs,workbuddy_build_tests.rs,workbuddy_store.rs,workbuddy_store_tests.rs,paths.rs}`、`crates/ss-accounts/src/{agents.rs,service.rs,service_sessions.rs,service_tests.rs,token_import.rs}`、`crates/ss-accounts/src/oauth/agents/workbuddy.rs`、`crates/ss-accounts/src/usage/fetch/{workbuddy.rs,workbuddy_tests.rs}` 与 `tests/fixtures/workbuddy/accounts.json`（真实回答脱敏原样落盘）、[Accounts](./features/accounts/README.md)、[Usage](./features/usage/README.md)、[errors.md](./errors.md)。

## D-131：切号后给一键重启客户端，重启是一段独立脚本（修订 D-121）

- 日期：2026-12-08
- 状态：accepted（修订 [D-121](#d-121切号不再自动重启客户端)：切号本身仍不碰客户端进程；「不探测、不退出、不拉起」改为「用户点了才做」）
- 背景：D-121 撤销了 D-120 的「每次切换后自动优雅重启」，代价是 Antigravity 这类只在启动时读凭据的桌面端切号后仍显示旧账号，要用户自己去退出再打开。负责人 2026-12-08 要应用在切号后帮着把客户端关掉再重启，并且这一步是「原子的」（提出时设想用 Lua 脚本）。查证：仓库与本机都没有 Lua，参照的 magpie 也没有——它用的是系统自带的 `osascript`；要的「原子」不来自语言，来自脚本在 SkillStar 之外独立跑完。
- 决策：
  1. **切号不自动重启**（D-121 的这一半不变）。切换成功后，若这一家登记了只在启动时读凭据的桌面客户端、且它此刻在运行，结果里带 `ActivateOutcome.clientRestart`（一次只读的进程表探测）；账号页把入口挂在切换成功的反馈上——主窗口是那条 toast 带一枚「重启客户端」按钮（留 15 秒，悬停时计时暂停），托盘下拉窗里不显示 toast，另给一条带按钮的提示条（同样 15 秒后自己走，可关）。用户不点，什么都不会发生。
  2. **重启是一段独立脚本**，不在 SkillStar 的调用栈里分步做。macOS 上是一次 `osascript`（AppleScript，系统自带，不加依赖）：请客户端按 ⌘Q 的方式退出（至多等它答复 15 秒，没答复不算拒绝）→ 等应用包里一个进程都不剩（主进程、helper、sidecar 都算，至多 30 秒）→ 等 SkillStar 放行 → 拉起。脚本自成进程组、不随 SkillStar 走：SkillStar 中途退出，脚本等不到放行也会把客户端开回来——客户端退净后 20 秒内，但不早于脚本启动后 37 秒（SkillStar 放弃等待之后）。两边对「退了没」的判断不一样：脚本只看窗口在不在，SkillStar 要等应用包里的进程全部退净（写回旧会话的正是 sidecar）；兜底若抢在前面把客户端开起来，凭据核对就会做在一个正在启动的客户端底下。
  3. **凭据只在空窗里动**。SkillStar 看到客户端的应用包里一个进程都不剩，才在这家的 `AgentRefreshLock` 里读回客户端凭据；等到轮次后再看一眼进程表，客户端已经回来了（脚本的兜底、用户自己打开）就不核对，如实报「没核对过」。核对是：不是刚切的账号（客户端退出前把内存里的旧会话写了回去）就按切号自己的那几步再写一遍并读回；写不进去或没生效，就把客户端原先那份放回去（与切号同一个回滚），原因留给结果，客户端照常拉起。然后写下放行标记，脚本才拉起客户端；10 秒内没起来由 SkillStar 自己开一次，再没起来请 Finder 代开（D-120 留下的最后手段）。新进程稳定存活 2 秒才算回来了。
  4. **不强杀、不勉强**。客户端不肯退（有确认框、卡住，30 秒内窗口没关）、窗口关了但有进程迟迟不退，或系统拒绝替它发退出，都作罢并如实报是哪一种：凭据保持切号写完的样子，能退的照退、不勉强任何进程。被强杀过的 Antigravity 拉不起来（[errors.md](./errors.md)），D-120 留下的这条禁令不变。
  5. **首批只有 macOS 上的 Antigravity**，登记在 `AgentSpec.desktop`。别的 agent、别的平台要接，先取证它的桌面端确实只在启动时读凭据，再登记；Windows 与 Linux 这一版没有重启通路（不给按钮）。
- 后果：切 Antigravity 后点一下就换好账号，不必自己去退出再打开；什么时候打断客户端里在跑的任务由用户决定。代价与没验证的部分：
  - macOS 上替用户发「退出」要过系统的「自动化」授权，第一次点时可能弹。发布产物是未签名的安装包（macOS 是 ad hoc 签名的 `.app`，见 D-133），弹不弹、记在谁名下由系统按应用身份决定；被拒时按原因报错并指向系统设置。
  - 重启在途时占着账号页的单动作锁（切换、删除、签到都等它）：空窗里那一遍核对按「这次切的账号」写凭据，期间再切别的账号会被它盖回去。
  - 认客户端靠进程表里可执行文件的全路径（`ps -axo pid=,comm=`），只在 macOS 27.2.1 上看过是这个样子；别的版本上若只给文件名，认不出运行中的客户端，结果是**不给入口**，不会误伤。
  - 脚本的机制 2026-12-08 在本机（macOS 27.2.1）用系统「计算器」当替身、经真实代码路径（进程表、脚本、编排）实跑过两条 `#[ignore]` 探针：放行后重启全程约 3 秒；等不到放行时脚本过了普通宽限还在等，37 秒才自己把计算器拉了回来。**Antigravity 本身没有跑过**（当时没开着），用户在真实账号上的首次点击才是端到端验证；它退出要多久、会不会弹确认框、sidecar 会不会随窗口一起退，也没量过——后者是这条通路在真机上最可能出岔子的地方（出了岔子会报「窗口关了但有进程没退」，不核对凭据、客户端原样打开，不会写坏任何东西）。
  - 客户端退出时会不会把旧会话写回钥匙串，此前一直是「仍未确认」；第 3 条让这件事不再取决于运气，但真遇上并被重新写入的那一帧还没见过（只有注入式测试）。
- 证据：`crates/ss-accounts/src/switch/{client_restart.rs,client_restart_macos.rs,client_restart_tests.rs}`、`crates/ss-accounts/src/{agents.rs,lib.rs,service.rs,service_tests.rs}`、`crates/ss-core/src/infra/paths.rs`、`gui/native/src/facades/accounts.rs`、`gui/src/pages/accounts/{clientRestartFlow.ts,state.ts,bridge.ts,types.ts,quotaPopover.tsx,quotaPopoverParts.tsx,accounts.test.tsx,accounts.test.host.tsx,quotaPopover.test.tsx,quotaPopover.test.host.tsx}`、`gui/src/services/translation.ts`、[Accounts](./features/accounts/README.md)。

## D-132：生产代码不 unwrap、不 expect、不 panic，失败不静默丢弃；unsafe 与豁免都写明理由

- 日期：2026-12-08
- 状态：accepted
- 背景：棘轮规则只让「全仓库实测为 0」的 lint 进 `[workspace.lints.clippy]`，`clippy::unwrap_used`（2744 处）和 `clippy::expect_used`（689 处）一直因此留在表外（表里的旧注释记的就是这两个数）。结果是生产代码里的 panic 点、`let _ =` 吞掉的失败、没写理由的 `#[allow]` 和没写 `// SAFETY:` 的 `unsafe` 都只能靠人看。ohmyrust 的 audit 也帮不上：它按文件名猜「是不是测试」，`*_tests.rs` 全算成生产代码，报出三千多条没法用的 error。
- 决策：
  1. **生产代码里 `.unwrap()` / `.expect()` / `panic!()` / `unreachable!()` 一律是编译错误**：`unwrap_used`、`expect_used`、`panic`、`unreachable` 进 `[workspace.lints.clippy]` 的 `deny`（2026-12-08 实测 lib 与 bin 目标为 0）。确实证明了的不变量（编译期常量能解析的正则、不会失败的序列化）写 `#[expect(clippy::…, reason = "…")]`：过期即报 unfulfilled，不会积灰。锁被污染时不做恢复而是 `expect`，每处的 reason 写明为什么带着半截状态继续跑比中止更糟。
  2. **可失败调用的结果不静默丢弃**。要给上层就 `?`；确实可以丢的，写 `<expr>.ok();` 并用一句话说明为什么可以丢，或者记日志。日志分两档：自己会好的（缓存没写上、空目录没删掉）记 `debug`，丢了用户会有感觉的（回滚没做成、明文凭据没存回去）记 `warn` / `error`。测试之外不再出现 `let _ = <可失败调用>`。
  3. **每个 `unsafe` 块上方有 `// SAFETY:`，每个 `#[allow]` 带 `reason`**：`undocumented_unsafe_blocks`、`allow_attributes_without_reason` 进 `deny`（2026-12-08 实测全目标为 0，测试也算在内）。
  4. **测试怎么放行**。`clippy.toml` 的 `allow-unwrap-in-tests` / `allow-expect-in-tests` / `allow-panic-in-tests` 管 `#[test]` 函数体和带 `#[cfg(test)]` 的项；它们够不到的地方由带 reason 的 `allow` 放行：crate 根的 `#![cfg_attr(test, allow(…))]`（测试模块里的辅助函数）、`tests/` 与 `benches/` 每个文件顶部的 `#![allow(…)]`、`test-support` 模块自己的 `#[allow]`（它在 lib 构建里也会被编出来）。
  5. **测试里改环境变量，一个测试二进制一把环境锁**，改的期间一直持着；守卫类型把 `MutexGuard` 存成字段，不靠调用方记得先拿锁。锁的定义处写明它保证什么（写不重叠）、不保证什么。
- 后果：
  - 新增的生产 `unwrap` / `expect` / `panic!` / 无理由 `allow` / 无注释 `unsafe` 在 `cargo clippy --workspace --all-targets` 直接报错，CI 与 pre-push 的棘轮都会拦；默认 clippy 诊断降到 0，`scripts/internal/clippy_baseline.txt` 同步下调。
  - 清理时顺带修了三处行为，不是风格问题：URL 脱敏失败时不再原样回显带凭据的地址（fail closed）；MCP 路由的健康探针设不上读超时就按不健康处理；`ctrl_c` 监听出错时路由不再退出。
  - 环境锁只保证「写不重叠」。只读环境、不拿锁的测试仍可能在另一个测试改到一半时读到旧值（glibc 上这是数据竞争；macOS libc 与 Windows 的环境读写自带锁）。要堵上得把整套测试串行化，没有做。
  - ss-core 与 ss-marketplace 的测试二进制原本各有两把互不相干的环境锁，`repo_favorites` 集成测试改 `SKILLSTAR_DATA_DIR` 时没拿锁，这次已并掉 / 补上（[errors.md](./errors.md)）。
  - ohmyrust audit 的豁免写在 `.ohomyrust/project.json`，只豁免它的扫描器看不见的地方（`*_tests.rs` 当成生产、path 依赖名里带 `-git`、`nsh` 生成的 `gui/.nsh/`、只读块上方两行找 `SAFETY:`），真正的约束由 clippy 执行。三类判断型 warn 没豁免、也还没做：`RAW_BOOL_PARAM`（104 个布尔参数，改成枚举是一次全仓库的 API 改名）、`CLONE_DENSITY`、`TOKIO_FULL_IN_LIB`。
- 证据：`Cargo.toml` 的 `[workspace.lints.clippy]`、`clippy.toml`、`scripts/internal/{check_clippy_ratchet.sh,clippy_baseline.txt}`、`.ohmyrust/project.json`；生产口径的实测命令 `cargo clippy --workspace --lib --bins --locked -- -W clippy::unwrap_used -W clippy::expect_used -W clippy::panic -W clippy::unreachable -W clippy::allow_attributes_without_reason -W clippy::undocumented_unsafe_blocks`（0 条）。

## D-133：Release 只发三平台安装包，不发裸二进制

- 日期：2026-12-08
- 状态：accepted
- 背景：到 v0.0.3 为止，Release 挂的是 `skillstar` 可执行文件：用户要自己放进 PATH；macOS 上没有 `.app`，Dock 里是通用图标，登录项和通知没有稳定的身份；Windows 上开始菜单项、卸载项、覆盖升级都得手工。D-091 退掉的是签名安装包和 Tauri 更新器，从没决定过「只发二进制」，`release.yml` 里那句「不要加安装包」是当时顺手写的。
- 决策：
  1. **Release 的资产只有安装包**，只发 Windows、macOS、Linux 三个系统：macOS 两种处理器各一个 `.dmg`（`SkillStar.app`，ad hoc 签名），Windows x64 一个 Inno Setup 安装器，Linux x64 一个 `.deb` 和一个 `.rpm`。不再上传 `skillstar` 可执行文件，不发其它平台。
  2. **打包逻辑在 `scripts/release/`，一个系统一个脚本**；`.github/workflows/release.yml` 只负责构建、调用和上传。脚本都能在本机或容器里手跑，先于 CI 验证。
  3. **形状照 nsh 自己的 `nsh package`**（nsh-cli 的 `windows.rs`）：按当前用户安装、不需要管理员权限，Windows 装进 `%LOCALAPPDATA%\Programs\SkillStar`，AppId 用 `gui/nsh.json` 的 `id`，升级时关掉常驻中的应用再覆盖，卸载时带走登录项和通知注册、不动用户数据。
  4. **`skillstar.exe` 带图标和版本信息**：根 `build.rs` 用 `embed-resource` 嵌入；嵌不了只告警、不挡构建（没有资源编译器的机器照样能编译），`windows-installer.ps1` 打包前核对，缺了就不出安装器。
  5. **资产名和产品代码共用一张表**：「关于」页的升级卡片按文件名打开本机系统的安装包（`ss-core::infra::release_check` 的 `RELEASE_ASSETS`），测试 `asset_templates_match_the_packaging_scripts` 盯住脚本里的文件名模板和这张表。
  6. **都不签名**：仓库没有证书。版本检查不另设签名清单；安装包的完整性靠 GitHub Release 给每个资产登记的字节数与 SHA-256 摘要核对，后台下载与应用内安装见 [D-138](#d-138应用更新在后台静默下载用户点了才安装并重启)。
- 后果：
  - 用户拿到能装、能卸、能覆盖升级的程序。未签名的代价写进了 README：macOS 首次打开要在「系统设置 → 隐私与安全性」放行，Windows 有 SmartScreen 提示，Linux 的包没签名。
  - macOS 的命令行在 `SkillStar.app/Contents/MacOS/skillstar`，要全局可用得自己建软链；Windows 安装器默认把安装目录加进用户 PATH；Linux 这条腿只有 CLI。
  - tag 跑的是 tag 指向的提交里的 workflow，打不出来就没法为那个 tag 修，所以改过打包脚本或 workflow 先空跑（`workflow_dispatch`，不勾 `publish`）再打 tag。
  - 从裸二进制换成 `.app` 后，macOS 按新的应用身份记系统权限（通知、自动化授权），可能重新问一次。这一条是按 TCC 的规则推断的，没有在真机上从旧版升过来试过。
- 证据：`scripts/release/`、`.github/workflows/release.yml`、`build.rs`、`crates/ss-core/src/infra/release_check.rs`、[Platform](./features/platform/README.md#updater-与发布)。

## D-134：发版流水线不重复已做过的事：tag 用空跑的安装包，无产品改动的提交走 CI 快路径，nsh 的桥构建进缓存

- 日期：2026-12-08
- 状态：accepted
- 背景：发 v0.0.4 时量到的三处空转。① 空跑在一个提交上建好了四份安装包，tag 打在同一提交上又原样建一遍，Windows 一条腿 36 分钟。② 只改一行发布脚本的提交也让 `ci.yml` 和 `windows-ci.yml` 从头跑（Windows 那条 58 分钟），而 tag 必须等它们变绿；当天为此重来了两轮。③ nsh 把桥的 Rust 构建放在 `gui/target`，不在 rust-cache 存取的 `target/` 里，每个任务都从零编，Windows 上 15 分钟。
- 决策：
  1. **tag 复用空跑的产物**。`release.yml` 在构建腿之前先跑 `scripts/release/reuse-dry-run.sh`：找同一提交上成功的手动运行，四份 `installers-*` 产物齐全且没过期，下载、按种类和版本核对，挂到草稿上，构建腿跳过。找不到可用的就回 `reused=false`，腿照旧构建；这个任务不为「没有空跑」判红。
  2. **CI 快路径**（规则在 `scripts/internal/ci_scope.sh`，两个 CI workflow 各有一个 `scope` 任务）。同时成立才跳过编译、测试和 lint：是往 main 的 push；本 workflow 最近一次成功运行的提交是本次提交的祖先；两者之间只改了没有任何门读的文件，即 `docs/`、`*.md` 和 `.github/workflows/release.yml`。只改 `scripts/release/` 时另跑读它的那一个 Rust 测试，读清单和文档的结构守卫每次都跑。需要工具链的门跟产品一起跳过，页面导入守卫算在这一类里（它靠 `nsh check` 取文件图），所以快路径上工具链、nsh 和 Cargo 缓存一概不装。PR、手动触发和别的分支没有快路径。
  3. **nsh 的桥构建进工作区的 `target/`**。工具链动作在恢复缓存之前设 `CARGO_TARGET_DIR`，nsh 照它走（实测：它调 `cargo build` 时不带 `--target-dir`，并到这个目录下找编出来的程序），桥的依赖随 `target/` 一起被 rust-cache 存取。顺序是有意的：rust-cache 把名字以 `CARGO` 开头的环境变量算进键，而键已存在就永不重写，所以这个设置必须排在恢复缓存之前，键才会变一次，之后存的才带着桥的依赖；排在后面则键不变，桥的依赖永远进不了缓存。
- 后果：
  - 在空跑过的提交上打 tag，Release 从「最长的一条腿」变成几分钟的下载和上传。空跑因此成了打 tag 的前提而不只是建议：之后又推了提交就得重新空跑，否则 tag 上照旧构建，不会出错，只是慢。查找、下载、核对和上传都在本机对着真实的空跑验过（上传是对一个临时草稿，首次和覆盖各一次；下载下来的文件被动过就拒绝）；只有 workflow 里的接线要到下一次发版才第一次真跑。
  - 快路径的绿是「上一次绿的基础上只动了不相关的东西」，不是重新跑过。被新 push 取消的那次运行不算绿，所以叠在没检查过的产品改动上的文档提交照样全量。
  - 快路径的两种情况都在干净的 runner 上跑过（把判定换成固定答案，其余步骤原样）：只改文档 59 秒出绿（Windows CI 37 秒），只改打包脚本 1 分 45 秒。判定本身用任务令牌和真实 API 验过三种模拟提交（只改文档、只改打包脚本、改了源码）。
  - 「不算产品」的清单只能收着加：新增一条路径之前先搜测试里谁读它。`scripts/release/` 就是查过才知道有测试盯着。
  - 各任务的缓存多存一份桥依赖的 debug 产物：CI 的三份实测从 0.92 / 1.35 / 1.61 GB 涨到 1.72 / 1.94 / 2.12 GB（Linux / macOS / Windows），发布腿 macOS 0.67 → 1.01 GB、Linux 0.31 → 0.75 GB、Windows 0.77 → 1.14 GB，合计贴着仓库缓存 10 GB 的上限，用得少的先被淘汰。缓存留下的是依赖，不是整个构建：整条 CI 从 46 分 51 秒降到 24 分 16 秒，macOS 任务的 nsh 步从 37 分 19 秒降到 18 分 30 秒，Linux 的两步合计从约 20 分钟降到 9 分 26 秒，Windows CI 从 50 分 36 秒降到 30 分 14 秒（nsh 步 40 分 09 秒 → 22 分 44 秒），都是 2026-12-08 在同一提交上冷、热各跑一遍量到的；剩下的是工作区自己的 crate，rust-cache 存之前会清掉它们，所以每次照编。
  - 键变过一次之后，每个任务的第一轮是冷的，之后才精确命中、不再重复保存。冷的原因在缓存动作本身：它的恢复键带着环境哈希（`v0-rust-<任务>-<系统>-<架构>-<环境哈希>`），环境一变就没有可匹配的旧快照——键变化的那一轮，main 上的三个 CI 任务和四条发布腿都报 `No cache found`。所以动工具链或 `CARGO*` 变量的那个提交，CI 要按冷的等（当天 CI 42 分钟、Windows CI 38 分钟）。
- 证据：`.github/workflows/{ci.yml,windows-ci.yml,release.yml}`、`.github/actions/{ci-scope,setup-toolchain}`、`scripts/internal/{ci_scope.sh,test_ci_scope.py}`、`scripts/release/reuse-dry-run.sh`、[Platform](./features/platform/README.md#updater-与发布)。

## D-135：重置卡可以在账号页花掉一张，只打官方客户端自己的那一个接口，确认之后才发

- 日期：2026-12-09
- 状态：accepted
- 背景：Codex、ZCode 与 Antigravity 把「重置额度窗口」的机会做成重置卡攒在账号里。账号卡此前只读展示手里的张数与逐张的到期时刻（[D-108](#d-108账号管理重建与-nsh-账号页) 落地时把主动花卡划在范围外），要用掉一张只能去官方客户端。[D-129](#d-129自动签到按账号显式开启只打上游自己的签到接口) 写明签到是 [D-071](#d-071不做-antigravity-语言服务唤醒网关)「严格只读」的唯一例外，别的会改上游状态的日常动作要另写决定——花卡正是这样一个：它消耗用户在上游的一件东西、重置一个额度窗口，正是 D-071 拒绝的「主动消耗或重置配额」要做的事，区别只在走不走官方接口。
- 决策：
  1. 只打官方客户端自己发的那一个接口，请求与答复照官方客户端的代码写（Codex 的 `rate-limit-reset-credits/consume`、ZCode 的 `coding-plan/reset/use`）；不发合成流量，不伪装网关，D-071 拒绝的那条线仍然不动。D-071 的「严格只读」从此只约束额度读取；会改上游日常状态的只有签到（D-129）与花卡（本条），再有要另写决定。官方客户端没有「用掉一张」这个动作的，不自己造。
  2. 只有用户点的那一下会花卡：账号卡上重置卡的「N 张」读数是入口，点了先过共享确认卡的警告形态（`danger`，与删除账号、卸载同一套——这一下不可逆），按了「使用」才发请求。没有后台自动花卡，没有定时花卡，没有 CLI 入口。花掉不退，所以不省掉确认这一步；两种卡都能花时先在确认卡里选用哪一种。
  3. 能力是 `AgentSpec` 上的一格（`reset_card: Option<ResetCardDispatch>`），页面只读 `AccountView.supports_reset_card`，不按客户端 id 分支。首批接 Codex 与 ZCode。Antigravity 不接：它的领取（官方语言服务的 `claimBankedQuotaReset`）要逐张的 `reset_id`，额度汇总里没有这个字段，没有真实样本就接不上——照旧只读。
  4. 收场以上游为准，不替上游断言花没花。上游的回绝（此刻没有可重置的额度、没有可用的卡、同一次请求已经花过）是三种结果而不是错误，卡原样留着；问不到上游、或答复认不出，按调用失败报错并把原话交给用户，报错之前先重读一遍额度，卡上的张数不停在花之前的那份。花掉了之后的重读读不回数字也不算失败——卡已经花了，报错撤不回它：读数留在花之前的那一份，原因跟着结果走。
  5. 处理是异步的（ZCode）就照官方客户端的节奏等：发之前先读基线，发完按同样的间隔读确认；等到了是花掉了，没等到如实报「没等到」。
- 后果：用户的账号多了一件点一下就不可逆的事，所以入口只在能花、手里还有卡的账号上出现，确认卡走警告形态，上面写明花哪一种、回满哪个额度、用掉不退。代价与没验证的部分：两家的请求与答复形状都取自官方客户端的静态取证（ZCode 4.2.0 的 `useCodingPlanReset`、Codex rust-v0.175.0 的 `consume_rate_limit_reset_credit`），**真实的「花掉」答复没有抓到过**——抓一次就要真花一张卡。解析按官方代码写、用合成的答复钉住；第一次真机花卡就是它的验证，形状有出入就按真实返回改解析并补 fixture。Antigravity 的接口形状只有官方 proto 为据，同样没有真实样本。这一版不在托盘下拉窗里直接花：点了先回主窗，确认卡只画在主窗；分享的长截图里那一枚只是读数。
- 证据：`crates/ss-accounts/src/reset_card/{mod.rs,codex.rs,codex_tests.rs,zcode.rs,zcode_tests.rs,mod_tests.rs}`、`crates/ss-accounts/src/live_tokens.rs`、`crates/ss-accounts/src/agents.rs`、`gui/native/src/facades/accounts.rs`、`gui/src/pages/accounts/{resetCard.tsx,resetCardFlow.ts,resetCard.test.tsx,resetCard.test.host.tsx}`、[Usage](./features/usage/README.md#花掉一张重置卡use_reset_card)、[Accounts](./features/accounts/README.md#花掉一张重置卡)、[boundaries](./boundaries.md)。

## D-136：账号的凭据种类记在账号记录上

- 日期：2026-12-12
- 状态：accepted
- 背景：受管账号此前只有一种凭据——一套会过期的 OAuth 令牌，账号模型里没有「这一行拿什么证明自己」这一格。OpenCode 的官方客户端（`@opencode/cli` 2.5.1）在同一个 integration 下挂两种认证方式：设备授权的浏览器登录，与「API key (service account)」，两种存在同一张 `credential` 表里、争同一行「当前」。接 OpenCode 时要么把 API key 塞进令牌的位置并靠「有没有 refresh token」去猜，要么把种类明写出来；前者会让刷新、过期、失效后的去处（重新登录还是重新粘贴）都建立在推断上，而且每加一家这样的客户端都要再猜一遍。
- 决策：
  1. 凭据种类是账号记录上的一等字段（[`credential.rs`](../crates/ss-accounts/src/credential.rs) 的 `CredentialKind`：`oauth` / `api-key`），跟 `Account` → `IndexEntry` → `AccountView` 一起走，也是导入、额度读取与切号写回入参（`ImportedToken` / `LocalCredential` / `Credentials` / `SwitchRequest`）上的一格。缺省是 `oauth`：这个字段出现之前的每一条记录都是登录得来的，读旧账号库不需要迁移。两个拼写是账号库、桥与界面共用的契约（`api-key` 的短横线写死，不靠 kebab-case 的自动改名）。
  2. 一个客户端有两种凭据时接成**一个 agent 加一格种类**，不拆成两个 agent：同一个客户端、同一张凭据表、同一行「当前」，拆开「当前在服务谁」就对不上。
  3. API key 存在 access token 的位置上，没有 refresh token、没有过期时刻，刷新这一步对它什么都不做；被上游拒了是 `AuthRequired`，只能重新粘贴，界面不说「重新授权」。
  4. 哪家收 API key 由注册表说（`AgentSpec.api_key`，桥下发 `AgentRow.supportsApiKey`），页面不按客户端 id 分支。入口复用添加弹窗已有的粘贴页：收 key 的那家，这一页改说 API key。今天只有 OpenCode 收，由测试点名。
  5. OpenCode 的取证口径不变：请求与答复照官方客户端写；真机只验证过的那一部分照实写进文档，没走通的逐项登记（见 [Accounts](./features/accounts/README.md#验证)），fixture 由真实返回脱敏落盘，没有真实样本的注明是合成的。旧版本客户端留下的 `opencode-go` 那一族凭据只读不写。
- 后果：刷新、过期与失效后的去处都读这一格，不再推断；后来再有「两种凭据」的客户端只需要在自己的注册项上标一格。代价：账号记录多一个字段（旧记录靠缺省值读通），全链路的入参多一格；界面上 API key 的行多一枚徽章。没验证的部分（2026-12-12）：OpenCode 的设备授权登录与刷新、切号写回后正在运行的客户端会不会立刻换过来，都只在静态取证的层面上成立；额度读取的两条路已在真实账号上走过，仍没走通的逐项以 [Accounts](./features/accounts/README.md#验证) 为准。
- 证据：`crates/ss-accounts/src/credential.rs`、`record.rs`、`store.rs`、`token_import.rs`、`agents.rs`（`opencode_is_the_one_agent_with_an_api_key_leg`）、`oauth/agents/opencode.rs`、`usage/fetch/opencode.rs`、`switch/opencode.rs`、`gui/native/src/facades/accounts.rs`、`gui/src/pages/accounts/{addFlow.ts,card.tsx,credentialKind.test.tsx}`、[Accounts](./features/accounts/README.md#opencode一个-agent两种凭据)、[Usage](./features/usage/README.md#每家端点与解析)。

## D-137：桌面界面从 nsh 迁往 GPUI Kit

- 日期：2026-12-15
- 状态：accepted（2026-12-15 切换产品入口，2026-12-17 完成旧界面清理；2026-12-23 已由 [D-144](#d-144桌面界面从-gpui-kit-迁往-native-shellnsh的纯-rust-形态) 取代）
- 背景：用户要求「nsh 迁移到 https://gpui-kit.com/」。今天的桌面界面是 nsh（[D-110](#d-110nsh-成为唯一桌面应用框架并下线所有历史原型壳)）：TSX 视图（`gui/src`）+ `ss-gui-bridge` 的 JSON 原生桥（`gui/native`）+ `ss-gui-host` 的 AppKit/Win32 宿主（`gui/host`）。GPUI Kit 1.0.0（gpui-base + gpui-component + gpui-kit-assets）是 GPUI 之上的纯 Rust 桌面 UI 框架：视图、状态、事件、测试都在 Rust 进程里，不需要 TSX 编译，也不需要 JSON 桥。
- 决策：
  1. 桌面界面改用 GPUI Kit：新建 `gui/kit`（crate `ss-gui-kit`）承载全部界面，直接调用 `ss-*` 的域 facade（不再有 `ss-gui-bridge` 那层 JSON 边界）；产品入口 `src/main.rs` 在切换时从 `ss_gui_host::run` 换成 `ss_gui_kit::run`。
  2. 分阶段迁移、每阶段单独可回退：先新 crate 与空壳窗口，再壳与主题、再七个页面（按小到大）、再平台能力、最后切换。切换之前 nsh 界面仍是产品界面，各阶段门禁必须保持绿。
  3. 工具链随之上调：`rust-toolchain.toml` 的 channel 升到 1.100.x、`workspace.package.rust-version` 升到 1.100 —— GPUI Kit 要求 Rust 1.100+（gpui-pre-macros 0.3.16 的 `str::trim_prefix`）。
  4. 切换后删除 nsh 全套：`gui/src/**`、`gui/App.tsx`、`gui/native`、`gui/host`、`gui/nsh.json`、`gui/.nsh` 与 nsh-* 依赖；CI 与发布脚本不再装 nsh，界面测试从 `nsh test gui` 换成 GPUI Kit 的 `#[gpui_kit::test]`。
  5. 切换第一步（2026-12-15 已做）：`src/main.rs` 的 `launch_gui` 已改调 `ss_gui_kit::run`，根 `Cargo.toml` 的 target 依赖从 `ss-gui-host` 换成 `ss-gui-kit`，`docs/boundaries.md` 与 `check_workspace_deps.py` 的边同步。
  6. 2026-12-17 清理剩余的账号页与测试源码，移除旧框架的检查和例外配置。CI 通过 Rust workspace 测试界面，发布流程从根清单读取产品版本。
- 后果：界面与域逻辑同在一门语言里（不再有 TSX↔Rust 的 JSON 边界），GPUI Kit 的组件与主题词汇直接可用；代价是一次大改（`gui/src` 约 10.6 万行 TSX，含 2.9 万行测试）、工具链与依赖全量上调（Cargo.lock 675 → 1058 个包）、CI 编译更重。GPUI Kit 没有系统托盘 API：托盘额度窗、常驻与单实例（[D-115](#d-115桌面宿主扩到-windows关闭窗口改为应用层隐藏两平台一致的常驻)）要在平台层自研或另找实现，迁移前先验证。没验证的部分以迁移工作稿的记录为准。
- 证据见[产品入口](../src/main.rs)、[桌面界面](../gui/kit/src/lib.rs)、[构建检查](../tests/host_bundle_build.rs)和 [CI](../.github/workflows/ci.yml)。

## D-138：应用更新在后台静默下载，用户点了才安装并重启

- 日期：2026-12-17
- 状态：accepted（修订 [D-103](#d-103应用版本检查为-check-only共享-github-api-冷却) 里「应用永不下载或替换二进制」；检查与冷却部分当时不变，冷却部分后来由 [D-139](#d-139匿名-github-额度里技能更新检查给版本检查让路) 修订）
- 背景：用户要求「升级模式要是后台静默下载，不是跳转 github 下载」。按 D-103，版本检查只提示，再用系统浏览器打开安装包：要离开应用、等下载、自己装。Release 只发安装包（[D-133](#d-133release-只发三平台安装包不发裸二进制)），而 GitHub 给每个资产登记着字节数和 SHA-256 摘要，拿它就能核对下载到的安装包，不需要另设签名清单或 updater endpoint。
- 决策：
  1. 检查到本机能装的新版本，安装包就由应用在后台从 GitHub 下载（`ss-core::infra::release_update`）：直连资产的 `browser_download_url`、断点续传、按 Release 登记的字节数与摘要核对，落在 `cache/app-updates/`。下载不经加速源，用户的代理配置照常生效。
  2. 下载不等于安装：安装由用户在关于页或提示条上点「安装并重启」触发。域层复核暂存的安装包，在运行中的那份旁边展开并核对（macOS 读 `SkillStar.app` 的版本号、验 ad hoc 签名；Windows 运行 Inno Setup），然后启动一个脱离应用的脚本并退出；脚本等这个进程退出后换包、拉起新版本。退出之后换包失败时，脚本把原来的应用拉回来，并把原因留给下次启动去说。
  3. 只有能替换自己的那份才这么升级：从 `.app` 里运行的 macOS（Gatekeeper 的转置副本不算）和 Windows。裸可执行文件和 Linux 照旧给发布页链接。
- 后果：升级不再离开应用；代价是多一套后台下载和两份换包脚本要维护，失败路径各自兜底。安装包不签名，安全性整个落在摘要核对上：本地的检查记录被改写，等同于本地已被攻破，和二进制被替换是同一级的事。macOS 27.2 上实测过（2026-12-17，ad hoc 签名的 `.app` 放在 `/Applications`）：系统没有拦「应用替换自己」，换包、清掉旧版本、拉起新版本都成；别的系统版本上如果被「应用管理」保护拦下，脚本会拉回原应用，提示条指引用户放开后重试。Windows 这条路径只过了编译，没在真机上走过。
- 证据：`crates/ss-core/src/infra/release_update/`（`tests.rs` 里有回环下载和 macOS 真实换包的用例）、`crates/ss-app/src/release_check_wake.rs`、`gui/kit/src/shell/update.rs`、`gui/kit/tests/settings_update.rs`。

## D-139：匿名 GitHub 额度里，技能更新检查给版本检查让路

- 日期：2026-12-18
- 状态：accepted（修订 [D-103](#d-103应用版本检查为-check-only共享-github-api-冷却) 里两者共用一份冷却的部分）
- 背景：0.3.2 及之前的关于页长期显示「检查更新失败：GitHub API rate-limit cooldown is active」。`api.github.com` 对未登录请求按出口 IP 每小时只给 60 次，技能更新检查和版本检查都在花这一份，而且每个请求都计数，带 ETag 的 `304 Not Modified` 也算——文档原先写的「304 不消耗配额」是错的。技能检查一轮几十个请求（本机 53 个技能实测 24 个），每次启动和每个检查间隔各跑一轮，一小时两三轮就把额度用光；版本检查随后吃到的 403 被一律当成限流、写死一小时冷却，冷却里的手动检查直接回「cooldown is active」。失败结果还算「24 小时内查过」，后台不再补查。
- 决策：
  1. 额度读数只有一处：`ss-core::infra::github_http` 读每次**直连** `api.github.com` 应答的 `x-ratelimit-remaining` / `x-ratelimit-reset`，记进 `state/skills/github_api_cooldown.json`；加速源的应答不读。
  2. 应答自己说是限额（`x-ratelimit-remaining: 0`、429、带 `Retry-After` 或正文写明 rate limit 的 403）才是额度花光，冷却到 GitHub 给的 `reset` 为止，没有 reset 才按一小时；别的 403 是普通失败。
  3. 花光期间两者都不请求 API。额度只剩 10 次（`YIELD_BELOW`）时技能更新检查也让路、直接走克隆，把余下的留给版本检查；已登录 GitHub App 时技能检查走 5000 次/小时的认证额度，不受此限。
  4. 版本检查被额度挡住时回 `RateLimited`（带恢复时刻），不覆盖上一份记录——它可能还在供着下载；后台唤醒每 5 分钟评估一次，冷却结束后自动补查，失败的检查 10 分钟后重试，都不被检查的间隔压住。
- 后果：版本检查每小时至多一个请求（启动时另算一次），在给版本检查留下的 10 次额度里总能排上；代价是额度见底时技能更新检查退回 git 快照（慢一些，结果不变），以及一次花光的窗口关闭后版本检查会多查一次。出口 IP 被别的工具或同一代理出口的其他人用光额度时，版本检查仍要等，关于页写明几点恢复。
- 证据：`crates/ss-core/src/infra/{github_http,github_api_cooldown,release_check}.rs`、`crates/ss-skills/src/{update_api,update_check}.rs`、`crates/ss-app/src/release_check_wake.rs`、`gui/kit/tests/settings_wiring.rs`；规则见[架构](./architecture.md#网络)，排查见 [errors.md](./errors.md)。

## D-140：版本检查每次启动都查，运行期间每小时查

- 日期：2026-12-18
- 状态：accepted（修订 [D-103](#d-103应用版本检查为-check-only共享-github-api-冷却) 里「每 24 小时评估一次」的节奏）
- 背景：用户要求「软件启动要自动检测版本，也要定时检查版本」。原先每天至多一次：启动 30 秒后那次检查也受「24 小时内查过」约束，只有第一次运行、换过版本或隔了一整天才会真查。SkillStar 常驻后台，一天往往只启动一次，发版后要等到第二天才发现，除非自己去点「检查更新」。关于页的记录又只在进页面和手动检查时读，后台查完了页面也不变。
- 决策：
  1. 每次启动都查。唤醒在启动 5 秒后做第一次评估（`Occasion::Launch`），只被两件事挡住：上一份答案不到 1 分钟（更新器装完立刻重启、崩溃循环，再查也得不到新东西），以及匿名额度的冷却。不再看上一份检查是不是 24 小时内。
  2. 运行期间定时查。应用开着时每小时查一次（`PERIODIC_CHECK_INTERVAL_SECS`），失败的检查 10 分钟后重试，额度恢复后补查一次，都由每 5 分钟一次的评估兑现（[D-139](#d-139匿名-github-额度里技能更新检查给版本检查让路)）。
  3. 记录写盘即通知。`release_check` 每写一次记录就经 `release_check::subscribe()` 发一次信号，关于页跟着重读自己这份运行中的版本的记录；手动检查进行中时不碰，它自己的答案才是要显示的。
- 后果：常驻一天的用户至多花 24 个请求在版本检查上，启动另算，每次一个，都在给版本检查留下的 10 次额度之内；发版后最迟一小时被发现，重启应用则是几秒内。一启动就点进关于页，不会再停在旧的「检查更新失败」上。间隔不到一分钟的反复重启不会各发一次请求。
- 证据：`crates/ss-core/src/infra/release_check.rs`（`should_auto_check`、`Occasion`、`subscribe`）、`crates/ss-app/src/release_check_wake.rs`、`gui/kit/src/pages/settings/actions.rs`（`follow_checks`）；行为见 [Platform](./features/platform/README.md#updater-与发布)。

## D-141：OAuth 登录凭证保活：独立 60 秒 TokenKeeper、15 分钟提前量

- 日期：2026-12-19
- 状态：accepted
- 后续：同日的 D-142 把 wake 改为自适应并补同会话回写。
- 背景：OAuth 登录后的凭证续期此前只搭在账号页的「自动刷新（错峰轮询）」上：没有独立的后台保活，300 秒的提前量与 5 分钟默认轮询同值，Cursor OAuth 登录的 `expires_at` 还是 `None`，因此经常出现「需要重新授权」。全量审计与 cockpit-tools 对照见 [OAuth 登录凭证保活](./tech-docs/oauth-credential-keepalive.md)。
- 决策：
  1. `ss-app::token_keeper_wake` 每 60 秒调 `ss_accounts::run_due_token_refreshes()`。账号域只看 OAuth、未 `requires_reauth`、有 `refresh_token`、非 Devin Desktop 的账号：`expires_at <= now + 15 分钟` 才算到期。刷新走 `service::refresh_tokens_if_due_with`，与 `refresh_record_with` 共用 `prepare_tokens` 的闸门（`AgentRefreshLock` → 重读 → 重判 → `oauth::refresh` → 窄写），不读额度、不碰额度失败退避。每 agent 每轮最多 3 个，失败账号 15 分钟后才再试（进程内存，成功清除）。
  2. 提前量统一为 `oauth::TOKEN_REFRESH_LEAD_SECONDS = 15 * 60`：`token_refresh_lead_seconds(agent) = max(refresh_skew_seconds, 900)`，`service::refresh_record_with`、`live_tokens::renewed`、`usage::fetch::tokens_for_read` 与 token keeper 共用同一把尺。Devin Desktop 保持自己的 120 秒（它的 refresh 会换掉客户端会话），token keeper 也不碰它。
  3. Cursor 的 OAuth 登录与刷新响应没有 `expires_in`：`oauth/agents/cursor.rs` 的 `fill_jwt_expiry` 从 access token 的 JWT `exp` 补 `expires_at`（已有显式值不覆盖，opaque token 仍为 `None`）。
- 后果：登录凭证的续期不再取决于用户是否开了自动刷新菜单：只要 GUI 进程在跑，到期前 15 分钟就会被独立唤醒换新。仍受进程生命周期限制（`background_run` 默认 false，关窗即退）；调度状态只在内存，重启清零。提前量从 300 秒抬到 900 秒，会让凭证更早换新，单次换新仍是同一把 `AgentRefreshLock` 串行。
- 证据：`crates/ss-accounts/src/token_keeper.rs`、`token_keeper_tests.rs`、`service.rs` 的 `prepare_tokens` / `refresh_tokens_if_due_with`、`oauth/mod.rs` 的 `TOKEN_REFRESH_LEAD_SECONDS`、`oauth/agents/cursor.rs` 的 `fill_jwt_expiry`、`crates/ss-app/src/token_keeper_wake.rs`、`bootstrap.rs`；行为见 [Accounts](./features/accounts/README.md#登录凭证保活tokenkeeper)。

## D-142：TokenKeeper 同会话回写与自适应唤醒

- 日期：2026-12-19
- 状态：accepted
- 背景：D-141 的 token keeper 刷新成功后只更新 SkillStar 的记录（WorkBuddy 的 handback 除外），客户端仍拿着刚被轮换掉的旧令牌，下一次请求可能 401 或要求重新授权；无事时也每 60 秒读一遍全量账号。P2 还提过 Codex「默认 profile 让位」。
- 决策：
  1. 刷新成功且刷新前是当前账号（`reconcile::live_for_agent` 的 `account_id` 等于该账号 id）时，重拿 `AgentRefreshLock` 再读客户端 live：只有 `same_session` 成立（access 指纹等于刷新前那份；两边都有 refresh 指纹时还须相等）才 `switch::snapshot` → `switch::write` 把新令牌写回，并回读校验。写回失败只 `service::roll_back` 并 warn，不改已成功的刷新计数、不记失败退避、不改 `last_used_at`；不是当前账号或会话已变则不写。WorkBuddy 已有 handback 跳过，Cursor 先经 `switch::cursor::writable_tokens`。
  2. `token_keeper_wake` 自适应：有尝试（含失败）后 60 秒，无事 10 分钟。10 分钟仍小于 15 分钟提前量，留 5 分钟余量。
  3. 不照搬 cockpit 的 Codex「默认 profile 让位」：SkillStar 的 Codex 只有 `switch/paths.rs::codex_home` 下的一份 `auth.json`，没有独立于它、能拿到 refresh token 的官方默认 profile；拿同源文件比较会让当前账号永远跳过刷新。同会话回写已覆盖 Codex。
- 后果：刷新后的新令牌当轮就进客户端，不用等用户切号；非当前会话不被覆盖。静默时唤醒次数降到 1/10。回写是 best-effort，失败只记日志。未改 `background_run` 默认值等其它 P2 项。
- 证据：`crates/ss-accounts/src/token_keeper.rs` 的 `same_session` / `write_back_if_same_session` / `run_due_at`、`token_keeper_tests.rs`、`TokenKeeperOutcome`（`refreshed` / `attempted`）与 `crates/ss-app/src/token_keeper_wake.rs` 的 `ACTIVE_WAKE` / `IDLE_WAKE`。

## D-143：账号可以从第三方凭据池只读导入（CLIProxyAPI、sub2api）

- 日期：2026-12-20
- 状态：accepted
- 背景：[CLIProxyAPI](https://github.com/router-for-me/CLIProxyAPI)（下称 CPA）与 [sub2api](https://github.com/Wei-Shaw/sub2api) 是两类常见的**凭据池**：它们替用户登进 Codex、Claude Code、Antigravity 这些订阅账号，把令牌攒在一起，再用统一的接口分发。用它们的人手里已经有若干账号，其中不少是经它们自己的登录腿登进去的，官方客户端的本机存储里没有，「本地导入」看不到；此前的另一条路是逐个「粘贴令牌」，而 sub2api 的令牌在它的管理 API 里是脱敏的，连粘都粘不到。
- 决策：
  1. 账号工作台多一条导入入口（添加弹窗的「从其它工具导入」页签），只读地把凭据池里的登录收进账号库。它跨客户端：池子里是哪家的账号就落到哪家，一次可以收多个。
  2. 两家各走各的正规通道，不绕：CPA 读它 auth-dir 里的凭据文件（默认 `~/.cli-proxy-api`，可以指到别的目录或单个文件），不调它的管理 API；sub2api 读它后台「导出账号数据」的 JSON（文件路径或直接粘贴），也不调它的管理 API——那边列表与详情脱敏，导出要过 2FA step-up，本来就没有第二条拿得到令牌的通道。
  3. **只读、只拷贝**：SkillStar 不写、不改名、不删那边的文件，令牌按账号库既有的方式加密落盘。「明文凭据导出」仍然不做，方向只有进来。
  4. 落到哪家由池子自己的类型说了算（CPA 的 `type`，sub2api 的 `platform` 加 `type`）。对不上的不硬凑——Gemini CLI 已不在受管清单（[D-119](#d-119移除-gemini-cli-账号支持)），Kimi、Copilot 这些没有对应的客户端，API key 供应商账号没有对应的凭据种类——扫描结果里只报数量。
  5. 导入与「粘贴令牌」是同一条路（`token_import` 的 `build` → 落库前核验一次额度 → 同一 agent 同一身份的旧行原地替换）：上游已经拒了的凭据不落库，核验口径不因为来源是池子而放松。
  6. **续期不协调**。导入的是一份拷贝：池子那边若还在续期同一个账号，而这家上游的续期会换出新的 refresh token，谁先续谁拿到新令牌、另一份被作废。被顶掉的一边重新导入即可。这一条不替用户处理（不去改池子的调度，也不在池子里回读新令牌），在页签上写明。
- 后果：经 CPA、sub2api 登进去的账号不必再手抄令牌；池子那边一个字节不动。代价是两边各拿一份、互不知道对方续没续——长期并用、且上游会轮换 refresh token 的账号，迟早有一边要重新导入。没验证的部分：本机没有装这两个工具，凭据文件的形状全部读自两边的源码（CPA `v8` 分支 `bdfbde6`、sub2api `main` `fd2cd2e`），夹具是照源码里的结构体合成的，没有见过真实文件；导入后的读取与切号也没有在真实账号上走过，清单见 [Accounts](./features/accounts/README.md#从其它工具导入cli-proxyapi-sub2api)。
- 证据：`crates/ss-accounts/src/pool/`（`cli_proxy_api.rs` / `sub2api.rs` / `mod.rs` 与各自的测试）、`switch/paths.rs` 的 `cli_proxy_api_auth_dir`、`token_import.rs` 的 `build`、`gui/kit/src/pages/accounts/add_dialog_view/batch.rs`、`actions/batch_import.rs`；映射表、两边的取证事实与没验证的清单在 [Accounts](./features/accounts/README.md#从其它工具导入cli-proxyapi-sub2api)。

## D-144：桌面界面从 GPUI Kit 迁往 Native Shell（nsh）的纯 Rust 形态

- 日期：2026-12-20
- 状态：superseded（2026-12-23 完成入口切换与 `gui/kit` 清理；同日由 [D-145](#d-145桌面界面升级为-nsh-首推的-tsx-ui-dsl--rust-nshm-扩展范式) 演进取代）
- 背景：用户要求「ui 框架从 gpui-kit 迁移到纯 rs 的 nsh」。今天的桌面界面是 GPUI Kit（[D-137](#d-137桌面界面从-nsh-迁往-gpui-kit)）：`gui/kit`（crate `ss-gui-kit`）约 9.5 万行 Rust，其中约一半是不碰框架的纯逻辑（状态、桥接、类型、格式化），其余是视图；另有约 2.6 万行测试。nsh 的纯 Rust 形态（`nsh init --template rust`）是：crate 依赖 `nsh-core`、`nsh-base` 与各平台的 `nsh-platform-*`，用 `#[component]` 写组件，`nsh.json` 的 `"root"` 指向根组件，整份界面编译进原生二进制，不带 TSX、不带 QuickJS；桌面能力（多窗口与托盘弹窗、托盘图标、全局快捷键、应用菜单与右键菜单、Dock 与任务栏进度、退出模式、登录项）在 `nsh-core` 里就有，界面用平台自己的视图画（macOS 的 AppKit、Windows 的 Win32）。
- 决策：
  1. 桌面界面改用 nsh 的纯 Rust 形态：新建 `gui/nsh`（crate `ss-gui-nsh`）承载全部界面，直接调用 `ss-*` 域 facade（与 `ss-gui-kit` 同一组依赖，见 [boundaries.md](./boundaries.md)）。整份界面是 Rust，不带 TSX、不带 QuickJS。
  2. 分阶段迁移，每一阶段单独可验证；产品入口切换之前，产品界面一直是 GPUI Kit。阶段依次是：① 新 crate 与根组件；② 基础层（主题、文案、图标、布局常量、跨页控件）；③ 壳（侧栏、工作区、遮罩、菜单、更新提示、托盘接线）；④ 七个页面从小到大（projects、skill_cards、marketplace、mcp、settings、accounts、my_skills）；⑤ 平台能力与测试；⑥ 切换根 `src/main.rs` 的入口；⑦ 删除 `gui/kit`、`gpui-kit` 依赖及其余引用。各阶段的 `cargo check --workspace --locked` 与测试门禁保持绿。
  3. 迁移期间不改 `gui/kit`：不碰框架的文件原样搬进 `gui/nsh`；视图按页面模型重写——页面保留 Kit 的形状（状态结构 + 整页重画的渲染函数，`gui/nsh/src/page.rs` 的 `Cx`），渲染函数挂在 `page::repaint` 的区域里，失效信号一跳整块重画，取色、分支、循环照普通代码写（每一轮渲染造的监听器活到这一轮提交，一轮里连着来的事件不丢；带输入框的子状态视图并排挂，不套在别的渲染函数里）；只有每帧都变的动效和很长的列表才用 nsh 的信号绑定和 `list`。跨页控件仍经 `gui/nsh/src/chrome/` 与 `toolbar.rs` 的出口，提示条、投影、弹窗、拖动各只有一个出处。测试换成 `nsh_testing::Headless` 的无头驱动（真引擎、不出窗）加纯逻辑的单测；做法见 [nsh 移植手册](./tech-docs/nsh-porting-guide.md)。
  4. `nsh-*` 依赖的版本钉在项目所用的 `nsh` CLI 版本上（根 `Cargo.toml` 的 `[workspace.dependencies]`），升级 CLI 时一起升。产品二进制仍只有 `skillstar`：`ss_gui_nsh::run` 自己调平台后端的 `run_app`，不用 nsh 生成的 runner；`nsh check` / `nsh test` 在 `gui/nsh` 下照常可用。
  5. 平台范围不变：产品界面仍是 macOS 与 Windows（与 `ss-gui-kit` 相同），Linux 照旧只有 CLI。
  6. 壳和页面之间只有 `PageHost` 一个接缝（`gui/nsh/src/shell/host.rs`）：页面向壳回答视图、失效信号、弹窗、任务、按键和侧栏里归它的那两块，到 `pages::hosts()` 登记；壳按 `PageId` 的顺序通用调度，不认识具体页面，页面之间的事走 `events`。壳的元素树只建一次：常驻的东西（各页、页面的层、通知带、设置弹窗）直接挂在窗口内容的树上，会变的事实写成信号，易变的小块才是跟着 `tick` 重画的区域；页面发往壳的事件延后到壳的同步处理；应用菜单、托盘和全局快捷键只在根 owner 下设。细则见 [nsh 移植手册 §2.4–2.5](./tech-docs/nsh-porting-guide.md)。
- 后果：界面从根到渲染都是 Rust，不再带 GPUI Kit 这一整条依赖；nsh 的桌面窗口模型（窗口种类、层级、失焦即关的弹窗、托盘）取代 `gui/kit` 里自研的托盘与窗口适配。代价是一次大改：约 4.9 万行视图要按页面模型重写，约 420 个走 GPUI 测试窗口的用例要改成无头流程（无头驱动量得出控件的几何、屏上文字和可点元素；但引擎跑在自己的线程上，页面内部的状态要么经通道交到测试线程、要么在页面上直接走步骤（`test_support::Steps`），原生输入框的观感与输入法只能上真机核对——调试构建里有一个画廊窗给这件事用）；nsh 迭代很快，版本必须与 CLI 钉在一起；Cargo.lock、cargo-deny 与 CI 的依赖面随之变化。没验证的部分以迁移工作稿的记录为准。
- 证据：`gui/nsh/`（`Cargo.toml`、`nsh.json`、`src/lib.rs`、`src/page.rs`、`tests/root.rs`）、根 `Cargo.toml` 的 workspace 成员与 `nsh-*` 依赖、[项目边界](./boundaries.md#gui-壳native-shell--nsh)、[nsh 移植手册](./tech-docs/nsh-porting-guide.md)。2026-12-20 已验证：`ss-gui-nsh` 作为 workspace 成员能 `cargo check` / `cargo test`（无头驱动），`nsh check` 与 `nsh test` 在 `gui/nsh` 下可用；页面模型在无头引擎里钉成了常驻测试（`page/tests.rs`：`notify` 重画、子状态与壳事件、整页重画保留输入框与滚动位置、一轮里连着来的按键都落下、监听器里起的任务不随重画被清、套在渲染函数里的子视图跟着重来而并排的不会、后台任务回来时在 `update` 里 `notify` 不撞车、`list` 两种摆法都跟着页面重搭；嵌套按压不冒泡钉在项目页的视图测试里）；壳的无头流程（`shell/tests.rs`：页面常驻而壳重画不带着重画页面、换页、整窗与面板两种弹窗层、任务卡与退出确认、关窗留在后台、设置弹窗与 Esc 的先后、按键路由、应用菜单的快捷键在壳重画后仍活、窗口控件让位的几何）同日跑通。同日续：壳补齐了深色主题的星空（`shell/sky.rs`，nsh 的 canvas 加帧信号，走帧任务只在星空看得见时跑）、macOS 的后台常驻（`shell/background.rs`，Dock 图标的激活策略是不碰 AppKit 的状态机）和托盘（`shell/tray.rs`，nsh 的 `set_tray` 与全局快捷键）；通知带照 Kit 的规矩让位——设置弹窗开着时换画在弹窗之上（`chrome::modal_with`、`PageHost::layer_view_above`）。跨页控件先搬了三组并进了调试画廊：抓握拖动调序（`chrome/reorder.rs`）、通知带（`notice_band.rs`、`notice_band_view.rs`）、卡片与图标（`card_shell.rs`、`scroll_top.rs`、`agent_icons.rs`、`repo_avatar.rs`、`chrome/agent_rail.rs`、`chrome/markdown.rs`、`chrome/source.rs`）。同日续：第一个整页（projects）照页面模型搬完——不碰框架的文件原样搬、视图重写、`PageHost` 实现并登记，流程经 `Steps` 在页面上走步骤、视图用无头驱动（`pages/projects/tests/`）。搬这一页时页面模型补了一条：借页面的入口（`update` / `with` / 监听器 / `callback`）都跑在一个更新轮里，`notify` 在哪里调都行；后台任务回来时引擎不在更新轮里，没有这一层，任务回调里第一个 `notify` 就让视图当场重跑、再借一次页面。`ss-gui-nsh` 的 217 条无头测试跑通、clippy 无告警。真机（调试画廊）核对过的：原生输入框的观感和占位、连打不丢字、中文直接输入、多行、打码、清空按钮、通知带、真鼠标拖着调序；还没核对：输入法组字、提示条、下拉菜单、拖动松手后的观感，和壳本身（托盘、Dock 图标、星空开销、通知带在设置弹窗之上）。
- 同日续（第二个整页）：卡组页（`pages/skill_cards/`）照页面模型搬完，页面模型随之补了一条——任务归页面的生命周期，不管在哪起的。壳层确认卡的「确定」是不经监听器的原生回调，那里起的任务曾跟着那一轮渲染被清（卡收了、桥没收到，「删除卡组」什么都没发生）；`Cx` 的任务入口改为一律归页面，`Confirm::show` 经 `Cx::in_page` 跑 `commit`（`page/tests.rs` 的 `a_task_started_outside_a_listener_belongs_to_the_page_too`）。编进二进制的图不再依赖 nsh CLI 的 `asset:/`（`embedded_image.rs`：`include_bytes!` + `data:` URI，守卫测试盯着没有人再用 `asset!`；真机日志里品牌标加载失败是这么查出来的），仓库头像的字节回到域层取（`ss_marketplace::remote::github_avatar`，界面只编码）。`ss-gui-nsh` 的 281 条无头测试跑通、clippy 无告警；品牌标和卡组页的真机复核还欠着。
- 同日续（两页的 Kit 用例对账）：项目页和卡组页在 `gui/kit/tests/` 里的集成用例逐条对到 `gui/nsh`（项目页 66 条、卡组页 29 条）：量几何的断言改成无头驱动的 `layout(..)`，点出来的接线经 `Steps` 在页面上读状态。`ss-gui-nsh` 的 324 条无头测试跑通、无告警。对账量出来的缺陷都是照 Kit 的几何才看得见的，修法进了[移植手册](./tech-docs/nsh-porting-guide.md)：nsh 的百分比对着直接父级算，弹窗卡片上的 `relative(..)` 把 420 算成 399、把卡压到自身高度的 85%（`chrome::modal_fit`、`chrome::pane_veil` + `chrome::pane_fit`）；`flex_1()` 的 basis 是 0，自动高度的卡里套 `scroll().flex_1()` 塌成 0（`chrome::modal_scroll_card`：整卡自己滚）；`.truncate()` 只认 `text(..)`；`list` 行间默认没有缝（`row_gap`，估算不含缝）；**`list` 的格子内容只建一次**，行闭包要把整行包在 `dynamic` 里读下标——不然滚过一屏之后格子里还是头几行（卡组页的看板和候选表都这么错过，真机上就是滚到底还是头几张卡、选中的是头一行）；同一个 `list` 换行高（网格 ↔ 列表）要按模式给 key，不然滚动锚定把 `reset` 顶掉。测试侧三条：等着回收的空格子不从布局树消失，`press(..).is_err()` 探不出「不接点击」（`test_support::geom::takes_presses`），骨架屏的门按真实时间走。
- 同日续（第三个整页）：MCP 页（`pages/mcp/`，外部服务管理 + 商店 + 调用监控）照页面模型搬完——`McpBridge` 的阻塞域调用统一走页面 `dispatch`（真桥在 `domain_task` 的阻塞线程上跑，测试替身在页面上直接跑，Kit 的 `tests/mcp_wiring*` 逐条落成无头流程、`tests/mcp_page` 落成视图用例）；三条虚拟列表的滚轮到底用例钉住「格子内容只构建一次、行内容回 `dynamic` 读下标」。搬完时 `ss-gui-nsh` 的 346 条无头测试跑通、clippy 无告警；这一页的真机复核还欠着。收尾对账把上一轮没落的接线补成从界面上点出来的无头用例（粘贴入库的端到端、Esc 先关弹窗再关更多菜单、监控页签的读数复用与 20 秒循环单实例、清空调用的确认卡、路由保存的 4 秒复查与写库中二次按压被忽略、快捷路由钮截到 6 台、商店安装范围按已安装过滤），三处 Kit 几何也量了出来（抽屉面宽 328 与 Kit 同值，商店卡宽走 card_shell 的响应式轨道、在壳里铺满内容宽三列 336 与 Kit 同——搬时 `store_body` 多留的一层内边距让它变过两列 472，在壳的夹具里量出后改回，编辑器路由行在超时行之上），`ss-gui-nsh` 的 535 条无头测试跑通。
- 同日续（第四个整页）：设置页（`pages/settings/`，九个分区）照页面模型搬完——偏好类的保存留在页面线程直接调桥，诊断、存储、agent 写入这些文件作业经 `domain_task::run` 派 worker（测试假桥带线程守卫）；键盘 Esc 先问页面（`escape_consumed`）再还壳；Kit 的 `tests/settings_*` 逐条落成无头流程与视图用例（逐控件的 Tab 焦点圈、键盘滚行跟随没有搬：nsh 页面模型没有逐控件焦点管理，留给壳的通用方案）。合回时 `ss-gui-nsh` 的 525 条无头测试跑通。搬这一页的子代理报过「三颗嵌套按钮在无头里按不动」并把流程改成直调动作；逐颗复核后三颗都是用例写错、不是引擎的问题（诊断按钮按得动；模型菜单的开关在拉完模型后菜单本就已自动展开，按一下是收起；自定义镜像的测速测的是进页时装进来的那份已存地址），用例已改回从界面上按——凡「无头里按不动」的说法，先写一条探针按一次再信。
- 同日续（第五个整页，七页里最大的一个）：技能页（`pages/my_skills/`）搬完——网格与列表两套视图、详情抽屉与技能阅读器、导入与发布弹窗、GitHub 设备码登录、共享频道工作区（`channels_workspace_view/`）与它的八种弹窗（创建 / 注册 / 审阅 / 发布 / 成员 / 回滚 / 转换 / 导出）全部就位；本地技能、频道、GitHub 登录三条桥各有假实现，Kit 的 `tests/my_skills_*`、`channels_wiring`、`github_auth_wiring` 的页面级用例落成无头流程与视图用例。这一页另补一条经验：换视图（网格 ↔ 列表）时滚动回顶的命令要等列表按新模式重建之后再发，当拍发会被重建吞掉（`toolbar_view.rs` 延到下一帧；卡组页同一处用的是按模式换 `list` 的 key，见手册 §3.1）。搬运中查出并修掉两处真缺陷：换视图后滚动没有回顶；Channels 范围下顶栏的搜索与动作没像 Kit 那样收起。原生输入框观感、输入法组字与弹窗观感的真机复核还欠着。
- 同日续（第六个整页）：市场页（`pages/marketplace/`，含发布者详情与仓库下钻两页）照页面模型搬完并登记进 `pages::hosts()`——技能板面、官方表、仓库表三处长列表的行闭包包在 `dynamic` 里读 `at.index()`（官方表和仓库表的行高原来含缝、和 `row_gap` 叠成双缝，改成不含缝），每个列表补了滚到底的用例；`Cx::emit` 改为延后到更新轮收尾之后发布（订阅方常会再进同一个页面——市场页装完技能当场 `emit(SkillsChanged)`、host 订着它重读——当场发布会撞上页面还没放开的借用）；`BoardScroll::reset` 分三段落零（归顶命令、16 ms 后信号落零并再压一次，等带着旧偏移的滚动事件过去）；`chrome::field` 加 `focus_ref`（给已经在屏上的输入框交焦点，⌘F 那条路用；`auto_focus` 只管第一次挂载）；弹窗卡统一 `chrome::modal_fit(chrome::modal_scroll_card(..))`（Kit 的卡片写相对百分比，nsh 里百分比是对着卡片外那层「接住按压」的包装算的）；skill-md 弹窗由壳单独挂 `PageHost::layer_view`。Kit 的 28 条用例逐条对上（`tests/flows.rs` 18、`tests/view.rs` 13）；合回主树时 `ss-gui-nsh` 794 条无头测试跑通。
- 同日续（壳层对账二、账号页工具栏、词条键守卫）：壳带着真页面的用例又对了一批，落成 `shell/tests_pages.rs` 的 3 条和 `shell/tests.rs` 的 1 条（技能导航逐页各落到自己的页面、官方发布者卡在壳里下钻到发布者页再返回、市场页 ⌘2 / ⌘F 与阅读器占满整窗并收 Esc、通知通道里的提示进得了通知带、最小窗口（960×600）下账号页工具栏折成两行后通知带贴着顶栏下沿），上一条里没对的「市场页与发布者页、`SelectPublisher`、换行工具条下的通知带」至此对完。顺带修了五处：① 发布者页的首读绕过了页桥（单测里直接去读真实的市集域）——读取改走 `MarketplaceBridge::publisher_state` / `repo_state`，壳装真桥、夹具装假桥；② 阅读器的 SKILL.md 卡片在 nsh 里占到窗口的 95%×94%（Kit 自己给这张卡的上限是 92%×78%）；③ 壳里的 Esc 先轮到壳自己的绑定（`Shell::menu_key`），页面用 `chrome::modal` 开的弹窗要在页面的 `key("escape")` 里自己收——市场页的阅读器补上了（`chrome::modal_with` 的遮罩带 `modal-veil` 测试 id）；④ `ShellEvent::ReadMarketDocument` 在 nsh 里没有人发也没有人接（阅读器归页面自己），删掉；⑤ 账号页工具栏整条照 Kit 的 `view/toolbar.rs` 重做。原来的那一版是更早的样子，和 Kit 差着一整条：不折行（960 宽时「添加账号」被挤出窗外）、视图切换是下拉且按钮上写着没翻译的键 `accountsPage.view`、触发钮是无边框的小字、菜单行的勾在右端、筛选只有「全部 / 需重新授权 / 额度异常」三项（Kit 按套餐列出并带数量）、「删除选中」是灰字、顶栏没有上下留白、不量高、也不是窗口拖动区。现在左右分组（左：检索、三格分段视图切换、筛选、排序、排序方向；右：添加、自动刷新、刷新全部、删除选中、隐私、额度速览）各自折行，顶栏（`acct-top-drag`）是拖动区、带 Kit 的上下留白、量到多高写进 `bar_height`，壳的通知带照它让位（Kit `notice_tracks_the_bottom_of_a_wrapped_toolbar` 同款用例）；市场页自己的顶栏同样量高、做拖动区、让出右上角的窗口按钮。额度速览入口在 nsh 里照旧画着（Kit 只在没有壳的独立视图里给；nsh 的托盘速览窗还没接，接上以后去掉）。词条键守卫：`t` 查不到键就把键名原样画到屏上，账号页有 13 处用错了键（空态的「没有匹配的账号」与添加按钮、添加弹窗的标题与页签、重置卡弹窗的标题、速览窗的重启提示与长截图失败提示），界面上一直显示的是 `accountsPage.noMatchTitle` 这类字符串——键改对；选择栏里 nsh 自己加的「清除选中」（键不存在）去掉（Kit 只读已选数），错误条的「知道了」文字钮换成 Kit 的叉；新增 `i18n::keys_test`（扫源码：查词调用里写死的键必须在某张词表里有一行，运行时拼的键管不到）。账号页余下的出入（空态、添加弹窗、重置卡弹窗的形状与 Kit 现行版本不同）交给整页对账。`ss-gui-nsh` 的 893 条无头测试跑通、clippy 零告警、守卫全绿。
- 同日续（第七个整页）：账号页（`pages/accounts/`，三视图 + 额度下拉窗 + 添加弹窗）收尾合回。主体第一轮只搬了域文件和视图外壳，这一轮把线接上：右键菜单经 `page_row_menu` 落地（原先只记下右键、菜单画不出来）、签到区、选择框与批量条、订阅到期列、OAuth 等待态（user_code、复制授权链接、打开浏览器、回调表单）与模式条、两池导入的清单与导入按钮、工具栏四个下拉的开关门控（原先触发钮不接按压、面板常开）、面板的错误条 / 重启条按钮与组展开、备选切换；error 条与横幅改成 Kit 的并列（原实现互斥）。顺带修了两处测试基建：无头夹具的环境改成桌面 idiom（`Environment::default()` 是手机，悬停这类桌面态的分支都不一样），`Steps::listen` 跑完步骤后重画（`update` 只改状态）。合回后 `ss-gui-nsh` 857 条无头测试跑通、`cargo check` 与 `clippy --all-targets` 零告警。还没接的（各带 `dead_code` 放行、写明等哪一步）：托盘额度速览窗的壳接线（12 处，`shell/tray.rs`）、真桥的 warmup 快照与界面偏好（4 处）；Kit 118 条用例的逐条对账表还没出（做这件事的子代理中途断了）。
- 同日续（壳层对账）：七个整页都搬完之后，照 Kit 壳带着真页面的用例（`gui/kit/tests/shell_smoke.rs`、`desktop_parity.rs`、`sidebar_github.rs`，和 `github_auth_wiring.rs` 里经侧栏走的那一段）把壳这一层逐条对了一遍，跨页的流程落成 `shell/tests_pages.rs` 的 14 条无头用例（换页、未激活的页面留着状态、侧栏的四个控件、品牌标与收起的侧栏、最小窗口里那一栏滚得动而底部按钮不动、点一家就切过去并清掉搜索、项目 / MCP / 导入弹窗盖住侧栏并吞掉换页直到 Esc、设置弹窗居中且语言到达各页、商店卡在壳里 336 宽、通知带那一行把按压让给底下的页面、侧栏 GitHub 入口两条）。跨页事件这一层随之补齐：Kit 的壳盯着设置页的两个计数（翻译配置、智能体注册表）替各页重置，nsh 的壳不认识页面，改成各页自己订阅（`TranslationPrefsChanged` / `AgentsChanged` / `SkillsChanged`，订阅在各自的 `host.rs`，产品入口与测试夹具同款装）——技能页重读档案、清掉失效的智能体筛选并丢掉旧译文，卡组页、项目页、市场页（含发布者详情）重读。对出来三处真缺陷，都修了并钉住：① 侧栏底部的 GitHub 入口一直没画出来，共享频道工作区的「重新授权 / 退出登录」发出去的四个事件（`GitHubRefresh` / `GitHubLogout` / `GitHubExpired` / `GitHubFlowChanged`）也没有人接——入口改归技能页（壳每次重画经 `PageHost::sidebar_entry` 来取；点击处理在 `pages/my_skills/github_entry_actions.rs`，连接摘要由技能页存着，Kit 存在壳上），四个事件在技能页的订阅里落掉（`pages/my_skills/tests/sidebar_github.rs` 4 条、壳里 2 条）；② GitHub 登录和导入两个整窗弹层没算进技能页的 `modal()`，Esc 关不掉——`dialog_open` / `dismiss_top_dialog` 照 Kit 壳 `menu_key` 的次序排（登录 → 共享频道 → 导入 → 发布 → 阅读器样式 → 阅读器）；③ 侧栏里账号那一栏的滚动容器不会自己让位（Kit 的 `div` 会），账号多、窗口矮的时候（30 家、960×600）整条撑到 1212 pt，把 GitHub 入口和底部的按钮顶出窗外——账号模式下那一栏给 `flex_1`（`shell/sidebar.rs`）。有意不搬的一处：Kit 的侧栏在没登录时自己发起设备授权、等待授权期间再点一下替它轮询一次（`sidebar_click_while_polling_polls_the_device_flow_then_connects`）——nsh 的入口在没登录时一律开技能页的登录弹层，设备授权由它发起。壳的用例里还有一批没对（市场页与发布者页的跨壳用例、`SelectPublisher`、换行工具条下的通知带、导入弹窗里的原生编辑快捷键、网格从表头拖动、设置页的 `/` / 回车 / 面包屑），真机复核照旧欠着。这一轮收尾时 `ss-gui-nsh` 的 885 条无头测试跑通、clippy 零告警、守卫全绿。
- 同日续（四页的 Kit 用例逐条对账）：市场页 / 发布者页、技能页、账号页、设置页各由一个子代理在隔离拷贝里对着 Kit 现行源码与 Kit 的集成用例逐条核，结论分四种——已覆盖、本轮补上、只有真机看得出来、有意不搬。市场页 28 条 = 24 / 4 / 0 / 0，对出 8 处形状出入（状态条参数、5 处丢失的提示条、2 处等宽字体、1 个图标尺寸、元信息值对齐、横幅详情块与阅读器的卡内滚动、装载骨架的脉动动画），都按 Kit 改齐并各有无头用例；技能页 76 条 = 66 / 5 / 1 / 4；账号页 110 条 = 92 / 5 / 1 / 12，三视图卡片、列表表头、骨架、空态 / 选择栏 / 无匹配、添加弹窗、重置卡确认卡、错误条 / 横幅照 Kit 现行源码对齐，查出的实现问题（面板错误条的重试钮、切换按钮的门语义反了——Kit 是「可切才有按钮、不可切挂覆盖层提示」、各块的内边距结构、徽标与菜单行的无障碍名）都已修；设置页 56 条 = 40 / 16 / 0 / 0，6 处形状出入改齐，nsh 的键盘能力按源码加探针查清（Enter / Space 按焦点控件、Tab 停靠点的定义、Tab 每步自动滚进视野、菜单项不是停靠点、popover 不是 FocusTrap），写进手册 §3.4 / §4.2。有意不搬的主要是只有真机看得出来的观感与真桥落盘、Kit 的窗口级焦点圈与逐控件 Tab 序、nsh 没有对应物的引擎能力（虚拟列表的 `scroll_to_index`、popover 的焦点圈）和真桥子进程的集成测试。
- 同日续（托盘额度速览窗）：点菜单栏 / 通知区图标、按 ⌘⇧U 开的那扇速览窗在 nsh 上接上（`shell/quota.rs`、`pages/accounts/quota_popover.rs`、`tray_popover_state.rs`）。nsh 的窗口是声明出来的，不养 Kit 那样的常驻原生窗：位置每回开的时候现算（图标的位置来自点击事件，全局快捷键没有就落在主屏右上角），窗高跟着面板走；弹出窗失焦即收，收了告诉壳把「开着」落回去；Esc 被壳在根上登记的处理器先接到、由壳关窗，关窗键反过来先问壳（手册 §2.5 第 10 条）。`shell/tests_quota.rs` 的 9 条无头用例钉着落位、失焦冷却、Esc / ⌘⇧U / 关窗键、额度入口关着时退回页内浮层。接的过程中查出并修掉两处：壳的回调重入借壳，应用菜单的命令落空（`errors.md` 有专条）；账号页工具栏的速览入口原先无条件画着，照 Kit 收回、只在没挂进壳的独立视图里给。Kit 的两段平台判定（`tray_popover_blur_closes`、`tray_popover_presentation_takes_focus`）在 nsh 里是弹出窗的平台规矩，没有搬。
- 同日续（事后的键盘焦点）：⌘F、设置弹窗里的 `/`、弹窗一开就要把键盘交进输入框——这些输入框那会儿早在屏上，nsh 的 `auto_focus` 只管第一次挂载。`chrome::field` 改成输入框自己持有焦点句柄（按输入框 id 记，建在 detached 的 owner 下、活过页面每一轮渲染），`Field::request_focus` 只置标记、重画一轮，一律挂上句柄、按标记决定要不要焦点；原先只有市场页在自己状态里存句柄的做法删掉，页面回到 `derive(Default)`。顺带查出壳把 Kit 的 ⌘F 整条漏了（Kit 只认市场页，别的页的 `focus_search` 在 Kit 里也是没人调的死线），照 Kit 补回；设置页的 `/` 聚焦检索、技能页导入弹窗的返回 / 打包、卡组页的重试导入与新建卡组这几处原先只置标记、没人交焦点的，随之生效。`chrome/field.rs` 1 条、`shell/tests_pages.rs` 2 条钉住。平台编辑快捷键（⌘V / ⌘A / ⌘C）无头引擎不模拟，留真机（手册 §5）。
- 同日续（账号页网格与拖动调序）：对 Kit `desktop_parity` 剩下的几条时量出两处真缺陷。① 网格 / 紧凑视图在 nsh 里排成了单列（Kit 是每行按宽度排几张卡，卡宽 336、缝 16）——改成会换行的行容器 `chrome::reorder::scroll_grid_body`，列数按量到的宽度算，1286 宽三列、960 宽两列，和 Kit 同（`pages/accounts/tests/layout.rs`）。② 网格上的拖动调序是坏的，按下点还混了两套坐标（`errors.md` 有专条）：包装层往里传、`draggable` 包到最外层；按下点按行容器的页面位置换算（行容器上的 `on_mouse_move` 报），判定认的是按下点、不被按下后的挪动改写；触摸屏上没有鼠标报位置，退回近似。技能页看板的几何也照 Kit 的窗口尺寸钉住（1082×784 下 24 张卡不出工作区、1202×784 下网格三列 376 宽与列表视图整行 160 高）。两条拖动的回归用例都用「改坏的代码」跑红过才留下。这一轮收尾时 `ss-gui-nsh` 的 955 条无头测试跑通、clippy 零告警、守卫全绿；真机复核照旧欠着（手册 §5 第 11–13 条）。
- 同日续（产品入口的三处缺口与放行审计）：页面级用例全绿、产品入口却缺东西——nsh 的页面夹具都走 `X::Host::with(page)` 装假桥，产品入口的 `X::Host::new()` 只有 `mount` 调，搬页时挂的「等壳接线」放行又没摘。逐条对读之后补了三处：账号页宿主照 Kit 壳的构造先装 `real_data::initial_state()`（顺序偏好与智能体名册）再读快照，`warmup` 按 Kit 的判定（托盘额度入口开着、或启动就落在账号页，`pages::hosts(warmup_accounts)`）；技能页宿主把停到后台还在装载的导汇报成任务（`jobs()` / `cancel_jobs()`，Kit 壳 `cancellable_jobs` 读的就是它）——之前导入进行中 ⌘Q 直接退、不出「中断进行中的任务」确认卡（`pages/my_skills/tests/import_publish.rs` 的 `a_parked_import_is_a_cancellable_job_for_the_shell`，把宿主两个方法改成空的验过会红）；退出前先把还在进行的授权登录取消——`PageHost` 加 `will_exit()`（默认什么都不做），`Shell::exit` 退出前叫各页的它，账号页收掉添加弹窗（Kit 壳的 `on_app_quit`；`pages/accounts/tests/wiring.rs` 的 `quitting_the_app_cancels_a_pending_login`、`shell/tests.rs` 里退出次序的断言，两处都改空验过会红）。发布者详情页补上 Kit 的调试口 `SKILLSTAR_UI_PUBLISHER`；壳也补上 Kit 的 `SKILLSTAR_UI_PAGE=quota_popover`（调试构建启动就把托盘额度速览窗开出来——菜单栏状态项电脑操作够不着，真机复核速览窗要靠它；`shell/quota.rs` 的 `open_quota_window_at_start`，`shell/tests_quota.rs` 两条无头用例，把「开」改空、把两处额度入口的守卫一起摘掉各验过会红）。又把 Kit 最近几版的功能和当时未提交的两项在制品（账号批量导入 D-143、浮层材质）对着 nsh 核了一遍：实现、词条和用例都对上，补了两条批量导入的动作级用例（桥没接凭据池时明说、导入中途关弹窗，都改坏实现验过会红）。顺带把全库的 `dead_code` 放行按编译器重审：215 条里 23 条是空的（条目早有人用），摘掉；其余理由改成现状——125 条只有单测在用、59 条产品和单测都没人用（逐个对过 Kit，Kit 里同样无人调，不是移植缺口）、3 条在平台门后面。审法写进 `docs/tech-docs/nsh-porting-guide.md` §6.1，教训记 `errors.md`。工具栏的额度速览入口照 Kit 的 `bus.is_none()` 收成只在独立视图里给（`AccountsPage::in_shell`）。收尾时把 `gui/kit/tests` 按文件清点了一遍（55 个文件、451 条，都有归属和对账结论；卡组页 29 条此前没有逐条表，按内容补了对，查出抽屉页脚的分享按钮只有挂载断言、没有用例按它，补了一条，改坏实现验过会红）。`ss-gui-nsh` 的 962 条无头测试跑通、clippy 零告警、example 与守卫全绿；真机复核照旧欠着（手册 §5 第 11–15 条）。切产品入口那一步在隔离拷贝里预演过（入口、根 `Cargo.toml` 的界面依赖、依赖守卫表及其夹具、`boundaries.md` 依赖图里的一条边，共五处；`ss-bin` clippy 零告警、根 `tests/` 全过、脚本守卫全绿），清单在手册 §8。`gui/nsh` 此前没进过提交、Linux CI 没编过它：按 `errors.md` 的镜像配方翻判定跑了一遍 clippy，没有一条真告警；`objc2`、`nsh-platform-*` 的引用都在 `cfg` 门里，Linux 目标的依赖闭包不要系统库；随后在真实的 Linux 容器里（linux/arm64，rustc 1.100.1）跑了一遍——960 条全过、clippy 零告警，头一回跑报的 4 条 `redundant_locals` 是本机 clippy 不报、只在 Linux 上报的（`errors.md`），已删。
- 同日续（整页重画的对位规则）：项目页「检索后列表停在底下」那条红查出 nsh 的一条规则，并牵出全库一类缺陷。nsh 把无键的新元素配给「游标之后第一个同种类、无键、还没用掉的旧兄弟」，游标只往后走：一个会来去的普通兄弟排在带状态的兄弟前面，它一出现就认走后面的某个同类——有时是带状态的那个自己，有时是排在更后面的底栏（这时游标越过中间的滚动区，滚动区照样重建）。后果是真机上输入框丢焦点、列表滚回顶上，页面级的无头用例却全绿。逐页审计、逐条用无头用例证实后修掉的：卡组页的导入弹窗与新建卡组弹窗、技能阅读器、账号页行区前的三条提示与添加弹窗的错误条、额度速览窗的反馈条（顺带两个结构问题：列表区塌成 0 高、面板每轮重画整块重建）、MCP 页三处、技能页的频道工作区与导入弹窗、市场页的两条横幅、通知带。修法两条写进页面模型：无状态的来去块用 `Cx::transient` 包成自己的区域；会来去的块自己带状态（可滚动的详情、滚动列表）时给后面的带状态兄弟 `.key(..)`。nsh 的对位行为钉在 `gui/nsh/src/page/tests/siblings.rs`，nsh 升级后它先红、规则跟着改（[`errors.md`](./errors.md) 2026-12-21「会来去的兄弟把对位的游标带走了」；规则在 [nsh 移植手册](./tech-docs/nsh-porting-guide.md) §2.2 第 4 条）。同一条线上：项目页列表改成 nsh 的虚拟列表，回顶的滚动要发给列表自己（行数一变它按行号锚定，盖过发给滚动容器的命令），句柄要在页面装进壳时建好；只有上限的容器里滚动区不能带 `flex_1`。与 Kit 一致、不改：空态横幅与列表互斥换着出时列表回顶。只记账不改：翻转由点击触发、焦点不在输入框的几处（设置页代理的提示条与诊断面板等），被重建的全是无状态的东西的几处。门槛：macOS 978 条、clippy 零告警；Linux amd64 三轮各 976 条、arm64 976 条全过，clippy 零告警。
- 续（2026-12-22，台账逐条复核与 chrome 层落点）：四页的 Kit 用例台账逐条对代码重核（账号 110 条、技能 76 条、设置 58 条、市场 28 条）。子代理记成「有意不搬 / 只有真机看得出来」的条目绝大多数是没去看、不是做不到：账号页 12 条里 11 条、技能页 5 条里 4 条判错，改后账号 104 / 6 / 0 / 0、技能 69 / 6 / 0 / 1（已覆盖 / 本轮补上 / 只有真机看得出来 / 有意不搬；只剩的一条是 Kit 壳自管设备流的映射函数，产品入口走不到）。判错的条目底下藏着三处真缺陷（速览窗备选行拖不起来、按住额度正文不滚、点行不收右键菜单），其余是用例早就在，或者搬得动——技能导入链的真桥回环补成集成测试（`gui/nsh/tests/my_skills_real_bridge.rs`）。同一路数又对出 chrome 层两处落点差异并改成和 Kit 一致：右键菜单开在按下的那一点（Kit 在 macOS / Windows 用系统菜单，它的应用内菜单也锚在按下点；`chrome::point_menu_at`）；菜单和触发器的间隙照 Kit 的写法随触发器的高变（`chrome::menu_gap`：38 / 34 减触发器的高，原先对所有触发器都用 6 / 2，四处各差 4 pt）。规矩由此进手册 §7：台账里的「有意不搬」不能当结论用，先去看代码。
- 完结（2026-12-23，阶段⑥与阶段⑦）：删除 `gui/kit/`；根 `src/main.rs` 切换至 `ss_gui_nsh::run`；根 `Cargo.toml` 移除 `gui/kit` 成员及 7 个 GPUI 专属依赖（`gpui-kit`、`global-hotkey`、`tray-icon`、`block2`、`raw-window-handle`、`windows`、`image`），刷新 `Cargo.lock`；精简 `objc2-app-kit` / `objc2-foundation` features；`build.rs`、`scripts/release/`、`tests/host_bundle_build.rs`、内部守卫、CI / Release 工作流、`deny.toml`（移除 5 条 GPUI 专属 `unmaintained` 忽略项及 `0BSD`、`NCSA` 许可，保留 `bincode` 并改写为 `nsh-base` 链路）及现行文档全部切换至 `gui/nsh` / `ss-gui-nsh`。

## D-145：桌面界面升级为 NSH 首推的 TSX UI DSL + Rust `nshm` 扩展范式

- 日期：2026-12-23
- 状态：accepted（取代 [D-144](#d-144桌面界面从-gpui-kit-迁往-native-shellnsh的纯-rust-形态)）
- 背景：D-144 将桌面界面从 GPUI Kit 迁至纯 Rust nsh（`gui/nsh`），但 Native Shell（nsh）官方首推的架构范式是「**TSX 作为 UI DSL + Rust `nshm` 扩展底层与重计算**」——界面布局、路由、双窗口、跨页控件和轻量表单走 TSX 与热重载，而底层平台能力、高帧率画布、复杂域桥接和重计算留在 Rust `nshm` 模块与原生组件中。
- 决策：
  1. **拆分为薄宿主 + Rust `nshm` 扩展**：
     - `gui/nsh/`（crate `ss-gui-nsh`，薄桌面宿主 `host/{lib,startup,platform}.rs`）：只依赖 `ss-gui-nshm`、`ss-app`、`ss-core` 与 `nsh-*`，经 `AppSource::Bundle` 内嵌 `gui/nsh/gen/bundle.js` 并注册 `nsh_base::registry()` 与 `skillstar_native::registry()`，不再使用 `AppSource::Rust`。`gui/nsh/build.rs` 在构建时调用 `nsh build -o gen .`（隔离 `CARGO_TARGET_DIR`）。
     - `gui/nsh/ext/skillstar-native/`（crate `ss-gui-nshm`，库 `skillstar_native`）：导出 `#[native_module("skillstar-native")]`，集中承载域 facade 调用、底层平台 API、高帧率画布与尚未迁入 TSX 的页面宿主。不依赖 `nsh-platform-*`。
  2. **按两轮迭代落地 TSX UI DSL 层**：
     - 第一轮：TSX 根入口 `gui/nsh/App.tsx`、双窗口（`main` + `quota-popover`）、完整壳（`src/shell/{Shell,Sidebar,Workspace,CaptionGutters,QuotaWindow,desktopWiring}`）及核心 `nshm_api` 模块与组件（`Runtime`、`Platform`、`BrandAssets`、`DragOrder`、`ShellBridge`、`NativeHostRoot`、`SkyBackdrop`、`UsageMeter`、`MarkdownView` 与既有页面宿主表面）。`./dev.sh`（含 `--no-pull`）默认构建 TSX bundle 并启动 TSX + `nshm` 桌面应用，`./dev.sh --hot` 运行 `nsh run gui/nsh` 热重载。
     - 第二轮：跨页 TSX `src/chrome/` 组件库（`WorkspacePane`、`PageBar`、`Modal`、`Controls`、`UsageMeterView`），异步 `ProjectsDomain`（复用 `RealProjectsBridge`）与 `SettingsDomain`（运行时摘要），纯 TSX `src/pages/projects/` 页面接入 `Workspace`/`App`，并拆分 `nshm_api/components.rs` 使源文件保持在 1000 行以内。
  3. **既有红线不变**：统一额度进度条仍只复用 `UsageMeter` / `window_meter`；拖动调序统一走 `DragOrder` + `chrome/reorder.rs`；页面之间禁止互相 import（`check_page_imports.py` 同时校验 Rust 与 TSX 页面目录）；`nsh-engine` 仅启用 `js-core`、`nsh-testing` 关闭默认特性，避免拉入 `rsa` / `RUSTSEC-2023-0071`。
- 后果：获得 TSX UI DSL 与 `nsh run` 热重载开发体验，同时保留全部 Rust 域逻辑、统一额度条与底层能力；CI / Release / `setup-toolchain` 恢复 `nsh` CLI 钉版安装并在 Cargo 测试前执行 `nsh check`、`nsh test` 与 `nsh build`。
- 证据：`gui/nsh/nsh.json`、`gui/nsh/App.tsx`、`gui/nsh/host/`、`gui/nsh/src/`、`gui/nsh/ext/skillstar-native/src/nshm_api/`、`tests/host_bundle_build.rs`、`dev.sh`、[项目边界](./boundaries.md#gui-壳native-shell--nsh)。

## 新增记录格式

```text
## D-NNN：标题

- 日期：YYYY-MM-DD
- 状态：proposed | accepted | superseded
- 背景：为什么必须做选择
- 决策：选择了什么
- 后果：获得什么、承担什么
- 证据：代码、测试、issue 或提交
```
