# Marketplace

状态：active

本文件维护技能市场快照、搜索和 Publisher 浏览契约。

## 所有权

- `ss-marketplace` 拥有 SQLite snapshot、FTS、远程 seed/refresh、Marketplace 专用 DTO。
- 市场列表、搜索结果与已安装技能共用 `ss-core::types::Skill`；Marketplace 不定义同名副本，也不增加仅用于掩盖重复所有权的转换链。
- `db` 与远程 loader 是 crate 内实现，不作为外部深路径 API；调用方消费 crate root DTO 或明确的 `snapshot` use-case 入口。
- 市场快照由 `ss-app::bootstrap::init_marketplace_snapshot` 装配。CLI、桌面启动和两个市场页的首次读取共用该入口；数据库路径相同便复用已迁移的池，数据根与安装查询回调随当前配置更新。切换数据库或迁移失败后的首次读取会重新初始化。查询和 schema 归 `ss-marketplace`，MCP serve 跳过此入口。
- 首页与发布者页共用列表快照的四个字段 `data`、`snapshotStatus`、`snapshotUpdatedAt` 和 `error`。列表错误含 `kind/scope/detail`，详情抽屉直接显示错误字符串。首页保留安装时的原名 `called`，发布者仓库行省略该字段。
- 技能安装仍归 `ss-skills`；“搜索结果 → 安装”的跨域流程通过 command/`ss-app` 组合窄 facade。

## 本地优先

- 页面和 CLI search/find 先查询本地 snapshot/FTS，返回 freshness/seeding 状态。
- 远程同步是明确后续动作，不能让页面直接以浏览器 HTTP 替代本地数据源。
- publisher/detail 页面与主列表复用同一 local-first flow；缺 description 时不在浏览器临时 hydrate 另一份数据。
- DB 操作优先短生命周期 WAL connection，避免进程级单 connection lock 阻塞并发读。
- 所有远程 HTTP 使用 `probe_http_client`，GitHub repo 操作遵循 mirror/fallback。
- 同一个仓库有两个写入方：`publisher_repos:<publisher>` 来自 `/official` 聚合（仓库清单完整，但会保留仓库已经不再提供的技能），`repo_skills:<source>` 来自仓库页（当前状态）。仓库页一旦同步成功就是该仓库技能行的唯一权威，聚合刷新只给从未抓过仓库页的仓库做种子；仓库卡片上的技能数由本地技能行推导，没有行时才回退到聚合计数，因此卡片与点进去看到的列表不会不一致。
- taxonomy/pack 没有界面；对应 crate API（`models`、`snapshot::registries`、`snapshot::taxonomy`）已随死代码清理删除，仅 SQLite 历史表结构在迁移中保留。

## 描述回填

榜单 SSR 载荷与 `/api/search` 行都不携带 description（2026-10-06 实测：SSR 技能对象只有 `source/skillId/name/installs/weeklyInstalls/isOfficial`），技能的一行描述只存在于各自详情页的 JSON-LD `SoftwareApplication.description`（`remote::fetch_skill_description`）。

- 每次榜单同步（含内容未变的 skip-rewrite）都会在后台 fire-and-forget 触发一轮 `snapshot::backfill_missing_descriptions`：取榜单排名最高、仍缺描述的 `ENRICH_BATCH`（24）个技能，`ENRICH_CONCURRENCY`（6）并发抓详情页，把描述写回 `marketplace_skill.description` 并刷新 FTS。测试构建不触发，单元测试不会因此碰网络。
- 只回填 `ENRICH_RANK_CAP`（300）名以内的技能；可见的头部几屏在数轮同步内填满，长尾不值得逐页流量。
- snapshot schema v15 给 `marketplace_skill` 加 `description_sync_at` 水位：详情页没有描述或抓取失败的技能不会被每一轮反复重试，`ENRICH_RETRY_DAYS`（7 天）后才再次尝试。抓到空白（纯空白文本）按未命中处理，只写水位。
- 写入用 `WHERE description = ''` 守卫，不会覆盖更完整来源（如 detail sync、搜索 seed）写入的描述。
- 市场页（`gui/kit/src/pages/marketplace/`）在手动同步成功后延迟重读列表，让当轮回填的描述无需用户操作即可浮现；其余读取路径按各自正常节奏看到新描述。
- 仓库技能没有榜单排名，`ENRICH_RANK_CAP` 的候选查询永远选不到它们，所以另有 `snapshot::backfill_repo_descriptions(source)`：候选来自 `marketplace_repo_skill`（按页面顺序 rank/installs 排序），在 `get_repo_skills_local` 读到空描述时 fire-and-forget 触发一轮。[发布者详情页](../../../gui/kit/src/pages/marketplace/publisher/view/sync.rs)在可见时每 100 ms 查看进度。进度变化或本轮结束时重读，只填补同仓同名技能的空白描述，保留选择、安装状态和滚动位置。切走暂停轮询，返回后继续，切换仓库后忽略旧结果。详情页的 JSON-LD 在文档头部，抓到就停，不再把剩余 HTML 下完。重读不重新扫描已安装技能。水位与批量仍是 `ENRICH_*`；仓库这一轮的并发是 `REPO_ENRICH_CONCURRENCY`（12）。

## 多源拉取与内容寻址

对抗审查设计：商店不能依赖单一远端。

- 拉取按 host 候选链执行：`remote::marketplace_hosts()` 以 `https://skills.sh` 为首；若启用了 GitHub 加速，则追加 `{mirror}https://skills.sh/`（按用户排序、跳过熔断源，去重）。`fetch_with_failover` 按序尝试，成功即停，全部失败返回聚合错误。商店没有单独的加速源列表。
- 每次成功拉取产生 `FetchMeta{payload_sha256, source_host, etag, degraded}`：sha256 是响应体内容指纹；`source_host` 记录实际服务端；服务端 ETag 存在时记录；`degraded` 标记这份 payload 是解析降级/兜底得到的，不是完整可信结果。
- `If-None-Match` **只**发给当初签发该 ETag 的 `source_host`。把 skills.sh 的 validator 带到加速源包装地址上会产生假 304，把快照钉死在旧 host 上。
- snapshot schema v11 起，`marketplace_sync_state` 含 `source_host`/`payload_sha256`/`etag` 三列。快照同步是内容寻址增量写：本次 payload 与上次记录相同（304 或 sha256 一致）时，只刷新 scope 时间戳并保留旧指纹与旧 `source_host`，不重写数据表；内容变化才走既有 delete+reinsert 事务。唯一例外是 `etag`：服务端可能在同字节响应上轮换 validator，所以本次带回 ETag 就采纳（`COALESCE(new, old)`），否则一直发一个服务端已经不认的 token，再也拿不到 304。
- snapshot schema v14 清理了已下线历史 MCP 商店的表及其 `marketplace_sync_state` 行。
- 加速包装只在主站请求失败后尝试。加速源是中间代理，只在用户打开 GitHub 加速时进入候选链。

## 降级数据不冒充新鲜数据

远端结构改版或响应无法完整解析时，拉取侧可以退回兜底解析，让用户至少看到一部分内容，但这份内容不允许以「已是最新」的姿态呈现。

- 判定发生在**合并兜底数据之前**：榜单是否降级由「SSR HTML 有没有解析出榜单」决定，而不是由合并后的行数决定。`/api/search` 只是补充；HTML 解析不出东西时它就成了全部答案（≤200 条对字面词 "skill" 的模糊匹配、没有 skills.sh 的排名），这个事实本身就置位 `degraded`。合并后再问「结果是不是空的」永远得到「不空」，等于整套机制在它唯一要防的场景里不生效。
- 两半都没有产出（HTML 解析为空且 API 也失败）不是降级而是**没有载荷**：直接失败，不允许用空榜单覆盖已有快照。
- `FetchMeta.degraded` 为真时，scope 同步落库后不写正常 TTL，而是把该 scope 标记为**需要再次刷新**：下一次本地读到的状态是 `stale`，不是 `fresh`。
- degraded 状态必须有出口。完整载荷是唯一出口，且**优先于内容寻址**：stored 为 degraded 时，即使字节与上次完全相同也强制重写（当时存下的指纹属于一份「当时解析不了」的载荷，解析器修好后重新解析同一份字节正是主要恢复路径）；同理 stored 为 degraded 时不发 `If-None-Match`，否则只拿到 304 就永远没有 body 可重新解析。
- 读路径的新鲜度契约按**该读路径有没有自己的 scope**分两级，两级都不得因为「表里有行」就断言 `fresh`：
  - 有 scope 的读路径（`all` 列表、hot / trending 榜单、publishers、repo skills、skill detail）完整遵守 scope 新鲜度：TTL 过期或 degraded 一律 `stale`。`all` 列表的数据虽然读全表，新鲜度仍由 `leaderboard_all` scope 决定。
  - search / AI search 读的是 `marketplace_skill` 全表，没有自己的 TTL（命中可能来自榜单同步，也可能来自刚刚的单次 query seed，后者不因榜单到期而变旧），因此只适用契约中的降级部分：`leaderboard_all` 处于 degraded 期间，search 一律报 `stale` 而非 `fresh`——兜底写入的行同样会被搜出来，不允许以「已是最新」呈现。
- AI search / 市场搜索是否要为某个关键词回远端补种，**按关键词逐个判定**，判据是该关键词自己的 `search_seed:<keyword>` 同步记录（大小写归一），并在本地 FTS 命中不足（少于 5 条）且超过 10 分钟未补种时自动从远程获取补充结果写入快照后返回（离线/无远程 fetcher 时退回纯本地结果）。
- 默认 `all` 榜单采用同源仓库交错打散（同一 `source` 连续最多排 2 条），防止单一百技能热门仓库刷屏。
- 市场搜索框支持直接识别 GitHub URL、`owner/repo` 或 `npx skills add ...` 安装命令字符串，展示直达跳转卡片进入导入扫描；市场卡片已安装状态同时匹配同源重命名并存的本地技能（通过 `library.json` 的 `called` 原名与 `source` 映射）。这张映射也是卡片动作的身份：安装或卸载成功后页面就地翻被操作的那一行，不以桥返回的落盘名为准（并存改名后落盘名是 `<name>-<owner>`）；从卡片卸载按行的 `source` + 原名解析落盘目录（`ss_marketplace::snapshot::installed_folder_for`，与已安装判定共用同一张索引），不会卸掉占用原名的另一条技能。
- 界面因此会在降级数据上显示 stale 标签并触发一次后台自动刷新；用户看到的是「这份数据不完整、正在重取」，而不是一个静默的残缺榜单。
- 降级写入本身仍是成功路径（数据可用），不把 scope 记成失败态（`degraded_reason` 非空、`last_error` 保持 NULL）。但 `last_success_at` 与 `last_error` 同时非空是**正常可达状态**（任何一次成功之后的刷新失败都会产生它，包括拒绝降级载荷时）：`last_success_at` 回答「数据何时落地」，`last_error` 回答「最近一次刷新为何失败」，「数据可不可信」只由 `degraded_reason` 回答。诊断消费方不得用 `last_error.is_some()` 推断「没有数据」。

## 快照状态与错误呈现

`LocalFirstResult<T>`、`SnapshotStatus`、`SyncStateEntry` 的形状只有一个 SSOT：`crates/ss-marketplace/src/snapshot/mod.rs`；`MarketplaceSkillDetails` 与 `SecurityAudit` 的 SSOT 是 `crates/ss-marketplace/src/remote/skill_details.rs`。安装前查询复用这一行结构，查询条件见[技能](../skills/README.md)。改这些结构时同步调整 `gui/kit/src/pages/marketplace/bridge.rs` 和 `gui/kit/src/pages/marketplace/types.rs`。

`LocalFirstResult.snapshot_status` 的六个取值在界面都有明确呈现，没有"未知即当作正常"的分支。

- 状态按 scope（`leaderboard` / `publishers` / `search`）分别持有。skill tab 只读 leaderboard/search 的状态，publisher tab 只读 publishers 的状态；一个 scope 的失败不会串到另一个 tab。
- 首次响应落地前状态是"未知"，页面不渲染任何新鲜度断言，也不会先闪一下"fresh"。
- `fresh` 不显示标签；`stale` / `seeding` / `miss` / `error_fallback` / `remote_error` 各有独立标签。
- `seeding` 且当前无内容时并入 loading 态，不渲染成"市场为空"。
- `miss` 与 `remote_error` 且当前无内容时渲染专用空态并带动作按钮（立即同步 / 重试），不再退化成普通"无结果"。搜索场景仍优先走"在线搜索并保存到本地"。
- `error_fallback` 表示本地快照读取失败、已用在线数据兜底，渲染为警告级提示条而非错误级，且不遮挡内容。

错误呈现遵循一条边界：hook 层不产出面向用户的文案。hook 只吐结构化错误 `{ kind, scope, detail }`（`kind` ∈ `remote_error` / `error_fallback` / `query_failed` / `sync_failed` / `search_failed`），渲染层把 `kind` 映射到 i18n key。后端 `LocalFirstResult.error` 与 IPC 抛出的原始错误链只作为 `detail`，收在可折叠的"详细信息"里并写入 console，不作为主文案。

自愈与重试：

- [市场读侧](../../../gui/kit/src/pages/marketplace/load.rs)按页签和去掉首尾空白的查询缓存结果。返回已访问的列表时先画缓存，再读本地快照。市场、发布者仓库和仓库技能列表在首次加载 300 ms 后仍为空时展示六张与实际卡片同列宽的骨架卡，快照正在初始化且无数据时直接展示。发布者的仓库和技能总数在首次读取中或读取失败且没有缓存时显示「—」，读取成功的空列表显示 0。已有数据的后台刷新保留原内容。发布者页本地搜索保留滚动位置，结果变短时收回到末尾，清空结果或切换仓库时回顶。搜索结果不足时，同一关键词在本次会话只尝试一次补充，跳过仓库地址和安装命令。手动同步成功后约 8 秒再读一次回填的描述，离开市场则等返回后再读。切换页签或输入其他查询会使旧请求失效。
- 快照为 `stale` 时后台自动刷新。失败后间隔 5 秒重试。刷新失败**不再**永久禁用该 scope，只消耗一次重试额度（同一 scope 上限 3 次），额度耗尽后仍可由显式重试重置。
- 每个错误提示条都带重试按钮：leaderboard / publishers 走与后台刷新相同的 sync + refetch 路径，search 走一次在线搜索。用户不需要靠切走再切回 tab 解锁。

## 技能搜索与导入

- GitHub repo import 分为 scan 和 install 两阶段，扫描本身不改变安装状态。
- Marketplace 只返回可安装描述；repo cache、root-first discovery 和实际 install 属于 Skills 域。
- Marketplace 卡片安装直接调用 Skills 域的 `install_skill`，进行中标记该卡忙碌，不订阅 `skillstar://git-progress`。忙碌按技能名各记一笔，不是整页一个：多个技能可以同时在装，一个结束只放开它自己，其余照旧在飞；在飞的技能不再接受第二次安装或卸载，卡片和详情列读同一份记录。按钮上的阶段句和能否升到任务卡片见[界面约定的等待](../frontend/README.md#等待)。导入对话框仍用自己的 progress sink。
- Publisher 与 curated source 的完整清单以 seed/registry 代码和测试为准，文档不复制数量或排序。

## 界面

- Marketplace 只做技能发现：总排行 / 趋势 / 热门 / 官方技能发布者。
- [顶栏搜索框](../../../gui/kit/src/pages/marketplace/view/toolbar.rs)与技能页共用 GPUI Kit 输入组件：190 宽、32 高、放大镜 + 占位词，有词时才出现清除 X；没有浮层、没有键帽触发器，不再有「点开才能输入」的第二步。键入经 200ms 防抖落到读侧的本地优先搜索（直接来源识别见上），清除 X 回到当前 tab 的全量列表并回顶；⌘F 只把焦点交给这条输入框，且只在市场页是当前页时生效。
- 技能 Publisher drill-down 复用主市场的 grid/list 和 toolbar 交互，不创建第二套 fetch 逻辑。
- 官方发布者列表和发布者详情的仓库列表是分类浏览，不是技能卡：两处展示紧凑行（发布者：GitHub 头像、名称、仓库数与技能数；仓库：`owner/repo`、技能数、安装数），不套 160px 技能卡外框。发布者头像是 GitHub 组织头像 `github.com/<name>.png?size=120`，与技能卡头像共用 [头像控件](../../../gui/kit/src/repo_avatar.rs)和[域缓存](../../../crates/ss-marketplace/src/remote/avatars.rs)，未取到时渲染回退图标；发布者列表行和详情页顶部横幅用同一枚。
- 市场技能卡（榜单和发布者详情里的同一张卡）左上角是来源仓库的 GitHub 头像，不是另一套图标。owner 由 `owner/repo` 解析，只在进入可视区后按所有者加载并缓存 `github.com/<owner>.png`。
- 发布者详情标题里的发布者名可以点击，回到上一级：在仓库技能列表时回到该发布者的仓库列表，在仓库列表时回到市场，和旁边的「返回」同一动作。当前仓库名不是链接。
- 发布者详情的仓库技能列表使用 GPUI Kit 自适应换行和独立滚动区（见 [界面约定](../frontend/README.md#技能卡)），与市场榜同款。发布者信息卡与首排仓库或技能卡相隔 12 pt。选中技能时，信息卡和技能列表共用左栏，右侧详情与信息卡顶端对齐。仓库列表按可用宽度分列，只渲染可见区域附近的行。修改检索词时滚回顶部。仓库内检索只筛选左栏。即使没有匹配项，右侧仍可查看和操作原先选中的技能。清空搜索后，对应卡片保留选中状态和最新安装状态。
- 网格与来源 chip 见 [界面约定](../frontend/README.md#技能卡)。市场详情列打开时先减去列宽再算列数，规则同一处。
- 主列表和发布者仓库的技能按可见行渲染，刷新已有数据时保留当前位置。官方发布者的标题与计数随列表滚动。主列表（技能与官方发布者）向下滚动超过阈值（`SHOW_AFTER_PX`）后，在内容区右下角显示“回到顶部”悬浮按钮，点击回到列表顶部（`gui/kit/src/scroll_top.rs`）；切换 tab、清除搜索或网格/列表切换都会重置滚动位置，从新数据集的顶部开始。

市场和发布者仓库按卡片进入可见区域的顺序触发[描述翻译](../../../gui/kit/src/pages/marketplace/view/translation.rs)。中文界面开启自动翻译后，先用现有译文，再把缺失的原文去重并分批补齐。翻译引擎拒绝后暂停自动请求，切换翻译配置时清除旧队列并忽略旧结果。用户为单个技能选择的原文或译文优先。

## 技能详情列

市场技能卡（榜单和发布者详情里的同一张卡）点击后打开右侧详情列，几何与我的技能详情列相同：同一条 352px 轨道（`gui/kit/src/layout.rs` 的 `DETAIL_COLUMN_W`，打开正好少一列）、共用 `gui/kit/src/chrome/detail.rs` 悬浮表面，作为工具栏下方的兄弟列，不覆盖卡片，也不裁掉最右一张卡的边框。再次点击同一张卡或点关闭会收起。打开的卡使用 [界面约定](../frontend/README.md#技能卡) 的选中面。安装按钮和来源链接分别接收点击，点击不会打开或关闭详情列。技能库和市场[共用来源地址解析](../../../gui/kit/src/chrome/source.rs)，支持 HTTP(S) 仓库地址与 GitHub 的 owner/repo 路径。

打开时网格按减去详情列宽度后的内容宽度重算列数；列表模式仍是单列。切到官方发布者、离开当前技能列表，或当前列表不再包含该技能时关闭详情列。

详情标题按需显示前百名次、热门与已安装徽标。描述、元数据和安全审计随正文滚动，「查看 SKILL.md…」在正文末尾。元数据卡按实际内容显示，Git 地址在卡内单行截断，悬停可看完整值，只有可用的网页链接允许打开。安装或卸载操作与 skills.sh 链接固定在底部。

详情列先展示列表行已有的名称、描述、来源、下载量和安装状态，同时按 `source` + `name` 读取 `get_skill_detail_local`。没有 `source` 时不发请求。请求绑定当前选择（epoch + source + name），切换选择后旧响应不得覆盖新选择。详情补全摘要、周安装量、GitHub 星标、首次出现和安全审计。SKILL.md 不嵌在列里；正文和描述不同时，「查看 SKILL.md…」打开与技能页相同的阅读弹窗，渲染这次详情里的全文，不再读盘。描述翻译与 [技能详情](../skills/README.md) 是同一套规则：设置开关开着时，卡片和详情列上的英文描述换成已缓存的译文；「描述」标签右侧同样放语言图标按钮，点一下只翻译当前打开，并按技能名记住选择（`config/translation.json` 的 `description_choices`，与我的技能共享），卡片跟随换语言；关掉开关后选过译文的卡和列仍保持所选语言，没选过的只显示原文。本地结果为 `stale` 或 `miss` 时后台再同步一次，不循环。安装直接调用安装接口；卸载先走共享确认框，确认后才卸载；榜单卡、发布者技能卡和两侧详情列共用这一步，见 [技能](../skills/README.md)。实现在 `gui/kit/src/pages/marketplace/view/detail.rs` 与 `gui/kit/src/pages/marketplace/read_side.rs`。

## 验证

```bash
cargo test -p ss-marketplace --locked
cargo test -p ss-gui-kit --locked --test marketplace_page --test marketplace_wiring --test publisher_page
```
