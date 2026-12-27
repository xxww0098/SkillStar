# Accounts（账号工作台）

状态：active

账号工作台按 agent 管理多份登录凭据，并把选中的那份写进本机客户端，让 CLI/IDE 真的换成它。
产品二进制直接启动 [nsh 桌面界面](../../../gui/nsh/src/pages/accounts/)，账号入口是侧栏顶部的模式胶囊「技能 / 账号」，切到账号后左栏列出 `ss_accounts::Agent::supported()` 中的 agent。默认按这份清单排，用户拖动后的顺序见下「拖动排序」。

## 范围

- 受管清单以 [`crates/ss-accounts/src/lib.rs`](../../../crates/ss-accounts/src/lib.rs) 的 `Agent::supported()` 及 [`crates/ss-accounts/src/agents.rs`](../../../crates/ss-accounts/src/agents.rs) 的 `spec()` 为唯一代码真相；侧栏与额度下拉窗的展示顺序默认跟这份清单，用户拖动后改走偏好（见「拖动排序」）。各家认证腿与落点见下「每家认证腿与落点」。侧栏名称是产品当下的叫法（`display_name`），不跟着代码里的 id 走：Cursor 客户端已改名 **Grok Build**（本机装的是 `Grok Build.app`），agent id 仍是 `cursor`，客户端目录、凭据键名与切号落点都不变；原 Windsurf 编辑器在侧栏叫 **Devin**（不带 Desktop），agent id 仍是 `devin-desktop`，见 [Agents](../agents/README.md) 的 Devin 注册说明。
- 登录令牌（`oauth`）、额度抓取（`usage`）、每日签到（`checkin`）与账号库、切号写回（`store` / `switch` / `service`）统一内聚在 `crates/ss-accounts`。
  账号页通过 `ss-accounts` 的顶层 facade 取得 `AccountView`，凭据不出 crate。
- Gemini CLI 的账号管理（登录、额度、切号写回、本机导入）已移除（[D-119](../../decisions.md#d-119移除-gemini-cli-账号支持)）；其存量账号记录在下次读取列表时从磁盘删除（见下「存储与安全」），技能分发与 Antigravity 不受影响（Gemini CLI 的 MCP 支持亦已按 [D-122](../../decisions.md#d-122移除-gemini-cli-mcp-支持) 移除）。

## 页面

账号工作台的左侧栏显示客户端图标、名称和账号数，支持拖动排序。右侧工具栏位于窗框上，圆角面板承载账号内容。面板内的卡片区居中，最大宽度为 `CARD_ROW_W`。[工作区与侧栏](../frontend/README.md#壳) · [卡片宽度与排列](#卡片)

### 拖动排序

拖动的手感全应用一致，约定在[界面 · 拖动排序](../frontend/README.md#拖动排序)；这一节只写账号相关的顺序数据与各表面的放大比例。

侧栏每一行和额度下拉窗每一张卡片都可以上下拖动，改的是同一份 Agent 顺序。鼠标与键盘操作遵循[统一的拖动排序约定](../frontend/README.md#拖动排序)。下拉窗只画出有账号或正在登录的 Agent；拖其中一张时，没画出来的 Agent 留在原来的邻居旁边。松开后写入 `gui_prefs.json` 的 `accounts_agent_order`（缺这个键时顺序就是 `Agent::supported()`）。新加进注册表、用户还没排过的 Agent 接在已保存顺序的末尾。点一行仍然是选中；下拉窗里点卡片标题仍然是展开备选，按下或拖动都不会把这扇窗收起来。纵向移动 6 pt 才算排序，标题上的拖动不带动列表滚动——滚动仍从卡片正文拖（滚轮、触控板与正文拖动，见下「内容区始终可滚」）。异常胶囊落到的那一家按这份顺序取最靠前的。截长模式不挂拖动手势。

松手时工作台和已打开的额度窗立即同步顺序。拖动备选账号保留主账号在自定义顺序中的位置，不改变工作台正在使用的排序选项。同一 Agent 下的账号卡片支持在工作台与托盘下拉窗之间同步拖动排序（[账号顺序](../../../gui/nsh/src/pages/accounts/order.rs)与[拖动几何](../../../gui/nsh/src/drag_order.rs)）：

- **工作台三态视图**：至少有两个可见账号时才显示调序手柄。网格与紧凑视图从卡片头部（`acct-card-head-*`）二维拖动，多列时支持跨行折返。列表视图可从整行纵向拖动。多选框与操作按钮仍可点击。调序后更新默认排序下的当前展示，并在排序菜单显示「自定义排序」（筛选或搜索藏起来的账号留在原邻居旁边；临时切去按配额/最近使用/添加时间排序时不抹掉自定义顺序，切回默认档即恢复）。
- **托盘下拉窗备选账号**：同一 Agent 展开区有至少 2 个备选账号时，每条备选行可上下拖动调序（与工作台共享并同步持久化到 `gui_prefs.json` 的 `accounts_card_order`）。主槽仍保持本机当前在役账号优先（无在役时取排序首位），展开区标题随状态切换为「备选账号（自定义排序）」；新添加或未入列的账号接在自定义顺序末尾。截长模式保留自定义顺序并隐藏手柄、禁用拖动。

主区由上至下依次为：

1. **页面工具栏**：当前智能体没有账号、单个账号正在操作、批量操作中或已经在刷新时，全部刷新按钮不可用且不参与键盘导航。搜索或筛选到零条不影响刷新全部账号。刷新期间显示转圈，其余不可用状态降低不透明度。每个控件都用 [界面约定](../frontend/README.md)的工具栏尺度（`toolbar.rs` 的 `BAR_*`），页面不再自绘按钮：左侧含实时搜索框（`bar_search_input`，匹配名称、邮箱、ID 与套餐）、三态视图切换分段（`BarSegmented`：紧凑 `compact` / 列表 `list` / 卡片网格 `grid`，当前模式用 `card` 底描边）、套餐与异常筛选下拉（`BarMenuTrigger` + `BarMenuPanel`：全部、各套餐档位、`需重新授权`、`额度异常`）以及排序菜单（默认当前优先 / 按综合配额 / 按最近使用 / 按添加时间）配升降序图标按钮；右侧依次含主色 `+` 添加账号按钮（该条唯一的主色动作）、自动刷新周期菜单（见下「自动刷新（错峰轮询）」）、全部刷新按钮（仅正在刷新的卡旋钮）、勾选了可见账号才出现的「删除选中」按钮（见下条）与隐私打码开关（开启时走 `accent_soft` 激活态，对邮箱与显示名称脱敏，不影响搜索匹配）。
2. **批量操作**：勾选账号后，列表上方出现选择栏，栏里只读已选计数、不放按钮；三种视图一致，顶部不放带文字的全选按钮。刷新用工具栏的「刷新全部」，不另设「刷新选中」，勾选不改变它的范围（仍是当前智能体的所有账号）。删除是工具栏上的「删除选中」：勾选了可见账号才出现，紧跟全部刷新按钮、排在隐私开关之前，红色字形配浅红底与红描边，高度与工具栏尺度一致；只删当前可见的已选账号，走共享确认框。单个账号操作或批量删除进行中降低不透明度、按不动、不进键盘导航，批量删除进行中字形换成转圈。全选只有列表视图表头选择框列的那一枚，与各行选择框同尺寸、同一条竖线，只带字形，悬停与读屏读作「全选」或「取消全选」；一个没选、选了一部分、全选分别画空框、减号框、勾选框，再点一次全选会清掉当前可见账号的勾选。网格与紧凑视图没有表头，也就没有全选入口，卡片逐个勾选。
3. **可关闭错误横幅**：动作出错时出现在列表上方，可手动关闭；单卡刷新的失败在横幅右侧给「重试」。成功一律不在正文里插提示：切换（「已切换至 <账号>」，开启隐私模式时同步脱敏）、添加账号、两种导入、删除与批量删除、刷新与批量刷新、签到（领到的那一下，与自动签到的开 / 关）都只发页面顶部那条短 toast（约 3 秒自动消失），列表不被顶下去、布局不跳动。添加/导入的失败留在对话框内的行内文案上；手动签到被上游拒绝（见下「签到」）走这条错误横幅。
4. **多视图内容区**：首次加载且尚无数据时，按[界面约定的等待](../frontend/README.md#等待)展示与卡片网格同几何的 `AccountsSkeletonGrid`；已有卡片时刷新保留卡片。有数据时，网格（`AccountGridView`）、紧凑（`AccountCompactView`）与列表（`AccountListView`）视图均走 `<List>` 行虚拟化 + 按 index/id 复用的 `<Each>`，仅挂载视口附近行并用行级 `computed` 与 `ReadonlySet` 收窄刷新/勾选扇出；页面处于切走隐藏态（`currentPage() !== "accounts"`）时，`AccountsWorkbench` 通过 `pageActive()` 门控跳过后台账号与刷新队列推送，仅在重新切回工作台时恢复同步。无账号时居中展示空态引导与「添加账号」按钮（已有账号后不在网格末尾常驻虚线占位卡）；筛选无结果时展示无匹配提示与「清除筛选」按钮。
   空态与筛选无匹配态**占满工具栏以下的内容面板**（`accounts-content`）：状态容器（`content.rs` 的 `centered_state`）撑满面板的剩余高度，240 pt 只是极矮窗口的下限；上方没有错误横幅或提示横幅时去掉内容列的顶部内边距，引导图标、标题、说明与「添加账号」按钮落在面板垂直正中，面板下方不留空白带；有横幅时在横幅下方的剩余空间里居中。「添加账号」是实心强调色按钮，字用 `on_accent`。

添加对话框显示顶部 Tab（`OAuth 授权` / `Token / JSON` / `本地导入` / `从其它工具导入`；当客户端元数据 `supportsOauth` 为 `false` 时禁用「OAuth 授权」入口并默认切到「本地导入」）。前三个页签属于弹窗抬头点名的那个客户端；第四个跨客户端，把 CLIProxyAPI、sub2api 这类凭据池里的账号批量收进来（见下[「从其它工具导入」](#从其它工具导入cli-proxyapi-sub2api)）。OAuth 段按后端 `Agents` 下发的 `LoginFlow` 与可选 `oauthModes` 配置渲染（[`add_dialog_view.rs`](../../../gui/nsh/src/pages/accounts/add_dialog_view.rs)）：

| flow | 界面 |
| --- | --- |
| `LocalCallback` | 授权链接展示 + 「复制链接」+ 「在浏览器打开」+ 可粘贴回调链接或授权码的输入行。Claude Code 是这条的一个变体：监听与换票都是它官方 CLI 自己的，粘贴框收授权页给的 `授权码#state`，或浏览器落地后的 `http://localhost:<端口>/callback?…` 地址（见下「Claude Code 的登录」） |
| `RemotePoll` | 设备码（支持复制）+ 验证地址 + 轮询等待（没有粘贴框）；支持 `oauthModes` 切换（如 Kiro 的 `portal` / `idc`，选 `idc` 时展示 `idcRegion` 与 `idcStartUrl` 输入项） |
| `SchemePaste` | 提示粘贴 scheme 协议回调 URL；支持 `oauthModes` 切换（如 ZCode 的 `zai` / `bigmodel` 端点模式） |
| `Immediate` | 无用户操作，立即完成（`supportsOauth = false` 的本地客户端走这条；页内默认落到「本地导入」Tab 并提示改用「本地导入」或「Token / JSON」。目前没有一家走这条） |

等待态显示旋转指示与「取消」。`start_login` 要等登录腿给出链接才回来：多数登录腿是立刻的，Claude Code 要等它自己的 CLI 起来，这段时间「开始浏览器授权」转着。迟到的结果只属于发起它的那一次打开——对话框关掉又为别的 agent 打开之后才回来的 `start`，当场取消，不落进新的对话框（[`add_flow.rs`](../../../gui/nsh/src/pages/accounts/add_flow.rs) 的 `generation`）。

## 卡片

账号卡解剖（D-109 及其后续修订），数字固定，颜色一律走 `Token::X.color(mode)`，兼容深色/浅色双主题：

- 完整额度卡采用精致横向名片比例：宽 336 pt（`QUOTA_CARD_W`），列间距 16 pt，单/双窗口卡高约 152–175 pt、四窗口卡高约 200–222 pt。1040 pt 的内容区正好并排三张，空间不足时依次收为两列或一列，内容区窄于 336 pt 时随容器收窄。紧凑卡宽 336 pt（`SKILL_CARD_W`），同一区域并排三张矮条芯片卡。[布局尺寸](../../../gui/nsh/src/layout.rs)
- 网格卡片采用名片式紧凑留白（上 10 pt、下 9 pt、左右 12 pt，内容间距 6 pt，连续圆角 12 pt、描边 1 pt 与细顶缘内高光，品牌底图和渐变在卡片底部按同一圆角裁切）。单卡自然高度由身份、额度窗口与签到行决定（配额舱带 74 pt 最小高度以维持单窗口/纯积分卡的名片横纵比例）；同一视图列表内的卡片按当前可见行实测的最高卡统一等高（行容器设统一 `minHeight` + `alignItems: "stretch"`，切换 agent、筛选或改窗宽后按新列表重算，不残留旧高度），多余高度由中段额度内框（`QuotaArea` 的 `flexGrow: 1`）吸收，内框与底栏之间不留裸露空洞，无额度/报错提示与纯积分在拉伸后的内框内垂直居中，各行卡片的签到行与底部操作栏齐平；紧凑视图同理。
  hover 只换底色与描边色——本仓库的状态切换零过渡契约继续有效，不做位移、半透明模糊与阴影过渡。
- 身份行（`card-top`，横 flex，gap 5）：勾选复选框（18×18 热区）→ 客户端品牌图标（`<AgentIcon>`，网格、紧凑与列表均为 14 pt，随主题自动切换单色墨色）→ [账号名](../../../gui/nsh/src/pages/accounts/display.rs) 13/600 单行显示，过长时从中间省略，首尾平分可用宽度，按字素截断。脱敏先于排版，辅助功能保留脱敏后的完整读数。窄列表同时显示当前状态、凭据种类和套餐时只缩小徽标间距和内边距，保留账号名首尾，不移动其他列 → 当前生效胶囊（`ok` 软底绿字 10/600、高 18、圆角 999）→ 错误胶囊（额度读取失败时 `danger` 软底、`danger` 图标 + Tooltip 详述）→ 套餐徽标 `margin-left:auto` 靠右（10/600 大写、高 18、圆角 999）。
  套餐配色按**等级**上色，不分厂商，同一等级在各家账号上同色：

  | 档位 | 认的词根（示例） | 配色 |
  | --- | --- | --- |
  | 顶档 | `ultra` `max` `heavy` `promax`（Grok Build/Antigravity Ultra、Claude Max、Codex Pro Max、GLM Coding Max、SuperGrok Heavy） | 琥珀金 `amber_bg`/`amber_fg`/`amber_border` |
  | 次顶 | 顶档带 `lite` 或 `5x`（Ultra 5X、Max 5x）、pro 带加号（Pro+、PRO_PLUS） | 冷蓝 `info_bg`/`info`/`info_border` |
  | pro | `pro` `professional` `supergrok` | 主色实底白字 `accent`/`on_accent` |
  | pro 降配 | `prolite` `pro lite` / pro 带 `5x`（Codex Pro Lite 即 PRO 5X） | 同色系软底 `accent_soft`/`accent_fg`/`accent_soft_edge` |
  | plus | `plus` `premium`（含 `Premium+`） | 绿 `ok_bg`/`ok`/`ok_border` |
  | 入门付费 | `lite` `basic` `starter` `standard` `go`（GLM Coding Lite、standard-tier、ChatGPT Go） | 青 `cyan_bg`/`cyan`/`cyan_border` |
  | 团队 | `team` `business` | 紫 `violet`/`violet_fg` |
  | 企业 | `enterprise` | 暖黄 `warn_bg`/`warn`/`warn_border` |
  | 免费/未知 | `free` 与认不出的套餐名 | 中性灰 `well`/`fg_muted` |

  词根表在 [display.rs](../../../gui/nsh/src/pages/accounts/display.rs) 的 `planKind`（按顶档到免费的顺序认词，先命中先定档；切词而非子串匹配，`elite` 不会被当成 `lite`），配色在 [plan_badge.rs](../../../gui/nsh/src/pages/accounts/plan_badge.rs) 的 `planColors`；一处一档一色由单测钉住。筛选下拉的 `ULTRA` 同时覆盖 20X 与 5X，`LITE` 只在有账号时出现；Codex Pro Max 按顶档归 `ULTRA`，Pro Lite 与认不出档位的账号一样只出现在「全部」里。

  **代号换文案，能分到哪一层看上游给什么**：分档与文案都只吃套餐字符串。Codex 的 `plan_type`（wham/usage）与 JWT 的 `chatgpt_plan_type` 是同一个值，只给档位 slug（`plus` / `prolite` / `pro` / `promax` / `team` / `business_*` / `go` / `free` …），**不含倍率**。Pro 的三档是三个不同的 slug（官方 Codex 二进制 0.174.0 的 `PlanType` 枚举，`accounts/check` 的报价代号同为 `pro_lite` / `pro` / `pro_max`），所以分得出：`prolite` → `PRO 5X`、`pro` → `PRO 20X`、`promax` → `PRO 50X`，倍率按价位从低到高对应（官方叫 Pro 100 / Pro 200 / Pro 500，不写倍率）。`pro` 已在真机回复上核对（2026-12-06）；`prolite` / `promax` 只有枚举与报价代号为据，未在真实账号的回复上复验。换算表只对 Codex 生效，同一串代号在别家原样显示。Antigravity 的代号自带 `LITE`，20X 与 5X 同理分得出。
- 所有视图（网格、紧凑、列表与托盘下拉窗）的身份区统一收敛为**单行邮箱优先主标题**（移除第二行邮箱/占位副标题）：有邮箱时直接以邮箱作为主标题（`textOverflow: "ellipsis-middle"` 中间省略截断，同时完整保留前缀辨识度与 `@域名`）；若账号同时具有独立用户名（非空且不等于邮箱、客户端名、账号 ID、内部 id），则将用户名挂在主标题的悬停 Tooltip 气泡上（隐私打码状态同步），搜索框仍同时匹配邮箱与用户名。无邮箱时依次回退到独立用户名/手机号、上游 `accountId`，三者皆无时显示「暂无邮箱」。认证失效时在身份区下另显示 `danger` 文案「登录已失效，需重新授权」及「重新授权」按钮。
- 账号卡使用[品牌背景](../../../gui/nsh/src/pages/accounts/usage_backdrop.rs)。网格、列表与托盘主卡共用 [`window_meter`](../../../gui/nsh/src/pages/accounts/usage_section_view.rs)，颜色、分层和紧凑读数见[额度卡与托盘](../frontend/README.md#额度卡与托盘)。
- 导入或刷新时尽力从凭据的用户资料中读取用户名和邮箱，保留用户自定义名称。算不算「有用户名」由 [display.rs](../../../gui/nsh/src/pages/accounts/display.rs) 的 `accountName` 定：`display_name` 为空，或只是邮箱、客户端名、账号 ID、内部 id 的回写，都按拿不到用户名处理、邮箱顶上。
- Grok 从本机 CLI 凭据的 `first_name` / `last_name` 读取姓名；与当前 CLI 登录匹配的旧账号可立即显示，并在刷新时保存。单独存在且等于邮箱前缀的 `first_name` 不作为用户名。
- Devin 的用户名、邮箱与组织 id 读自 `GetUserStatus`（登录换票后问一次，之后每次读额度都带回）。主标题是它给的 `name`，没给就邮箱。每个 Devin 账号都坐在一个组织里，个人账号的组织是上游自建的（实测叫 `My Team`）；组织不是身份，不进标题，只以 `orgId` 记为账号 id。早先把组织拼进名字的行（`邮箱 · My Team`）读到时改回邮箱，下一次读到用户名再换上（[store.rs](../../../crates/ss-accounts/src/store.rs) 的 `load_record_locked`）。真实形状由 [`get_user_status.json`](../../../crates/ss-accounts/tests/fixtures/devin-desktop/get_user_status.json)（2026-12-07 本机免费席位的只读抓取）的解析测试钉住。
- Antigravity 导入或刷新时，缺少账号身份则尽力读取 Google 用户名和邮箱，保留用户自定义名称。套餐徽标按表把 tier 代号换成用户认得的那一层：`G1-ULTRA-TIER` → `ULTRA 20X`（琥珀）、`G1-ULTRA-LITE-TIER` → `ULTRA 5X`（冷蓝），两档不同色；表里没有的代号去掉世代前缀 `G1` 与后缀 `TIER`、分隔符换成空格再大写（`standard-tier` → `STANDARD`），已是人话的套餐名（如 `PRO`）与其他 Agent 的套餐名原样显示。归一在 `planLabel`（[display.rs](../../../gui/nsh/src/pages/accounts/display.rs)），徽标文案对所有 Antigravity 账号说同一套话。
- Codex 的 Pro 三档徽标按表换成带倍率的短名：`prolite` → `PRO 5X`（主色软底）、`pro` → `PRO 20X`（主色实底）、`promax` → `PRO 50X`（琥珀，顶档，同 Claude Max），三档三色；表外的 slug（`plus`、`team` …）原样显示。换算表是 `planLabel` 的 `CODEX_TIER_LABELS`，三档 slug 原样进快照由 [`usage_pro_live.json`](../../../crates/ss-accounts/tests/fixtures/codex/usage_pro_live.json) 的解析测试钉住。
- OpenCode 的套餐徽标与左下角的到期日读的是同一份答复：Console 网页端 Go 页的订阅状态（`GET {console}/api/go/status`）。`product` 照网页端自己的叫法进快照的 `plan`——`Go`、`Go Plus`、`Go Teams`——徽标按词归档配色（`Go` 轻档、`Go Plus` plus 档、`Go Teams` 组织档；`teams` 是复数，词表里单独列出才不会被 `go` 认成轻档），付到的期限进 `subscriptionExpiresAt`。登录本身不带档位，这两样都随额度读取回来，而且每次读取都问（档位随时可能升级，徽标要跟着换）。API key 在这个端点上被拒，key 的卡上两样都没有。哪家有、取自哪个字段见 [Usage](../usage/README.md#订阅到期subscription_expires_at)。
- ZCode 的徽标写基本套餐（Coding Plan）：额度读取带回的档位代号换成官方的产品名——`max` → `GLM Coding Max`、`pro` → `GLM Coding Pro`、`lite` → `GLM Coding Lite`（卡片上的徽标按大写显示，读作 `GLM CODING MAX`；顶档按词表归琥珀色），对不上的代号原样显示。没读到基本套餐才写 Start Plan 的套餐名（如临时的 `ZCODE WEEKEND BUILD`），再没有才读账号资料。一个账号同时有基本套餐和一份临时发放时，额度行两份都画（见 [Usage](../usage/README.md#每家端点与解析)），徽标只写基本套餐那一份。换算在 [`zcode_parse.rs`](../../../crates/ss-accounts/src/usage/fetch/zcode_parse.rs) 的 `coding_plan_product`，随额度读取进快照的 `plan`，不多打接口。
- [额度为空时的显示](../../../gui/nsh/src/pages/accounts/empty.rs)以当前视图能显示的读数为准。网格在额度内框居中显示说明，上游提供 HTTPS 操作入口时在说明下方显示按钮，即使没有错误文字也能打开。紧凑与列表用一行左对齐文字，超出时省略。读取失败但仍有缓存时保留读数，错误只在标题旁提示。隐私模式隐藏错误原文。紧凑与列表需要补授权时优先显示补授权入口。
- 额度内框（`well` 软底圆角 10 容器，padding 10、1px `border_soft` 描边、纵向 gap 8）：每个窗口独占一列，自上而下按 `five_hour` -> `week` -> 其它窗口排列（倒计时落在条内，并排放不下，不再双列）。窗口读数是 [`usage_section_view.rs`](../../../gui/nsh/src/pages/accounts/usage_section_view.rs) 的 `WindowMeter`，卡片、列表视图与额度下拉窗用同一枚：顶行（label 11/600 次要色 + 可选 chip 10 + 右对齐剩余百分比 11/700 tabular-nums，按**剩余**率分段：>=80 `ok`、>=40 `warn`、>=10 橙 `amber`、<10 `danger`）之下是统一进度条的三个要素。条本身是 chrome 的 [`Meter`](../frontend/README.md)（三要素各自的画法与几何只写在那里），这里只定用量语义：三件各自独立成层，层级自下而上是 条 → 匀速线 → 倒计时牌，**叠在上面的层都不改动条**——有的部分（填充）从左端一整条铺到剩余率处，空的部分（斜纹消耗区）从那里首尾相接、一整条铺到右端，倒计时牌浮在条上，不把消耗区截成小盒，匀速线落在哪条都不断开；每个窗口不论剩多少、线落在哪、牌底下是什么，画的都是同一条。
  - **递减进度条**：填充宽度即剩余率，左端锚定、右端随消耗左退；填充取分档色的 58% 透明度，与百分比同一色系。
  - **匀速进度线**：叠在条上的一条 2px `fg` 竖线（浅色主题下是黑线），比条高出一点——上下各探出条 2px，位置 = 剩余时间 ÷ 窗口时长（自左端量起）。窗口刚开在右端，随时间匀速左移，到了重置时刻回到右端重新走——下一窗已经开始。刷新带回新快照之前，剩余率与「已重置」牌都还是上一窗的，所以线不钉在左端（那会被读成「时间用完了」，和「已重置」自相矛盾）。到期类窗口（`expiring`，如 Kiro 的奖励额度与试用期）没有下一窗：到了到期时刻线不画了，等刷新带走这一行。线不切条：落在填充里还是斜纹区上都一样，填充与斜纹照常从线底下铺过去，条上不留缺口。窗口时长优先用上游给的**实际周期**：窗口同时带 `resetsAt` 与 `startsAt` 时就是两者之差（按月计费的周期 28 到 31 天不等；Grok Build 的三个额度窗口挂在同一个订阅周期上，全靠这一对时间，见 [Usage](../usage/README.md)）。没有起点时才按周期词推：key 或标签里的 `5h` / `Weekly` / `Monthly` 分别按 5 小时、7 天、30 天（[`window_pace.rs`](../../../gui/nsh/src/pages/accounts/window_pace.rs)）。周期认不出、或没有 `resetsAt` 的窗口不画线。真实位置落到倒计时牌底下时不贴牌、不让位：牌盖住它，只有探出条上下的那 2px 从牌的上方与下方露出来——线不认牌，牌也不让线。
  - **斜纹消耗区与倒计时牌**：已耗部分从填充末端起铺 45° 斜纹，与填充首尾相接，一直铺到条右端；倒计时牌（`rotateCcw` 图标 + `4h 54m`，已重置显示「已重置」；到期类窗口换成 `clock` 图标 + 上游给的到期日——与此刻同年到期写到分 `12/09 10:18`，跨年只写到日 `2027/12/01`——过了到期时刻显示「已过期」）是条内的一枚小圆角矩形：四周缩进 2px，`card` 不透明底 + 1px `edge` 描边 + 圆角 4，贴在条右端。**不论消耗区多宽都是这一种**：牌浮在填充上还是压在斜纹上，差别只在它底下是什么——填充与斜纹照常从牌底下铺过去，在牌四周的缩进里透出一圈，不另做「标签」「并入斜纹」等变体；匀速线落在牌底下时同样由牌盖住（探出条上下的那 2px 露在牌外），不贴牌左缘。画法与几何是 chrome 的 `MeterBadge`（[界面](../frontend/README.md) 的统一进度条），账号页不另写。
  - 倒计时与匀速线随墙钟走：读数绑定共享分钟钟（[`view.rs`](../../../gui/nsh/src/pages/accounts/view.rs)），每分钟整分重算一次，按在场的读数计数起停；刷新带回的快照只改剩余率。额度数据行不挂 Tooltip（避免悬停气泡盖住卡片读数），只有重置卡的「N 张」胶囊挂一个，见下。

  内框底部依次是分隔后的 Credits 行（credits 无进度条，只显示数值或「无限」；写成靠左的一句 `可用积分: 数值`——数值紧跟标签的冒号，不甩到行尾，网格卡片的三种形态与托盘主卡同一写法）-> 可选的金额读数行（上游记的是钱包与花费的账号，目前是 DeepSeek；见下一条）-> 可选重置卡行（有窗口、有 credits、有重置卡而没有金额读数时，Credits 这一句和重置卡并进同一条底部分隔行：积分在左，「重置卡:」与胶囊贴右；`resetCredits` 非空时显示剩余重置卡张数，如 Codex 的 `2 张` / `0 张`；ZCode 与 Codex 同款，ZCode 的数量来自 [`coding-plan/reset/status`](../usage/README.md)；Antigravity 也同款，数量来自额度汇总里的 `bankedResets`，三家的口径见 [Usage](../usage/README.md#模型不变量)）。上游给了过期时刻时，网格卡片把 Tooltip 挂在「N 张」胶囊上（不是整行，悬停标签不冒气泡）：每张卡一行、从上往下，每行是「哪种重置卡：时刻（剩余时长）」，不写「最快」也不写「过期」——主语靠类别名里的「重置卡」点明，时刻是这张卡的期限，不是额度的重置时刻。上游按窗口分类给了卡（`resetCreditKinds`，ZCode）就用类名区分，如「5h重置卡：12/06 22:02（剩余 1h 43m）」；不分窗口的卡（Codex 只发一种，就是周额度的重置卡）跟周的那类同名，也叫「7d重置卡」，两张卡隔两周到期就是「7d重置卡：12/13 06:45（剩余 5d 21h）」「7d重置卡：12/26 14:20（剩余 19d 4h）」两行——只留最早的那张会把晚到期的藏掉。Antigravity 的卡按它回满的窗口叫：只回满 5 小时限额的是「5h重置卡」，只回满周限额的是「7d重置卡」；两个窗口都回满的，和认不出回满哪些限额的，没有自己的叫法，统称「重置卡」（如「重置卡：12/20 08:00（剩余 3d 4h）」），不另造类名。同一时刻到期的那几张并成一行，行尾写 `x` 加张数（不挪进行首的类别名里），如「7d重置卡：12/22 23:59（剩余 15d 14h）x3」「7d重置卡：12/27 23:59（剩余 20d 14h）」；哪张卡过期了哪一行就消失。文案是 [`reset_card.rs`](../../../gui/nsh/src/pages/accounts/reset_card.rs) 的 `reset_card_tip`（纯逻辑，随共享分钟钟重算），气泡是 chrome 的 `TipLines`；紧凑视图的胶囊、列表视图与额度下拉窗的同一行挂同一个提示，没有可提示的过期时刻时不挂。这一枚读数是 [`reset_card.rs`](../../../gui/nsh/src/pages/accounts/reset_card.rs) 的 `ResetCardCount`（三种视图与下拉窗共用），在能花卡的账号上同时是花卡的入口，见下「花掉一张重置卡」。无可用窗口、点数与重置卡数据时，若 `usage.error` 非空则在槽内合并空白后完整换行展示错误原因（不再截断到 2 行；完整原始信息仍挂在顶部错误角标 Tooltip），否则居中写 11px「暂无额度数据」。这次失败带着上游点名的处理入口时（快照的 `action`，哪家会给、给的是什么见 [Usage](../usage/README.md)），错误原因下面多一枚 22px 高的小按钮（`QuotaAction`，`testID` 是额度区的 `testID` 加 `-action`）：居中、圆角 6、`accent_soft` 底 + 1px `accent_soft_edge` 描边，11px `externalLink` 图标 + 10px/600 的 `accent_fg` 文字，文字照抄上游自己的叫法（首家是 Antigravity 待验证账号的「Verify your account」）；按下用系统浏览器打开上游给的链接，悬停与按下换 `accent_hover`。它跟 `usage.action` 一起来、一起走（域层只和 `error` 一起写它），卡高签名里有它一位，所以只换了入口的落地也会重排卡片；网格卡片画它，紧凑视图、列表视图与托盘额度下拉窗不画。
- 金额读数行（快照的 `moneyReadings`，只有上游记钱包、不记周期窗口的账号才有，目前是 DeepSeek；三行怎么从真实回答里来见 [Usage](../usage/README.md#模型不变量)）：没有进度条，内框里一行一行读钱——「充值余额 / 赠金余额: ¥1.66 / ¥0.02」「累计消费: ¥260.47」「近 30 天花费与请求数: ¥0.14 / 27 次」。头一行用纯积分卡的大字（标签 11/600、读数 14/700），其余是小字分隔行（10px，上面一条内框分隔线），从上到下照域层给的顺序；钱写到分、四舍五入，认得的币种写符号（`¥`、`$`），别的前置 ISO 代码，读不出写 `—`。叫法按域层的 `key` 走共享文案（`accountsPage.readingWallets` / `readingTotalSpend` / `readingRecentSpend`，请求数的单位是 `readingRequests`），页面不认的 key 用上游自己的叫法。同一套读数在四个面上的写法：网格名片卡是上面的三行；紧凑视图一句读数一个整体、放不下整句换行（不连成一句：连成一句会在窄卡上被裁掉后半句）；列表视图用「 · 」连成一句、放不下整块换行；托盘下拉窗的内框同网格卡片的小字行，备选账号那一行只放得下头一行的钱包余额。读数行数进了卡高签名（行数变了卡的高度也变）；`usageEqual` 逐行比金额读数，只换了读数的那次读取同样算一次变化。[money.rs](../../../gui/nsh/src/pages/accounts/money.rs) · [用例](../../../gui/nsh/src/pages/accounts/tests/view.rs)
- 底部操作行：紧跟额度区（或签到行），上方 1px 分隔线（`padding-top` 10）。统一卡高拉伸的多余高度由中段额度内框吸收，这里不产生空隙，各行底栏与签到行自然齐平。左侧是订阅到期读数（没有就空着），右侧排布 28×28 图标按钮（圆角 8、图标 14）：切换（非当前用 `play` 绿色图标；当前生效展示禁用 `checkCircle`）、单卡刷新（仅刷新中的卡旋钮）、删除。切不了号的 agent（账号行的 `supportsSwitch` 为 `false`，按 agent 注册表派生；目前没有这样的 agent，这一位留作机制）切换键留在原位但禁用、转灰，不再拿绿色邀请点击：悬停提示点名这家客户端、说去它里面登录换账号（`accountsPage.switchUnsupported`）；它若正在在役，照旧是禁用的 `checkCircle`「当前」。右键菜单对它不列「切换」（原生菜单放不了原因），托盘下拉窗见下。
- 订阅到期读数（三个视图同一枚 [`card.rs`](../../../gui/nsh/src/pages/accounts/card.rs)，文案在 [`window_pace.rs`](../../../gui/nsh/src/pages/accounts/window_pace.rs)）：上游给了订阅到期（快照的 `subscriptionExpiresAt`，哪家有、取自哪个字段见 [Usage](../usage/README.md#订阅到期subscription_expires_at)）就读它——`badgeCheck` 图标 +「到期 12/15 22:09」，日期与到期类窗口的牌同一写法（与此刻同年写到分、跨年只写到日 `2027/09/21`），过了到期时刻换成红色的「已过期」。这家上游不报套餐期限、或还没读到额度时，这一格**空着**，不拿登录时间或最近使用时间顶替（网格与紧凑卡片里留一个不占宽的占位，操作按钮照旧靠右）。读数随共享分钟钟重算；订阅到期在上次刷新之后过去的账号在自动刷新里插队（见下）——到期日没过时刷新不再为它多打接口（沿用已存的那个数），到期后的那次刷新才再向上游问新一期的日期（见 [Usage](../usage/README.md#订阅到期subscription_expires_at)）。OpenCode 是例外：它多读的那一次问的主要是档位，每次都问、不沿用。
- 签到行（只有 `supportsCheckIn` 的 agent 才有）：状态点 + 一句读数，右侧是「签到」与「自动签到」两枚小胶囊。三个视图都挂：网格卡片与紧凑卡挂在额度读数之下，列表行挂在身份栏里；额度下拉窗不挂。读数与胶囊见下「签到」，画法见[界面约定](../frontend/README.md)。
- 列表视图与紧凑视图：列表视图（`AccountListView`）固定表头下挂 `<List>` 行，展示复选框、身份与徽标、窗口额度读数（同一枚 `WindowMeter`：每个窗口至少 180px 宽，放得下就并排，放不下换行）、订阅到期（表头「到期」，没有到期日的行空着）与操作按钮；紧凑视图（`AccountCompactView`）沿用按窗口自适应列数的 `<List>` 网格，展示勾选、脱敏身份、彩色圆点百分比胶囊、签到行（有签到的才有，矮一档的紧凑形态）与快速操作按钮。胶囊是文字读数，不是进度条：圆点 + 窗口名 + 百分比，色与条的分档色同源（[`usage_section_view.rs`](../../../gui/nsh/src/pages/accounts/usage_section_view.rs) 的 `toneColor`）；不换成整条进度条，换了会让紧凑卡片高出一倍。
- 卡内只放 身份 / 套餐 / 额度 / 时间 / 操作。代理、API 服务、速度档、会话、备注/2FA 不放进卡片。

SkillStar 每次启动都会在后台读取所有受支持客户端的本机登录状态，核对各自正在使用的账号（D-109）。关闭托盘或停在技能页也会校准。读取时工作台显示加载占位，完成后工作台和托盘共用同一份账号和在役身份，只为匹配到的账号显示「当前」。首次加载期间的过期额度补刷请求合并为一次，等列表就绪后执行。后台校准失败时保留上次在役状态。客户端已退出登录、登录了尚未导入的账号或无法读取时，该客户端的所有卡片都撤下标记。校准只读取客户端的登录状态。

### 账号右键菜单

工作台各视图和托盘的主卡、备选行共用[菜单规则](../../../gui/nsh/src/pages/accounts/account_context_menu.rs)。仅右键打开，菜单跟随界面语言。当前账号显示勾选。工作台、右键菜单和托盘优先采用客户端的实时登录状态，缺少该智能体的实时记录时才采用本地的当前标记。刷新中的账号禁用切换、刷新、补授权和删除，仍可复制标识。授权失效时显示对应的补授权操作。复制使用完整邮箱或账号名。删除只在工作台提供，托盘中的「打开工作台」只定位智能体，不切换生效账号。

## 全局额度下拉窗（状态栏 / 托盘）

为支持主窗口隐藏或处于「技能 / 市场 / 卡组 / 项目 / MCP」任意页面时快速查看配额与切号，[额度窗](../../../gui/nsh/src/pages/accounts/quota_popover_view.rs) 提供 `340pt` 宽的三段式紧凑面板 `QuotaPopoverView`，只挂在系统状态栏 / 托盘的弹出窗（[`shell/quota.rs`](../../../gui/nsh/src/shell/quota.rs) + [`shell/tray.rs`](../../../gui/nsh/src/shell/tray.rs)），与账号工作台共享同一份状态（零重复轮询、零跨进程状态同步）。侧栏底栏不设额度按钮：入口只有这个弹出窗与原生菜单的额度速览项（`⇧⌘U` / `Ctrl+Shift+U`）。

- **系统状态栏 / 托盘弹出窗**。nsh 的速览窗是声明式窗口（[`shell/quota.rs`](../../../gui/nsh/src/shell/quota.rs)）：打开时按托盘图标位置和屏幕边界定位、高度跟随内容，失焦即收，收起时停止面板刷新，保留已展开的智能体。

面板交互规则：
- 顶栏下按顺序显示错误、重启建议和临时提示。仅针对某个账号的刷新失败才显示重试按钮，关闭错误条时同步清除工作台的对应错误。提示条与底栏不随中部列表滚动。
- 本机已登录但没有受管账号时，点击卡内纳管入口会打开对应智能体的账号工作台。登录失效时，重新授权条取代主卡额度区域，避免展示失效读数。单账号的刷新入口在卡头，多账号的主卡刷新入口在备选列表标题右侧，标题同时说明当前排序方式。
- **仅展示已配置或在役 Agent**：按当前 Agent 顺序（默认 `Agent::supported()`，用户拖动后见「拖动排序」）筛选至少存有 1 个账号或 `reconcile()` 探测到在役身份的客户端，未配置客户端不渲染空行；全库无账号时展示精简空态与「打开工作台添加」入口。卡片标题行可上下拖动，改的是同一份顺序。
- **手风琴单开备选切号**：每个 Agent 默认展示一张独立固定尺寸的主品牌卡片（宽高仅由该供应商自身的进度条与配额行数决定，品牌半调背景按固定 2:1 原始比例锚定在单卡内，绝不拉伸放大），卡片头行在品牌图标右侧直接展示当前账号邮箱优先标识（支持中间省略与独立用户名 Tooltip，不显示 Agent 名称），内部配额舱复用同一枚 `WindowMeter`，单列通栏遵循 `five_hour` → `week` → 其它 → `Credits` → `重置卡` 顺序，认证失效时原位展示「重新授权」入口；拥有多个账号的 Agent 点击卡片头部展开备选列表时（头行右侧的「1/N」胶囊是同一开关：收起时箭头朝上，展开时朝下），**备选账号抽屉（`quota-alternates-*`）独立渲染在主品牌卡片外部正下方的纯中性深色容器中**（不含品牌点阵背景，不改变或拉高上方主品牌卡片的尺寸），未自定义排序时按综合剩余配额降序排列，自定义后与工作台同步并支持直接上下拖动调序，点右侧绿色 `play` 按钮即调 `activate` 写回客户端并回读校验。备选行不画进度条，用文字胶囊报前两个窗口的剩余百分比（圆点取同一套分档色），行高不随窗口数变。切不了号的 agent（`supportsSwitch` 为 `false`）没有「待切换」可言：主卡不在役时不出那枚「切换」胶囊，备选行的 `play` 留在原位但禁用、转灰，悬停提示同样说去它的客户端里登录换账号。
- **顶栏、错误条与底栏联动**：顶栏含异常计数胶囊、与账号页实时同步的隐私脱敏开关（`privacyMode`）、全库一键刷新与分享长截图按钮（不带目标的「工作台」入口只在底栏，不在顶栏重复；顶栏的异常计数胶囊自己可点，见下一条）。异常计数胶囊（`quotaPopover.alertsCount`）**只数账号出了问题的异常**，按 Agent 计，一个 Agent 最多算 1 项：主账号需重新授权，或读不出读数的读取失败。**额度用完不算**（任一窗口剩多少、是不是归零都不看）：那是正常消耗，窗口一重置就回来，没有谁要去处理——卡片上的低额度配色照旧，只是不进这个计数。调度器会自己退避重试的瞬时失败（网络不通、限流，即 [`UsageError::Transient`](../../../crates/ss-accounts/src/usage/error.rs) 落盘的 `usage.error`）在卡片还显示着上次读数时**不算**——它自己会恢复，卡上只留读取失败的小角标（原因在悬停提示里），分享出去的长图不会因为一次网络抖动报「需关注」；瞬时失败而卡上没有读数可显示时照旧计入。判定在 [`quota_popover.rs`](../../../gui/nsh/src/pages/accounts/quota_popover.rs) 的 `accountNeedsAttention`；刷新或切号动作出错时在内容区上方渲染可手动关闭的紧凑错误条（`PopoverErrorStrip`，[`quota_popover_view.rs`](../../../gui/nsh/src/pages/accounts/quota_popover_view.rs)，支持 `dismissError()` 与可选单账号 `retryId` 重试）；底栏左侧向上展开与工作台共用的[自动刷新菜单](#自动刷新错峰轮询)，右侧提供「`+ 添加`」与「工作台」快捷唤起动作。
- **异常计数胶囊可点，直接落到要处理的那一项**：点一下收起下拉窗、拉起主窗口并切到账号工作台，选中列表里第一个需关注的 Agent，把那张主账号卡滚进视口。胶囊按 Agent 计数，所以多项时落在当前 Agent 顺序里最靠前的那一家，悬停提示点名它并带上总数（`quotaPopover.alertsJump` / `alertsJumpMany`）；处理完这一项，下一次点胶囊自然轮到下一项。落地是三步，由 [`gui/nsh/src/lib.rs`](../../../gui/nsh/src/lib.rs) 的 `focusWorkbenchFromTray(agentId, accountId)` 在一次 `batch` 里写完：选中 Agent 与切页同时落地（账号页是保活页，藏在别的页面后面时行冻结在上次的 Agent 上；分两步写，视图就按旧的 Agent 找卡，找不到便把这一跳丢掉）；`selectAgent` 清掉搜索词并复位筛选——换 Agent 本来就会复位筛选，搜索词却会留着，不清目标卡就被「无匹配」挡住；`revealAccountId` 记下要落到的卡，三个视图共用的 `useListLanding`（[`content.rs`](../../../gui/nsh/src/pages/accounts/content.rs)）把它所在的行滚进视口后交回这一次请求，之后的刷新、排序不会再把列表拉回去。那张卡已经不在列表里（跳过来的路上被删了）时请求同样交回：换了 Agent 的一跳落在列表顶上，没换的停在原处。
- **只展开菜单，不激活应用**。macOS 后台唤起时只把面板置前：键盘焦点留给当前应用，已经收起的主窗口也不会被带回——后台运行收起的、⌘H 隐藏的都一样，置前之前先把主窗摘出「取消隐藏要带回」的名单，额度窗收起后应用回到隐藏（[shell/background.rs](../../../gui/nsh/src/shell/background.rs)），见[平台约定](../platform/README.md#窗口tray-与后台运行)。前台唤起和 Windows 弹窗才在失焦时收起。`WindowKind::Popup` 失焦即收，收起后同步壳的开关状态；左击状态栏图标切换展开。
- **分享长截图**。状态机在 [quota_long_shot.rs](../../../gui/nsh/src/quota_long_shot.rs)；因 nsh 0.11.0 暂无像素读回接口，点顶栏最右的分享按钮目前弹出「当前平台暂不支持」的说明条（2.6 秒后自动收起）。见[反馈样式](../frontend/README.md#额度卡与托盘)。
- **内容区始终可滚**：卡片列表一律挂在 `<Scroll>` 里，视口框写明确上限 `QUOTA_POPOVER_BODY_MAX_H`（392pt），面板上限由常量推导 `QUOTA_POPOVER_MAX_H`（40 顶栏 + 392 + 34 底栏 + 2 描边 = 468pt）。组数少时视口收缩到内容高度、弹出窗不留空白；组数多时滚轮、触控板与拖动都在列表内翻阅。**不要按组数阈值决定挂不挂滚动容器**——组数少但单卡窗口多的列表会被面板 `overflow: hidden` 裁掉且无处可滚（[errors](../../errors.md)）。

## 自动刷新（错峰轮询）

工作台工具栏和托盘底栏的「自动」菜单显示同一组选项、当前勾选和轮询预估。点开只查看，选中后由账号页立即调整调度任务并保存一次。两处同步生效，关闭托盘不会覆盖工作台更新的周期。该设置按**单个可用账号的刷新周期** T 工作（关 / 30 秒 / 1 / 2 / 5 / 15 分钟，未配置时默认开启 **5 分钟**档），对全库所有受管 Agent 的可用账号统一调度（在役账号优先），实际步进按当前全局可用账号数 N 动态切分：

- 步进 `Δt = max(T / N, 2s) × (1 ± 15%)`，抖动让多实例不会在同一秒一起打接口（分母 `N` 按当前未冷却、未禁用的可用账号数计算，不扣除当次在途账号）；每次只挑**一个**账号发请求，选的是「最久未尝试或刷新」的那个（从未尝试且未刷新过的排最前，同批次内在役主账号优先，其次按 `max(lastAttemptedAt, lastRefreshedAt)`，最后回退到快照的 `fetchedAt`；失败尝试同样后移至队尾，防止单个异常账号霸占队首饿死其余账号）。**有窗口在上次成功刷新之后才到期重置的账号插到最前**：它的剩余率还是上一窗的旧值，最该先换新；订阅到期（`subscriptionExpiresAt`）在上次刷新之后过去的同样插队，好把到期日换成新一期的；刷新时那个时刻本就已过去的不算（上游就这么报的），冷却与在途的照旧跳过。
- 与手动刷新及展开补刷共享 `refreshingIds` 单飞锁：在途账号这一轮跳过，不重复请求。页面正文正在删除、或批量动作进行时整轮让路。
- 失败保留旧配额并局部冷却，不把卡片清空：`429`（限流）按 60s 起指数退避、封顶 10 分钟；其它瞬时错误按 15s 起指数退避、封顶 10 分钟；当所有可用账号均在冷却中时，调度器定时在最早冷却到期时刻自动唤醒恢复、不永久停摆；仅 `401` / `AuthRequired`（需要重新授权）直接把该账号钉住，直到它下一次刷新成功（例如重新授权后手动刷新一次）才解除。`403` / `forbidden` 属于 `Unreadable` 读取失败，**不得**置 `requiresReauth`。错误匹配见 `classifyRefreshError`（[auto_refresh.rs](../../../gui/nsh/src/pages/accounts/auto_refresh.rs)）。
- 菜单里的预览文案「N 个可用 · 约每 M 秒轮询 1 个」和后台调度共用[可用账号计数](../../../gui/nsh/src/pages/accounts/auto_refresh.rs)。需要重新授权、被暂停或冷却中的账号不计入预估。

周期跨重启保存在 `~/.skillstar/config/gui_prefs.json` 的 `accounts_auto_refresh_ms`（与设置页的语言、背景同一份文件；缺省键默认 `300000` 即 5 分钟，显式关闭写 `null` 以跨重启保持关闭状态）。读写走 `Settings` facade 的 `load_accounts_auto_refresh` / `save_accounts_auto_refresh`（[settings.rs](../../../gui/nsh/src/pages/settings/bridge.rs)），页面侧接缝是 [prefs.rs](../../../gui/nsh/src/pages/accounts/prefs.rs)。两个页面写同一份文件，所以两边的写入都是「先读整张表、只替换自己的键」。

账号数据加载后，调度器按已保存的周期启动，无需先打开账号页。开启「后台运行」后隐藏主窗口继续轮询（[D-115](../../decisions.md)；`background_run` 缺省 false，关窗即退出，调度全停）。可用账号数不变时沿用已排定的下一次刷新。全部账号都已移除或需要重新授权时停止计时，重新出现可用账号时恢复。

刷新请求完成但快照里仍有错误时，保留返回的额度和警告，按限流或短暂失败退避。快照中的登录提示不会单独触发重新授权。手动刷新、自动刷新、展开补刷和使用重置卡后返回的额度共用[结果处理](../../../gui/nsh/src/pages/accounts/auto_refresh_scheduler.rs)。

### 登录凭证保活（TokenKeeper）

- **独立于自动刷新的自适应 wake**：`ss-app::token_keeper_wake` 启动即看一次，之后有尝试（含失败）60 秒再看、无事 10 分钟再看（10 分钟仍小于 15 分钟提前量）。它调 `ss_accounts::run_due_token_refreshes()`。它不读额度：`service::refresh_tokens_if_due_with` 复用 `prepare_tokens` 的 token 闸门（`AgentRefreshLock` → 重读 → 重判 → `oauth::refresh` → 窄写），只换令牌。自动刷新菜单关着时它照跑；进程不在时照旧没人跑（`background_run` 默认关，关窗即退）。
- **只看 15 分钟窗口**：`expires_at <= now + token_refresh_lead_seconds(agent)`（`oauth::TOKEN_REFRESH_LEAD_SECONDS = 900`），与 `service::refresh_record_with`、`live_tokens::renewed`、`usage::fetch::tokens_for_read` 同一把尺；Devin Desktop 仍用自己的 120 秒（它一刷会换掉客户端的会话）。`expires_at` 为空的令牌不算到期（不猜）。
- **预算与退避**：每 agent 每轮最多 3 个账号；失败账号 15 分钟后再试，成功清掉。跳过 `requires_reauth`、API key、没有 `refresh_token` 的账号和 Devin Desktop。状态只在内存里，进程重启清零。
- **Cursor 登录的到期时间**：OAuth 登录/刷新响应没有 `expires_in`，`expires_at` 从 access token 的 JWT `exp` 读（`oauth/agents/cursor.rs` 的 `fill_jwt_expiry`）；之前 OAuth 登录写 `None` 导致 `needs_refresh` 永远 false。本地导入入口原本就用 `identity::jwt_exp`。
- **刷新后只回写同会话**：刷新成功且刷新前是当前账号（`reconcile::live_for_agent`）时，客户端 live 的 access 指纹仍等于刷新前那份（两边都有 refresh 指纹时还须相等，`same_session`）才 `switch::snapshot` → `switch::write` 写回新令牌并回读校验；否则不写。写回失败 `service::roll_back` 后只 warn，不推翻已成功的刷新，也不动 `last_used_at`。WorkBuddy 已有 handback 跳过，Cursor 先过 `switch::cursor::writable_tokens`。
- **Codex 没有默认 profile 让位**：SkillStar 的 Codex 只有 `switch::paths::codex_home` 下的一份 `auth.json`（`switch/codex.rs` 读写同源），没有独立于它、能拿 refresh token 的官方默认 profile；cockpit 的 `DeferredToDefaultProfile` 不适用，same-session 回写已覆盖 Codex。

## 签到（每日签到）

有的客户端每天送一份额度，要人点一下才领（Qoder CN 是北京时间 10:00 翻页的 100 积分；Workbuddy CN 是「Buddy 加油站」按北京时间翻日的 100 积分）。账号工作台替用户问与领：卡上多一行读数，旁边一枚「自动签到」开关。它是账号域里第一个会改上游日常状态的请求（第二个是花掉一张重置卡，见下一节），取舍见 [D-129](../../decisions.md#d-129自动签到按账号显式开启只打上游自己的签到接口)。

- **默认关、按账号开**（`Account.auto_check_in`）。打开时立刻签一次；关掉只清位，上一次的答案留在卡上。没有全局总开关。同一个账号重新登录（`upsert_replacing_identity`）保留开关与答案。
- **只打上游自己的签到接口**：查是活动列表或今日状态，领是按活动号的领取或当天的领取，不发合成流量，不消耗、不重置额度窗口（[D-071](../../decisions.md#d-071不做-antigravity-语言服务唤醒网关) 拒绝的那条线不动）。
- **「今天」由上游说**，不自己翻日历——Qoder 是 10:00 翻页，不是午夜；WorkBuddy 直接回答今天签没签。
- **哪家有签到**以 [`agents.rs`](../../../crates/ss-accounts/src/agents.rs) 的 `AgentSpec.check_in` 为准（目前 Qoder CN 与 Workbuddy CN，`qoder_cn_and_workbuddy_have_a_check_in` 钉住）。`AccountView.supportsCheckIn` 由它派生，三个视图据此出行；页面不按客户端 id 分支。

Qoder CN 的契约在 [`checkin/qoder_cn.rs`](../../../crates/ss-accounts/src/checkin/qoder_cn.rs)，活动列表的真实回答在 [`campaigns.json`](../../../crates/ss-accounts/tests/fixtures/qoder-cn/campaigns.json)：

| 动作 | 请求 | 判读 |
| --- | --- | --- |
| 查 | `GET openapi.qoder.com.cn/sash/api/v1/me/campaigns`，设备令牌，请求头同额度读取 | 只认 `actionType == "CLAIM_BENEFIT"` 的活动。顶层 `claimable` 与 `VIEW_DETAILS` 活动上的 `CLAIMABLE` 都不是签到，别拿它们判 |
| 领 | `POST …/sash/api/v1/me/campaigns/{campaignId}/claim`，体 `{}` | 成功是 `status == "CLAIMED"`（可能包在 `data` 里）；数额取领取回答的 `benefit.amount`，没有就取活动上写的。**领取的真实回答还没抓到过**，形状以 magpie 的实现为据 |

Workbuddy CN 的契约在 [`checkin/workbuddy.rs`](../../../crates/ss-accounts/src/checkin/workbuddy.rs)，两份真实回答在 [`checkin_status.json`](../../../crates/ss-accounts/tests/fixtures/workbuddy/checkin_status.json)（已签那天的状态）与 [`checkin_already_claimed.json`](../../../crates/ss-accounts/tests/fixtures/workbuddy/checkin_already_claimed.json)（已签那天再领时的回答）：

| 动作 | 请求 | 判读 |
| --- | --- | --- |
| 查 | `POST www.workbuddy.cn/v2/billing/meter/checkin-activity-status`，体 `{}`，请求头同额度读取 | 信封走额度读取那张表。`active` 为假是「没有签到」；`today_checked_in` 说今天的份领了没（已签读 `today_credit`，没签读 `daily_credit`）。两个都必须是真假值，缺了不猜——猜错会盲领。`streak_days` 是连签天数，照抄进答案的 `streak`（说了 0 也照留，卡上不写出来） |
| 领 | `POST …/v2/billing/meter/daily-checkin`，体 `{}`（每天的签到没有活动号） | 成功是 2xx + `code 0`，数额取 `data.credit`，没有就取状态上写的。**`code 10001`「今天已签到，请明天再来」不算失败**：这一天的份有了（别的客户端抢在前面），编排随后的状态读取把它读成「已签」。其余拒绝带着上游的话记一次失败 |

官方客户端只在这两个路径上另带设备令牌（图灵 SDK）；不带的请求在真实账号上照样进了业务逻辑。真遇上只拒签到、不拒登录的账号（magpie 见过免费版如此），`status` / `claim` 再读一次额度汇总分辨：读得到就只记一次失败，并说清去 WorkBuddy 客户端里签，不置 `requires_reauth`。

一次询问的结果留在账号记录的 `checkIn`（`CheckInState`：`outcome` / `at` / `credit` / `askAgainAt`，失败时另有 `message`，已签时另有上游数了的 `streak`），旧记录没有这一栏照常读得回：

| outcome | 什么时候 | 卡上读数 | `askAgainAt` |
| --- | --- | --- | --- |
| `claimed` | 这次领到了（一次最多连领 3 份，多出的等下一次） | 绿点「今日已签到 +100」，上游报了连签就接「 · 连续 N 天」 | 活动的收场时刻；活动没说就 6 小时后；WorkBuddy 是下一个北京时间零点 |
| `done` | 进行中的活动已经领过（在官方客户端里领的也算） | 绿点「今日已签到 +100」，上游报了连签就接「 · 连续 N 天」 | 同上 |
| `not_yet` | 有签到活动，但此刻没有开场中的 | 琥珀点「今日未签到」 | 下一场已经挂出来的开场时刻；否则 30 分钟后，正处在翻页窗口里则是 2 分钟后（见下） |
| `unavailable` | 上游没有签到活动 | 灰点「暂无签到活动」 | 30 分钟后；正处在翻页窗口里则是 2 分钟后（见下） |
| `failed` | 没问到（网络、限流）或上游拒绝 | 红 ×「签到失败」，原因在悬停提示里 | 30 分钟后 |

怎么跑：

- **连签天数只在上游报了的时候写**：WorkBuddy 的状态回答带 `streak_days`，随「已签」的答案留在 `streak` 里，卡上接在读数后面（「今日已签到 +100 · 连续 52 天」）。上游给 0、没这一项、或领到了但确认的那一次状态读取没回来，读数后面什么都不接，也不拿领之前的数顶。Qoder CN 的活动列表里没有连签这一说，不留。数只照上游的写，`streak_days` 算不算当天不去推。
- **`askAgainAt` 是唯一的调度依据**：到点了才再问一遍，没到点不发请求。过了这个时刻，卡上的读数也不再作数——昨天签过不等于今天签过——一律读回「今日未签到」，由共享分钟钟翻面，不等刷新。
- **翻页窗口**：上一场的答案一到期（Qoder 上一条 09:59 收场、下一条 10:00 开场），接下来 15 分钟内每 2 分钟问一次，问出开场中的活动为止；过了窗口回到 30 分钟一次。翻页那会儿列表有两种样子——一条签到活动都没挂，或只挂着刚收场的旧活动——都按这个走，新的一场晚挂几分钟也不会让签到晚半小时。
- **WorkBuddy 的「今天」到北京时间零点为止**：上游不说今天的签到几点结束（`end_time` 是整期活动的），一份「已签」留到下一个北京时间零点。这只用来定何时再问——今天领没领仍由上游回答，零点后照例先问再领。零点后的头半小时里上游可能还按前一天回答（magpie 的 #3326），这期间读到的「已签」只留到 00:30 整再问一遍，所以至多多问一次，不会把今天漏掉。活动没开（`active` 为假）读作「暂无签到活动」。
- **后台**：GUI 存活期间 `ss-app::checkin_wake` 每 60 秒调一次 `ss_accounts::run_due_check_ins()`，只问「自动签到开着、没被标记需重新授权、agent 有签到、答案已过期」的账号，其余账号一次请求都不发。主窗口只隐藏时照跑（[D-115](../../decisions.md)），电脑睡眠错过了醒来后一分钟内补签。它不发通知、不发 UI 事件，只打 `account_checkin` / `accounts` 的日志；卡上那一行在该账号下一次刷新或回到账号页时更新。
- **编排**照额度刷新（`service::refresh_record_with`）：令牌临近过期先换新（轮换串行在每家的 `AgentRefreshLock` 里，HTTP 在锁外），结果经 `store::update` 窄写，不冲掉并发的改名。401 置 `requires_reauth`，之后自动签到不再碰这个账号，直到重新授权；403 与其它拒绝只记一次失败，不置 `requires_reauth`。
- **手动**：卡上的「签到」每次都重问一遍（用户要的是此刻的事实），只在没有有效答案或上一次失败时出现。领到了发成功 toast（「今日已签到 +100」，上游报了连签就连着写）并静默刷一次额度，让新领的数额马上上卡；上游拒绝走错误横幅（「签到失败: 原因」）；没有活动或还没到点只补一声提示，不报错。它与切换、删除、自动开关共用同一把单动作锁：在途时这张卡的两枚胶囊都锁住，别的卡按下不发请求。

- 手动签到和切换自动签到均在后台执行，刷新同一账号期间不可点击。只有手动签到或打开自动签到带回 `claimed` 才静默刷新一次额度。已领过、关闭开关、未开场、没有活动或失败都不追加刷新。

## 花掉一张重置卡

有的客户端把「重置额度窗口」的机会做成重置卡攒在账号里（Codex、ZCode、Antigravity 各自的口径见 [Usage](../usage/README.md#模型不变量)），此前只能去官方客户端里用。账号工作台替用户用掉一张：入口就是卡上那一枚「N 张」读数，点了先过共享确认卡，按了「使用」才发请求（[D-135](../../decisions.md#d-135重置卡可以在账号页花掉一张只打官方客户端自己的那一个接口确认之后才发)）。接口、请求体与怎么读答复在 [Usage](../usage/README.md#花掉一张重置卡use_reset_card)。

- **哪家能花**以 [`agents.rs`](../../../crates/ss-accounts/src/agents.rs) 的 `AgentSpec.reset_card` 为准（目前 Codex 与 ZCode），`AccountView.supportsResetCard` 由它派生，页面不按客户端 id 分支。不能花的（Antigravity，与没有重置卡的各家）那一枚只是读数，过期时刻的提示照旧。
- **入口只在该出的地方出**：这家能花、而且手里还有可用的卡（按类的明细里有 `count > 0` 的一类；没有明细、或明细里一条能用的都没有时合计大于 0），「N 张」才是一颗按钮；一张都没有时读数还在（`0 张`），按不动。三种视图与下拉窗里的读数是同一枚 [`ResetCardCount`](../../../gui/nsh/src/pages/accounts/reset_card.rs)：网格卡片是额度区右侧的胶囊，紧凑卡与列表行是带图标的芯片（有窗口时单独一行排在窗口读数下面，不跟窗口读数同行），只有点数与重置卡的那一行里接在点数后面，下拉窗是行尾的字。外形不因能花而变——读数本身就是按钮，不另加图标或底色，悬停时描边换 `ok`（后两种给 `ok_bg` 底）。
- **先确认再花**，花掉不退。确认卡是共享确认卡的警告形态（[`dialog.rs`](../../../gui/nsh/src/dialog.rs) 的 `Confirm`，与删除账号、卸载同一套）：「使用」那颗按钮走危险色，不是主色按钮，因为这一下不可逆。一种卡能花时（Codex 只有一种、不分窗口）确认卡直接问「用掉一张 7d重置卡？」，正文写花掉几张、回满哪个额度、「用掉不退」；不分窗口的卡回满哪个窗口由上游定，正文只说「把额度回满」。两种都能花时（ZCode 的 5 小时与周）标题是「用哪一种重置卡？」，卡里一行两枚可选（类名加 `x` 张数，选中的主色实底），先选中它回满的那个窗口剩得最少的一种，对不上窗口或剩得一样多时选第一种。类名与悬停提示是同一套叫法（[`reset_card.rs`](../../../gui/nsh/src/pages/accounts/reset_card.rs) 的 `reset_card_kind_label`）。[选择器](../../../gui/nsh/src/pages/accounts/reset_card.rs)只更新选中项，[页面动作](../../../gui/nsh/src/pages/accounts/reset_card_actions.rs)处理确认与结果。
- **在途锁**：花卡与切换、删除、签到共用单动作锁（`busyId`）。打开确认卡后若该账号开始刷新，按「使用」时保留确认的账号和卡种，等该账号刷新结束或从批量刷新队列移除后再发一次。若该卡种已经不可用，停止并提示，不改用其他卡种。在途期间、以及这张卡的额度正在刷新时，入口暗下去、按不动；别的卡看着能按，但不出确认卡。
- **收场只报一条 toast，不插横幅**——上游的答复是用户刚才按的那一下的结果。花掉了报成功「已用掉一张 7d重置卡，额度已回满」；卡花了、额度却没读回数字报提示「已用掉一张 7d重置卡，但额度没读回来，稍后会自动刷新（原因）」，读数留在花之前的那一份；没等到报「已提交使用 5h重置卡，额度稍后回满」；三种回绝各一句——「当前没有需要重置的额度，重置卡没花」「没有可用的重置卡」「这张重置卡已经用过了」。只有没问到上游（桥报错）才按调用失败处理：状态行与错误横幅写「使用重置卡: 原因」，登录被拒的把这张卡翻成要重新登录。
- **花完的读数怎么落地**：域层花完已经重读过额度，带回的视图与刷新走同一条落地（记一次读取结果，再就地更新），所以回满的额度与少了一条的卡数立刻上卡。回绝时账号原样交回，卡上的数字不动。
- **托盘下拉窗里也能花**：主卡里那一行「N 张」是同一枚入口。确认卡只画在主窗，所以在下拉窗里点了先收起它、拉起主窗并切到这家 agent，确认卡在那里等着；按「使用」之前不问上游。分享的长截图里那一枚只是读数（截图窗不给这个回调）。
- **没有后台花卡**：不自动花，不定时花，也没有 CLI 入口。

## 添加与登录

- **OAuth**：`start_login` 返回 `LoginStart`（flow / auth_url / user_code / 验证地址 / 间隔 / 过期），
  页面按 flow 渲染；`submit_login_callback` 投递粘贴的回调；`finish_login` 阻塞拿到结果并落库。
  同一 agent + 同一身份的旧行**原地替换**，不产生重复卡。
- **Antigravity OAuth**：默认使用公开的安装型桌面客户端配置登录和刷新；需要时可通过 `SKILLSTAR_ANTIGRAVITY_CLIENT_ID` / `SKILLSTAR_ANTIGRAVITY_CLIENT_SECRET` 或 `config/antigravity_oauth.json` 覆盖。自定义客户端 ID 需要提供对应的 secret。
- **Claude Code 的浏览器登录借它自己的 CLI**：`start_login` 跑的是本机的 `claude auth login --claudeai`，SkillStar 不讲它的 OAuth——授权链接、PKCE、环回监听与换票都是 CLI 的。弹窗是 `LocalCallback` 那一种，粘贴框收授权码或环回地址。前提、隔离方式与没验证的部分见下「Claude Code 的登录」。
- **从本机导入**：读客户端当前凭据组装账号行。Codex 读 `~/.codex/auth.json`（尊重 `CODEX_HOME` 与
  `SKILLSTAR_TOOL_SYNC_HOME` 覆盖）。
- **粘贴令牌**：接受裸 access token，或含 `access_token` / `refresh_token`（或 Grok Build 混合存储的驼峰
  `accessToken` / `refreshToken`）的 JSON。落库前尽力核对一次额度：`AuthRequired` 拒绝落库，
  `Transient` 允许落库但额度留空，`Unreadable`（如上游配额通道停服或缺 GCP 项目）与 `ActionRequired`（上游点名了要先办的事，如 Antigravity 账号待验证）允许落库并在 `usage.error` 记录诊断原因，后者连同 `usage.action` 的处理入口。（如上游配额通道停服或缺 GCP 项目）与 `ActionRequired`（上游点名了要先办的事，如 Antigravity 账号待验证）允许落库并在 `usage.error` 记录诊断原因，后者连同 `usage.action` 的处理入口。
- **两种凭据（[D-136](../../decisions.md#d-136账号的凭据种类记在账号记录上)）**：受管账号此前只有 OAuth 令牌一种；OpenCode 的官方客户端同一张凭据表里既有设备授权的登录、又有 API key，所以账号记录多了一格**凭据种类**（[`credential.rs`](../../../crates/ss-accounts/src/credential.rs) 的 `CredentialKind`，`"oauth"` / `"api-key"`，缺省是 `oauth`——这一格出现之前的每一条记录都是登录）。它跟着令牌穿过导入、额度读取与切号写回，随 `AccountView.credentialKind` 到界面。API key 存在 access token 的位置上：不过期、不刷新，被上游拒了只能重新粘贴。
  - 哪家收 API key 由注册表说（`AgentSpec.api_key`，桥下发 `AgentRow.supportsApiKey`），页面不按客户端 id 分支。收的话，添加弹窗的「Token / JSON」页就是入口：标签页读「API key / JSON」，裸字符串是 key，凭据 JSON 里的 `type` 说是哪一种。今天只有 OpenCode 收（[`opencode_is_the_one_agent_with_an_api_key_leg`](../../../crates/ss-accounts/src/agents.rs)）。
  - 卡片上 API key 的那一行带「API key」徽章（登录是常态，不标）；凭据失效时那一行说「API key 已失效 / 重新粘贴」，点了停在粘贴页，不开浏览器授权（[`tests/view.rs`](../../../gui/nsh/src/pages/accounts/tests/view.rs)）。
  - 各家的凭据形状、读取与写回见下「OpenCode」。

### 从其它工具导入（CLIProxyAPI、sub2api）

取舍见 [D-143](../../decisions.md#d-143账号可以从第三方凭据池只读导入cli-proxyapi-sub2api)。添加弹窗的第四个页签「从其它工具导入」把**凭据池**里已经登过的账号批量收进来：[CLIProxyAPI](https://github.com/router-for-me/CLIProxyAPI)（下称 CPA）与 [sub2api](https://github.com/Wei-Shaw/sub2api) 都是替用户登进这些订阅账号、再把令牌攒在一起分发的工具，用它们的人的账号在池子里，不在官方客户端的本机存储里，「本地导入」看不到。这一页跨客户端——池子里是哪家的账号就落到哪家，一次可以收多个。读取、解析与导入在 [`pool`](../../../crates/ss-accounts/src/pool/mod.rs)，页面在 [`add_dialog_view/batch.rs`](../../../gui/nsh/src/pages/accounts/add_dialog_view/batch.rs)。

| 池子 | 读什么 | 怎么指 |
| --- | --- | --- |
| CLIProxyAPI | auth-dir 里的凭据文件：一个账号一个明文 JSON，`type` 写明是哪家，字段是各家的存储结构体（`internal/auth/<provider>/token.go`、`sdk/auth/antigravity.go`） | 默认 `~/.cli-proxy-api`（CPA 自己的默认 `auth-dir`）。它的 `config.yaml` 没有固定位置也没有环境变量，只有 `-config` 一个启动参数，所以自定义过 `auth-dir`、或 Docker 把目录挂在别处的，把那个目录填进来；也可以只指一个文件（比如从远端 CPA 的管理面板下载下来的一份）。只读目录第一层的 `*.json`，不递归。**不调它的管理 API** |
| sub2api | 后台「导出账号数据」的 JSON（`GET /api/v1/admin/accounts/data`，要过 2FA step-up）：`{"exported_at", "accounts": [{"name", "platform", "type", "credentials", "extra"}]}`，`credentials` 是原文 | 填导出文件的路径，或把 JSON 直接贴进输入框。后台下载下来的是 `sub2api-account-<时间>.json`，内容就是这份载荷；连响应信封一起存下来的 `{"data": {…}}`、只存了 `accounts` 数组的、单个账号的也都认。**不走它的管理 API**：那边列表与详情里的 `credentials` 一律脱敏（只剩 `has_access_token` 这样的状态位），导出是唯一拿得到令牌的通道，而它要管理员本人过 2FA，程序替不了 |

落到哪一家由池子自己的类型说了算，对不上的不硬凑：

| 池子里的类型 | 落到 | 取哪些字段 |
| --- | --- | --- |
| CPA `codex` | Codex | `access_token` `refresh_token` `id_token` `account_id` `email`；`expired`（RFC 3339）是过期时刻。与官方 `auth.json` 的 `tokens` 段同名同义，一样不少 |
| CPA `claude` | Claude Code | `access_token` `refresh_token` `email`；`expired` 是过期时刻，`rate_limit_tier` 进 `provider_state.plan`（这一家的档位只从这一格读） |
| CPA `antigravity` | Antigravity | `access_token` `refresh_token` `email` `expired`；`project_id` 进 `provider_state`，读额度时直接用，省掉一次建项 |
| CPA `xai` | Grok | `access_token` `refresh_token` `id_token` `email` `sub`；`expired` 是过期时刻 |
| CPA `devin` | Devin | `api_key`（即 `session_token`，带 `devin-session-token$` 前缀）`email` `user_name` `plan`；`base_url` 进 `provider_state.api_server_url` |
| sub2api `anthropic` / `oauth` | Claude Code | `access_token` `refresh_token` `expires_at`（unix 秒）；邮箱不在 `credentials` 里，在 `extra.email_address`（那边建账号时放的），`credentials.email` / `credentials.email_address` / `extra.email` 有也算 |
| sub2api `openai` / `oauth` | Codex | `access_token` `refresh_token` `id_token` `expires_at`（RFC 3339）`email` `chatgpt_account_id` `plan_type` |
| sub2api `antigravity` / `oauth` | Antigravity | `access_token` `refresh_token` `expires_at`（unix 秒）`email` `plan_type`；`project_id` 进 `provider_state`，读额度时直接用 |
| sub2api `grok` / `oauth` | Grok | `access_token` `refresh_token` `id_token` `expires_at`（RFC 3339）`email` `sub` |
| sub2api `opencode_go` / `apikey` | OpenCode，API key 那一种（[D-136](../../decisions.md#d-136账号的凭据种类记在账号记录上)） | `api_key` |

过期时刻三种写法都认：RFC 3339、unix 秒（数字或数字串，毫秒也算）。池子里写的档位（`plan_type` `paid_tier` `plan`）只给清单上的徽标用，落库那一行的档位照旧由额度读取回来——例外是 Claude Code，它的档位只认 `provider_state.plan`，所以随导入一起落库。文件没写邮箱或账号 id 时，从令牌自己的声明里补（与粘贴令牌同一条路）。

- **带不进来的**：CPA 的 `gemini`（[D-119](../../decisions.md#d-119移除-gemini-cli-账号支持) 已移除）、`kimi` / `meta` / `copilot` / `google-ultra`（没有对应的客户端）；sub2api 的 `gemini`、`setup-token`（只够推理的令牌，读不了额度）、各 API key 供应商平台（`kimi` `zhipu` `deepseek` `minimax` …——SkillStar 的 DeepSeek 与 ZCode 是登录，不是 API key）、OpenCode Go 之外的 `apikey` 账号；读不出来的（不是 JSON、没有令牌）也算在内。扫描结果只报「还有几个带不进来」，不逐个列。
- **导进来的令牌换得动**：Codex、Claude Code、Antigravity 与 xAI 的登录，CPA、sub2api 与 SkillStar 用的是官方客户端同一个 OAuth client id（xAI 都是 `b1a00492-…`），refresh token 落到谁手里都续得了。Grok 例外的是切号：CPA 要的 scope 里没有 `conversations:read` / `conversations:write`，这样导进来的 Grok 账号读额度、续期都行，切号会被 [`switch::grok`](../../../crates/ss-accounts/src/switch/grok.rs) 的 `check_cli_scopes` 拒绝，和粘贴一枚 scope 不够的令牌一样。
- **一份拷贝，续期不协调**：导入之后 SkillStar 与池子各拿一套同样的令牌，互相不知道对方续没续。这家上游续期时换出新的 refresh token 的话，谁先续谁拿到新的，另一边手里的那份随即被作废——Codex 是这样，CPA 自己的文档写明不参与它那套续期日志的外部客户端没法协调同一份授权（`docs/codex-refresh-recovery.md`）；别家以各自上游为准。被作废的一边重新导入就好。要长期两边并用，导入后把池子那边的这个账号停掉，或者接受时不时重新导入。页签上写着这一条。
- **只读、只拷贝**：SkillStar 不写、不改名、不删那边的文件，令牌按账号库既有的方式加密落盘（[D-072](../../decisions.md#d-072密钥纯本地加密-json-存储为主仅对官方硬要求目标定点豁免钥匙串)）。反方向不做：不把账号库导出成 CPA 的凭据文件或 sub2api 的导入数据（「明文凭据导出」仍然不做）。
- **「已导入」怎么认**：同一个 agent 下，账号 id 或邮箱对得上，或者 refresh token 的指纹与库里某一行相同（[`reconcile::match_live`](../../../crates/ss-accounts/src/reconcile.rs) 的同一套判据），就是已导入。已导入的默认不勾；想拿池子里较新的令牌覆盖库里那一份，勾上再导一次，同一身份原地替换。
- **收场**：逐个导入，每一个都走「粘贴令牌」那条路——落库前核验一次额度，`AuthRequired` 不落库，`Transient` 落库但额度留空。顺序按清单来（先 CLIProxyAPI 后 sub2api，各按扫出来的行序），不看勾选的先后。成功的先落地；全部成功关弹窗、报一条 toast「已导入 N 个账号」，有失败的同样关弹窗，失败的数量与最后一条原因进错误横幅。导入途中关掉弹窗就停：正在导的那一条照常落地，队列里剩下的不导、也不报。

## 切号写回

切号 = 将账号库中选定的登录身份写回客户端并读回校验。写回失败不移动 `last_used_at`、不改索引，并恢复旧状态。

| agent | v1 落点 | 说明 |
| --- | --- | --- |
| codex | `<codex home>/auth.json` | 写 `OPENAI_API_KEY: null` + `tokens{id_token,access_token,refresh_token,account_id}` + `last_refresh`；v1 **不写钥匙串**，macOS 上 Codex 可能优先读 `Codex Auth` 钥匙串条目，如实标注 |
| claude-code | `<claude config dir>/.credentials.json` | 只读改写 `claudeAiOauth` 段（兄弟键如 `mcpOAuth` 原样保留），`expiresAt` 是**毫秒**；切号只写文件，不桥接 macOS 钥匙串条目 `Claude Code-credentials`（浏览器登录读的是 CLI 为 SkillStar 临时目录写的另一条条目，见下「Claude Code 的登录」） |
| cursor | `<Cursor userData>/User/globalStorage/state.vscdb` | Grok Build 的本机会话要求 `cursorAuth/accessToken` 和 `cursorAuth/refreshToken` 同时非空。只有访问令牌时仍可导入和读取额度。切换需要可写的两枚令牌，凭据不全时提示重新授权。两枚令牌、`cursorAuth/cachedEmail`、`cursorAuth/authId` 和镜像 `cursor.accessToken`、`cursor.email` 在同一事务写入后回读校验。 |
| antigravity | macOS 钥匙串 / Windows Credential Manager `gemini` / `antigravity`（权威）+ `~/.gemini/jetski-standalone-oauth-token`（+ `antigravity-cli/` 存在时同目录 token 文件）+ `<userData>/User/globalStorage/state.vscdb`（**旧版 IDE 才有**） | 2.x 桌面端只读系统凭据、不再创建 `state.vscdb`，因此投影按「文件在场」决定写不写：不在场既不是失败，也不由我们建库；系统凭据值带 `go-keyring-base64:` 前缀（Windows 经 [`antigravity_wincred.rs`](../../../crates/ss-accounts/src/switch/antigravity_wincred.rs) 调用 `advapi32` 读写 `gemini:antigravity`），并按客户端原载荷合并（保留 `writer_id` / `token.expires_in` 等客户端自有字段，`id_token_email` 指到这次写入的账号）；vscdb 在场时另写键 `antigravityUnifiedStateSync.oauthToken`（base64+protobuf，sentinel `oauthTokenInfoSentinelKey`）；写完回读同一 refresh_token 才成功（vscdb 不在场时以系统凭据回读为准），任一步失败按快照回滚（D-114） |
| grok | `~/.grok/auth.json`（`GROK_HOME` 可覆盖）的 scope 条目 | xAI 设备码（`auth.x.ai`，404 时退回环 56121）；**不写钥匙串** |
| kiro | `~/.aws/sso/cache/kiro-auth-token.json` + `<sha1(startUrl)>.json` + Kiro `profile.json` | 门户 PKCE 或 AWS IdC 设备码（注册信息进 `provider_state`）；**不写钥匙串** |
| zcode | `~/.zcode/v2/credentials.json`（`enc:v1:` / `enc:v2:` 密文）+ `setting.json` 家族模式 | `zcode://` 深链粘贴（zai / bigmodel），换票 `zcode.z.ai/api/v1/oauth/token`；写入跟随这份存储当前的方案：已是官方 4.x 的 v2 且那把密钥读得到就按 v2 原样写回，否则写官方 4.x 仍认的 v1；切号会清掉上一个会话的 `oauth:linked_bigmodel`；**不写钥匙串**（v2 的密钥只读，[D-125](../../decisions.md)） |
| devin-desktop | `~/.local/share/devin/credentials.toml`（macOS / Linux；`$XDG_DATA_HOME/devin/credentials.toml` 可覆盖。Windows `%APPDATA%\devin\credentials.toml`。`SKILLSTAR_TOOL_SYNC_HOME` 沙箱优先）+ 已存在的 `state.vscdb`（`Devin`，回退 `Windsurf`）三行 | 浏览器 PKCE 与 `devin auth login` 相同。切号写 CLI 的四行（`windsurf_api_key`、`api_server_url`、`devin_webapp_host`、`devin_api_url`），编辑器库已经存在时再更新三行，不存在不新建。文件和库一起回滚（`ClientSnapshot::Devin`）。不写钥匙串，也不读 `WINDSURF_API_SERVER_URL` |
| workbuddy | `<本地数据根>/CodeBuddyExtension/Data/Public/auth/workbuddy-desktop.info`（macOS `~/Library/Application Support`、Windows `%LOCALAPPDATA%`、Linux `~/.local/share`） | 照客户端自己登录后的形状写（[D-130](../../decisions.md#d-130workbuddy-的凭据保护信封用客户端自己的主密钥解切号照它的形状写回)）：`auth` 是令牌，`account` / `accounts` / `allAccounts` 来自读额度时带回来的账号资料（`provider_state.clientProfile`；还没有能用的资料就拒绝，说先刷新额度，文件不动）。走它的目录写锁，写完读回核对，换了登录撤掉它的 `.logged-out`。客户端开着「凭据保护」时令牌、昵称、手机号是 `{"$wbEncrypted":1,"envelope":"…"}` 信封：主密钥从用户自己装的客户端程序里读，读得到就开、也照它封；读不到就写明文，客户端读到明文会自己封好（目前只认得出 arm64 的 macOS 程序）。**不写钥匙串** |
| qoder-cn | `~/.qoder-cn/qoder_oauth_creds.json`（`QODERCN_CONFIG_DIR` / `QODERCN_CLI_HOME` / `QODERCN_CONFIG_DIR_NAME` 可覆盖，按 CLI 自己的顺序）的 `accounts.cn` 条目 | 设备授权页 + 远程轮询（`openapi.qoder.com.cn`）。只换这一条，别的区域（国际站的 `global`）与未知键原样保留；同一个账号换新令牌时保留它的组织字段与首次登录时刻。条目必须过官方读取代码的校验（`userId` / `userName` / 两把令牌是非空字符串，`expiresAt` / `createdAt` / `updatedAt` 是数），所以缺账号 id 或 refresh token 的记录宁可拒绝，也不写一条官方会略过的「半登录」；上游没说寿命的令牌把 `expiresAt` 写成「现在」，CLI 启动即刷新。官方 CLI 另有一份加密存储 `~/.qoder-cn/.auth/user`（它自带的 `qoder_auth_wasm` 加解密）不读不写；**不写钥匙串** |
| opencode | `<数据目录>/opencode/opencode.db`（`$XDG_DATA_HOME/opencode`，否则 `~/.local/share/opencode`，每个平台一样；`OPENCODE_DB` 可覆盖）的 `credential` 表里 `integration_id = opencode` 的各行 | 照官方客户端自己的做法在一个事务里切：「当前」是 `active` 的那一行，其余行置为不活跃；已有同一条凭据的行就地顶起（行 id 不变，客户端对它的引用还在），没有就插一行新的（API key 写 `{type:"key", key}`，OAuth 写设备授权那一行的形状，label 是组织名）。**不建库**：库不在就是这台机器还没登录过，切号拒绝并这么说；失败按快照回滚。旧版本记在 `opencode-go` 下的登录只读不写（见下「OpenCode」）。**不写钥匙串** |
| deepseek | `~/.dsh/.credentials.yaml`（`DSH_HOME` 可覆盖）里 `records` 下的 `deepseek-account-platform/default` 一条 | 浏览器 PKCE 登录到 DeepSeek 开放平台，换到的是一枚**不过期**的令牌。文件里还有设备号、浏览器会话与用户存的 API key，所以只做文本级的改动：认得出官方客户端的排版才动，只重写那一条记录所在的行，写前用 YAML 解析器核对「别处一件没变」，认不出就拒绝、文件不动；空文件从头写整份（带 `version: 1`）。走它自己的写锁（`<文件>.lock`，最多等 30 秒），同目录临时文件改名落盘（`0600`），写完读回核对，失败按快照回滚。官方客户端监视这份文件、防抖后重读，切号后不用重启。**不写钥匙串**。见下「DeepSeek 的登录与凭据文件」 |

### 切号不碰客户端进程；要重启才生效的那几家，切换后给一键重启

切号本身只写凭据，**不退出、不拉起客户端**（[D-121](../../decisions.md)）：什么时候重启仍由用户决定。要重启才生效的桌面端正在运行时，切换成功后给一个现成的入口（[D-131](../../decisions.md#d-131切号后给一键重启客户端重启是一段独立脚本修订-d-121)），不点，什么都不会发生。

- **哪家要重启**以 [`agents.rs`](../../../crates/ss-accounts/src/agents.rs) 的 `AgentSpec.desktop` 为准（目前只有 Antigravity）。Antigravity 桌面端只在**启动时**读凭据（会话在常驻 sidecar `language_server` 的内存里）：外部改写系统凭据（macOS 钥匙串或 Windows WinCred）它不会热加载，运行中还会把内存里的旧会话写回系统凭据。别家要接，先取证它的桌面端确实如此，再登记。
- **给不给入口**：`activate` 在切号成功后只读地看一眼进程表（`ps`），客户端正在运行才在结果里带 `clientRestart`（`RestartOffer`：agent 与客户端的叫法）。切号结论仍由磁盘回读决定，与客户端进程是否在跑、跑的是哪个实例无关；探测不到就不给入口，切号照常成功。测试沙箱（设了 `SKILLSTAR_TOOL_SYNC_HOME`）里不探测，`restart_client` 也拒绝——测试永远碰不到桌面进程。
- **入口长什么样**（[`actions/restart.rs`](../../../gui/nsh/src/pages/accounts/actions/restart.rs)）：主窗口在切换成功的那条通知上加一枚「重启客户端」按钮，多说半句「Antigravity 要重启后才会读到新账号」（通知停留 15 秒，悬停暂停倒计时）；托盘下拉窗里不显示通知，另给一条带按钮与关闭钮的提示条（同样 15 秒后自己走；关掉它，主窗那条通知也一起收）。重启前核对最新的切号请求和当前账号，旧通知不会触发重启。重启在途是一条留着的进度通知，这张卡的动作与切换、删除、签到共用同一把单动作锁：空窗里那一遍核对按这次切的账号写，期间再切别的账号会被盖回去，所以不放行。
- **重启怎么做**（[`switch/client_restart.rs`](../../../crates/ss-accounts/src/switch/client_restart.rs)，`restart_client(id)`）：一段独立脚本一口气做完，不在 SkillStar 的调用栈里分步做。macOS 上是一次 `osascript`（AppleScript，[`client_restart_macos.rs`](../../../crates/ss-accounts/src/switch/client_restart_macos.rs)）：
  1. 按客户端正在运行的那一份应用包发「退出」（与 ⌘Q 是同一条 Apple Event，系统因此可能要一次「自动化」授权；至多等它答复 15 秒，没答复不算拒绝）；
  2. 等应用包里一个进程都不剩（`ps`：主进程、helper、sidecar 都算），最多 30 秒。窗口没关报「不肯退」；窗口关了但有进程没退也作罢——写回旧会话的正是 sidecar，这时不核对凭据；
  3. 空窗里读回客户端凭据：拿到这家的刷新轮次后再看一眼进程表，客户端已经回来了（脚本的兜底、用户自己打开）就不核对，结果里如实报「没核对过」；还在空窗里才是核对——不是刚切的账号（客户端退出前把旧会话写了回去）就再写一遍并读回，结果里记 `reapplied`；写不进去或没生效就把客户端原先那份放回去（与切号同一个回滚），原因留给 `warning`，客户端照常拉起；
  4. 写下放行标记，脚本拉起客户端；10 秒内没起来由 SkillStar 自己开一次，再没起来请 Finder 代开。新进程要稳定存活 2 秒才算数。

  脚本自成进程组、不随 SkillStar 走：SkillStar 中途退出，它等不到放行也会把客户端开回来——退净后 20 秒内，但不早于脚本启动后 37 秒（SkillStar 放弃等待之后）。两边对「退了没」的判断不同：脚本只看窗口，SkillStar 等全部进程；兜底若抢在前面，凭据核对就会做在一个正在启动的客户端底下。放行标记与脚本输出在 `~/.skillstar/runtime/client-restart/<一次重启>/`，结束即删。
- **不强杀、不勉强**：客户端不肯退（有确认框、卡住）或系统拒绝替它发退出，就作罢并报原因——凭据保持切号写完的样子，客户端不动。被强杀过的 Antigravity 拉不起来，需要重启时**不要**用 `kill -TERM` / `kill -KILL` 结束它，用客户端自己的退出（macOS ⌘Q、Windows 关窗口）（[errors.md](../../errors.md)）。
- **结果**（`RestartOutcome`）：`restarted`（起来了并稳住）、`reapplied`（空窗里重新写入过切换）、`warning`（哪里不对，都顺利时为空）。起来了且没有 `warning` 报成功通知（`reapplied` 时多说一句「账号已重新写入」），其余按错误横幅报（「重启客户端： 」加域侧那句话；重启这一侧的失败不带「凭据不可用」之类的前缀）。回来了但没核对过（放行前被兜底或用户打开）也进横幅，照实说没核对过。
- Windows 与 Linux 没有重启通路：不给入口，`restart_client` 直接拒绝（只有 macOS 知道怎么做）。

## 存储与安全

- 路径：`~/.skillstar/secrets/accounts/accounts.json`（索引，明文元数据）+
  `~/.skillstar/secrets/accounts/records/<id>.json`（整条记录，令牌字段 AES-256-GCM 密文），
  文件权限 0600，写锁 `~/.skillstar/runtime/locks/accounts/storage.lock`。
- 加密：key = SHA-256(machine uid)，12 字节随机 nonce，存 `base64(nonce || ciphertext)`（沿用旧实现的方案，
  换成别的派生会让已有记录全部解不开）。
- 明文令牌不出 crate：`AccountView` 与任何 Debug 或序列化输出都不得含令牌。
- 路径语义全部走 `ss_core::infra::paths`，`SKILLSTAR_DATA_DIR` 覆盖继续生效。
- 已下线客户端的账号记录不留存：每次读取列表（`ss_accounts::list()`）先在存储锁内删掉这些记录文件并重建索引，旧令牌不再留在 `secrets/accounts/` 里；客户端自己的文件不属于 SkillStar，保持原样（不会因此删客户端数据）。

## 验证

- `cargo test -p ss-accounts`（登录、额度抓取、加密存储、切号与错误分类）。
- `cargo test -p ss-gui-nsh --locked`（页面与桥；假桥注入 AccountView fixture）。
- 客户端的真实写回尚未全面验证。Antigravity 2.x 的写回已在本机按「同一账号再切一次」验证过：钥匙串写-回读、合并后保留 `writer_id`、两份 `~/.gemini` 文件都成功；切成另一个账号也已在真机切通（`target = gemini:antigravity (macOS Keychain)`、`lastUsedAt` 与钥匙串 `mdat` 对得上）。
- 切号不碰客户端进程（D-121）：真机上切号只更新钥匙串与 `~/.gemini` 文件，`pgrep -x Antigravity` 的进程号在切号前后不变。
- 一键重启（D-131）：2026-12-08 在本机（macOS 27.2.1）用系统「计算器」当替身、经真实代码路径（进程表、脚本、编排）跑过两条 `#[ignore]` 探针——`cargo test -p ss-accounts --locked --lib the_real_script -- --ignored --nocapture`：放行后重启全程约 3 秒（`restarted: true`）；等不到放行时脚本过了普通宽限（20 秒）还在等，37 秒才自己把计算器拉了回来（计算器本来就开着时探针跳过，不碰用户的实例）。编排、进程表解析、脚本原文与「空窗里重新写入」由注入式测试钉住（`client_restart_tests.rs` 与 `client_restart_macos.rs`，含「窗口关了但有进程没退」「放行前自己回来」「等锁期间回来」三种不核对的情形）；页面这一侧（带按钮的通知、下拉窗提示条、占锁、失败进横幅）在 [账号集成测试](../../../gui/nsh/tests/accounts_real_bridge.rs) 里。**没有真机验证的**：Antigravity 本身（当时没开着；它退出要多久、会不会弹确认框、sidecar 会不会随窗口一起退，也没量过——最后这条是真机上最可能出岔子的地方，出了岔子报「窗口关了但有进程没退」，不核对凭据、客户端原样打开）、真实账号上客户端退出时把旧会话写回钥匙串并被重新写入的那一帧、系统拒绝「自动化」授权时的报错（-1743 的判定只有注入式测试）、别的 macOS 版本上 `ps` 是否同样给出可执行文件全路径、Windows。
- 仍未确认：运行中的客户端在用户重启它之前会不会把内存里的旧会话写回系统凭据（它自己刷新令牌时就会写回）——这正是切号后要重启客户端才生效的原因；一键重启会在客户端退净后的空窗里再核对一遍、被写回就重新写入（D-131）。Windows 平台 Antigravity 2.x 的 WinCred（`gemini:antigravity`，`advapi32`）读写、载荷合并、回读校验与失败回滚已通过跨平台 `WinCredStore` 抽象与单元测试落地，实际桌面重启联动待真机端完整验证。
- Kiro 两条登录腿**没有做过真实登录的端到端验证**（开发机没装 Kiro）：门户腿按三份独立实现与 Kiro IDE 回调地址的一致口径落地，设备码腿只补了轮询请求体；哪些结论有端点实证、哪些只有口径佐证，记在 [errors.md](../../errors.md) 的 Kiro 条目里。首次真机验证请用 Google / GitHub 走一遍门户腿、用 Builder ID 走一遍 AWS IdC 腿。
- Qoder CN **真机走过的是登录与额度读取**（2026-12-06，macOS，Pro 账号）：真实账号已入库并读回两个积分池与到期时刻，徽章的档位名与官方「套餐」接口给的一致；令牌带 30 天寿命，是登录响应自己给的（缺省的 1 天没用上）。哪些形状有实证，见 [Usage](../usage/README.md) 的 qoder-cn 行。**没有真机复验的**：刷新（令牌 30 天后才到期，刷新路径没被触发）、切号写回（本机没装官方 CLI）、团队共享池与专属包（账号里没有）。排查顺序与没验证的清单见 [errors.md](../../errors.md) 的 Qoder CN 条目。
- Qoder CN 的签到**真机只验证到活动列表**（2026-12-06，macOS）：`GET /sash/api/v1/me/campaigns` 的真实回答里签到活动（`CLAIM_BENEFIT`）是「已领」状态，fixture 原样脱敏落盘，官方 CLI 的 `campaigns list` 读的是同一接口、只做列表。「今天已签时点『签到』直接读回『今日已签到 +100』、不发领取」是由这份真实列表钉住的测试，还没在真机上点过。**没有真机复验的**：领取接口（`POST …/claim`，真实回答没抓到过，成功帧按 magpie 的形状解析）、自动签到连跑一天、电脑睡眠后的补签。次日 10:00 后打开自动签到，就是领取接口的首次验证——回答形状有出入，按真实返回改解析并补 fixture。
- WorkBuddy **真机走过的是登录、额度与只读解开**（2026-12-06 / 07，macOS arm64，WorkBuddy 5.12.3）：浏览器外链登录（用户确认后换到令牌与账号）、刷新（会轮换 refresh token）、刷新后再读额度、汇总里几池的数字与池名、资源包两个接口的查询、账号资料接口 `GET /v2/plugin/accounts` 的真实回答；用户当晚在应用里登录后，读回并存库的三池时间与官方客户端同一时刻的显示逐秒一致；开着凭据保护的真实登录文件，用从本机客户端程序里读出的主密钥只读解开、令牌读回（`#[ignore]` 的探针 `the_real_login_file_opens_with_the_key_read_from_the_real_client`）。**没有真机复验的**：切号写回（客户端开着时会不会跟上、要不要重启）、两边共用会话时刷新的交还与被拒后的顶替、读额度时补账号资料那一步、企业账号、国际版、Windows 与 Intel Mac。排查顺序见 [errors.md](../../errors.md) 的 WorkBuddy 条目。
- Workbuddy CN 的签到**真机验证到状态与「已签到」时的领取回答**（2026-12-07，macOS）：`checkin-activity-status` 回 200（那天已签，`today_credit` 100），请求不带官方的设备令牌；已签那天调 `daily-checkin` 回 HTTP 400 + `code 10001`「今天已签到，请明天再来」。两份都原样落成 fixture；那份状态里 `streak_days` 是 0，非零的样子没见过，卡上「 · 连续 N 天」只在假数据上看过。**没有真机复验的**：领取成功那一帧（每天都被别的工具先签掉；成功帧按官方客户端与 magpie 的读法取 `data.credit`，读不到就取状态上的 `daily_credit`）、零点后上游滞后多久、只拒签到不拒登录的账号（分辨逻辑只有单测）。第一次真机领取就是它的验证——回答形状有出入，按真实返回改解析并补 fixture。
- Claude Code 的浏览器登录**对着本机真装的 CLI（2.1.337，macOS）走到了拿链接为止**（2026-12-06）：SkillStar 接到 CLI 交给浏览器的环回链接、连上它自己的本机监听并得到应答、取消后 CLI 退出、登录目录收回，`~/.claude` 与用户自己的钥匙串条目没被碰。其余部分由一个照 2.1.337 的举止写的替身 CLI 钉住（截链、两条粘贴、读回、取消、超时、清场），真 CLI 那一条是 `#[ignore]` 的探针，手动跑。**没有做过真实账号的端到端登录**（开发机没有登录 Claude Code 的账号）：浏览器授权之后 CLI 实际存下的 `claudeAiOauth` 有哪些键、从应用的进程里读钥匙串会不会弹系统授权框、`auth status` 兜底有没有用上，都只有 CLI 源码与 magpie 的实现为据。Windows 没验证（接管浏览器的是 `.cmd` 脚本，CLI 在那里存文件不存钥匙串）。刷新要不要跟 CLI 2.1.337 一起换到 `platform.claude.com` 并带上 `scope` 也没有结论（探测时被限流）。
- Antigravity 的重置卡**真机核对到「读到了、一张也没有」**（2026-12-08，macOS）：四个能读额度的真实账号（Ultra、Pro、两个纯免费档）经读取链路读回的汇总里都没有 `bankedResets`，卡片记 `0 张`；待验证的账号照旧停在「验证账号」那一步。**没有真实样本的**：带 `bankedResets` 的回答本身——键名取自官方客户端内嵌的服务端定义（`QuotaSummaryBankedReset`），计数、排序、覆盖范围与到期显示的读法照官方界面消费这份结构的代码，解析、读取链路与界面测试里的条目都是按这两样合成的（桶的部分用真实汇总的夹具）。哪个账号真的有了卡，那一次读取就是它的验证：形状或口径有出入，按真实返回改解析并把那一份落成 fixture。
- 花掉一张重置卡**没有真机验证过**（2026-12-09）：开发时没有真花过一张卡——抓一次真实的「花掉」答复就要花掉用户的一张卡。请求与答复的形状取自官方客户端的静态取证（ZCode 4.2.0 的 `useCodingPlanReset`、Codex rust-v0.175.0 的 `consume_rate_limit_reset_credit`），哪一部分有谁的实证见 [Usage](../usage/README.md#花掉一张重置卡use_reset_card)。域层的编排与两家对答复的判读，由 `cargo test -p ss-accounts` 里注入假上游、喂合成答复的测试钉住；页面这一侧（入口只在该出的地方出、确认前不花、两种卡先选、回绝只报提示、在途锁、托盘交棒、长截图里没有入口）在 [`flows.rs`](../../../gui/nsh/src/pages/accounts/tests/flows.rs) 里。第一次真机花卡就是它的验证：卡上点「N 张」再按「使用」，答复有出入就按真实返回改解析并补 fixture。

- OpenCode **额度读取的两条路都在真机上走过了**（2026-12-12，macOS arm64，官方 CLI 2.5.1）。API key 那一路（本机一枚 service-account key）：读本机凭据库里那一行的形状、`opencode.ai/zen/go/v1/usage` 回 200（三条窗口）、`/api/v2/me` 回 200，余额端点 `/api/billing/status` 与订阅状态 `/api/go/status` 都回 403。OAuth 那一路（账号库里已有一个 OAuth 登录的账号）：带组织头读 Go 回 200、`/api/user` 回 200、余额回 200、订阅状态回 200（档位 `Go`，付到 `2027-01-11T09:53:05Z`）——两路的原样答复落在 [`tests/fixtures/opencode/`](../../../crates/ss-accounts/tests/fixtures/opencode/)。**没有在真实账号上走通的**：设备授权登录与刷新本身（那一个账号进账号库的那两步没有抓答复；要码与换票的形状按官方 CLI 的解析器合成）、补读 `/api/orgs`（账号库里那个账号已带着组织，这一步没被触发）、没有 Go 的 OAuth 账号、团队订阅下订阅状态的数组形状、切号写回与**正在运行的客户端会不会立刻换过来**（官方靠自己的事件总线通知，外部写库不发事件，新起的进程才一定读到）。第一次在界面上登录、或第一次切号，就是它们的验证：答复有出入，按真实返回改解析并把那一份落成 fixture。域层的读两条路都连起来在真机上走过，两个只读探针（只发 GET、不写账号库、不打印 key 与令牌）：`the_real_credential_on_this_machine_reads_its_quota`（`cargo test -p ss-accounts --locked the_real_credential_on_this_machine -- --ignored --nocapture`）从本机那一行读到 key，读回 Go 的三条窗口与 service account 的身份，余额被拒、退避时刻记下；`the_real_accounts_on_this_machine_read_their_tier_and_term`（`cargo test -p ss-accounts --locked the_real_accounts_on_this_machine -- --ignored --nocapture`）读账号库里的 OpenCode 账号，看档位与付到的期限是不是跟着额度一起回来（令牌落在刷新窗口里时它不读、只说明：读到的新令牌没人存回去）。账号已在界面上出过卡（三条窗口与 Zen 余额）；带上徽标与到期日之后的那张卡，还没有在屏幕上看过。
- DeepSeek **真机走过的是「读本机登录、读余额、补身份」**（2026-12-12，macOS arm64，官方客户端 DeepSeek Harness 0.2.2-rc.5 的登录）：只读探针从真实的 `~/.dsh/.credentials.yaml` 读回 64 位令牌，`get_user_summary` 回 200、钱包读回充值 1.66084516 + 赠金 0.015803（与落盘的 fixture 一致），`users/current` 回 200 并补上账号 id、邮箱与名字；两份回答脱敏落在 [`tests/fixtures/deepseek/`](../../../crates/ss-accounts/tests/fixtures/deepseek/)，凭据文件的脱敏副本（只换值、不动排版）也在那里。登录的第一步 `auth_init` 与作废 `auth_cancel` 对着真实平台打过（不带 UA、环回端口 54321，都回 200）。`auth_exchange` 拿假授权码对着真实平台打过：不带 `x-client-platform` 回 HTTP 422（2026-12-12 在界面上登录时撞到的，见 [errors.md](../../errors.md)），带上 `desktop-mac` 回 `biz_code 1 / INVALID_CODE`、进了业务层；两份回答原样落在同一个 fixture 目录。三行金额读数（充值余额 / 赠金余额、累计消费、近 30 天花费与请求数，同日下午加的）的正式代码对着真实平台只读跑过一次（三个 GET：算出的 30 天区间与网页端预设逐秒一致，读数与 fixture 逐位一致），卡面在迁移前的 macOS 测试宿主上用真实形状的数据出图看过（深浅主题、中英文、三个视图与下拉窗）；在跑着的应用里用真实账号看这张卡还没看（要等重建后的应用替掉现在开着的那个）。**没有在真机上走通的**：浏览器里登录并回跳后换到真令牌（请求体的形状按官方客户端的代码写；补上请求头之后还没有真人再登录一次）、切号写回（文本级的改法只在脱敏副本上验过；官方客户端开着时会不会立刻跟上只有它的代码为据——它监视这份文件）、两个账号之间的切换与回滚、两种币种的钱包同时存在、把真实账号加进账号库后那张卡的样子、Windows 与 Linux（那边不接管残留的锁；`os_version` 只报平台名）。第一次在界面上登录、或第一次切号，就是它们的验证：答复有出入，按真实返回改解析并补 fixture。

- 从其它工具导入（CLIProxyAPI、sub2api）**没有真机验证过**（2026-12-20）：开发机两个工具都没装，凭据文件的形状全部读自两边的源码（CPA `v8` 分支 `bdfbde6`、sub2api `main` `fd2cd2e`），夹具是照源码里的结构体合成的、没有见过真实文件（[`tests/fixtures/pools/`](../../../crates/ss-accounts/tests/fixtures/pools/)）。域层的扫描、字段映射、去重与「核验后被拒不落库」由 `cargo test -p ss-accounts` 用临时目录与注入的假上游钉住；页面这一侧（第四个页签、扫描、勾选、逐个导入与收场）在 [`dialogs.rs`](../../../gui/nsh/src/pages/accounts/tests/dialogs.rs) 里。**没验证的**：真实凭据文件有没有源码里没写出来的字段或变体（尤其 CPA 的 Antigravity 新登录按哈希命名、`email` 可能是空的）；导入后的额度读取、续期与切号在真实账号上走得通不走得通；Grok 账号切号被 scope 闸门拒绝时的那句话；sub2api 导出文件在真实后台下载下来的样子（字段以 `backend/internal/handler/admin/account_data.go` 的 `DataPayload` 为据）；两边续期互相顶掉之后，哪一边先报错、报的是哪一句。第一次对着真实的 CPA 目录或 sub2api 导出导入就是它的验证：形状有出入，按真实文件改解析并补 fixture。

## 未覆盖（如实登记）

- 多开实例、只靠 API key 登录的客户端家族（OpenCode 的 API key 是同一家的一种凭据，见 [D-136](../../decisions.md#d-136账号的凭据种类记在账号记录上)）、GitHub Copilot、ChatGPT 登录：本版不做（D-108）。
- DeepSeek 只接 DeepSeek 开放平台的账号（官方客户端 DeepSeek Harness 登录的那一个）。它凭据文件 `refs` 下用户存的 API key 是调模型用的 key，不是登录，不导入、不读额度；企业与组织账号没有样本。
- Antigravity 的重置卡只读展示数量与逐张的到期时刻，不在 SkillStar 里花（[D-135](../../decisions.md#d-135重置卡可以在账号页花掉一张只打官方客户端自己的那一个接口确认之后才发)）：它的领取是官方语言服务自己的 `claimBankedQuotaReset`，要逐张的 `reset_id`，额度汇总里没有这个字段，而且没有真实样本（见上「验证」）。ZCode 与 Antigravity 的卡按类区分，Codex 只有 7d 一种。
- 其余客户端的系统钥匙串写回：不做，见上表与下述口径。
- Qoder CN 的企业专属实例（`<instance>.vpc.qoder.com.cn`）与团队版（`qoder.com.cn`）：不做，只接公网的 `qoder.cn` / `openapi.qoder.com.cn`。
- WorkBuddy 只接国内版（`www.workbuddy.cn`），国际版不接；企业账号没有账号可验。切号写回、解信封与令牌联动自 [D-130](../../decisions.md#d-130workbuddy-的凭据保护信封用客户端自己的主密钥解切号照它的形状写回) 起做了，没在真机上验证的部分见上「验证」。Windows 与 Intel Mac 上读不到客户端的主密钥（程序是另一种指令形状）：那一台上导入报错、对账只剩 uid、切号写明文。
- 签到这一版只接 Qoder CN 与 Workbuddy CN，没有「每天几点签」的设置、按家总开关与桌面通知，也没有 CLI 入口；额度下拉窗里不放签到行（[D-129](../../decisions.md#d-129自动签到按账号显式开启只打上游自己的签到接口)）。
- 从其它工具导入**只进不出**：不把账号库导出成 CPA 的凭据文件或 sub2api 的导入数据；不调 CPA 的管理 API（远端或纯 Docker 部署、auth-dir 不在本机的，把凭据文件下载到一个目录再指过去）；不读 sub2api 的数据库或管理 API。池子里对不上的类型不硬凑，清单见上「从其它工具导入」。被池子那边续期顶掉之后，不去池子里回读新令牌——重新导入。
- 拖拽排序、账号备注/2FA、标签/分组持久化、明文凭据导出：不做。
- **翻译独立于账号工作台**（刻意边界，[D-126](../../decisions.md#d-126翻译大模型只用手填接口与密钥不接账号-oauth)）：设置页「翻译」已为大模型翻译提供独立的端点（`llm_base_url`）、模型 ID 与手动 API Key（落盘至 `secrets/translation/api_key`）配置入口，不与 Accounts 工作台的订阅凭据耦合或互通。

## 每家认证腿与落点

| agent | 登录腿 | 额度来源 | 导入 | 对账判据 |
| --- | --- | --- | --- | --- |
| codex | OpenAI 回环（可粘贴） | `chatgpt.com/backend-api/wham/usage` | 本机 `~/.codex/auth.json` / 粘贴令牌 / 凭据池 | account id，其次指纹 |
| claude-code | 官方 CLI 的回环：跑本机的 `claude auth login --claudeai`，可粘贴 `授权码#state` 或环回地址（见下「Claude Code 的登录」） | `api.anthropic.com/api/oauth/usage` | `~/.claude/.credentials.json` / 凭据池 | 令牌指纹 |
| cursor | 远程轮询 | `cursor.com/api/usage-summary` | `state.vscdb`（本机导入可读明文镜像 `cursor.accessToken`，加密的刷新令牌留在客户端） | 主会话的邮箱或账号 ID，其次为主会话可读令牌的指纹 |
| antigravity | Google 回环（localhost:51121） | Cloud Code `loadCodeAssist` 系 | Keychain（只读优先）/ vscdb / 凭据池 | email，其次指纹 |
| grok | xAI 设备码（退回环 56121） | `cli-chat-proxy.grok.com` 的 `/v1/billing?format=credits` 与 `/v1/settings` | `~/.grok/auth.json` / 凭据池 | user_id，其次 email |
| kiro | 门户 PKCE（Google / GitHub）或 AWS 设备码（Builder ID / IAM Identity Center），见下「Kiro 两条登录腿的契约」 | `q.{region}.amazonaws.com/getUsageLimits` | AWS SSO 缓存 token 文件 | userId / email，其次指纹 |
| zcode | `zcode://` 深链粘贴 | JWT 通道：`zcode.z.ai/api/v1/oauth/profile` + `billing/balance`（Start Plan）；业务通道：上游 `userinfo` / `getCustomerInfo` + `quota/limit`（Coding Plan） | `~/.zcode/v2/credentials.json`（`enc:v1` / `enc:v2` 都读；bigmodel 的业务令牌取关联账号 `oauth:linked_bigmodel` 那条，其次登录腿的），或粘贴单条 `enc:` 密文 | `customerNumber` / `userId` / `id`，其次 JWT `customer_id` / `sub`；显示名优先读取 `customerName` / `displayName` / `username` / `name` |
| devin-desktop | 浏览器 PKCE（`https://app.devin.ai/auth/cli/continue`，回调 `http://127.0.0.1:<port>/callback`，`prompt=select_account`，`cli_pkce_marker=1`；换票 `ExchangeDevinCLIPKCECode`。session token 没有 refresh，401 要重新授权） | `SeatManagementService/GetUserStatus` | CLI `credentials.toml`（没有钥匙再读 `state.vscdb`）/ 粘贴 session token、apiKey 或 `cog_` key / 凭据池 | email，其次指纹；显示名读它的 `name`，没给就邮箱，组织不进名字（见[卡片](#卡片)） |
| workbuddy | 远程轮询：`POST www.workbuddy.cn/v2/plugin/auth/state?platform=workbuddy` 取授权链接，用户在浏览器里确认后每秒轮询 `GET /v2/plugin/auth/token?state=`（还没好是业务码 11217）与 `GET /v2/plugin/login/account?state=`（还没好是 12151），最多 5 分钟；刷新 `POST /v2/plugin/auth/token/refresh`（`X-Refresh-Token`，**会轮换 refresh token**） | `www.workbuddy.cn` 的 `billing/meter/get-user-resource-summary`，见 [Usage](../usage/README.md) | 本机登录文件（客户端开着凭据保护时，用从本机客户端程序里读出的主密钥解信封；读不到主密钥如实报错）/ 粘贴令牌（裸 access token，或登录回答、登录文件那样带 `accessToken` / `refreshToken` 的 JSON；信封同样解，解不开才拒） | uid（access token 是 JWT，`sub` 就是 uid），其次 email |
| qoder-cn | 设备授权页（`qoder.cn/device/selectAccounts`，PKCE S256）+ 远程轮询设备令牌（`openapi.qoder.com.cn/api/v1/deviceToken/poll`，404 = 还没授权）；刷新 `POST …/api/v1/deviceToken/refresh`（400 / 401 = 登录作废） | `openapi.qoder.com.cn` 的 `/sash/api/v2/me/usage` | `~/.qoder-cn/qoder_oauth_creds.json`（只读 `accounts.cn`，条目须过官方校验） / 粘贴令牌（裸设备令牌，或含 `access_token` / `refresh_token` 的 JSON） | userId，其次 email |
| opencode | 设备授权：`POST https://opencode.ai/console/auth/device/code`（`client_id=opencode-cli`、`supports_org_scope=true`）取码，浏览器打开 `verification_uri_complete` 并输 `user_code`，轮询 `POST …/auth/device/token`（`authorization_pending` 接着问，`slow_down` 每轮多等 5 秒，`access_denied` / `expired_token` 等就此失败）；刷新是同一个端点（`grant_type=refresh_token`，400 配 `invalid_grant` = 登录作废） | OpenCode Go 的三条窗口 + Zen 的余额 + 订阅状态里的档位与付到的期限（[Usage](../usage/README.md)）。身份与组织不在登录里读：第一次额度读取去问 `/api/user` 与 `/api/orgs`；档位与到期日也随额度读取回来，每次都问 | 本机 `opencode.db` 的 `credential` 表（`opencode` 各行，一行都没有才回退 `opencode-go`）/ 粘贴：裸字符串是 **API key**，或凭据 JSON（官方表里一行的值、旧版 `auth.json` 里挂在 `opencode` / `opencode-go` 下的那一条）/ 凭据池（只有 API key） | OAuth：`metadata.accountID`（补读的 `/api/user` 的 `id`），其次邮箱；API key：`/api/v2/me` 的 service account id，没有就是官方给 key 派的 `key-<sha256(key) 前 12 位>` |
| deepseek | 浏览器 PKCE：`POST platform.deepseek.com/auth-api/v0/dsh/auth_init` 要授权页（`authorize_url`、`authorize_id`、600 秒），浏览器打开它、登录并授权后回跳 `http://localhost:<port>/oauth/callback?code=…&state=…`，`POST …/dsh/auth_exchange` 换令牌（带 PKCE 校验串与设备身份；请求头必须带 `x-client-platform`，缺了回 422）。令牌不过期、不刷新，没有刷新腿。等待被中止（超时、取消）时 `POST …/dsh/auth_cancel` 作废这次尝试，见下「DeepSeek 的登录与凭据文件」 | 钱包余额 `get_user_summary`，一条 `credits`、没有窗口（[Usage](../usage/README.md)） | 本机 `~/.dsh/.credentials.yaml` 的 `deepseek-account-platform/default` 记录（文件里没有身份，第一次读额度时补）/ 粘贴令牌（裸令牌，或含 `access_token` 的 JSON） | 令牌指纹（文件里不写身份） |

导入列里的「凭据池」指[「从其它工具导入」](#从其它工具导入cli-proxyapi-sub2api)（CLIProxyAPI、sub2api）。

keychain 口径：只有 antigravity 写系统钥匙串（D-114，客户端只认钥匙串）；其余一律不写，读得到就读。Claude Code 的浏览器登录也不写：macOS 上是它官方的 CLI 把登录写进一条按 SkillStar 临时目录命名的条目（`Claude Code-credentials-<8 位十六进制>`），SkillStar 读回之后删掉；用户自己的 `Claude Code-credentials` 条目不读、不写、不删（[D-128](../../decisions.md#d-128claude-code-的浏览器登录借官方-cli不自己讲它的-oauth)）。读侧另有两处要知道：ZCode 官方 4.x 的 `enc:v2:os` 密钥在系统钥匙串里（service `ZCode Credential Encryption`，账号 = credentials.json 绝对路径的 SHA-256），只读、按文件戳缓存、`SKILLSTAR_TOOL_SYNC_HOME` 沙箱内不读，macOS 上第一次读可能弹一次系统授权框（[D-125](../../decisions.md)）；读不到时 `enc:v2:os` 的值如实报错，不当作空会话。WorkBuddy 的登录文件在客户端开了凭据保护时也是加密信封，密钥不在钥匙串里——从用户自己装的客户端程序里读，按程序文件的戳缓存，读不到就如实报错（[D-130](../../decisions.md#d-130workbuddy-的凭据保护信封用客户端自己的主密钥解切号照它的形状写回)）。

签到口径：qoder-cn 与 workbuddy 有每日签到（Qoder CN 是 `openapi.qoder.com.cn` 的 `/sash/api/v1/me/campaigns` 与按活动号的 `claim`，Workbuddy CN 是 `www.workbuddy.cn` 的 `/v2/billing/meter/checkin-activity-status` 与 `daily-checkin`，见上「签到」）；其余各家在 `AgentSpec.check_in` 填 `None`，卡上不出签到行，后台也不问。

### ZCode 令牌被拒后的自愈

ZCode 的令牌没有可走的刷新（没有过期时间），SkillStar 记的又是自己那份拷贝：官方客户端重新登录或换了关联账号的令牌之后，旧记录就被上游拒绝。额度读取被拒时（整次 `AuthRequired`，或只读回 JWT 那一半、`usage.error` 带着话），服务层读一次官方客户端的会话——属于同一个账号（`account_id` 或 email 对得上）且拿着**另一套**令牌，就拿它再读一次：读得回来才落库，上游（zai / bigmodel）跟着客户端的会话走；读不回来保持原样，绝不为了「可能更新」换掉手里这套（[`service.rs`](../../../crates/ss-accounts/src/service.rs) 的 `reread_with_the_clients_zcode_session`，先例是 Grok Build 的 `heal_cursor_tokens_from_local`）。

已被标记 `requires_reauth` 的卡片不参与自动刷新（[`auto_refresh.rs`](../../../gui/nsh/src/pages/accounts/auto_refresh.rs) 的 `isEligibleForAutoRefresh`），所以官方升级前就红了的旧卡片要点一下卡片上的刷新，走这条自愈恢复；之后官方再换令牌，下一次刷新自己跟上。

### Kiro 两条登录腿的契约

两条腿都在 [`oauth/agents/kiro.rs`](../../../crates/ss-accounts/src/oauth/agents/kiro.rs)，添加弹窗里按「Kiro Portal / AWS IdC」切换（选项 `leg` = `portal` / `idc`）。门户腿有三处与别家的环回登录相反，改它之前先读 [errors.md](../../errors.md) 的 Kiro 条目。

- **Kiro Portal（门户 PKCE）只走 Google / GitHub。**授权页是 `https://app.kiro.dev/signin`（PKCE S256、`redirect_from=KiroIDE`）。
  - 回调监听只绑门户会回跳的十个端口之一（`CALLBACK_PORTS`：`3128、4649、6588、8008、9091、49153、50153、51153、52153、53153`），按序取第一个空闲的；全被占就拒绝并点名端口（多半是别处正在登录 Kiro IDE），**不退回 OS 随机端口**。`callbackPort` 选项只接受这十个之一，给别的端口直接拒绝。
  - 授权请求的 `redirect_uri` 只报 origin（`http://localhost:<端口>`），落到哪个路径由门户决定。
  - 换票（`POST prod.us-east-1.auth.desktop.kiro.dev/oauth/token`）的 `redirect_uri` 是浏览器**实际落地的地址**：origin + 回调路径（`/oauth/callback` 或 `/signin/callback`）+ `?login_option=<google|github>`。所以回调从监听到换票一路带着路径（`LoopbackCallback.path`），不是只有查询参数。
  - 门户页上选 **AWS Builder ID / IAM Identity Center** 时回调不带授权码（只带 `issuer_url`、`idc_region`、`login_option`）：这条腿不接续 AWS 流程，报错并提示改选「AWS IdC」。选企业自有身份提供方（`login_option=external_idp`）同理，只能先用 Kiro 官方客户端登录再「从本机导入」。
  - 粘贴兜底请贴**完整回调链接**：只贴授权码时没有路径和 `login_option`，换票地址只能按 `/oauth/callback` 拼，可能被拒。
- **AWS IdC（设备码）覆盖 Builder ID 与 IAM Identity Center。**先 `POST oidc.<region>.amazonaws.com/client/register` 注册 public client（Start URL 留空即 Builder ID 的 `https://view.awsapps.com/start`），`/device_authorization` 取设备码，再**带着注册的 `clientId` / `clientSecret`** 轮询 `/token`；注册信息进 `provider_state`，刷新也要用。
- 浏览器落地的回调不带授权码时（被拒绝，或上面两种登录方式），监听页不给「登录成功」，具体原因由登录流程报出。这条规则对全部环回登录生效（[`loopback.rs`](../../../crates/ss-accounts/src/oauth/loopback.rs) 的 `recv_callback`）。

### WorkBuddy 的登录、凭据保护与切号

登录、刷新与协议事实在 [`oauth/agents/workbuddy.rs`](../../../crates/ss-accounts/src/oauth/agents/workbuddy.rs)；客户端登录文件的读写在 [`switch/workbuddy.rs`](../../../crates/ss-accounts/src/switch/workbuddy.rs)，读主密钥的那一段在 [`workbuddy_build.rs`](../../../crates/ss-accounts/src/switch/workbuddy_build.rs)，信封、写锁与登出标记在 [`workbuddy_store.rs`](../../../crates/ss-accounts/src/switch/workbuddy_store.rs)。取舍见 [D-130](../../decisions.md#d-130workbuddy-的凭据保护信封用客户端自己的主密钥解切号照它的形状写回)。

- **账号从哪进来**（按推荐顺序）：
  1. 「OAuth 授权」：官方给插件用的登录腿。拿到的令牌是**独立的一套会话**，不动 WorkBuddy 客户端自己的登录；点了切换才写进它。没有本地监听、也没有可粘贴的回调，弹窗里是「授权链接 + 在浏览器打开 + 轮询等待」，等用户在浏览器里确认，最多 5 分钟。
  2. 「粘贴令牌」：裸 access token（它是 JWT，`sub` 就是 uid，账号据此落行，与浏览器登录进来的同一个账号在同一行），或登录 / 刷新回答、客户端登录文件那样带 `accessToken` / `refreshToken` 的 JSON。贴客户端整份登录文件也认，信封同样解。
  3. 「从本机导入」：读客户端登录文件 `CodeBuddyExtension/Data/Public/auth/workbuddy-desktop.info` 的 `auth` 与 `account`。开着「凭据保护」时文件里是信封，用本机客户端的主密钥解；读不到主密钥就如实报错并指向浏览器登录。
- **凭据保护照客户端自己的方案解**：客户端开了保护后，文件里的 `accessToken` / `refreshToken` / 昵称 / 手机号 / 部门都是 `{"$wbEncrypted":1,"envelope":"…"}`（AES-256-GCM）。主密钥不在任何配置或钥匙串里——它是客户端程序里一段密钥包，启动时由一段固定的解码循环现场解出。SkillStar 按指令的形状在用户自己装的程序里找到那段循环，照它自己的寄存器与立即数解同一份密钥包：不写死常量，仓库里不出现任何版本的真实密钥。目前只认得出 arm64 的 macOS 程序；换平台、换架构或换了混淆方式就读不到，这时不猜、不硬解——导入如实报错，对账只拿文件里明文写的 uid 给「当前」做记号。
- **切号照客户端的形状写回**：登录文件是 `{auth, account, accounts, allAccounts}`。令牌来自账号记录；`account` 是当前账号的资料，`accounts` 是其中开了插件的，`allAccounts` 是全部，都来自读额度时顺手带回来的那一份（客户端自己登录后向 `/v2/plugin/accounts` 取的也是它；只在还没有能用的资料时才问一次，存进 `provider_state.clientProfile`）。没有能用的资料就拒绝并说先刷新额度，文件一个字节不动。写入走它的目录写锁（等 2 秒）、原子写入 `0600`、写完读回核对；换了登录撤掉它的 `.logged-out`；写不上或核对不上，把原文件与标记一起放回去。受保护字段能封就封——读得到主密钥、并且这份文件现在就是它封的（或还没有文件）就写信封，否则写明文，客户端读到明文会自己封好。
- **令牌各用各的，共用的一套才联动**：access token 28 天、refresh token 约 30 天（真实返回的 `expiresIn` / `refreshExpiresIn`），刷新会换出一把新的 refresh token，旧的作废。从客户端导入、或切换之后，SkillStar 与客户端拿着同一套会话；各自登录的则是两套。规则只有两条：记录自己的令牌能用时就只用自己的，不去动客户端的会话；SkillStar 刷新之后，客户端文件里若正是被换掉的那把，就把新令牌交还给它（挂在注册表的刷新上）。记录自己的刷新被拒时，客户端若在服务同一个账号，就拿它文件里的那一套顶上（能用就直接用，要刷新就刷它那一把），顶得上不算登录失效。交还不上只记日志——客户端下一次刷新会被拒、要重新登录。
- **额度**：几池积分各一个窗口，时间怎么配见 [Usage](../usage/README.md)。池名是上游按请求语言给的，SkillStar 不带 `Accept-Language`，拿到的是默认的中文池名（实测带 `Accept-Language: en` 会换成英文）。

### Claude Code 的登录：借官方 CLI，不讲它的 OAuth

取舍见 [D-128](../../decisions.md#d-128claude-code-的浏览器登录借官方-cli不自己讲它的-oauth)。登录腿在 [`oauth/agents/claude_code_login.rs`](../../../crates/ss-accounts/src/oauth/agents/claude_code_login.rs)（怎么找 CLI、给它什么环境在同目录的 `claude_code_cli.rs`，链接与粘贴怎么读在 `claude_code_paste.rs`），读回在 [`switch/claude_code_store.rs`](../../../crates/ss-accounts/src/switch/claude_code_store.rs)。下面的事实读自 Claude Code 2.1.337 的 CLI，改这块之前先对着当时的 CLI 再核一遍。

- **怎么跑**：找 `claude`（`SKILLSTAR_CLAUDE_CLI` 指定了可执行文件就用它，否则在桌面应用看得到的 PATH 上找），在系统临时目录下新建一个只属于这次登录的配置目录（`skillstar-claude-login-<随机>`，仅本人可读写执行），以 `CLAUDE_CONFIG_DIR=<该目录>` 跑 `claude auth login --claudeai`，标准输入输出都接着管道（CLI 不要求终端）。找不到 `claude`，或它太旧不认识 `--claudeai`，报错并指向「本地导入」或「Token / JSON」。
- **环境隔离**：子进程的环境里剥掉会把登录指向别处的变量——`CLAUDE_CONFIG_DIR` / `CLAUDE_SECURESTORAGE_CONFIG_DIR`（用户自己的配置目录与钥匙串条目）、`CLAUDECODE` / `CLAUDE_CODE_ENTRYPOINT`、`BROWSER`、`ANTHROPIC_BASE_URL` 与两把 `ANTHROPIC_*` 令牌、`CLAUDE_CODE_OAUTH_*`、自定义 OAuth 端点与客户端、staging / local 开关。用户自己的 `~/.claude` 与 `Claude Code-credentials` 条目不读、不写、不删。
- **拿链接**：CLI 会把授权链接交给它的「浏览器」。SkillStar 把 `BROWSER` 指成自己写进登录目录的一个小脚本，它只把链接记下来，不开任何东西。这条链接回到 CLI 自己起的本机监听（`redirect_uri=http://localhost:<端口>/callback`），是弹窗里打开的那条。CLI 在标准输出上另印一条手工登录的链接（落到 `platform.claude.com/oauth/code/callback`，不回本机），只在浏览器程序没被叫到时（印出链接 3 秒后）才退而用它。30 秒拿不到链接就停掉 CLI。
- **两条粘贴**（浏览器没能自己回到本机时）：
  1. 授权页最后显示的代码，形如 `<授权码>#<state>`：原样写进 CLI 的标准输入，就像有人坐在它的提示符前，由 CLI 自己换票；
  2. 浏览器落地后的地址 `http://localhost:<端口>/callback?code=…&state=…`：替浏览器把它发给 CLI 的监听。

  两条都先核对是不是这次登录的（`state` 相同，环回地址还要端口相同），不是就当场拒绝、登录继续等着。CLI 对 `state` 对不上的回调会整次作废，所以来路不明的粘贴不能递进去。4 到 10 位的纯数字验证码不收：那是另一种登录用的，CLI 也拒。
- **读回**：CLI 以 0 退出后读它存下的登录，与「从本机导入」同一份解析（`claudeAiOauth` 段）。macOS 上 CLI 把登录存在钥匙串：service 是 `Claude Code-credentials-<目录路径 SHA-256 的前 8 位十六进制>`，账号是 `$USER`（名字不合它的规矩就用 `claude-code-user`）；SkillStar 把 `$USER` 直接告诉子进程，条目一定找得回来。别的平台是目录里的 `.credentials.json`。邮箱与套餐读 CLI 写在目录里的 `.claude.json`（`oauthAccount.emailAddress`），没有就问一次 `claude auth status --json`。
- **清场**：登录结束（成功、失败、取消、超时都一样）先删掉这次登录的钥匙串条目，再删整个登录目录，所以账号库里那份是唯一的一份。取消与超时会先停掉 CLI、等一秒再清：它可能刚好起了一次钥匙串写入，等写入落地才删得掉。
- **身份与去重**：身份是邮箱，与「从本机导入」进来的同一个账号落在同一行。刷新仍是 SkillStar 自己的请求（`console.anthropic.com/v1/oauth/token`），没跟着 CLI 2.1.337 的端点走，见下「验证」。

### OpenCode：一个 agent，两种凭据

官方客户端（`@opencode/cli` 2.5.1）把凭据存在数据目录下 `opencode.db` 的 `credential` 表里，一个 integration（`opencode`）挂两种认证方式：设备授权的浏览器登录，与「API key (service account)」。SkillStar 把它接成**一个 agent（`opencode`）加一格凭据种类**，不拆成两个 agent：同一个客户端、同一张表、同一行「当前」，拆开对账对不上（[D-136](../../decisions.md#d-136账号的凭据种类记在账号记录上)）。

| 种类 | 怎么来 | 官方那一行的值 | 过期与失效 |
| --- | --- | --- | --- |
| `oauth` | 设备授权（见上表） | `{type:"oauth", methodID:"device", access, refresh, expires(毫秒), metadata:{server, accountID, email, orgID, orgName}}`，行的 label 是组织名 | 临近过期刷新同一个令牌端点；400 配 `invalid_grant` 是登录作废 |
| `api-key` | 粘贴：裸字符串，或凭据 JSON（`type` 为 `key`；旧版 `auth.json` 的 `api`，与令牌就是 key 本身的 `wellknown`） | `{type:"key", key}`，label `default` | 不过期、不刷新；上游拒了是 `AuthRequired`，只能重新粘贴 |

- **读本机**：「当前」是 `opencode` 这一行里 `active` 的那一行，官方的排序是 `active DESC, time_created DESC, id DESC`。旧版本把 Go 的登录记在另一个 integration（`opencode-go`）下，当前客户端只在它已经有凭据时才认它：这一族**只读不写**——`opencode` 一行都没有时才退回去读它，切号永远写 `opencode`，也不去动它。既不是登录也不是 key 的行（环境变量接的 external 连接）不导入。
- **行里没有账号是谁**：API key 那一行不带身份，由第一次额度读取去问 `/api/v2/me`；刚粘贴进来的 API key 账号在读到 service account 之前标题是空的。
- **不替官方客户端建库、不建表**：库不在就是没登录过，导入报「先在官方客户端里登录一次」，切号拒绝。
- **粘贴进来的凭据只在本机核验**：`add_from_token` 拿它读一次额度，读不通就拒绝落库（口径同上「粘贴令牌」）；核验用的只有上面的只读端点。

### DeepSeek 的登录与凭据文件

登录腿在 [`oauth/agents/deepseek.rs`](../../../crates/ss-accounts/src/oauth/agents/deepseek.rs)，请求头与平台信封在 [`oauth/agents/deepseek_envelope.rs`](../../../crates/ss-accounts/src/oauth/agents/deepseek_envelope.rs)（额度读取共用）；凭据文件的读、改、核对在 [`switch/deepseek_store.rs`](../../../crates/ss-accounts/src/switch/deepseek_store.rs)，写锁与落盘在 [`switch/deepseek_lock.rs`](../../../crates/ss-accounts/src/switch/deepseek_lock.rs)，接成切号入口的是 [`switch/deepseek.rs`](../../../crates/ss-accounts/src/switch/deepseek.rs)。下面的事实读自官方客户端 DeepSeek Harness 0.2.2-rc.5（2026-12-12），改这块之前先对着当时的客户端再核一遍。

- **账号是 DeepSeek 开放平台的**（`platform.deepseek.com`）：侧栏叫 DeepSeek，agent id 是 `deepseek`，与技能页的 DeepSeek Harness（同 id）是同一家客户端的两面。令牌放在 `x-dsh-auth-token` 请求头里（不是 Bearer），不过期、不刷新——没有刷新腿，令牌空了只能重新登录。
- **账号从哪进来**：「OAuth 授权」走浏览器登录；「粘贴令牌」收裸令牌或含 `access_token` 的 JSON；「从本机导入」读官方客户端凭据文件里的那一条记录，文件里没有身份，这一行一开始没有名字与邮箱，第一次读额度时补。
- **登录**：`auth_init` → 浏览器 → 环回 → `auth_exchange`。PKCE S256、随机 `state`，回跳路径固定 `/oauth/callback`、端口由系统给（实测平台认任意环回端口）。平台给的授权页地址必须落在 `https://platform.deepseek.com/dsh/authorize` 上，别的地址不交给浏览器。平台的期限（600 秒）只能把这里的等待缩短。`auth_cancel` 只在等待被中止时发（超时、取消、监听出错）；回调到了之后的失败不作废——授权码已经交出去了。官方客户端另带五个 `x-client-*` 头，登录的三次调用只带其中一个：`x-client-platform`，它在 `auth_exchange` 上是必填（缺了回 HTTP 422，取值只认 `web` / `desktop-win` / `desktop-mac`），macOS 报 `desktop-mac`、Windows 报 `desktop-win`、别的系统报 `web`。其余四个不带——不报官方客户端的版本号。参数校验的 422 不是信封，报错里带上它点名的字段（`HTTP 422: header.x-client-platform`）。授权页的语言写死 `zh_CN`。
- **身份**：换票答复顺带给的 `user` 优先，没有就用刚换到的令牌读一次 `users/current`；都读不到照样收下登录，名字与邮箱等下一次读额度时补。
- **设备身份**：`auth_exchange` 带 `device_id`、`device_model`（`darwin-arm64` / `win32-x64`）与 `os_version`（`darwin 25.2.0`，Windows 上只有平台名）。官方客户端的设备号记在凭据文件里、每次登录沿用；SkillStar 不读也不写那一条，每次登录新生成一个 UUID。
- **凭据文件**（`~/.dsh/.credentials.yaml`，`DSH_HOME` 可覆盖，各平台都在主目录下）：`version: 1` + `records:` + `refs:`。DeepSeek 的登录只是 `records` 下的 `deepseek-account-platform/default`（`kind: grant`，`payload: {version: 1, token, issuer: https://platform.deepseek.com}`）；同一个文件里还有设备号、浏览器会话与用户存的 API key。读的一侧只认那一条；写的一侧只动那一条——文本级的改法、写前核对与官方客户端自己的写锁，见 [errors.md](../../errors.md)。
- **对账**靠令牌指纹，因为这份文件不写身份：「当前」是文件里的令牌与哪张卡的令牌指纹相同。
- **切号后不用重启**：官方客户端监视这份文件、防抖后重读，所以不登记要重启的桌面客户端。

## 新增受管 Agent 统一配方（Recipe）

新增一个支持账号管理的 Agent（设注册 ID 为 `<id>`，Rust 模块蛇形命名为 `<snake>`）时，按下面清单改造。前端工作台、图标着色、空态与添加弹窗均由后端 `Accounts.agents()` 下发的能力元数据自动装配，**不要在 UI 或 Facade 层新增按 `<id>` 命名的分支或品牌图标表**。

### 一、下次新增改哪些文件（按执行顺序）

| 顺序 | 文件路径 | 目标符号 / 产物 | 具体改动 |
| --- | --- | --- | --- |
| 1 | [`crates/ss-skills/src/agents/builtin.rs`](../../../crates/ss-skills/src/agents/builtin.rs) | `BUILTIN_AGENT_DEFS` | 若该客户端也支持技能同步，按 [`agents/README.md`](../agents/README.md) 注册对应 profile；仅管理账号的客户端不注册技能目标 |
| 2 | `gui/nsh/assets/agents/<id>.svg` | 品牌 SVG 文件 | 放入紧凑居中的矢量图标（规范见下「图标规范」） |
| 3 | [`gui/nsh/src/agent_icons.rs`](../../../gui/nsh/src/agent_icons.rs) | `agent_icon_svg` / `normalize_agent_icon_id` | 在 `agent_icon_svg` 的 `match` 增加 `"<id>" => include_bytes!("../assets/agents/<id>.svg")`；仅当 SVG 文件名与技能 profile ID 不同时才在 `normalize_agent_icon_id` 增加别名映射（如 `"claude-code"` 共用 `"claude"`） |
| 4 | [`crates/ss-accounts/src/lib.rs`](../../../crates/ss-accounts/src/lib.rs) | `pub enum Agent` / `Agent::supported()` | 新增枚举变体（如 `MyAgent`），并在 `Agent::supported()` 返回切片中的目标位置插入 `Self::MyAgent`（该切片是侧栏与额度下拉窗的默认顺序，也是 `reconcile` 的遍历顺序；用户拖过之后新 Agent 接在已保存顺序的末尾） |
| 5 | `crates/ss-accounts/src/oauth/agents/<snake>.rs` + [`mod.rs`](../../../crates/ss-accounts/src/oauth/agents/mod.rs) | `start` / `refresh`（或复用 `immediate_auth_required`） | 新建登录与令牌刷新模块，并在 `oauth/agents/mod.rs` 声明 `pub(crate) mod <snake>;` |
| 6 | `crates/ss-accounts/src/usage/fetch/<snake>.rs` + [`mod.rs`](../../../crates/ss-accounts/src/usage/fetch/mod.rs) | `pub fn fetch(creds: &Credentials) -> UsageResult<UsageOutcome>` | 新建额度抓取与纯函数解析模块（响应复杂时拆 `<snake>_parse.rs`），并在 `usage/fetch/mod.rs` 声明 `pub mod <snake>;` |
| 7 | [`crates/ss-accounts/src/switch/paths.rs`](../../../crates/ss-accounts/src/switch/paths.rs) + `crates/ss-accounts/src/switch/<snake>.rs` + [`mod.rs`](../../../crates/ss-accounts/src/switch/mod.rs) | 路径函数 + `credential_path` / `write` / `read` / `snapshot` / `live_identity` | 在 `paths.rs` 新增基于 `&PathRoots` 的路径解析；新建 `<snake>.rs` 与 `<snake>_tests.rs` 实现本机读取、切号写回与回滚，并在 `switch/mod.rs` 声明 `pub mod <snake>;`。该客户端若有自己的环境变量覆盖，同时在 [`test_support.rs`](../../../crates/ss-accounts/src/test_support.rs) 的 `Sandbox::new()` 把它们登记成 `None`，并把新路径函数加进 `the_sandbox_root_wins_on_every_platform` |
| 8 | [`crates/ss-accounts/src/agents.rs`](../../../crates/ss-accounts/src/agents.rs) | `spec(agent: Agent) -> AgentSpec` / `SUPPORTED_IDS` | 在 `match agent` 的编译器穷尽分支补齐 `AgentSpec`，并同步更新同文件 `#[cfg(test)] pub(crate) const SUPPORTED_IDS` 长度与数组项。切号那几个函数之外还填 `identity_without_tokens`（读不出客户端令牌时它还剩哪一点身份；没有就给 `switch::no_identity_without_tokens`）。这家切不了号（客户端的登录不由 SkillStar 写）时把 `SwitchDispatch.supported` 记 `false`，并把 `every_agent_can_be_switched` 改成点名它的清单：账号行的 `supportsSwitch`、界面的四处切换入口与 `activate` 的提前拒绝都从这一位派生，别在页面里按客户端 id 加分支。这家同时收 OAuth 登录与 API key 时把 `AgentSpec.api_key` 记 `true`，并把 `opencode_is_the_one_agent_with_an_api_key_leg` 改成点名它的清单（`supportsApiKey` 随之到界面，见下「二」的凭据种类） |
| 9 | 文档速查表 | 本页两表 + [`usage/README.md`](../usage/README.md) | 在本文件「切号写回」「每家认证腿与落点」及 [`usage/README.md`](../usage/README.md)「每家端点与解析」各补一行协议事实 |

### 二、常规接入复用层

- **域编排与存储层**：[`crates/ss-accounts/src/service.rs`](../../../crates/ss-accounts/src/service.rs)、[`reconcile.rs`](../../../crates/ss-accounts/src/reconcile.rs)、`store/`、`record.rs`、[`oauth/mod.rs`](../../../crates/ss-accounts/src/oauth/mod.rs)、[`usage/mod.rs`](../../../crates/ss-accounts/src/usage/mod.rs)、[`token_import.rs`](../../../crates/ss-accounts/src/token_import.rs) 全部通过 `Agent::supported()` 与 `agents::spec(agent)` 动态派发。
  - *仅在三种特殊协议下才需扩展共用原语*：① 客户端粘贴格式不是裸 token 也不是 JSON、而是类似 `go-keyring-base64:` 的专有外层封装时，在 `token_import.rs` 扩展解码入口；② 单次切号需跨多种全新存储介质做原子回滚时，在 `switch/mod.rs` 的 `ClientSnapshot` 增加枚举变体（单文件 JSON 用 `ClientSnapshot::File`，多文件用 `ClientSnapshot::Files`，VS Code 系数据库用 `ClientSnapshot::Items`；文件和库要一起回滚时单独加变体，Devin 的 `ClientSnapshot::Devin` 就是这一例）；③ 客户端自带一条登录命令、它的协议不值得复刻时，登录腿跑那条命令并把结果读回来，粘贴交给它处理——照 Claude Code 的做法（[`claude_code_login.rs`](../../../crates/ss-accounts/src/oauth/agents/claude_code_login.rs)），粘贴走会话注册表的原文门 `PendingLogin::pair_text`，别在页面里按客户端 id 加分支。
- **账号页数据装载**：[`gui/nsh/src/pages/accounts/real_data.rs`](../../../gui/nsh/src/pages/accounts/real_data.rs) 自动透传展示名、登录能力（含收不收 API key）、本地来源。
- **前端账号页与文案**：[`gui/nsh/src/pages/accounts/`](../../../gui/nsh/src/pages/accounts/view.rs) 默认复用通用组件；特殊登录方式以能力字段控制，勿在页面添加客户端 id 分支。
- **凭据种类**：[`credential.rs`](../../../crates/ss-accounts/src/credential.rs) 的 `CredentialKind` 是账号记录上的一格，随 `Account` → `IndexEntry` → `AccountView` 与导入、额度读取、切号写回的入参一起走（`Credentials` / `ImportedToken` / `LocalCredential` / `SwitchRequest`）。新 agent 的凭据只有一种时什么都不用做（缺省是 `oauth`）；又多一种凭据先问它能不能归进这两类里的一类，归不进再扩这个枚举（两个拼写是账号库、桥与界面共用的契约，钉在 `credential.rs` 的测试里）。
- **品牌底纹**：额度卡的氛围每家一份，注册表里多一家就要多一份——[`gui/nsh/assets/usage_backdrops/`](../../../gui/nsh/assets/usage_backdrops/) 放设计稿 `<键>.svg`（480×240：底色渐变、径向光、从左到右渐显的遮罩、半调点阵，点阵裁进这一家的标识）和预渲染的 `<键>.jpg`（720×360，即 1.5 倍；Chrome 无头 `--force-device-scale-factor=1.5` 截图后按质量 95、4:2:0 编码，与现有各份同一参数），在 [usage_backdrop.rs](../../../gui/nsh/src/pages/accounts/usage_backdrop.rs) 的 `backdrop_bytes`、`brand_card_bg` 与 `brand_mark_key` 各加一项。漏了的那家落到兜底底纹，不报错，所以别漏。

### 三、各改动点实现契约与可复用基建

#### 1. 图标来源与浅深主题规范（`assets/agents/<id>.svg` + `agent_icons.rs`）

- **素材与 `viewBox`**：从官方或开源社区图标库（如 Simple Icons / 厂商仓库）取 SVG，精简冗余元数据并居中到紧凑正方形 `viewBox`。
- **单色与彩色着色规则**：
  - 单色剪影图标统一将浅色主题下需跟随前景色反转的 `fill` / `stroke` 写成 `#e8eef8`（与 `agent_icons.rs` 的 `DARK_MONO_INK` 精确匹配）；浅色主题（`paper`）下 `agent_icon_data_uri` 会自动将 `#e8eef8` 替换为 `#18181b`（`PAPER_MONO_INK`）。
  - 品牌多色图标保留原色即可，但必须同时在深色（`current`）与浅色（`paper`）侧栏的 `panel_active` 选中底色下清晰可辨。
- **统一渲染**：侧栏与空态引导统一复用 [`src/chrome/agent_rail.rs`](../../../gui/nsh/src/chrome/agent_rail.rs) 的 `<AgentIcon id={...} />`，禁止在 `pages/accounts/` 自建 Canvas `Path2D` 图标表。

#### 2. OAuth 登录与刷新模块（`crates/ss-accounts/src/oauth/agents/<snake>.rs`）

模块需对 `crate::oauth::agents` 暴露两个入口（`ProviderState` 如 Kiro 需要传额外注册状态时 `refresh` 可直接收第 2 个 `Option<&Value>` 参数，否则用 `agents.rs` 闭包忽略）：

```rust
pub(crate) fn start(login_id: &str, opts: &StartOptions) -> OAuthResult<Started>
pub(crate) fn refresh(tokens: &TokenSet) -> OAuthResult<TokenSet> // 或带 Option<&serde_json::Value>
```

按客户端支持的登录方式选择对应复用基建：

| 登录形态 | `AgentSpec.oauth.supported` | 复用基建与参考实现 |
| --- | --- | --- |
| `LoginFlow::LocalCallback` | `true` | `oauth::loopback`、`oauth::pkce`、`oauth::agents::code_from_query`；参考 [`codex.rs`](../../../crates/ss-accounts/src/oauth/agents/codex.rs)。Devin 见 [`devin.rs`](../../../crates/ss-accounts/src/oauth/agents/devin.rs)：回调固定 `http://127.0.0.1:<port>/callback`，不用 loopback 默认的 localhost。客户端自带登录命令时监听与换票都交给它，SkillStar 只接链接、递粘贴、读结果：参考 [`claude_code_login.rs`](../../../crates/ss-accounts/src/oauth/agents/claude_code_login.rs)（[D-128](../../decisions.md#d-128claude-code-的浏览器登录借官方-cli不自己讲它的-oauth)）。平台先发授权页地址、浏览器再回跳环回，换到的令牌不过期、没有刷新腿的：参考 [`deepseek.rs`](../../../crates/ss-accounts/src/oauth/agents/deepseek.rs)——等待被中止（超时、取消）时作废平台上的这次尝试，回调到了之后的失败不作废 |
| `LoginFlow::RemotePoll` | `true` | 轮询 / 设备码流程；参考 [`cursor.rs`](../../../crates/ss-accounts/src/oauth/agents/cursor.rs)、`grok.rs`、`kiro.rs`、[`qoder_cn.rs`](../../../crates/ss-accounts/src/oauth/agents/qoder_cn.rs)（设备授权页 + 轮询换设备令牌，404 = 还没授权）、[`workbuddy.rs`](../../../crates/ss-accounts/src/oauth/agents/workbuddy.rs)（没有设备码：向服务端要 `state` 与授权链接，浏览器确认后轮询换票，「还没好」是专门的业务码） |
| `LoginFlow::SchemePaste` | `true` | 自定义协议深链解析；参考 `zcode.rs`（粘贴经会话注册表的原文门 `PendingLogin::pair_text`） |
| `LoginFlow::Immediate` | `false` | 直接调用 `oauth::agents::immediate_auth_required(login_id, OAuthError::AuthRequired(...))`。目前没有一家走这条 |

#### 3. Usage 额度模块（`crates/ss-accounts/src/usage/fetch/<snake>.rs`）

- 暴露唯一入口：`pub fn fetch(creds: &Credentials) -> UsageResult<UsageOutcome>`。
- 除「刷新会作废桌面 IDE 授权」等特殊情况外（见 `antigravity.rs`），读取前先调用 `super::tokens_for_read("<id>", creds)?` 自动在临近过期时走 `oauth::refresh`。
- 所有 HTTP 请求必须通过 [`usage/fetch/mod.rs`](../../../crates/ss-accounts/src/usage/fetch/mod.rs) 的 `super::http_get` 或 `super::http_post_json`（底层调用 `ss_core::infra::http_client::probe_http_client`，强制遵守用户代理配置与 20s 超时）；非 2xx 状态码统一经 `super::classify_status` 映射（401 → `AuthRequired`，429/5xx → `Transient`，其余 → `Unreadable`）。
- 上游把业务码放进 2xx 的**正文**时，光看状态码不够：照 [`usage/fetch/deepseek.rs`](../../../crates/ss-accounts/src/usage/fetch/deepseek.rs) 的做法，信封由 [`deepseek_envelope.rs`](../../../crates/ss-accounts/src/oauth/agents/deepseek_envelope.rs) 读（`decode` / `data_of`，「这次请求带没带令牌」是它的一个参数），额度读取经 `super::provider_error` 落到同样三态——同一个信封不在两处各读一遍。
- 没有「上限」的额度不造窗口，也不算百分比：只是一个数的（点数、按需上限）给一条 `credits`，币种写进标签；上游记的是钱包与花费的（DeepSeek）给 `money_readings` 几行金额读数，口径见 [Usage](../usage/README.md#模型不变量)。读不到的行不出，不写成 0（钱包花光了才是 0）。
- 窗口不变量：`UsageWindow.remaining_percent` 必须填写**剩余百分比**（`0..=100`）；`five_hour` / `week` 等键名规范见 [`usage/README.md`](../usage/README.md)。

#### 4. Switch 切号与本机读取（`crates/ss-accounts/src/switch/paths.rs` + `switch/<snake>.rs`）

- **路径解析（`switch/paths.rs`）**：路径函数只能基于注入的 `&PathRoots` 计算，且 `roots.sandbox_home`（由 `SKILLSTAR_TOOL_SYNC_HOME` 控制）必须永远优先于用户目录环境变量与真实 `$HOME`。若客户端自身支持专属环境变量（如 `CODEX_HOME`、`CLAUDE_CONFIG_DIR`、`GROK_HOME`），在 `PathRoots` 中增加对应字段并在 `PathRoots::from_env()` 读取。变量不止一个、且有先后时，按客户端自己的顺序解析成一个字段（参考 `paths.rs` 的 `qoder_cn_config_dir_from_env`），解析写成吃参数的纯函数，不碰环境就能测。
- **五个必需函数（对应 `SwitchDispatch`）**：
  ```rust
  pub fn credential_path(roots: &PathRoots) -> PathBuf
  pub fn write(roots: &PathRoots, request: &SwitchRequest<'_>) -> AccountResult<SwitchOutcome>
  pub fn read(roots: &PathRoots) -> AccountResult<Option<LocalCredential>>
  pub fn snapshot(roots: &PathRoots) -> AccountResult<ClientSnapshot>
  pub fn live_identity(identity: &Identity) -> Option<String>
  ```
- **三套可直接复用的写回/快照原语**：
  1. **单 JSON 文件**：复用 `switch::mod` 的 `read_json_file`、`write_restricted`（原子写入 + `0600` 权限）、`snapshot_file`（生成 `ClientSnapshot::File`），写时只更新凭据字段并保留客户端其它键；参考 `codex.rs`、[`claude_code.rs`](../../../crates/ss-accounts/src/switch/claude_code.rs)。
  2. **多文件客户端**：快照按写入顺序记录多个 `(PathBuf, Option<Vec<u8>>)` 到 `ClientSnapshot::Files`，由 `switch::restore` 自动逆序放回；参考 [`kiro.rs`](../../../crates/ss-accounts/src/switch/kiro.rs)、[`zcode.rs`](../../../crates/ss-accounts/src/switch/zcode.rs)。
  3. **VS Code / Electron 系 `state.vscdb`（`ItemTable`）**：
     - 路径复用 `switch/paths.rs` 的 `ide_user_data_dir(roots, "<AppDir>")` 定位 `User/globalStorage/state.vscdb`。
     - 数据库操作复用 [`switch/vscdb.rs`](../../../crates/ss-accounts/src/switch/vscdb.rs) 的 `open_existing`、`read_value`、`read_values`、`apply_rows`、`write_rows`（快照使用 `ClientSnapshot::Items`，`switch::restore` 自动通过 `vscdb::restore_items` 回滚）；参考 `cursor.rs`、[`devin.rs`](../../../crates/ss-accounts/src/switch/devin.rs)。
- **只读、不写回也是落得地的形态**：客户端的凭据存储 SkillStar 不写、或写不出它认的形状时，`write` 一律拒绝并说明去哪里登录，`snapshot` 给空的 `ClientSnapshot::Files`，`read` 读得到明文就导入、读不到如实报错。目前没有这样的 agent（WorkBuddy 自 [D-130](../../decisions.md#d-130workbuddy-的凭据保护信封用客户端自己的主密钥解切号照它的形状写回) 起能切）。同时在注册表把 `SwitchDispatch.supported` 记 `false`：**域里一律拒绝的动作，界面上就不能留一个可点的入口**——账号行带 `supportsSwitch: false`，卡片的切换键、右键菜单、下拉窗的备选行与主卡胶囊都读这一位；`activate` 经 `switch::check_switchable` 在刷新任何令牌之前就拒绝（拒绝的话还是 `write` 那一句，不在别处再写一份）。
- **登录文件是加密信封、又要照客户端的形状写回**：参考 [`workbuddy.rs`](../../../crates/ss-accounts/src/switch/workbuddy.rs) 与它旁边的 [`workbuddy_build.rs`](../../../crates/ss-accounts/src/switch/workbuddy_build.rs) / [`workbuddy_store.rs`](../../../crates/ss-accounts/src/switch/workbuddy_store.rs)。密钥从用户自己装的客户端程序里按指令形状读（不写死常量，仓库里不放任何版本的真实密钥）；信封的实现用**对方实现的真实输出**做已知答案向量，连认证标签一起比；写回跟着客户端的规矩走（它的写锁、它的登出标记、它现在的文件封不封），读不到密钥就退回明文；两边可能共用一套会话、而刷新又会轮换时，令牌各用各的，只在共用的一套上联动（刷新后交还、被拒后顶替）。
- **凭据文件是别的程序也在写的 YAML，里面还有不属于这一条登录的记录**：参考 [`deepseek.rs`](../../../crates/ss-accounts/src/switch/deepseek.rs) 与它旁边的 [`deepseek_store.rs`](../../../crates/ss-accounts/src/switch/deepseek_store.rs) / [`deepseek_lock.rs`](../../../crates/ss-accounts/src/switch/deepseek_lock.rs)。不走「解析—改—重新序列化」：那会把客户端自己的格式与别的记录挪位置。只做文本级的改动——认得出客户端写出来的排版才动，只重写这一条记录所在的行；写之前用解析器把改前、改后各读一遍，核对「除了那一条记录，别处一件没变」，核对不上就不写；认不出就拒绝，文件不动。写锁照客户端自己的约定（它也在写这份文件），落盘是同目录临时文件改名、一创建就是 `0600`。

#### 5. 单表接线（`crates/ss-accounts/src/agents.rs`）

在 `spec(agent: Agent) -> AgentSpec` 新增分支，填写：
- `id`、`display_name`、`local_source`（添加到弹窗「本地导入」Tab 展示的客户端凭据位置说明）。
- `oauth`（`supported`、`refresh_skew_seconds`、`start`、`refresh`）、`usage`、`switch` 三个子域分派器。
- `check_in`（可选）：这家有每日签到时填 `Some(CheckInDispatch { status, claim })`，没有就填 `None`（见下「签到模块」）。
- `reset_card`（可选）：这家能在 SkillStar 里花掉一张重置卡时填 `Some(ResetCardDispatch { spend })`，没有就填 `None`（见下「花卡模块」）。
- `provider_account_id`：粘贴令牌导入时从 token 提取上游账号 ID；不需要的可填模块私有函数 `no_account_id`，需要解 JWT 的可复用 [`identity.rs`](../../../crates/ss-accounts/src/identity.rs) 的 `jwt_subject_tail` / `jwt_nested_claim`。
- 同步将新 `<id>` 加入 `#[cfg(test)] pub(crate) const SUPPORTED_IDS`。

#### 6. GUI 自动装配与设计骨架（无需改前端代码）

接入后端表后，账号页按智能体名册的能力字段呈现与现有 Agent 一致的外观与交互：
1. **左侧品牌导航行**（[`rail.rs`](../../../gui/nsh/src/pages/accounts/rail.rs)）：`AccountsProviderMenu` 渲染 `<AgentIcon>` + `displayName` + 实时账号计数，选中行随主题使用[侧栏配色](../frontend/README.md#色彩系统与排版)。
2. **页面工具栏**提供搜索、视图切换、筛选与排序，使用[工作区间距](../frontend/README.md#间距)。[工具栏布局](../../../gui/nsh/src/pages/accounts/view.rs)
3. **三态数据视图**（[`content.rs`](../../../gui/nsh/src/pages/accounts/content.rs) + [`logic.rs`](../../../gui/nsh/src/pages/accounts/logic.rs)）：网格卡片（`AccountGridView`）、紧凑多列卡（`AccountCompactView`）与列表行（`AccountListView`），统一基于 `<List>` 虚拟化，自动复用 `planKind` 徽标配色、`remainingTone` 剩余百分比阈值着色与 `formatCreditValue` 额度格式化。
4. **加载骨架与空态**（[`content.rs`](../../../gui/nsh/src/pages/accounts/content.rs)）：首次且列表还空时，按[界面约定的等待](../frontend/README.md#等待)展示 `AccountsSkeletonGrid`，网格和紧凑视图的占位卡沿用各自的列宽。刷新时保留已有卡片。空列表时在撑满面板的居中容器里显示智能体图标、`displayName` 与「添加账号」按钮；筛选无匹配时用同一容器显示无匹配提示。
5. **添加/重授权弹窗**（[`add_dialog_view.rs`](../../../gui/nsh/src/pages/accounts/add_dialog_view.rs) + [`add_flow.rs`](../../../gui/nsh/src/pages/accounts/add_flow.rs)）：根据 OAuth 能力选择默认 Tab，显示本地来源；本机导入自动识别账号。`supportsApiKey` 的那家，粘贴页改说 API key；API key 的账号点「重新粘贴」停在粘贴页，不开浏览器授权。
6. **签到行**（[`check_in.rs`](../../../gui/nsh/src/pages/accounts/check_in.rs)）：`AccountView.supportsCheckIn` 随 `AgentSpec.check_in` 派生，填了那一格的客户端在三个视图（网格卡片、紧凑卡、列表行）自动多出这一行，额度下拉窗不挂。
7. **重置卡的入口**（[`reset_card.rs`](../../../gui/nsh/src/pages/accounts/reset_card.rs)）：`AccountView.supportsResetCard` 随 `AgentSpec.reset_card` 派生，填了那一格的客户端在三个视图与额度下拉窗里的「N 张」读数，手里有卡时自动成为花卡的入口（点了过共享确认卡）；不填只是读数。

#### 7. 签到模块（可选，`crates/ss-accounts/src/checkin/<snake>.rs`）

这家有每日签到时才做（取舍见 [D-129](../../decisions.md#d-129自动签到按账号显式开启只打上游自己的签到接口)）。签到怎么做全在账号域，`ss-app::checkin_wake` 只负责到点调用，页面不按客户端 id 分支。

- 新建 `checkin/<snake>.rs` 与 `<snake>_tests.rs`，在 [`checkin/mod.rs`](../../../crates/ss-accounts/src/checkin/mod.rs) 里声明 `pub(crate) mod <snake>;`，暴露两个入口：
  ```rust
  pub(crate) fn status(creds: &Credentials) -> UsageResult<CheckInStatus>
  pub(crate) fn claim(creds: &Credentials, offer: &CheckInOffer) -> UsageResult<Option<f64>>
  ```
  `status` 把上游的活动归成「现在能领 / 已经领了 / 还没开场 / 没有签到」四选一（`CheckInStatus`），`claim` 领一份并回报领到的数额（上游没说就给 `None`，编排会退回活动上写的）。判读写成吃 `(status, body, now)` 的纯函数，请求函数只负责收发。上游报连签天数的（WorkBuddy 的 `streak_days`）放进 `CheckInOffer.streak`，没有这一说的留 `None`；编排随「已签」的答案留档，页面照数写在读数后面，不替上游数。
- HTTP 走 [`usage/fetch/mod.rs`](../../../crates/ss-accounts/src/usage/fetch/mod.rs) 的同一组 `http_get` / `http_post_json`，非 2xx 经 `classify_status`（401 → `AuthRequired`，429/5xx → `Transient`，其余 → `Unreadable`）；请求头复用那一家额度读取的（如 `fetch::qoder_cn::headers`）。
- 「今天」由上游说，不自己翻日历：以上游活动的开场 / 收场时刻为准（Qoder CN 的 `startAt` / `endAt`），上游直接回答今日状态的就以它为准（WorkBuddy 的 `today_checked_in`）。活动列表里混着与签到无关的活动时只认签到那一种（Qoder CN 只认 `actionType == "CLAIM_BENEFIT"`）。时间字段秒与毫秒都认（`fetch::parse::epoch_seconds`）。
- 上游不说今天几点结束时，「已签」的答案留到何时再问，由这一家的模块按上游的翻日规则定（WorkBuddy 按北京时间零点：[`checkin/workbuddy.rs`](../../../crates/ss-accounts/src/checkin/workbuddy.rs) 的 `hold_until`）。那只是何时再问，不是替上游判今天——领之前照例先问上游。
- 在 `agents.rs` 的 `AgentSpec` 填 `check_in: Some(CheckInDispatch { status, claim })`，并更新 `qoder_cn_and_workbuddy_have_a_check_in`（它列出所有有签到的家）。
- fixture 由真实返回脱敏落盘，不手抄，判读钉在上面（如 `tests/fixtures/qoder-cn/campaigns.json`、`tests/fixtures/workbuddy/checkin_*.json`）。编排（领取后留档、已签不重领、401 置 `requires_reauth`、`askAgainAt` 的各种落点）由 [`checkin/mod_tests.rs`](../../../crates/ss-accounts/src/checkin/mod_tests.rs) 用注入的假接口钉住，接第二家时不用重写。

#### 8. 花卡模块（可选，`crates/ss-accounts/src/reset_card/<snake>.rs`）

这家能在 SkillStar 里花掉一张重置卡时才做（取舍见 [D-135](../../decisions.md#d-135重置卡可以在账号页花掉一张只打官方客户端自己的那一个接口确认之后才发)）。先取证：官方客户端自己发的是哪一个接口、请求与答复长什么样——静态读它的代码就够，别为了抓答复真花一张卡；官方客户端没有「用掉一张」这个动作的，不自己造。怎么做全在账号域，编排（续令牌、回绝不重读、花掉后重读、读不回带原因、登录被拒标重授权）在 [`reset_card/mod.rs`](../../../crates/ss-accounts/src/reset_card/mod.rs)，接第二家时不用重写。

- 新建 `reset_card/<snake>.rs` 与 `<snake>_tests.rs`（子目录里的测试模块用 `#[path = "<snake>_tests.rs"] mod <snake>_tests;` 声明），在 [`reset_card/mod.rs`](../../../crates/ss-accounts/src/reset_card/mod.rs) 里声明 `pub(crate) mod <snake>;`，暴露一个入口：
  ```rust
  pub(crate) fn spend(creds: &Credentials, window: ResetCardWindow) -> UsageResult<SpendAnswer>
  ```
  `window` 是要花哪一类卡（`FiveHour` / `Week`，不分窗口的卡是 `Any`）；交回 `SpendAnswer`——上游收下了（`Spent` / `Unconfirmed`），还是哪一种不花卡的回绝。判读写成吃 `(status, body)` 的纯函数，请求函数只负责收发；答复认不出是 `Unreadable`，不替上游断言花没花。
- HTTP 走 [`usage/fetch/mod.rs`](../../../crates/ss-accounts/src/usage/fetch/mod.rs) 的同一组 `http_get` / `http_post_json`，非 2xx 经 `classify_status`；请求头复用那一家额度读取的。处理是异步的（发了不会立刻生效）就照官方客户端的节奏读确认（ZCode 的 `spend_confirmed`），读不到基线就不发。
- 在 `agents.rs` 的 `AgentSpec` 填 `reset_card: Some(ResetCardDispatch { spend })`，并更新 `codex_and_zcode_can_spend_a_reset_card`（它列出所有能花卡的家）。页面不用改：`AccountView.supportsResetCard` 随它派生，「N 张」读数自动成为入口。
- 编排由 [`reset_card/mod_tests.rs`](../../../crates/ss-accounts/src/reset_card/mod_tests.rs) 用注入的假上游钉住，两家的判读各由自己的 `<snake>_tests.rs` 钉住。**花卡的真实答复抓不得**（抓一次就花一张）：按官方客户端的代码写，把它自带的 schema 或 deserializer 当出处，并在模块头与 [Usage](../usage/README.md#花掉一张重置卡use_reset_card) 里写明「真实答复没有抓过」；第一次真机花卡就是它的验证，有出入按真实返回改解析并补 fixture。

### 四、必补测试与验证门禁

1. **新 Agent 必补两类离线单测**：
   - 在 `crates/ss-accounts/src/usage/fetch/<snake>.rs`（或 `<snake>_parse.rs`）补充纯函数 fixture 测试，覆盖正常额度、缺字段回退、401 `AuthRequired`、429/5xx `Transient` 与畸形响应。
   - 新建 `crates/ss-accounts/src/switch/<snake>_tests.rs`，完全使用 `TempDir` + `PathRoots`（禁止读写宿主真实 `$HOME` 或系统钥匙串）验证 `read`、`write` 回读校验、`snapshot` 与失败回滚 `restore`。
2. **自动生效的全仓一致性守卫（无需另写配置）**：
   - `specs_match_supported_agents_order_and_uniqueness`（`crates/ss-accounts/src/agents.rs`）：校验 `Agent::supported()`、`SUPPORTED_IDS`、`from_id`、`display_name`、`local_source` 完整唯一。
   - `account_and_mcp_targets_have_dedicated_icons`、`every_managed_account_has_a_branded_card` 与 `managed_account_rows_preserve_capabilities`（`gui/nsh/src`）校验受管客户端的品牌图标、额度底纹、技能配置与账号登录能力。
   - `all_agent_icons_render_in_both_themes`（`gui/nsh/src/agent_icons.rs`）：校验新 SVG 在深色与浅色主题下均可正常栅格化。
3. **验证命令**：

```bash
cargo test -p ss-accounts --locked
cargo test -p ss-gui-nsh --locked
```
