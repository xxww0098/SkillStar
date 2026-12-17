# 外部 MCP 管理与内置商店

状态：active（[D-118](../../decisions.md#d-118外部-mcp-管理域拆分到-ss-mcp-hub实施三层无损入侵并与-magpie-对齐-35-个-mcp-agent)、[D-122](../../decisions.md#d-122移除-gemini-cli-mcp-支持)、[D-124](../../decisions.md#d-124mcp-环回路由器与调用监控)）

本文档定义 `crates/ss-mcp-hub`、CLI `skillstar mcp` 管理子命令及 GUI **MCP** 页面的功能边界、支持的客户端、三层无损入侵约束与内置商店规范。本机项目技能推荐 stdio 服务仍在 [Project skills MCP](../project-skills-mcp/README.md)（`crates/ss-mcp`）。服务级 `route` 字段、本机环回路由器与调用监控在 [MCP 路由与调用监控](../mcp-router/README.md)：开启后条目写的是路由器端点，本章的无损写入规则不变。

---

## 1. 支持的 MCP 客户端

GUI、CLI、商店安装、配置发现与同步共用[客户端注册表](../../../crates/ss-mcp-hub/src/targets/paths_ext.rs)。注册表记录显示名、配置文件与安装探测方式，支持名单由[集成测试](../../../crates/ss-mcp-hub/tests/client_targets.rs)校验。项目页只展示其中具有项目配置适配的客户端，路径见[项目片段注册表](../../../crates/ss-mcp-hub/src/targets/project_targets.rs)。

- Grok Build 和 Grok 可单独选择，显示名与账号页一致，不带 Desktop / TUI 后缀；图标也一致：Grok Build 用桌面应用的官方图标（原 Cursor 立方体），与 Grok 区分开，见 [Agents](../agents/README.md)。Grok Build（桌面版）使用 `~/.cursor/mcp.json`，Grok（终端版）使用 `$GROK_HOME/config.toml`（默认 `~/.grok/config.toml`）。只有检测到 Grok Build 安装时，才会自动从共享的桌面配置中发现服务。Grok 也能读取桌面版的共享配置。[Grok Build MCP](https://docs.grok.com/build/agents-window/mcp)
- Kiro IDE 和 CLI 共用一个目标及 `~/.kiro/settings/mcp.json`。已有的 `kiro-cli` 分配和所有权记录归入 `kiro`。[Kiro MCP](https://kiro.dev/docs/mcp/configuration/)
- Amp 使用 `settings.json` 中的字面键 `amp.mcpServers`。[Amp MCP](https://ampcode.com/docs/customize/mcp)
- Muse Code 的用户配置带有 `schema_version: 1`，支持 stdio 和 Streamable HTTP，变量插值只用于 stdio 的 `env` 值。同步沿用现有服务器容器的拼写，项目片段使用 `mcpServers`。[Muse Code MCP](https://meta-models.github.io/muse-code-sdk/next/guides/extend/mcp-servers/)
- Pi 优先使用原生 `mcp.json`，仅有 `mcp-adapter.json` 时沿用适配器。Codex 保留 `env_vars`、`env_http_headers`、`bearer_token_env_var` 和工具禁用规则，OpenCode 的工具禁用写入 `tools`，Claude Code 的规则写入 `permissions.deny`。
- 升级会从 SkillStar 服务分配和写入账本中移除已下线客户端的 ID，保留服务定义和磁盘上的客户端配置。原先只分配给下线客户端的服务可在详情中重新选择目标。

---

## 2. 三层无损入侵契约

1. **字节 / 跨度（Byte/Span）保护**：
   - 编辑前完整检测 UTF-8 BOM 与 CRLF 行尾，写入后保持原编码与换行符。
   - 穿透 symlink 真实落盘路径写入，保持符号链接不被替换为普通文件；多硬链接目标采用同文件截断覆盖而非 rename 拆链；序列化字节与原文件完全一致时跳过磁盘写与备份。
   - **JSON / JSONC**：保留全部 `//`、`/* ... */` 注释、尾逗号、原有键序与缩进风格（`\t` 或空格数），仅替换目标 server 键值的字节区间或做最小补丁插入/移除。
   - **TOML**：精确解析 `[table]` 与 `[a.b]` 区间 span；修改 `[mcp_servers.<name>]` 及其 `[mcp_servers.<name>.env]` / `.headers` 子表或 dotted 键时，原样保留文件中其它全部表（如 Codex `[projects.*]`）、注释与排版。
   - **YAML**：DSH 只改目标行，保留文档头、无关配置与注释。
   - **DSH Patch**（`edit/dsh_patch.rs` 在 patch 文件里定位与编辑行，`edit/dsh_row.rs` 决定 SkillStar 的行长什么样；[D-123](../../decisions.md#d-123dsh-目标对齐-deepseek-harness-的-patch-分层纳管按服务名接管)）：patch 是「顶层序列 → `- insert:` 条目 → 行」三级，编辑器按行跨度定位到单个服务行。DSH 把多个 patch 文件分层组合：每个 profile 自己的 patch 在下，家目录层叠在上面；`insert` 只追加不去重，同一个 `serverName` 出现在两层就注册两次。
     - 目标文件：主路径是家目录层 `$DSH_HOME/cordis.patch.yml`，对全部 profile 生效。`profiles/*/cordis.patch.yml` 与仍存在的 `config.yaml`（DSH 0.2.x 不读，是旧版 SkillStar 的写入落点）列为 `also_paths`：只读，不往里写；撤回、同步时的接管与「移出原配置」会从里面删行。
     - 同步只往主路径写一份。写成功后，其它层里同名的 MCP 行一律移除，不管是谁写的：纳管或同步一个服务之后，它在 DSH 只剩 SkillStar 的那一行。旧版写进 `config.yaml` 与 profile patch 的 `# skillstar` 行在下一次同步时迁到家目录层。
     - 接管保留 SkillStar 不建模的东西：行的 `id`（带 `id` 的定向 patch 继续命中）、`disabled` / `inject` / `intercept` / `isolate`、`config` 里 `serverName` / `transport` / `command` / `args` / `env` / `url` / `headers` 之外的字段。新行追加在主路径末尾；这些字段取自第一条同名行，先看写入层，再看其余层。
     - 撤回只回收 SkillStar 自己的行：条目自身行内（`- insert:` 行上，或块内任意一行的缩进注释）带 `# skillstar` 标记，且该行的 `serverName` 或 `id` 命中目标。magpie 标成自己的行、`dsh mcp add` 写的行都不是 SkillStar 写的，撤回不碰它们。同一 `insert` 里的其它服务行原位保留；行删空的纯 `insert:` 条目整项移除。
     - 条目之间的空行与顶格注释不属于任何条目，删除条目时不带走。
     - `transport` 与 `@deepseek-ai/dsh-mcp-client` 的 schema 一致，只有 `stdio` 与 `streamable-http`；读取时 `http`（旧版 SkillStar 写出的值）也归一为 `Http`。读成 `!!js` 表达式的值写回时仍是 `!!js` 表达式。
     - 落盘前做两道校验：渲染出的行必须等于「原行换成受管字段」的语义树；编辑结果重新解析后必须等于「原文件按同一规则删掉目标行、再追加这一行」。对不上就不写：宁可拒绝并告警，也不落一份残缺配置。
   - **滚动备份**：写入真实变动前，将原文件（或空文件占位标记）归档至 `~/.skillstar/data/mcp/backups/` 并按滚动策略清理旧备份。

2. **条目级字段所有权合并**：
   - 每个 `McpFormat` 显式声明自己的 `owned_fields`；写入既有条目时先清理过时旧格式变体（如 `http` 切 `stdio` 时的互斥键），仅写入本次受管字段，保留用户手动加入的非托管字段（例如 `timeout`、`cwd`、`oauth`、`autoApprove`、`startup_timeout_ms` 与未显式覆写的 `startup_timeout_sec` 等）。

3. **账本级所有权追踪**：
   - `~/.skillstar/data/mcp/library.json`（互斥锁 `runtime/locks/mcp/library.lock`）记录 `servers[]` 与每个 Agent 的 `applied[agent].mcp` / `applied[agent].tools_off`。
   - 仅当 `agent` 在当前期望集合中或已存在 `applied[agent]` 记录时才读取/写入该 Agent 配置文件；删除操作仅移除账本中明确归属于 SkillStar 的同名条目。例外是分层目标（DSH）的同步：一个服务只留 SkillStar 写的那一行，其它层里的同名行随同步接管（[D-123](../../decisions.md#d-123dsh-目标对齐-deepseek-harness-的-patch-分层纳管按服务名接管)）。
   - 对 Agent 配置中未经纳管的现存 MCP（排除已知客户端内置服务，见下一条），只以 `foundServers` 暴露给用户选择「纳管（import）」或「带备份移除（remove-found）」。DSH 的发现覆盖它的全部层，家目录层在前，按 `serverName` 去重。
   - **客户端自带的服务不纳管、不监控**：命令或参数落在客户端自带运行时里的服务（Codex 的 `/cua_node/`、`/openai/codex/runtimes/`、`$CODEX_HOME/computer-use/`）由客户端自己写、自己改，SkillStar 对它一概不碰；判定只有 [`is_app_owned_internal`](../../../crates/ss-mcp-hub/src/targets/paths.rs) 一处。对自带它的那个客户端：发现里不出现，`import` 与 `remove-found` 都拒绝，保存或勾选智能体时把它分配给这个客户端会被拒（`AgentOwnedInternal`），同步时既不写入也不撤回，也不会被写成路由器端点。同一服务同步给别的客户端不受影响。
   - 旧版已把这样的服务纳管过的，下一次同步自动放掉：从该服务的智能体列表移除这个客户端（服务因此不再有智能体时整条移出库），账本不再认领，磁盘上的条目原样保留。条目若已被改写成路由器端点，先按服务自身的定义写回一次再放手，否则客户端会指向一个不再承载它的端口。`snapshot`（页面载入、`skillstar mcp list`）按同一条规则展示，但不动任何文件。
   - 已纳管的服务若仍被一条不是 SkillStar 写的行注册（别的工具把同名行写了回来），快照带 `managed_row_shadowed` 告警：DSH 会把服务注册两次。下一次同步会再次接管这些行；SkillStar 不阻止别的工具写 DSH。
   - 「移出原配置」是用户点名删除，按发现时的键匹配（条目名；DSH 为 `serverName`），不看这条是谁写的，DSH 的全部层一并处理。账本所有权只约束同步与撤回。逐文件执行后回读：目标仍在就必有告警——编辑器拒绝时是 `remove_failed`（带原因），没有任何拒绝却仍残留时是 `remove_found_incomplete`。GUI 与 CLI 以「这条是否还在 `foundServers`」判定成败，不把「调用没报错」当成功。

---

## 3. 内置商店、健康探测与 CLI / GUI 接口

- **内置 MCP 商店**：
  - `featured`：内嵌精选推荐列表（已移除 magpie 专有网关服务 `magpie-image` / `magpie-browser` / `magpie-web-search` / `magpie-vision` / `magpie-memory`）。
  - `snapshot`：嵌入自 magpie 对齐的离线快照 `crates/ss-mcp-hub/assets/market_servers.json`（包含 launch args / headers / env schema 提示），支持零网络即时检索与配置展开。
  - `online`：经 `ss_core::infra::http_client::probe_http_client` 查询官方 MCP Registry（`https://registry.modelcontextprotocol.io/v0/servers`），并在直输仓库/包名时在线探测 GitHub `pyproject.toml`（`github.com/owner/repo` 与裸 `owner/repo`）及 PyPI 包元数据；失败或离线时优雅回退至离线结果而不阻塞操作。
  - 直接地址识别：离线即可直接解析 `https://...`（Streamable HTTP / SSE）、`npm:<pkg>`、`npx ...`、`uvx ...` 命令串并支持手动 URL fallback；开启在线查询时补全 `github.com/owner/repo`、裸 `owner/repo` 与裸 PyPI 包名解析。
- **连通性探测（`check_server` / `skillstar mcp check`）**：
  - Stdio 经 `ss_core::infra::path_env::enriched_path()` 补全常用工具链与 Agent 二进制目录后执行 `initialize` → `notifications/initialized` → 分页 `tools/list`；HTTP / SSE 经 `probe_http_client_for_url` 执行 Streamable HTTP 与 Legacy SSE 握手（HTTP `405` 时自动互为回退）并分页获取工具列表；探测到的工具列表可在编辑/详情中逐项禁用并在支持的 Agent（`claude` / `codex` / `opencode`）中应用禁用规则，选中不支持工具禁用的 Agent 时详情页显示不兼容提示条（`mcp-detail-tools-unsupported`）。
- **项目级 MCP 片段**：
  - 按目标的项目配置格式生成可复制的预览，保留工程文件。
- **CLI 命令**：保留 `skillstar mcp serve --stdio` 与 `skillstar mcp approve <plan_id>`；提供 `list` / `agents [--installed]` / `store [query] [--online] [--limit N]` / `store-install` / `add` / `import` / `remove` / `remove-found` / `pause` / `resume` / `paste` / `snippets` / `tools` / `rename` / `sync` / `check` / `backups (list | restore)`（hub 子命令均支持 `--json`）。
- **GUI 页面**：Skills 侧栏导航组新增「MCP」入口（仅在 Skills 模式侧栏，保持 D-085 顶层两模式），[GPUI Kit 页面](../../../gui/kit/src/pages/mcp/bridge.rs) 通过 Rust 域接口读写服务。页面布局见下节；第 4 个页签「监控」的契约见 [MCP 路由与调用监控](../mcp-router/README.md#6-gui)。

---

## 3.1 GUI 页面布局（`gui/kit/src/pages/mcp/`）

MCP 页是操作台，不是长文档：**页面主体不滚动**，只有栏内滚动。一屏内同时看到服务清单、快捷智能体开关与当前服务的详情。

| 区域 | 代码 | 约定 |
| --- | --- | --- |
| 顶部工具栏 | [工具栏](../../../gui/kit/src/pages/mcp/view/toolbar.rs) 与 [共用尺寸](../../../gui/kit/src/toolbar.rs) | 顶部按服务、商店、项目、监控排列四个页签。「服务」和「商店」显示各自的搜索框与右侧 `···` 更多菜单（`mcp-btn-more`：立即同步全部、检测全部连通性、A→Z/Z→A 排序、批量管理、配置备份与恢复）和「添加」（`mcp-btn-new`）；「监控」页签右侧展示刷新与清空记录按钮；「项目」页签保持极简聚焦。 |
| 监控页签 | [调用记录](../../../gui/kit/src/pages/mcp/view/calls.rs) 与 [监控](../../../gui/kit/src/pages/mcp/view/monitor.rs) | 独立满宽页签：单行紧凑本地路由器条（可复制端点、折叠端口设置、开关与运行态胶囊）、24h/7d/30d 周期分段、三态智能引导空态、统计卡与含图例/悬停提示的逐桶柱状图、带相对占比条的服务与工具明细，以及有失败时才展示的失败归组（[契约](../mcp-router/README.md#6-gui)）。 |
| 左栏（服务列表） | [服务列表](../../../gui/kit/src/pages/mcp/view/catalog.rs) | 首次加载默认打开首项，关闭后刷新仍保持收起。当前服务移除后转到列表首项。批量删除失败保留勾选。加载时显示骨架屏，列表从上到下依次显示同步提醒条（单条直接显示，多条展开查看，重试不会改变展开状态）→ 发现已有服务条 → 轻量化总数与状态筛选条（存在已暂停服务时出现 `全部 / 启用中 / 已暂停` 胶囊）→ 间距 `10px` 的服务行清单（按可见区域绘制，批量全选覆盖完整筛选结果）；批量管理时底部浮出居中圆角操作胶囊（`mcp-batch-bar`）。 |
| 发现已有服务条 | [服务发现](../../../gui/kit/src/pages/mcp/view/discovery.rs) | 默认折叠成一行（标题 + 计数 + 来源 Agent + 无损保留提示）；`found` 不超过 3 条时默认展开；多于 1 条时提供主色「全部导入」（`mcp-adopt-all`），遇到同名不同配置冲突自动停下弹出策略框。展开后视口定高封顶 `120px` 并在内部滚动，行内动作按钮为「导入 / 移除」。移除后条目已消失才提示成功；条目仍在则报错误提示。 |
| 服务行 | [服务行](../../../gui/kit/src/pages/mcp/view/server.rs) | `68px` 独立圆角卡片行（`14px` 圆角、`10px` 间距、中性细边，选中时使用 `card_active` 底色）：`36×36` 传输方式图标块 + 名称（等宽）/ 路由徽标 / 可点开详情的连通状态胶囊（检测中黄点、成功绿点并显示工具数、失败红点，未检测时留空） / 端点命令；右侧依次是最多 4 枚可直接在行内一键启停的 `28×28` Agent 快捷开关槽（`+N` 或「未分配智能体」）与 `ok` 色调总启停开关。 |
| 详情栏 | [详情](../../../gui/kit/src/pages/mcp/view/details.rs) 与 [共用详情栏](../../../gui/kit/src/chrome/detail.rs) | 右侧详情列宽 352pt，两侧各留 12pt，面板圆角 16pt，带投影。顶部固定总开关和关闭按钮，滚动正文按高频到低频依次展示三张卡片（1. 同步到智能体：默认双列显示已安装的智能体，每项 135 × 34pt，间隔 6pt，名称最多两行，未选中的图标为灰度、42% 不透明度，底部可展开「查看全部智能体（数量来自注册表）」与搜索框，支持不兼容能力提示 → 2. [测试连接与工具](../../../gui/kit/src/pages/mcp/view/tools.rs)，显示检测状态、工具数和耗时。复测时保留上次结果并禁用重复检测。客户端不支持禁用工具时在结果前提示。工具按 32pt 等高行展示，最大高度 166pt，独立滚动，整行点击切换勾选，悬停可看完整说明 → 3. 连接与路由：命令或 URL 最多显示三行，复制时保留完整内容。环境变量与请求头只展示键名，启动超时大于零时单独显示秒数。路由器转发开关及路由器未开时的一键开启快捷按钮）→ 吸底编辑 / 删除脚。首次载入自动选中第一个服务，关闭后刷新不自动重开。 |
| 商店页签 | [商店](../../../gui/kit/src/pages/mcp/view/store.rs) | 顶部 `44px` 筛选栏（`全部 / 精选 / 本地 / 远程` 快捷筛选胶囊 + 错误提醒 + 带提示的「联网搜索」开关），搜索输入停顿 200ms 后查询，切换页签保留搜索与结果，旧请求不得覆盖新结果。首次加载超过 300ms 才显示骨架网格，空结果离线时提供「开启联网搜索试试」直达按钮；下方网格按可见行渲染，卡片高 156pt、间隔 16pt、圆角 16pt（带悬停反馈与 `38px` `well` 页脚承载运行方式、登录/配置提示及「安装 / ✓ 已添加 / 安装副本」操作）。 |
| 项目配置与弹窗 | [项目配置](../../../gui/kit/src/pages/mcp/view.rs)、[编辑器](../../../gui/kit/src/pages/mcp/forms/editor.rs)、[备份与恢复](../../../gui/kit/src/pages/mcp/view/modals.rs) | 项目配置改为通透单栏：顶部已安装客户端优先排序的横向胶囊栏 + 下方全宽代码预览卡片（相对路径旁标明格式，复制时反馈当前客户端，只有代码区滚动，底部固定只读提示）。添加与编辑共用弹窗。新建时顶部等宽切换「粘贴配置 / 手动填写」。单条解析后保留原文，表单顶部显示识别结果，确认后保存。多条按默认智能体批量导入，重名自动改名，项目页导入后留在原页。手动表单滚动区最高 440，底部操作固定。保存先检查名称、命令或地址，再检查参数、键值和超时。修改输入会清除错误，保存失败保留草稿。「高级选项」先列路由再列超时，编辑已有路由或超时时自动展开，超时校验失败也会展开。切到 SSE 暂停路由，切回时恢复原选择，保存 SSE 时始终关闭路由。[商店安装](../../../gui/kit/src/pages/mcp/forms/store.rs) 标注必填项，隐藏密钥输入，关闭即丢弃草稿。无配置项的已添加服务在商店原位打开编辑器，安装副本后入口指向实际新增的服务名。安装时支持就地切换「仅已装 / 全部」，并对当前列出的智能体提供「全选 / 取消全选」（列表外已选目标保留）；重名配置冲突弹双行说明策略框；滚动备份按文件名与路径分层展示。 |

文案走 [ms()](../../../gui/kit/src/pages/mcp/mcp_strings.rs)（`zh-CN` / `en` 同步维护），颜色一律经 [Token::color](../../../gui/kit/src/theme.rs)（`current` / `paper` 双主题）。新增字段或交互时同步更新上表与本节。

---

## 4. 如何向内置商店新增 MCP 服务

内置商店在 `crates/ss-mcp-hub/src/store/mod.rs`（`query_store`）中按 **`featured`（置顶精选） > `snapshot`（离线快照） > `online`（官方 MCP Registry / GitHub / PyPI）** 顺序聚合去重：

- 同 `id` 仅保留先命中条目；若 `snapshot` 的短 `name` 已在 `featured` 中出现，也会被去重让位于 `featured`。
- 两个离线数据源都在编译期嵌入二进制（`featured.rs` Rust 源码 + `assets/market_servers.json` 的 `include_str!`），**修改后需重新构建/运行程序方可生效**。

| 需求场景 | 修改位置 | 特点 |
| --- | --- | --- |
| 需置顶推荐、`featured` 徽标、精调描述或交互输入模板 | [`crates/ss-mcp-hub/src/store/featured.rs`](../../../crates/ss-mcp-hub/src/store/featured.rs) | 排在最前；可精确控制 `args`、默认 `env`、`StoreInputSpec` 与 `format` |
| 批量收录社区服务，或从 MCP Registry 格式 JSON 导入 | [`crates/ss-mcp-hub/assets/market_servers.json`](../../../crates/ss-mcp-hub/assets/market_servers.json) | 遵循官方 Registry JSON 结构；自动解析包管理器与环境变量输入提示 |

---

### 方式一：新增置顶精选服务（`featured.rs`）

在 `featured_servers()` 返回的 `Vec<StoreItem>` 中追加一条 `local(...)`（Stdio）或 `remote(...)`（Streamable HTTP）。严禁重新引入任何 `magpie-*` 专有条目。

#### 1) 本地 Stdio 服务示例

```rust
local(
    "postgres",                                  // 唯一 id 与默认安装名（建议 <=32 字符）
    "PostgreSQL",                                // 商店卡片标题
    "Model Context Protocol",                    // 发布者
    gh("modelcontextprotocol"),                  // 图标 URL（gh("owner") 生成 GitHub 头像，或传 PNG/SVG URL）
    "https://github.com/modelcontextprotocol/servers/tree/main/src/postgres",
    "Read-only access to PostgreSQL databases and schema inspection.",
    "npx",                                       // runs / 启动命令：npx | uvx | docker | 可执行名
    &["-y", "@modelcontextprotocol/server-postgres"],
    &[],                                         // 默认固定环境变量：&[("KEY", "VALUE")]
    vec![StoreInputSpec {
        key: "dsn".into(),
        where_field: "arg".into(),               // "env" | "header" | "arg"
        label: "Connection URL".into(),
        description: "PostgreSQL DSN passed as positional CLI argument".into(),
        placeholder: "postgresql://localhost/mydb".into(),
        secret: false,
        required: true,
        format: String::new(),                   // 含 "{}" 时按模板替换，如 "--dsn {}"
    }],
),
```

若只需一个必填的密钥型环境变量，可直接复用内置辅助函数 `secret_env(key, label, description)`：

```rust
local(
    "my-tool",
    "My Tool",
    "Acme",
    gh("acme"),
    "https://github.com/acme/my-tool-mcp",
    "Short description shown on card.",
    "uvx",
    &["acme-mcp-tool"],
    &[("DEFAULT_REGION", "us-east-1")],
    vec![secret_env("ACME_API_KEY", "API key", "Get token at app.acme.example/keys")],
),
```

#### 2) 远程 HTTP / SSE 服务示例

```rust
remote(
    "my-cloud",                                  // id 与默认本地服务名
    "My Cloud MCP",
    "Acme Cloud",
    gh("acme"),
    "https://docs.acme.example/mcp",
    "https://mcp.acme.example/mcp",              // Streamable HTTP 端点 URL
    "Manage cloud resources over MCP.",
    false,                                       // sign_in: true 表示首次使用需浏览器 OAuth
    vec![StoreInputSpec {
        key: "Authorization".into(),
        where_field: "header".into(),
        label: "API Token".into(),
        description: "Bearer token for Acme MCP".into(),
        placeholder: "tok_...".into(),
        secret: true,
        required: true,
        format: "Bearer {}".into(),              // 安装时自动格式化为 "Bearer <用户输入>"
    }],
),
```

> 注：`remote(...)` 默认构造 `Transport::Http`（各客户端兼容度最高）。若服务端点只支持旧版 SSE，可在构造后把返回项的 `transport` 与 `template.transport` 改为 `Transport::Sse`。

#### `StoreInputSpec` 字段说明

- `where_field`:
  - `"env"`：写入 `server.env[key]`
  - `"header"`：写入 `server.headers[key]`
  - `"arg"`：将格式化后的值按空白分词并追加到 `server.args` 末尾
- `format`：留空直接写入原值；包含 `{}`（例如 `"Bearer {}"` 或 `"--root {}"`）时，安装器会把 `{}` 替换为用户填的值。

---

### 方式二：新增或更新离线快照（`assets/market_servers.json`）

文件顶层为 JSON 数组（`RawMarketServer[]`），与官方 `registry.modelcontextprotocol.io/v0/servers` 的 `server` 结构对齐；检索权重优先按 `match_by_addr`、`name`/`title` 精确/包含匹配与 `stars` 排序。

#### 1) 包发布型（Stdio：npm / pypi / oci docker）

```json
{
  "name": "io.github.example/my-mcp-server",
  "title": "My MCP Server",
  "description": "One-line description displayed in built-in store.",
  "websiteUrl": "https://github.com/example/my-mcp-server",
  "repository": { "url": "https://github.com/example/my-mcp-server" },
  "icons": [{ "src": "https://github.com/example.png?size=96" }],
  "packages": [
    {
      "registryType": "npm",
      "identifier": "@example/my-mcp-server",
      "runtimeHint": "npx",
      "transport": { "type": "stdio" },
      "packageArguments": [
        {
          "type": "named",
          "name": "--workspace",
          "valueHint": "/path/to/workspace",
          "description": "Workspace root directory",
          "isRequired": true
        }
      ],
      "environmentVariables": [
        {
          "name": "EXAMPLE_API_KEY",
          "description": "API key for Example service",
          "isRequired": true,
          "isSecret": true
        }
      ]
    }
  ],
  "stars": 1200
}
```

自动映射规则（[`snapshot.rs`](../../../crates/ss-mcp-hub/src/store/snapshot.rs)）：
- 优先选用 `registryType` 为 `"npm"`（默认 `npx -y`）或 `"pypi"`（默认 `uvx`），其次为 `"oci"` / `"docker"`（默认 `docker run --rm -i`），也可用 `runtimeHint` 显式指定执行器。
- `packageArguments` 有固定 `value` 或 `default` 时直接加入默认 `args`；含 `valueHint` 或 `isRequired: true` 且无默认值时自动生成安装输入项（`where_field: "arg"`，`named` 类型自动带 `"--flag {}"` 格式）。
- `environmentVariables` 有固定 `value` 时写入默认 `env`；无固定值且 `isRequired` / `isSecret` 为 `true` 时自动生成 `where_field: "env"` 输入项。

#### 2) 远程端点型（Streamable HTTP / SSE）

```json
{
  "name": "com.example/remote-mcp",
  "title": "Example Remote MCP",
  "description": "Cloud-hosted MCP endpoint.",
  "websiteUrl": "https://example.com/mcp",
  "repository": { "url": "https://github.com/example/remote-mcp" },
  "remotes": [
    {
      "type": "streamable-http",
      "url": "https://mcp.example.com/v1",
      "headers": [
        {
          "name": "Authorization",
          "value": "Bearer {EXAMPLE_TOKEN}",
          "description": "API token from dashboard",
          "isRequired": true,
          "isSecret": true
        }
      ]
    }
  ],
  "stars": 850
}
```

- `remotes[].type` 填 `"streamable-http"` 映射为 `Transport::Http`，填 `"sse"` 映射为 `Transport::Sse`。
- `headers[].value` 若含 `{...}` 占位符，会自动转化为 GUI/CLI 安装输入弹窗（`Bearer {...}` 转为 `"Bearer {}"` 格式模板）。

---

### 收录前兼容性检查清单

1. **名称规范**：`id` 与生成的默认短 `name` 建议仅用 `[A-Za-z0-9_-]` 且长度 `<= 32`（满足 DeepSeek Harness `^[A-Za-z0-9_-]{1,32}$`）。
2. **环境变量键名**：优先使用全大写字母、数字与下划线（`^[A-Z][A-Z0-9_]*$`），保证 Codex `env_vars` 与 OpenCode `{env:NAME}` 无障碍透传。
3. **传输协议兼容度**：SSE 兼容性以客户端能力为准。远程服务建议优先提供 `streamable-http`（`Http`）并尽量附上对应的本地包（`packages`）。
4. **模板合法性**：Stdio 必须带非空 `command`；远程必须带有效 `http://` 或 `https://` URL，以便通过 `env_refs::validate_server`。

---

### 验证命令

完成编辑后，执行以下本地验证即可：

```bash
# 1. 自动校验 featured 唯一性/无 magpie 前缀，以及全部 featured + snapshot 模板合法性
cargo test -p ss-mcp-hub --locked

# 2. 用 CLI 检索并确认新条目展示与安装参数正常
cargo run -p ss-bin --bin skillstar --locked -- mcp store <关键词>

# 3. 验证 GUI 桥接与 MCP 商店视图
cargo test -p ss-gui-kit --locked
```
