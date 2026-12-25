# MCP 路由与调用监控

状态：active（[D-124](../../decisions.md#d-124mcp-环回路由器与调用监控)）

本文件是「让 Agent 经 SkillStar 访问外部 MCP 服务」与「记录经过 SkillStar 的 MCP 调用」两个能力的唯一契约：谁能被路由、线上形状、会话与失败语义、日志与聚合、CLI 与 GUI。外部 MCP 服务的纳管、客户端配置的无损同步与内置商店仍在 [MCP](../mcp/README.md)（`crates/ss-mcp-hub`）；本机项目技能 stdio 服务仍在 [Project skills MCP](../project-skills-mcp/README.md)（`crates/ss-mcp`），两者都不经过本路由器。

## 1. 所有权与运行位置

| 部分 | 代码 | 说明 |
| --- | --- | --- |
| 路由器 | [`crates/ss-mcp-hub/src/router/`](../../../crates/ss-mcp-hub/src/router/) | 环回 Streamable HTTP 端点；`ss-mcp-hub` 的公开模块 `router` |
| 调用日志与活动 | [`crates/ss-mcp-hub/src/calls/`](../../../crates/ss-mcp-hub/src/calls/) | JSON Lines 落盘、两代滚动、周期聚合 |
| 开关与端口 | [`crates/ss-core/src/config/mcp_router.rs`](../../../crates/ss-core/src/config/mcp_router.rs) | `config/mcp_router.json`，默认关闭 |
| 同步改写 | [`crates/ss-mcp-hub/src/library/sync.rs`](../../../crates/ss-mcp-hub/src/library/sync.rs) | 按开关与 `route` 决定写路由器 URL 还是直连 |
| GUI 守护 | [`crates/ss-app/src/mcp_router.rs`](../../../crates/ss-app/src/mcp_router.rs) | `spawn_gui_background` 里跟随配置热切换 |
| 终端 | [`crates/ss-app/src/cli/mcp_router.rs`](../../../crates/ss-app/src/cli/mcp_router.rs) | `skillstar mcp route` / `skillstar mcp calls` |

同一条路由器实现只在 `ss-mcp-hub`。GUI 进程与 `skillstar mcp route` 都只是它的宿主：GUI 关窗后进程继续（[D-115](../../decisions.md#d-115桌面宿主扩到-windows关闭窗口改为应用层隐藏两平台一致的常驻)），终端前台运行到 Ctrl-C。

## 2. 哪些服务会被路由

一个服务在**同一次同步**里写成路由器端点，当且仅当以下全部成立：

1. `config/mcp_router.json` 的 `enabled` 为真；
2. 服务自己的 `route` 为 `true`（`data/mcp/library.json`，GUI 编辑器的「经 SkillStar 路由」）；
3. 传输方式不是旧版 SSE（路由器只代理 stdio 与 Streamable HTTP）；
4. 目标 Agent 已注册，且其配置格式支持远程服务（`McpFormat::supports_remote`）；
5. 这个服务不是该 Agent 自带的（[客户端自带的服务](../mcp/README.md#2-三层无损入侵契约)）：同步永远不会把它写成路由器端点，`/mcp/<agent>` 也不承载它，哪怕 `library.json` 里还留着这样的组合。

满足时写进 Agent 配置的是 `url: http://127.0.0.1:<port>/mcp/<agent>`、远程传输，`command` / `args` / `env` / `headers` 全部清空——服务自己的命令、URL 与密钥只留在 `library.json`。任一条件不满足时保持直连。关掉全局开关或改端口不需要删除 `route` 标记：下一次同步会把直连写回；再打开时同样一次同步完成切换。

端口是同步结果的一部分（写进了所有路由条目的 URL），所以改端口必须重新同步；GUI 的开关/端口保存与 `skillstar mcp route --enable` 都会立即同步。

## 3. 端点与协议

| 端点 | 用途 |
| --- | --- |
| `POST /mcp/<agent>` | 该 Agent 的服务；路径里的规范 id 既用于筛选（`agents` 包含它）也写进调用日志。不在注册表中的 ID 返回 HTTP 404 |
| `POST /mcp` | 全部已路由服务；给手工配置的客户端用，日志的 Agent 为空 |
| `GET /healthz` | 路由器在线时返回 `ok`；`skillstar mcp calls` 与 GUI 状态条用它判断进程是否在服务 |

- 传输形状是 MCP Streamable HTTP 的 JSON 应答：一个请求一段 JSON-RPC 应答，不提供服务端事件流，也不分配 `Mcp-Session-Id`。`GET` / `DELETE` 返回 405（`Allow: POST`），只有通知的 POST 返回 202。
- 只绑 `127.0.0.1`。带 `Origin` 头的请求一律 403：浏览器里的网页不得借用户已配置的服务出网（与 magpie `mcpProxy` 的防护一致）。
- `initialize` 回显客户端请求的协议版本，声明 `capabilities.tools.listChanged=false`，`serverInfo.name` 为 `skillstar-router`。`ping` 返回空对象。其他方法返回 JSON-RPC `-32601`。
- 工具名是 `<server>__<tool>`（magpie `hubNamed`）：`tools/list` 并行向每个候选服务取工具（每服务 10 秒超时、8 页游标、结果缓存 60 秒，失败的服跳过并记 debug 日志，不阻塞其余服务），去掉 `disabledTools` 后加前缀；`tools/call` 按最长服务名前缀解析，再以服务自己的工具名转发。
- 未知工具、未选中该 Agent 的服务、被禁用的工具都返回 `-32602`；下游服务拒绝或超时以 `-32603` 报告，并把原因写进消息。工具自身的 `isError: true` 结果原样透传（Agent 照常看到工具错误），同时按失败记录。
- 一个服务一个会话：stdio 在第一次 `tools/list` 或 `tools/call` 时启动，闲置 15 分钟后关闭；远程服务保留 `mcp-session-id`，收到 404 时重新初始化一次再重试；服务定义（命令、URL、头、禁用工具等任何字段）变化后旧会话立即关闭。单次调用上限 5 分钟，列表 10 秒；超时或传输失败会关闭该服务的会话，下一次调用重新建立。
- URL 指回本路由器的服务不会被当作候选（自指环回会被跳过并记 debug 日志）。

## 4. 调用记录与活动视图

- 每次经过路由器的 `tools/call` 追加一行 JSON 到 `data/mcp/calls.jsonl`：`atMs` / `agent` / `server` / `tool`（服务自己的名字，不带前缀）/ `durationMs` / `ok` / `error?`。**不记录参数**（与 magpie 的 MCP 行一致）。
- 单个文件达到 8 MiB 时滚动：旧 `calls.1.jsonl` 删除、`calls.jsonl` 改名为 `calls.1.jsonl`、新文件重新追加。最多两代；写日志失败只影响这一行，不影响调用本身。
- 聚合周期：`24h`（以当前整点为终点 24 个小时桶）、`7d` / `30d`（本地自然日）。输出总数、失败数、P50/P95、逐桶序列、前一等长窗口的调用/失败数，以及按服务、工具、Agent 与失败归组（最多 20 组，每组最近 8 条）。
- 只有经过路由器的调用可见：直连服务显示 0 次调用，这不等于没有失败。历史只在两代日志内。

## 5. CLI

```bash
skillstar mcp route [--port N] [--enable]   # 前台serve；--enable 打开配置并同步 Agent 配置
skillstar mcp calls [--period 24h|7d|30d] [--server NAME] [--clear] [--json]
skillstar mcp add <name> ... --route         # 新增/更新服务时标记经路由器
```

`mcp list` 的文本输出把 `route` 服务标为 `routed`。开关或端口变化后需要一次 `skillstar mcp sync`（GUI 与 `mcp route --enable` 会自动做）。

## 6. GUI

MCP 页第 4 个页签[「监控」](../../../gui/nsh/src/pages/mcp/view/calls.rs)只在页面可见时每 20 秒刷新一次。重新进入只补缺失的数据，再点已选周期不重复查询。读取状态、统计和清空记录以及保存路由配置都在后台完成。端口和开关共用保存状态，读取初始状态或保存期间禁用重复提交。保存成功后立即刷新当前周期的调用统计，智能体同步失败时另发警告。保存失败则重读实际配置，较早发起的状态查询不能覆盖新端口。

- 顶部单行紧凑路由器条：本地路由器图标与标题、运行状态胶囊（运行中 / 未开启 / 未响应）、可点击直接复制的 `http://127.0.0.1:<port>` 端点胶囊、折叠式「端口 <N>」设置开关（1024–65535，回车或点击「应用」提交，空值与越界值恢复现有端口，未变更时直接收起），以及路由器总开关。
- 周期分段 `24小时 / 7天 / 30天` 与右侧「已接入 N 个服务」摘要；「刷新」与「清空记录」收于页面顶栏 `PageBar` 右侧动作区。
- 三态智能引导空态（`mcp-calls-empty`）：路由器未开启时提供「一键开启路由器」；已开启但尚无已路由服务时最多展示六个兼容服务的快捷入口，「为全部兼容服务开启路由」会接入全部兼容服务，跳过已暂停项和 SSE。没有兼容服务时显示说明；已接入时展示等待调用提示。
- 活动仪表盘：四枚统计卡（总调用 / 失败 / 中位耗时 / 慢请求，带较上期对比，变化率按旧版规则取最近整数，正好一半时向较大值取整）、[调用趋势](../../../gui/nsh/src/pages/mcp/view/monitor.rs)标注时间范围和成功、失败图例，按桶显示总调用量与底部失败部分，零调用桶留空。悬停可读时间和次数。服务占比条以最繁忙的服务为满宽，展开可看工具最近错误与耗时；失败归组仅在当前周期存在失败记录时展示。
- 服务行与详情抽屉显示路由标记（`mcp-route-badge-<server>` / `mcp-detail-route-pill`）；详情抽屉（`mcp-detail-route`）与编辑器高级选项（`mcp-editor-route`）可切换「经路由器转发」，SSE 服务的开关不可用且保存时按 `route: false` 写回；详情里开启路由但全局路由器未启用时，直接在提醒条内提供「立即开启路由器」按钮。[路由设置](../../../gui/nsh/src/pages/mcp/actions/router.rs)保存且处于开启状态时，等守护进程绑定端口，4 秒后再探一次状态。再次保存会取消上次待执行的复查；“清空记录”走页面统一的确认框。

## 7. 验证

```bash
cargo test -p ss-mcp-hub --locked            # router/calls 单测 + tests/router_sync.rs
skillstar mcp route --enable                 # 再检查 Agent 配置里是路由器 URL
skillstar mcp calls --period 24h
cargo test -p ss-gui-nsh --locked mcp::tests::   # 调用监控页签
```

路由器测试用一个假远程服务（tokio TCP，JSON-RPC）与一个把测试二进制自身再执行一次的假 stdio 服务跑端到端；同步测试用 `tests/router_sync.rs` 的真沙箱验证「路由器 URL / 直连 / SSE 永不路由」三种写盘结果。
