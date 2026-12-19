# OAuth 登录凭证保活：SkillStar 现状审计与 cockpit-tools 对照

> 状态：调研文档（2026-12-19，同日据此实施 D-141，见 §6） · 范围：OAuth 登录后的 access / refresh token 续期与后台保活
> 对照代码：`/Users/xxww/Code/tmp/cockpit-tools` 的 `src-tauri/src/modules/provider_token_keeper.rs`
> 缩写：不带路径的 `service.rs` / `oauth/mod.rs` / `usage/fetch/mod.rs` 等在 `crates/ss-accounts/src/` 下，`auto_refresh*.rs` 在 `gui/kit/src/pages/accounts/` 下；cockpit-tools 的 `P` / `R` / `T` 见 §3 开头。

## 0. 摘要

**SkillStar 目前没有独立的「登录凭证保活」系统。** OAuth 登录之后没有面向全部账号的定时续期；唯一面向全部账号的周期入口是账号页的「自动刷新（错峰轮询）」，它本来是为读额度设计的，只是顺带在 `service::refresh_record_with` 里内嵌了一次「快到期就换 token」。另有一条窄路：开了「自动签到」的账号，`checkin_wake` 每 60 秒在签到前也会走 `live_tokens::renewed` 顺带续 token（只有 workbuddy / qoder-cn、且按账号开关，`crates/ss-app/src/checkin_wake.rs:16-29` → `crates/ss-accounts/src/checkin/mod.rs:259`）。`crates/ss-app/src/bootstrap.rs:54-69` 的 GUI 后台任务里只挂 mcp_router、channel_wake、skill_wake、release_check_wake、checkin_wake，没有专门按 token 到期表扫描的 wake。

由此，「登录凭证经常过期」不是某一个点，而是几处缺口叠加出来的：

1. **Cursor（界面名 Grok Build）的 OAuth 登录把 `expires_at` 固定写成 `None`**（`crates/ss-accounts/src/oauth/agents/cursor.rs:106-121`）。`needs_refresh` 对 `None` 永远返回 `false`（`crates/ss-accounts/src/oauth/mod.rs:111-116`），所以它从 OAuth 登录进来后**从来不会主动刷新**；access token 一过期，额度读 401 就把账号标成 `requires_reauth`（`crates/ss-accounts/src/service.rs:230-233`）。同一把 token 走「本地导入」反而会用 `jwt_exp` 补 `expires_at`（`crates/ss-accounts/src/switch/cursor.rs:206`）——两条入口不一致。
2. **刷新提前量 300s 与默认 5 分钟的单账号刷新周期几乎同值**：`service.rs` 把阈值抬到 `max(refresh_skew_seconds, 300)`（`crates/ss-accounts/src/service.rs:98-105`），而账号页自动刷新 `T=5 分钟` 的步进带 ±15% 抖动（`gui/kit/src/pages/accounts/auto_refresh.rs:271-287`），步进可到 345s；余量 300s 挡不住抖动，会有周期直接跨过到期时刻。把「自动」菜单调到 15 分钟档更明显（窗口只有 1/3 机会落在 300s 内）。
3. **自动刷新可以关**（`accounts_auto_refresh_ms: null`，菜单「关」）。关掉之后，除了手动刷新、切号、签到/重置卡这些用户动作，没有任何东西会续期。
4. **自动刷新按 LRU 轮转，不按 token 到期时间排序**；账号多时还有 2 秒的步进下限（`Δt = max(T/N, 2s)`）：N > 150 时 `2s×N` 已超过 300s 提前量。
5. **`requires_reauth` 一置上，自动刷新就把它永久排除**（`gui/kit/src/pages/accounts/auto_refresh.rs:156-178`）；只能靠手动刷新/重新登录把它清掉（成功读回时 `service.rs:218` 才清）。一次 401 误判就是「一直过期」。
6. **共用会话的刷新冲突只有 WorkBuddy 有交还**（`crates/ss-accounts/src/switch/workbuddy.rs:105-140`）；其它家的 `refresh` 是裸的 OAuth 刷新，不通知官方客户端。两边拿同一套会轮换的会话时，谁先刷谁让对方那把 refresh token 作废。
7. **「后台运行」默认关**：`background_run` 缺省 false（`gui/kit/src/pages/settings/settings_state.rs:49-58`、`gui/kit/src/pages/settings/bridge.rs:597-600`）→ 点主窗关闭 `should_close_main` 走 `allow_quit`，最后一个窗口一关就 `cx.quit()`（`gui/kit/src/shell/quit.rs:42-58`、`gui/kit/src/lib.rs:109-118`）。**默认用户关掉窗口，进程就退出了**，上面所有调度全停；只有用户显式打开「后台运行」才留在后台。`docs/features/accounts/README.md:132` 的「隐藏主窗口后继续轮询（D-115）」只在开关开着时成立。
8. 纯「进程内」保活：GUI 进程不在了（用户退出应用）就没有任何刷新；这一点与 cockpit-tools 相同，不是差距，但属于「保活」的边界。
9. `usage::fetch::tokens_for_read` 的刷新路径**不走 `AgentRefreshLock`**（`usage/fetch/mod.rs:66-79`）——正常被 `service::refresh_record_with` 的 300s 预检挡住，但两次 `now_secs()` 跨过一秒时它可能自己 `oauth::refresh`，与另一路持锁的刷新并发（`verify_usage` 登录后的首次读也走 `usage::read`）。这是并发安全上的一个缝。

**cockpit-tools 的 TokenKeeper 是另一套做法**：独立后台任务（应用启动 5 分钟后开始，60 秒一拍），逐平台扫描，只在「到期前 15 分钟」才动手（JWT exp 兜底、`expires_at` 缺失按 due 处理），每平台每轮最多试 3 个账号，失败按账号冷却 15 分钟，成功 / 失败决定下一次扫描是 60 秒还是 10 分钟（active / idle 双速），刷新后只在「当前账号且会话快照未变」时才回写客户端；Codex 还让位给持有同一 refresh token 的官方默认 profile，Trae 运行中只做额度刷新。

## 1. SkillStar 现状：一条额度刷新链，没有 token keeper

### 1.1 数据模型与「到期」判定

- 一组 OAuth 令牌是 `TokenSet { access_token, refresh_token, id_token, expires_at: Option<i64>, token_type }`；`expires_at` 的单位是 Unix 秒，`None` 表示「上游没说」。（`crates/ss-accounts/src/oauth/mod.rs:94-107`）
- `TokenSet::needs_refresh(now, skew_secs)`：`Some(at) => at <= now + skew_secs`，`None => false`。（同文件 109-116）**没有 `expires_at` 的令牌永远不认为该刷新。**
- 每家的提前量登记在 `AgentSpec.oauth.refresh_skew_seconds`（`crates/ss-accounts/src/agents.rs`）：默认 120（`crates/ss-accounts/src/oauth/mod.rs:59-70`）、Antigravity 900（`oauth/agents/antigravity.rs:48`）、Kiro 300（`oauth/agents/kiro.rs:80`）。真正会走到调用的几处还会 `max(…, 300)`：`service.rs:101-105` 对 Devin 例外（只用 120，不抬）、`live_tokens.rs:26` 统一 `max(300)`、`usage/fetch/mod.rs:42` 固定 300。所以除 Antigravity 900s、Devin 120s 之外，「普通家」实际提前量都是 300s。

### 1.2 会刷新 token 的入口（全部）

| 入口 | 触发者 | 到期闸门 | 证据 |
| --- | --- | --- | --- |
| `service::refresh_record_with` | 单卡「刷新」、『刷新全部』、账号页自动刷新、`activate` 前、`reset_card` 后 | `needs_refresh(now, max(skew,300))`；持 `AgentRefreshLock` → 重新读盘 → 再判一次 → `oauth::refresh` → `store::update` 窄写 → 接着读额度 | `crates/ss-accounts/src/service.rs:82-160` |
| `usage::fetch::tokens_for_read` | 每个 fetcher 发额度请求前兜底；**Antigravity 明确不走**（它的 Google refresh 会作废 IDE 里的同一份授权），devin-desktop 也不走（无 refresh，`devin.rs:27-29`） | 固定 `REFRESH_SKEW_SECONDS = 300`；**无锁**（注释要求 service 的阈值与之对齐，别让它漏到这里） | `crates/ss-accounts/src/usage/fetch/mod.rs:41-79` |
| `live_tokens::renewed` | 每日签到（`checkin/mod.rs:259`）、花重置卡（`reset_card/mod.rs:163`） | 同套 `max(skew,300)`，同 `AgentRefreshLock`，锁后重读重判 | `crates/ss-accounts/src/live_tokens.rs:23-56` |
| `service::activate_with` | 切号（先 `refresh_record_with` 再写客户端） | 同上 | `crates/ss-accounts/src/service.rs:299-300` |

另有两个**不是刷新**的兜底：`service_sessions::heal_cursor_tokens_from_local` 只在 Cursor 的 access token 是密文、或 refresh_token 缺失且 `needs_refresh` 为真时，去客户端取同一账号的会话顶上（`service_sessions.rs:11-42`）；`reread_with_the_clients_zcode_session` 是 ZCode 读额度被拒时再拿客户端的另一套会话重试（`service_sessions.rs:49-89`）。WorkBuddy 的 `refresh_handing_back` 是注册表里的刷新包装（刷新完把新令牌交还客户端），不是独立入口。

**这些入口共用的两条纪律**（做对了，不要改坏）：
- **串行**：每家一把跨进程文件锁 `store::AgentRefreshLock::acquire(agent)`（`crates/ss-accounts/src/store.rs:97-139`，一个 agent 的刷新排队，不只到账号级）；拿到锁后必须**重读/重判**（`service.rs:110-120`），所以两个窗口/两个动作不会同时拿同一把 refresh token 去轮换。
- **失败分类**：`AuthRequired` 才 `mark_requires_reauth(id)`（`service.rs:134-155`、`528-534`）；Transient/Rejected 不动 `requires_reauth`，只把 `usage.error` 留下来（`service.rs:234-254`）。成功读回一次就 `requires_reauth = false`（`service.rs:218`）。

### 1.3 唯一的周期时钟：账号页的「自动刷新（错峰轮询）」

它是为**额度**设计的，不是为令牌设计的：

- 选项 `AUTO_REFRESH_OPTIONS = [关, 30s, 1m, 2m, 5m, 15m]`，`DEFAULT_AUTO_REFRESH_MS = 300_000`（`gui/kit/src/pages/accounts/auto_refresh.rs:9-17`）；存 `~/.skillstar/config/gui_prefs.json` 的 `accounts_auto_refresh_ms`，缺省 5 分钟，显式关写 `null`（`docs/features/accounts/README.md:130`）。
- 步进 `Δt = max(T / N, 2s) × (1 ± 15%)`（`auto_refresh.rs:271-287`），每次只挑**一个**账号发请求（`auto_refresh_scheduler.rs:423-458`）；挑选按「最久未尝试/刷新」的 LRU（`auto_refresh.rs:232-268`），另有「窗口已到重置的账号插队」，但**没有按 `expires_at` 排序**。
- 账号数据加载后即启动调度，不需要先打开账号页。**主窗口隐藏后继续轮询只在「后台运行」设置开着时成立**（`docs/features/accounts/README.md:132` 的 D-115 口径）；`background_run` 缺省 false（`gui/kit/src/pages/settings/settings_state.rs:49-58`、`bridge.rs:597-600`），默认关窗 = `allow_quit` → `cx.quit()`（`gui/kit/src/shell/quit.rs:42-58`、`gui/kit/src/lib.rs:109-118`），进程退出调度全停。启动时只有 `warmup`（托盘额度开或当前在账号页）才在 800ms 后补刷一轮（`gui/kit/src/shell.rs:198-201`、`auto_refresh_scheduler.rs:133-147`）。
- 调度失败：429 的 60s 起指数退避、其它瞬时 15s 起指数退避、封顶 10 分钟；`401/AuthRequired` 会把该账号钉住（`is_forbidden`，且界面 `requires_reauth`），直到下一次刷新成功才解（`auto_refresh.rs:104-141,156-178`；`auto_refresh_scheduler.rs:97-130`）。
- **关键耦合**：每一次自动刷新都是 `bridge.refresh(id)` → `ss_accounts::refresh(id)` → `service::refresh_record_with`（`gui/kit/src/pages/accounts/bridge.rs:66`；`crates/ss-accounts/src/lib.rs:227-229`）。所以「token 续期」只在**恰好轮到该账号的额度刷新**、又**恰好落在它 300s 邻期窗口**时发生；没有独立的到期扫描，也没有「还差多久到期」的一等状态。
- **除了签到这条窄路没有别的周期任务**：`spawn_gui_background` 只挂 mcp_router / channel_wake / skill_wake / release_check_wake / checkin_wake（`crates/ss-app/src/bootstrap.rs:54-69`）。`checkin_wake` 是 60s 一拍，只在 `auto_check_in` 开着的 workbuddy / qoder-cn 账号签到前走 `live_tokens::renewed` 顺带续 token（`crates/ss-app/src/checkin_wake.rs:16-29`、`crates/ss-accounts/src/checkin/mod.rs:259`），覆盖范围远小于自动刷新，不是通用保活。

## 2. 为什么现在的登录凭证「经常过期」

下面按「确定性 → 结构性」排：1–2 是能直接解释一次具体过期的事；3 以后是让保活看起来很脆的结构原因。

**先查这个顺序**：当前账号是 Cursor（界面名 Grok Build）→ 看 2.1；用户是不是关了主窗口（`background_run` 默认关）→ 看 2.7；自动刷新是不是关了或调到 15 分钟 → 看 2.3 / 2.2；卡片已显示「需重新授权」→ 看 2.5；同一个账号还在官方客户端里用 → 看 2.6。

### 2.1 Cursor OAuth 登录后 `expires_at = None`，永远不会主动刷新（确定性）

`parse_poll_body` 构造 `TokenSet` 时把 `expires_at` 写死 `None`（`crates/ss-accounts/src/oauth/agents/cursor.rs:106-121`）——它没有把 access token 的 JWT `exp` 拿来当到期时间。`needs_refresh` 对 `None` 返回 `false`（`oauth/mod.rs:111-116`），于是：`service::refresh_record_with` 的 300s 预刷新不会触发 → `usage::fetch::tokens_for_read` 的 300s 兜底也不会触发 → access token 真的过期 → 下一次额度读拿着过期 token → 上游 401 → `AccountError::AuthRequired` → `mark_requires_reauth`（`service.rs:230-233`）。账号从此显示「需重新授权」，自动刷新也把 `requires_reauth` 的账号跳过（`auto_refresh.rs:156-178`）。

对照：同仓库另一个入口「本地导入」的 Cursor 令牌用了 `identity::jwt_exp(&access_token)` 填 `expires_at`（`crates/ss-accounts/src/switch/cursor.rs:206`；`crates/ss-accounts/src/identity.rs:94-97`）——所以本地导入的账号能刷新，**OAuth 登录的不行**。这是两个入口的落差，也是「用户 OAuth 之后经常过期」最容易复现的一条。

### 2.2 300s 提前量 vs 5 分钟默认周期 + ±15% 抖动，可以跨过到期点

`service.rs:98-105` 把闸门抬到 300s，刚好等于 `DEFAULT_AUTO_REFRESH_MS = 300_000`（5 分钟）的 T 本身。单账号 N=1 时步进是 `300s × (1±15%) = 255~345s`：若一次轮到时 `expires_at - now` 稍大于 300（比如 320s），本次不刷，下一次（最多 345s 后）已经过期。此时下一次 `refresh_record_with` 仍会在读额度前看到 `needs_refresh=true` 并尝试换新（`service.rs:107`）——所以通常还能救回来，但中间已经有一段时间拿着过期 access token；遇到上游在过期后拒绝 refresh 的话就直接 `requires_reauth`。把「自动」调到 15 分钟档（`AUTO_REFRESH_OPTIONS` 里有 900_000）时，300s 窗口只占 1/3，错过概率大幅上升。账号多时还要看下一条。

### 2.3 自动刷新可被关，关掉后没有任何周期续期

`accounts_auto_refresh_ms: null` → `state.auto_refresh_interval = None` → 调度器 `next_wake` 返回 `None` 并停表（`auto_refresh_scheduler.rs:359-378` 的 `let plan = self.state.auto_refresh_interval.and_then(...)`）。之后只有用户手点刷新 / 切号 / 签到 / 花卡才能顺带换 token；没有后台 token keeper 兜底。

### 2.4 LRU 轮转 + 2 秒下限，不是按到期时间排队

`pick_next_lru_account` 按 `max(lastAttemptedAt, lastRefreshedAt)` 从旧到新挑（`auto_refresh.rs:232-268`），到期更早的令牌不优先。「有窗口在上次成功刷新之后到期重置」的账号反而会插队（同文件 209-230 附近）。并发 N 大时 `Δt` 被 `DEFAULT_MIN_GAP_MS = 2s` 托底（`auto_refresh.rs:19,271-287`）：N > 150 时全轮 `2s×N > 300s`，单账号周期已超过 300s 提前量，可能长期错过它的到期窗口。`eligible_count` 不算在途账号，又会让实际节奏再变。

### 2.5 `requires_reauth` 一置上就被自动刷新永久排除

`is_eligible_for_auto_refresh` 第一句 `if account.requires_reauth { return false; }`（`auto_refresh.rs:156-178`）。要清掉它只有：成功读回（`service.rs:218` 的 `requires_reauth = false`）或重新登录。手动刷新仍可走但需要用户知道。因此一旦因为某次 401（无论是 2.1 的过期、还是 2.6 的会话冲突）误判一次，这张卡就「一直过期」到用户手动处理。

### 2.6 共用一个会话时，SkillStar 刷新不会交还客户端（只有 WorkBuddy 会）

`crates/ss-accounts/src/switch/workbuddy.rs:105-140` 的 `refresh_handing_back` 是注册表里唯一挂在刷新上的「新令牌交还」；它的 `tokens_after_a_rejection`（`service.rs:141-157`）也是一路。其它家（例如 `oauth/agents/codex.rs:109-114`）的 `refresh` 是裸的 `oauth::refresh`：只改 SkillStar 自己的记录，不管官方客户端那份登录。两侧拿着同一套「刷新即轮换」的会话时，谁先刷谁让对方那把 `refresh_token` 作废；SkillStar 每五分钟的自动刷新反而会替用户制造「突然要我重新登录」。是否有轮换逐家未取证，机制上的不对称是确定的。

### 2.7 默认「后台运行」是关的：关窗即退出，进程外没有保活

所有上面这些都是 GUI 进程里的内存调度（`spawn_gui_background`，bootstrap.rs:54-69）——退出应用后没有网络活动。而 `background_run` 的缺省是 **false**（`gui/kit/src/pages/settings/settings_state.rs:49-58`、`gui/kit/src/pages/settings/bridge.rs:597-600`）：`should_close_main` 在这种情况下直接 `allow_quit`（`gui/kit/src/shell/quit.rs:42-58`），窗口关闭后 `cx.on_window_closed` 发现没有窗口就 `cx.quit()`（`gui/kit/src/lib.rs:109-118`）。**默认用户点一下关闭，整个进程就走了**，自动刷新调度、checkin wake 全停；只有用户显式去设置里打开「后台运行」（文案见 `gui/kit/src/i18n_data.rs:402-403`）才会留在后台。这很可能是「过几天登录就没了」最平常的一条路径。

重新打开时，`load_initial` 的 warmup 只补 `fetched_at > 60s` 的「陈旧」账号（`auto_refresh.rs:18`、`auto_refresh_scheduler.rs:247-267`），而且只有 `warmup == true` 才 800ms 后补（不是账号页且托盘额度关时 `warmup=false`）。重启后前一段时间里还没人碰的 token 就继续放着。

## 3. cockpit-tools TokenKeeper 拆解

实现文件：`src-tauri/src/modules/provider_token_keeper.rs`（下称 `P`，行号取快照于 2026-12-19 的工作树；同目录的 `codex_account_runtime_switch.rs` = `R`、`codex_account_token_refresh.rs` = `T`）。

### 3.1 启动与主循环

- 应用启动时 `lib.rs:621` 调 `provider_token_keeper::ensure_started(app.handle().clone())`；`TOKEN_KEEPER_STARTED: AtomicBool` 的 `swap(true)` 保证全进程单例（P:53-56）。
- 起手 `tokio::select!` 等 **5 分钟**（`TOKEN_KEEPER_STARTUP_DELAY_SECONDS = 5*60`）或一次配置变更通知的 `Notify`（P:18-19, 59-63）。之后是 `run_refresh_cycle(&app_handle)` → 睡 **60 秒**（`TOKEN_KEEPER_TICK_SECONDS = 60`）或再被 `TOKEN_KEEPER_CONFIG_CHANGED` 唤醒（P:65-71）。
- 每轮先看 `config::get_user_config().token_keeper_enabled`，默认 **true**（`config.rs:319-320,1097-1099`；设置页「后台授权保活」`SettingsGeneralPanel.tsx:914-936`）；改这个开关会 `notify_config_changed`（`system_network_general.rs:775-780`）→ 清 `NEXT_PLATFORM_SCAN_AT` → `notify_one`（P:75-83）。
- 每轮串行跑 **10 个平台**：codex、cursor、grok、github_copilot、kiro、codebuddy、codebuddy_cn、workbuddy、minimaxcode、trae（P:192-204）。**不在列表里的**：claude、antigravity、zed、qoder/qoder_cn、zcode 等（`tray_layout.rs:36-61`）。平台被「平台布局」禁用就跳过（P:250-252）。

### 3.2 调度：active / idle 双速 + 每平台每轮最多 3 个

- **平台扫描闸门**：`NEXT_PLATFORM_SCAN_AT: HashMap<&str,i64>`。`refresh_platform_if_due` 先 `allow_platform_scan`（未到点就跳过，P:219-225,244-261）→ 跑一轮 → `mark_platform_scan(platform, refreshed_any)`：**这一轮有刷新成功 → 60 秒后再扫（`TOKEN_KEEPER_ACTIVE_SCAN_SECONDS = 60`）；没有 → 600 秒后再扫（`TOKEN_KEEPER_IDLE_SCAN_SECONDS = 600`）**（P:21-22,227-236）。
- **每平台每轮预算 3**：`TOKEN_KEEPER_MAX_REFRESHES_PER_PLATFORM = 3`，走到 `attempted_refreshes >= 3` 就 `break`，剩下的留给下轮（P:20,263-265；各 `refresh_due_*` 循环里同一个写法）。
- **每账号失败冷却**：`NEXT_ALLOWED_ATTEMPT_AT: HashMap<String,i64>`，键是 `platform:account_id`，失败 `now + 900s`（`REFRESH_FAILURE_BACKOFF_SECONDS=15*60`，P:25,292-314）；成功 `clear_attempt_backoff`（P:398 等）。Trae 单独分档：瞬态 15 分钟，会话已过期/未认证/设备密钥缺失/互刷/ExchangeToken 等 **60 分钟**（`TRAE_SESSION_EXPIRED_BACKOFF_SECONDS=3600`，P:26-29,316-341），还另有 10 分钟一次的 strict check（`TRAE_STRICT_CHECK_INTERVAL_SECONDS=600`，P:29,343-361）。这些状态都在内存，不落盘。
- **账号列表单飞**：`ACCOUNT_LIST_IN_FLIGHT: HashSet<&'static str>` + `Drop` guard + `spawn_blocking` + 15s `TOKEN_KEEPER_LIST_TIMEOUT`（P:30,40-51,85-114）；上一次还没读完，本轮直接跳过。
- 任何一轮有 `refreshed_any` → 刷托盘菜单（P:206-208）。

### 3.3 「该不该刷」的判定：只看到期，且提前 15 分钟

`TOKEN_REFRESH_LEAD_SECONDS = 15 * 60`（P:23-24），`expires_at_seconds_due`：`Some(v) => v <= now + 900`，**`None => true`（视作 due）**（P:280-284）；毫秒版同构（P:286-290）。Cursor 不看数字字段，`jwt_token_expires_soon`：解 JWT `exp`，`exp <= now+900` 为真，**解不出来也返回 true**（P:267-278）。这就是与 SkillStar 的 `None => false` 正相反的默认。

各平台 due 判定：
- **Codex**：`is_managed_auth_refresh_due(account)`：API key / `requires_reauth` / 无 refresh_token → false；否则 **`managed_account_tokens_need_refresh` = access_token 过期**，或 **`token_updated_at` 为空/早于 8 天（`CODEX_PROACTIVE_REFRESH_INTERVAL_SECONDS = 8*24*60*60`，`codex_account_provider.rs:168`）** → true（R:3-16；T:294-300）。注释特别写：**不要拿 id_token 过期当必须刷新的理由**——refresh 响应可能不给 `id_token`，会把 refresh_token 白轮换光（T:294-300 的注释）。
- 其它平台（P:455-975 各函数）：grok 跳过 `reauth_required`、`expires_at` 秒；github_copilot `copilot_expires_at`；kiro / codebuddy / codebuddy_cn / workbuddy 秒级 `expires_at`（workbuddy 还跳 `REAUTH_REQUIRED`）；minimaxcode 毫秒 `expires_at`；**trae**：`trae_account_token_injection.rs:144-173` 的特殊判定（`expired_at` 缺失/已过/≤24h 或 `tokenReleaseAt` 为 1/3 → due；未到期的当前账号还会每 10 分钟调一次 `check_login_token`）。
- 每轮逐个账号前还查 `allow_attempt(&key)` 的退避；够 3 个 `attempted_refreshes` 就换平台。

### 3.4 刷新后的回写：有「当前账号 + 快照一致」闸门，Codex 还会让位官方客户端

- 成功刷新后，**只有 `current_id == updated.id`（当前在役账号）才 `sync_client(...)` 写回本地登录**（P:170-183 的 `sync_client`；`refresh_due_*` 里先 `resolve_current_account_id` 再判），写者自己还会再验盘上快照（`cursor_account.rs:995`、`kiro_instance.rs:1731`、`codebuddy_account.rs:1067-1077`、`workbuddy` 1928-1940 等）。
- `same_session(old_access, old_refresh, live_access, live_refresh)`（P:118-134）：access 相同；refresh 双有要比相等、单缺放行；access 空则要双 refresh 非空相同。`same_buddy_owner`（P:136-149）：enterprise 去空比较、uid 双有忽略大小写，缺一放行。写回前用它确认「准备这份刷新的时候，客户端手里还是同一套」，避免覆盖用户刚切过的号。
- **Codex 的 `keepalive_managed_account`**（R:418-487）：先拿账号锁（`codex_token_lock_for(account_id)`，R:422-423）+ 3 秒文件锁（R:432-435）→ `sync_account_from_authority_sources` 吸收官方更新 → 清 refresh_token_reused / 过期重登标记 → 还 `requires_reauth` 就 Err；之后最特别的一步：**如果 Codex 默认 profile（`~/.codex` 的 auth）还持有同一把 refresh token，返回 `DeferredToDefaultProfile`，交给官方客户端去续**（`default_profile_uses_keepalive_token`，R:410-416,472-482）；否则才 `perform_managed_token_refresh`（R:484-487）。`DeferredToDefaultProfile` 不计数只清退避（P:409-415）。
- **Trae**：先算「运行中的当前账号 + 实例绑定账号」的 protection map（`trae_account_token_injection.rs:823-862`）→ 命中的只做额度刷新（`refresh_account_usage_only_async`，P:993-1017）不碰 token；不命中的才走真的 `refresh_account_async`，并且成功/当前时还查 `is_trae_running_for_platform`（P:1027-1046）。这是为了避免和运行中的 Trae 客户端互抢 refresh token。
- 其它平台各有一个 `sync_*` 或等价 writer；grok 成功后还会 `sync_grok_upstream_auth_files_in_background` 写穿 sidecar（P:527-530）。

### 3.5 并发与单飞

`TOKEN_KEEPER_STARTED.swap` 保证只有一条循环（P:53-56）→ 逐平台 `await`（P:192-204），同名平台不会并跑；平台内是账号级别锁（`codex_account_storage_locks.rs:316-324,623-727`、`kiro_account.rs:649-665`、`trae_account_launch.rs:127-158`、`minimax_code_account.rs:1023-1037` 等）。另外三个全局表（`NEXT_PLATFORM_SCAN_AT` / `NEXT_ALLOWED_ATTEMPT_AT` / `NEXT_TRAE_STRICT_CHECK_AT`）都靠 `Mutex`，锁失败就放行（fail-open），没有持久化。

## 4. 对照表

| 维度 | SkillStar 现状 | cockpit-tools TokenKeeper |
| --- | --- | --- |
| 存在形态 | 无独立系统；附着在额度刷新链里 | 独立 `provider_token_keeper` 后台任务 |
| 启动 | 账号页加载后 `auto_refresh_scheduler` 启动；无独立 wake | 应用启动 5 分钟后开始，60s 一拍 |
| 周期 | T = 每账号 30s/1m/2m/5m/15m 或关，默认 5m；`Δt = max(T/N,2s)×(1±15%)`，每次 1 个账号 LRU | 平台级：active 60s / idle 600s；每平台每轮最多 3 次 |
| 到期判断 | 只有 `expires_at: Some` 才 `needs_refresh`；`None => false` | `expires_at <= now+900s`；`None => due`；Cursor JWT exp 兜底（解不出也 due）；Codex 8 天或 access 过期 |
| 提前量 | 300s（Devin 120s、Antigravity 900s） | 900s（15 分钟） |
| 触发排序 | LRU 的 lastAttempted/lastRefreshed | 逐个扫该平台账号列表，有上限配额 |
| 失败退避 | UI 侧 429 60s→10m / 其它 15s→10m 指数；401 钉死 `requires_reauth` | 每账号固定 15m（Trae 会话类 60m）；成功后清 |
| 并发 | `AgentRefreshLock` 每家一把跨进程文件锁，锁后重读重判；`refreshing_ids` 单飞 | 单循环 + 平台账号锁 + 文件锁 + 列表单飞 15s timeout |
| 刷新后写回客户端 | 只 WorkBuddy 有 handback；其余只改自己的记录 | 当前账号 + `same_session` 快照一致才写；Codex 默认 profile 占用时让位 |
| 覆盖 | 12 个受管 Agent（含 API-key 无 refresh 的） | 10 个平台；不含 claude、antigravity、zed、qoder 等 |
| 开关 | 自动刷新菜单（可关，默认 5m） | `token_keeper_enabled`，默认 true |

## 5. 建议（按优先级；P0/P1 已于 2026-12-19 实施，见 §6）

**P0 · 先补会直接造成过期的确定性缺口**
1. Cursor OAuth 登录补 `expires_at`：`parse_poll_body` 后若 `expires_at.is_none()` 用 `identity::jwt_exp(&access_token)` 兜底（与 `switch/cursor.rs:206` 同一套），并在 `parse_poll_body` 测试里钉住「JWT 带 exp → expires_at 有值」。更彻底的做法是在所有 token 来源（`token::tokens_from_json` / `carry_over`）统一 `expires_at.or_else(|| jwt_exp(access_token))`。
2. 把「提前量要 > 周期间隔 + 抖动」写成硬约束：把 `service.rs:101-105` 的 `max(skew,300)` 抬到 `refresh_skew_seconds(agent).max(900)` 或按 `TOKEN_REFRESH_LEAD=15m` 统一；先用 15 分钟抹掉 5m×1.15=345s 的抖动。

**P1 · 给 SkillStar 建一只自己的 token keeper（抄 cockpit-tools 的骨架，按 SkillStar 的边界落）**
3. 在 `ss-app` 新开一个 wake（放 `spawn_gui_background`，不放 shell；与 `checkin_wake` 同形）：`ss-app::token_keeper_wake::spawn(handle)` 60 秒一拍，启动后延迟 5 分钟（或首次扫描立刻），无 UI 事件，只记日志。它跟账号页是否可见无关（进程在跑就会跑；默认 `background_run=false` 时关窗即退，这是所有 wake 的共同前提）。落点原则照 D-129：定时器在 `ss-app`，业务在 `ss-accounts`。
4. 在 `ss-accounts` 增一个窄入口，例如 `run_due_token_refreshes(now) -> usize`：读 `IndexEntry` 找「到期前 15 分钟」的账号（`TokenSet.expires_at` 在加密记录里，`IndexEntry` 现在没有到期字段（`store.rs:160-193`）→ 加一个非敏感的 `token_expires_at` 或 `token_updated_at` 字段；`expires_at` 是数字不是秘密）。每平台每轮最多 3 个、失败账号 15 分钟退避、成功后 60 秒再看、无事 10 分钟再看——照抄 `provider_token_keeper.rs` 的 active/idle 双速与预算。
5. 只换 token，不要再顺带读一次额度：现在 `service::refresh_record_with` 的 token 旋转块（`service.rs:107-159`）被抽出来做 `service::refresh_tokens_only(id, oauth_refresh)`（同样 `AgentRefreshLock` → 重读 → 重判 → refresh → `store::update`；`AuthRequired` 才 `mark_requires_reauth`），`refresh_record_with` 也改走它，避免两份逻辑。不要直接 `ss_accounts::refresh`（那会发额度请求、吃一个额度请求预算、还受额度失败退避影响）。
6. 跳过 `requires_reauth`、跳过 API key/no-refresh 的账号；`AuthRequired` 才钉住，瞬时错误只记、不置；成功后把 `requires_reauth = false`（`service.rs:218` 已有先例）。

**P2 · 跟 cockpit-tools 一样处理「和官方客户端共用会话」**
7. 刷新前先读同账号的 live 会话快照，`same_session`（同 `provider_token_keeper.rs:118-134` 的做法）一致才允许把新令牌写回客户端；当前在役账号才写；写回失败只 warn 不推翻已经生效的刷新。WorkBuddy 的 handback（`switch/workbuddy.rs:105-140`）已经是这个模式的现存实现，其余家照它做。
8. Codex 的「官方默认 profile 持有同一把 refresh token 就让给官方客户端」也值得补：`default_profile_uses_keepalive_token` 的对照条件是 `~/.codex/auth.json` 的 refresh_token 与账号记录一致（`codex_account_runtime_switch.rs:410-416,472-482`）。**不要**把 `id_token` 过期当成必须刷新的条件（`codex_account_token_refresh.rs:294-300` 的注释是实证教训）。
9. Trae 的「运行中的账号只刷额度、不刷 token」、每平台 3 个的预算、账号退避、列表单飞、active/idle 双速是值得照搬的细节；`requires_reauth` 的恢复路径要单独设计（不是点一次「刷新」就会自动回来）。

**验收/观测建议**：加 `[TokenKeeper][<platform>]` 样式的 tracing 日志（成功/失败/退避）、统计每轮 attempted/succeeded/deferred；写单测包裹：`expires_at=None → due`、`at=now+900 → due`、`at=now+901 → not due`、`per-platform 上限`、`失败 15 分钟后才再试`。

## 附：一句话的版本

> SkillStar 的登录凭证保活现在是「额度刷新顺手做的」：没有独立的按到期时间驱动的后台任务，提前量 300s 又和 5 分钟默认周期打架，Cursor OAuth 登录还没有 expires_at——这些叠起来就是「经常过期」。cockpit-tools 另有一整套 TokenKeeper：60s tick、平台 active/idle 双速、15 分钟 lead、每平台 3 个/轮、15 分钟账号退避、当前账号快照一致才写回、Codex 让位官方 profile。照它的骨架在 `ss-app` 加一个 wake、在 `ss-accounts` 加 `run_due_token_refreshes` 即可。

---

## 6. 实施记录（2026-12-19，D-141、D-142）

按 §5 的 P0/P1 方向落地（有几处原文建议未照做，见末条）：

- `oauth::TOKEN_REFRESH_LEAD_SECONDS = 900` / `token_refresh_lead_seconds(agent)`：`service::refresh_record_with`、`live_tokens::renewed`、`usage::fetch::tokens_for_read` 统一抬高提前量；Devin Desktop 保持 120 秒。
- Cursor `oauth/agents/cursor.rs` 的 `fill_jwt_expiry`：OAuth 登录解析与刷新响应缺 `expires_in` 时，从 access token 的 JWT `exp` 读 `expires_at`（显式值不覆盖）。
- `ss-accounts/src/token_keeper.rs` 的 `run_due_token_refreshes()` + `ss-app/src/token_keeper_wake.rs`（第一轮固定 60 秒，§6.1 改为自适应；`spawn_gui_background` 挂着）：`expires_at <= now + 15 分钟` 的 OAuth 账号才到期；复用 `service::prepare_tokens` / `refresh_tokens_if_due_with` 只换 token 不读额度；每 agent 每轮 3 个、失败 15 分钟退避（内存）；跳过 `requires_reauth`、API key、无 `refresh_token`、Devin Desktop。
- 与 §5 原文的差异：未加 `IndexEntry` 到期字段（每轮 `store::list` 读全记录，无新增索引字段）；第一轮未做 active/idle 双速（当时统一 60 秒 wake，§6.1 已补）；`requires_reauth = false` 的成功清零无对象（这类账号整个跳过）；没有做 `tokens_from_json` 的统一 JWT 兜底（只补 Cursor 的登录解析与刷新响应）。
- **第一轮未做（§6.1 已补同会话回写）**：P2 的客户端写回 / Codex 默认 profile 让位（评估不适用）/ Trae 运行中只刷额度，以及任何 UI 开关或 `background_run` 默认值。
### 6.1 第二轮续优化（2026-12-19，D-142）

- **同会话回写**：`token_keeper::run_due_at` 在 `Ok(true)` 时，若刷新前是当前账号（`reconcile::live_for_agent` 的 `account_id`）且 `same_session` 成立（旧 `TokenSet` 的 access 指纹 == `live.access_fingerprint`，两边 refresh 指纹都有时也相等），重拿 `AgentRefreshLock` 后 `switch::snapshot` → `switch::write` 新令牌（Cursor 先 `switch::cursor::writable_tokens`，WorkBuddy 跳过）；写后 `switch::live` 用 `same_session(live, 新 tokens)` 回读校验。失败 `service::roll_back` 后只 warn：不改刷新计数、不记失败退避、不改 `last_used_at`。
- **自适应 wake**：`token_keeper_wake` 有尝试（含失败）后 60 秒，无事 10 分钟（`ACTIVE_WAKE` / `IDLE_WAKE`）；10 分钟仍小于 15 分钟提前量。
- **Codex 默认 profile 让位：不适用，未加**。SkillStar 的 Codex 只有 `switch::paths::codex_home` 下的 `auth.json`（`switch/codex.rs` 读写同源，`switch::live` 读这份），没有独立于它的官方默认 profile；照 cockpit 同源比较会让当前账号永远跳过刷新。同会话回写已覆盖 Codex。
- 新增测试：`same_session_requires_the_access_fingerprint_and_agrees_on_refresh_when_both_show_one`、`a_successful_refresh_writes_new_tokens_back_to_the_same_client_session`、`a_different_client_session_is_not_overwritten_after_refresh`；`token_keeper_wake` 的 `an_idle_tick_waits_ten_minutes_and_a_working_one_comes_back_in_a_minute`。
- **仍未做**：Trae 运行中只刷额度（SkillStar 无对象）、UI 开关或 `background_run` 默认值、`IndexEntry` 到期字段。

