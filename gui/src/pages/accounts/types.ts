// 账号页 DTO 镜像 —— native/src/facades/accounts.rs 直传的 ss-accounts 视图
// 与额度快照。两侧 serde 都是 camelCase（AccountView 在
// crates/ss-accounts/src/lib.rs，UsageSnapshot/UsageWindow/Credits/MoneyReading 在
// crates/ss-accounts/src/usage/snapshot.rs，CheckInState 在
// crates/ss-accounts/src/checkin/mod.rs，LoginStart 在
// crates/ss-accounts/src/oauth/session.rs）；
// 桥是唯一事实源，这里只做收窄，不改名。

/** ss-accounts::Agent::id()：受管 agent 的 ss-skills 注册 id。 */
export type AgentId = string;

/** 单个受管 agent 支持的多路 OAuth 登录方式元数据（由桥接层下发）。 */
export interface OAuthModeOption {
  id: string;
  label: string;
  optionKey?: "leg" | "provider";
  fields?: string[];
}

/** Accounts.startLogin 可选配置（如 Kiro IdC 或 ZCode 上游）。 */
export interface StartLoginOptions {
  leg?: string;
  provider?: string;
  idcRegion?: string;
  idcStartUrl?: string;
  region?: string;
}

/** ss-accounts CredentialKind（serde 写死的两个名字）：这一行账号拿什么证明自己。 */
export type CredentialKind = "oauth" | "api-key";

/** 桥 Accounts.agents() 的一行（能力与本地凭据来源元数据）。 */
export interface AgentRow {
  id: string;
  displayName: string;
  supportsOauth?: boolean;
  /** 这家 agent 收 API key：收，添加弹窗的 Token / JSON 页就是粘贴 API key 的入口。 */
  supportsApiKey?: boolean;
  localSource?: string;
  oauthModes?: OAuthModeOption[];
}

/** ss-accounts UsageUnit（serde kebab-case）。 */
export type UsageUnit = "percent" | "count" | "usd-cents";

/** ss-accounts UsageWindow：remainingPercent 恒为「剩余」，0..=100。 */
export interface UsageWindow {
  /** five_hour / week / month / 供应商模型 id。 */
  key: string;
  /** 供应商对这一窗口的叫法（已知 key 由页面本地化）。 */
  label: string;
  remainingPercent: number;
  used?: number | null;
  total?: number | null;
  unit: UsageUnit;
  /** 重置时刻，Unix 秒。 */
  resetsAt?: number | null;
  /** 窗口起点，Unix 秒；上游明说时才有。与 resetsAt 之差是窗口的实际时长。 */
  startsAt?: number | null;
  /** 到期作废、不会重来的额度（如 Kiro 奖励额度与试用期、按份到期的资源包）：resetsAt 是上游给的到期时刻。 */
  expiring?: boolean;
}

/** ss-accounts Credits：非窗口的点数/额度（unlimited 时 remaining 为空）。 */
export interface Credits {
  label: string;
  remaining?: number | null;
  unlimited: boolean;
  unit: UsageUnit;
}

/** ss-accounts MoneyAmount：一笔钱，币种的主单位（人民币的元、美元的元）。 */
export interface MoneyAmount {
  amount: number;
  /** ISO 4217：`CNY`、`USD`。 */
  currency: string;
}

/** ss-accounts MoneyReading：一行金额读数——上游记的是钱包与花费、不是周期窗口时（DeepSeek）。不是窗口：不会从头再来，所以没有百分比，也没有重置。 */
export interface MoneyReading {
  /** 稳定的 key，页面按它换叫法：`wallets` / `total_spend` / `recent_spend`。 */
  key: string;
  /** 上游自己的叫法；页面认得的 key 不用它。 */
  label: string;
  /** 这一行上的几笔钱，顺序由 key 定：钱包那一行先是充值余额，再是赠金余额。 */
  amounts: MoneyAmount[];
  /** 一段时间的花费背后有多少次请求；上游数了才有。 */
  count?: number | null;
}

/** ss-accounts ResetCardKind：一类可用重置卡——重置的是哪个窗口、还剩几张、每张何时过期。 */
export interface ResetCardKind {
  /**
   * 重置的窗口，拼法同 UsageWindow.key（five_hour / week）；不分窗口的卡（Codex）是空串。
   * Antigravity 按一张卡回满的全部窗口记（five_hour / week / five_hour+week），认不出回满哪些窗口的是 unknown。
   */
  key: string;
  count: number;
  /** 这一类里最快过期的那张，Unix 秒；上游没给过期时刻时为空。 */
  expiresAt?: number | null;
  /** 这一类里每张卡自己的过期时刻（Unix 秒，最早的在前，同一秒到期的各记一条）；没有逐张时刻时为空，只看 expiresAt。 */
  expiresAtPerCard?: number[] | null;
}

/** ss-accounts UsageAction：上游为 `error` 指定的处理入口——它自己的叫法，和打开即办的那条链接（如 Antigravity 的「Verify your account」）。 */
export interface UsageAction {
  label: string;
  url: string;
}

/** ss-accounts ResetCardResult（serde snake_case）：一次花卡怎么收的场。 */
export type ResetCardResult =
  /** 花掉了一张，额度回满了。 */
  | "spent"
  /** 上游收下了，但还没看到额度回满（处理是异步的）：下一次刷新会跟上。 */
  | "unconfirmed"
  /** 此刻没有需要重置的额度，卡没花。 */
  | "nothing_to_reset"
  /** 没有可用的卡。 */
  | "no_credit"
  /** 同一次请求已经花过一张了。 */
  | "already_redeemed";

/** ss-accounts UseResetCardOutcome（serde camelCase）：花卡的结果与账号的新视图。 */
export interface UseResetCardOutcome {
  account: AccountView;
  result: ResetCardResult;
  /** 卡花了、之后的额度重读却没读回数字时的原因（上游或网络的原话）；读回来了就没有这一项。 */
  note?: string | null;
}

/** ss-accounts UsageSnapshot：一次额度读取。 */
export interface UsageSnapshot {
  fetchedAt: number;
  windows: UsageWindow[];
  plan?: string | null;
  credits?: Credits | null;
  /** 可用重置卡数量（Codex rate_limit_reset_credits.available_count / ZCode 未过期的重置机会 / Antigravity 未过期的 bankedResets 张数）。 */
  resetCredits?: number | null;
  /** 可用重置卡里最快过期的那张，Unix 秒；上游没给过期时刻时为空。 */
  resetCreditsExpiresAt?: number | null;
  /** 同一批重置卡按类拆开（只列还有可用卡的那些）；没读到明细时为空。 */
  resetCreditKinds?: ResetCardKind[] | null;
  /** 最近一次读取失败的原因（账号本身仍有效）。 */
  error?: string | null;
  /** 这次失败要用户先办的那一步（上游给了链接才有，随 error 一起来、一起走）：卡片在原因下面给出入口。 */
  action?: UsageAction | null;
  /** 订阅到期时刻，Unix 秒：本期付到何时，照抄上游字段（自动续费的在这一刻续费）。上游不报套餐期限的 agent 没有这一项。 */
  subscriptionExpiresAt?: number | null;
  /** 账户里的钱与花掉的钱（DeepSeek：充值余额 / 赠金余额、累计消费、近 30 天花费与请求数）。别的 agent 没有这一项。 */
  moneyReadings?: MoneyReading[] | null;
}

/** ss-accounts CheckInOutcome（serde snake_case）：上一次签到怎么收的场。 */
export type CheckInOutcome = "claimed" | "done" | "not_yet" | "unavailable" | "failed";

/** ss-accounts CheckInState：留在账号上的上一次签到答案。 */
export interface CheckInState {
  outcome: CheckInOutcome;
  /** 问上游的时刻，Unix 秒。 */
  at: number;
  /** 领到的（已签时是活动里写的）数额；上游没说时为空。 */
  credit?: number;
  /** 这份答案到这一刻（Unix 秒）不再作数，之后要重问。 */
  askAgainAt: number;
  /** 失败的原因（上游的原话），只有失败时才有。 */
  message?: string;
  /** 连签几天，上游数了才有（WorkBuddy 的 streak_days）；说了 0 也照留，行上不写出来。 */
  streak?: number | null;
}

/** ss-accounts AccountView：UI 能看到的全部账号信息（凭据不出域）。 */
export interface AccountView {
  id: string;
  /** AgentId 之一（域侧是字符串，未知 id 由页面按空态处理）。 */
  agent: string;
  displayName: string;
  email?: string | null;
  accountId?: string | null;
  plan?: string | null;
  createdAt: number;
  lastUsedAt?: number | null;
  /** 存储的凭据已失效：卡面换「登录已失效」与重新授权行。 */
  requiresReauth: boolean;
  /** 客户端此刻真正在服务这个账号（磁盘真相）。 */
  isActive: boolean;
  /** 这个账号的 agent 能不能切号（按 agent 注册表派生，不是存下来的）：false 时客户端的登录由它自己保管，切换入口一律禁用。目前没有这样的 agent（WorkBuddy 自 D-130 起能切），这一位留作机制。 */
  supportsSwitch?: boolean;
  usage?: UsageSnapshot | null;
  /** 这个账号的 agent 有没有每日签到：有，卡片才出签到行（按 agent 注册表派生，不是存下来的）。 */
  supportsCheckIn?: boolean;
  /** 这个账号的 agent 能不能花掉一张重置卡（按 agent 注册表派生，不是存下来的）：false 时重置卡只读展示数量与到期时刻，不出花卡的入口（目前是 Antigravity 与没有重置卡的各家）。 */
  supportsResetCard?: boolean;
  /** 自动签到开着（按账号，默认关）。 */
  autoCheckIn?: boolean;
  /** 上一次签到的答案；从没问过时为空。 */
  checkIn?: CheckInState | null;
  /** 这一行拿什么证明自己（OpenCode 两种都有）。缺省是 OAuth：这一项出现之前的视图都是登录得来的。API key 的行不刷新、不过期，失效了只能重新粘贴，「重新授权」对它是重新粘贴。 */
  credentialKind?: CredentialKind;
}

/** ss-accounts AgentLive：每个 agent 此刻在服务谁（读不到时 identity 为空）。 */
export interface AgentLive {
  agent: string;
  identity?: string | null;
  displayName?: string | null;
  accountId?: string | null;
  source: string;
}

/** ss-accounts RestartOffer：桌面端只在启动时读凭据，而且此刻正开着（D-131）。 */
export interface RestartOffer {
  agent: string;
  /** 提示里怎么称呼这个客户端（「Antigravity」）。 */
  client: string;
}

/** ss-accounts RestartOutcome：一次一键重启怎么收的场。 */
export interface RestartOutcome {
  /** 客户端回来了，而且稳住了。 */
  restarted: boolean;
  /** 客户端退出时把旧会话写回去了：拉起之前重新写入过账号。 */
  reapplied: boolean;
  /** 哪一步没按计划走；客户端带着切好的账号回来了就是空。 */
  warning?: string | null;
}

/** ss-accounts ActivateOutcome。 */
export interface ActivateOutcome {
  account: AccountView;
  previous?: string | null;
  target: string;
  /** 要重启才生效的桌面端正开着：页面据此给一个「重启客户端」的入口（D-131）。 */
  clientRestart?: RestartOffer | null;
}

/** ss-accounts LoginFlow（serde kebab-case）。 */
export type LoginFlow = "local-callback" | "remote-poll" | "scheme-paste" | "immediate";

/** ss-accounts LoginStart：一次进行中的登录（对话框等待态渲染它）。 */
export interface LoginStart {
  loginId: string;
  flow: LoginFlow;
  authUrl: string;
  userCode?: string | null;
  verificationUri?: string | null;
  intervalSecs?: number | null;
  expiresAt?: number | null;
}

/** 该 flow 是否接受粘贴回调（remote-poll 只有配对码，immediate 无需动作）。 */
export function flowTakesPaste(flow: LoginFlow): boolean {
  return flow === "local-callback" || flow === "scheme-paste";
}
