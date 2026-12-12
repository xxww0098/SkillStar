// 账号页的无头测试装置（githubSignIn.test.host.tsx 样板）：假桥注入
// AccountsWorkbench 的 state 工厂位，装置动作换脚本（切换 ok/err、刷新、
// OAuth 的 finish ok/err、本机导入、令牌导入），读数 signal 在假桥调用点
// 直接 set（波 1 教训：普通计数变量不触发重渲染）。
//
// nsh 0.6 test 的 press 做命中测试：添加对话框是 position:fixed 覆盖层，遮罩之下
// 的装置按钮会以 ERR_NSH_TEST_COVERED 拒绝——装置动作因此挂在 host 事件
// 通道上（host.on("harness")），测试用 app.host.send("harness", {action})
// 驱动。不触文件系统、不打真网、不写 $HOME。

import { Text, View, effect, host, mount, signal, type JSX } from "nsh";
import { DialogHost } from "../../chrome/dialog";
import { subscribeNotify } from "../../shell/events";
import { setCurrentPage } from "../../shell/nav";
import { focusWorkbenchFromTray } from "../../shell/residentWindow";
import { AccountsWorkbench } from "./index";
import { AccountsProviderMenu } from "./rail";
import { createAccountsState } from "./state";
import type { AccountsBridge } from "./bridge";
import type { AccountOrderMap } from "./accountOrder";
import type { AccountOrderPrefs, AutoRefreshPrefs } from "./prefs";
import type {
  AccountView,
  ActivateOutcome,
  AgentLive,
  AgentRow,
  LoginStart,
  RestartOutcome,
  UsageWindow,
} from "./types";

// ---- 假域件 ---------------------------------------------------------------------

const AGENTS: AgentRow[] = [
  { id: "codex", displayName: "Codex", supportsOauth: true, localSource: "~/.codex/auth.json" },
  {
    id: "claude-code",
    displayName: "Claude Code",
    supportsOauth: true,
    localSource: "~/.claude/.credentials.json",
  },
  { id: "cursor", displayName: "Cursor", supportsOauth: true, localSource: "Cursor state.vscdb" },
  {
    id: "devin-desktop",
    displayName: "Devin Desktop",
    supportsOauth: false,
    localSource: "Devin Desktop state.vscdb",
  },
  {
    id: "kiro",
    displayName: "Kiro",
    supportsOauth: true,
    localSource: "~/.aws/sso/cache/kiro-auth-token.json",
    oauthModes: [
      { id: "portal", label: "Kiro Portal", optionKey: "leg", fields: [] },
      {
        id: "idc",
        label: "AWS IdC",
        optionKey: "leg",
        fields: ["idcRegion", "idcStartUrl"],
      },
    ],
  },
  {
    id: "zcode",
    displayName: "ZCode",
    supportsOauth: true,
    localSource: "~/.zcode/v2/credentials.json",
    oauthModes: [
      { id: "zai", label: "Z.ai", optionKey: "provider", fields: [] },
      { id: "bigmodel", label: "BigModel", optionKey: "provider", fields: [] },
    ],
  },
  {
    id: "antigravity",
    displayName: "Antigravity",
    supportsOauth: true,
    localSource: "Antigravity Keychain / state.vscdb",
  },
  // 同一家既收 OAuth 登录又收 API key（粘贴页贴的裸字符串是一枚 key）。
  {
    id: "opencode",
    displayName: "OpenCode",
    supportsOauth: true,
    supportsApiKey: true,
    localSource: "~/.local/share/opencode/opencode.db",
  },
  // DeepSeek 开放平台：官方客户端 DeepSeek Harness 的登录，额度是钱包余额与花费（金额读数）。
  { id: "deepseek", displayName: "DeepSeek", supportsOauth: true, localSource: "~/.dsh/.credentials.yaml" },
];

/** OpenCode 的一枚 API key 账号：Go 的三条窗口（上游只说何时重置，没有起点）加 Zen 的余额。 */
function opencodeKey(over: Partial<AccountView> = {}): AccountView {
  return account({
    id: "opencode-key",
    agent: "opencode",
    displayName: "svc example",
    email: null,
    createdAt: 900,
    credentialKind: "api-key",
    usage: {
      fetchedAt: NOW,
      windows: [
        {
          key: "five_hour",
          label: "5-hour",
          remainingPercent: 90,
          unit: "percent",
          resetsAt: NOW + 3 * 3600,
        },
        { key: "week", label: "Weekly", remainingPercent: 96, unit: "percent", resetsAt: NOW + 2 * 86400 },
        {
          key: "month",
          label: "Monthly",
          remainingPercent: 98,
          unit: "percent",
          resetsAt: NOW + 20 * 86400,
        },
      ],
      credits: { label: "Zen", remaining: 1234, unlimited: false, unit: "usd-cents" },
    },
    ...over,
  });
}

/**
 * OpenCode 的一个 OAuth 登录：档位与付到的期限出自同一份订阅状态，随额度一起回来
 * （右上角的徽标读 `plan`，左下角读 `subscriptionExpiresAt`）。窗口与余额同那枚 key。
 */
function opencodeLogin(over: Partial<AccountView> = {}): AccountView {
  const key = opencodeKey();
  return {
    ...key,
    id: "opencode-login",
    displayName: "dev@example.com",
    credentialKind: "oauth",
    usage: key.usage
      ? { ...key.usage, plan: "Go", subscriptionExpiresAt: SPLIT_FIVE_HOUR_AT }
      : key.usage,
    ...over,
  };
}

/** DeepSeek 的账号：没有窗口，卡上读的是三行金额（数字是 2026-12-12 真实回答经域层解析后的原值）。 */
function deepseekWallet(over: Partial<AccountView> = {}): AccountView {
  return account({
    id: "deepseek-wallet",
    agent: "deepseek",
    displayName: "dev@example.com",
    email: "dev@example.com",
    createdAt: 950,
    usage: {
      fetchedAt: NOW,
      windows: [],
      moneyReadings: [
        {
          key: "wallets",
          label: "Top-up / bonus balance",
          amounts: [
            { amount: 1.66084516, currency: "CNY" },
            { amount: 0.015803, currency: "CNY" },
          ],
        },
        {
          key: "total_spend",
          label: "Total spent",
          amounts: [{ amount: 260.46864484, currency: "CNY" }],
        },
        {
          key: "recent_spend",
          label: "Spent / requests, last 30 days",
          amounts: [{ amount: 0.135, currency: "CNY" }],
          count: 27,
        },
      ],
    },
    ...over,
  });
}

const NOW = 1763200000;
/** 按类拆开的重置卡两类的过期时刻：固定的未来时刻（2100-01-01 起），真墙钟下才算得出提示。 */
const SPLIT_FIVE_HOUR_AT = 4_102_444_800;
const SPLIT_WEEK_AT = SPLIT_FIVE_HOUR_AT + 16 * 86400 + 3 * 3600;

function account(over: Partial<AccountView>): AccountView {
  return {
    id: "x",
    agent: "codex",
    displayName: "x",
    email: null,
    plan: null,
    createdAt: 0,
    lastUsedAt: null,
    requiresReauth: false,
    isActive: false,
    usage: null,
    ...over,
  };
}

interface FakeDomain {
  rows: AccountView[];
  live: AgentLive[];
}

function seed(): FakeDomain {
  return {
    rows: [
      account({
        id: "codex-main",
        agent: "codex",
        displayName: "Primary Codex",
        email: "primary@example.com",
        plan: "pro",
        createdAt: 1,
        lastUsedAt: NOW - 120,
        isActive: true,
        usage: {
          fetchedAt: NOW,
          plan: "pro",
          windows: [
            {
              key: "five_hour",
              label: "5h",
              remainingPercent: 92,
              unit: "percent",
              resetsAt: NOW + 3 * 3600 + 4 * 60,
            },
            { key: "week", label: "Weekly", remainingPercent: 75, unit: "percent" },
          ],
          credits: { label: "Credits", remaining: 12.5, unlimited: false, unit: "count" },
          resetCredits: 2,
          // 固定的未来时刻（2100-01-01）：提示文案要在真墙钟下才算得出来。
          resetCreditsExpiresAt: 4_102_444_800,
          // 逐张带时刻（真机形状：Codex 的两张隔两周到期），不分窗口，记在空 key 下。
          resetCreditKinds: [
            {
              key: "",
              count: 2,
              expiresAt: 4_102_444_800,
              expiresAtPerCard: [4_102_444_800, 4_102_444_800 + 13 * 86400 + 3600],
            },
          ],
        },
      }),
      account({
        id: "codex-ultra",
        agent: "codex",
        displayName: "Backup Ultra",
        email: "ultra@example.com",
        plan: "ultra",
        createdAt: 2,
        lastUsedAt: NOW - 3600,
        isActive: false,
        usage: {
          fetchedAt: NOW,
          plan: "ultra",
          windows: [
            { key: "five_hour", label: "5h", remainingPercent: 64, unit: "percent" },
            { key: "week", label: "Weekly", remainingPercent: 25, unit: "percent" },
          ],
          resetCredits: 0,
        },
      }),
      account({
        id: "cursor-1",
        agent: "cursor",
        displayName: "Cursor Work",
        email: null,
        plan: "plus",
        createdAt: 3,
        requiresReauth: true,
        isActive: false,
        usage: {
          fetchedAt: NOW,
          plan: "plus",
          windows: [
            { key: "week", label: "Weekly", remainingPercent: 38, unit: "percent" },
          ],
          error: "quota endpoint refused the token",
        },
      }),
      account({
        id: "kiro-credits",
        agent: "kiro",
        // Kiro 的真实落库形状：上游不给用户名，display_name 回写的就是邮箱。
        displayName: "kiro@example.com",
        email: "kiro@example.com",
        plan: "pro",
        createdAt: 4,
        isActive: false,
        usage: {
          fetchedAt: NOW,
          plan: "pro",
          windows: [],
          credits: { label: "Credits", remaining: 12.5, unlimited: false, unit: "count" },
        },
      }),
      account({
        id: "ag-ultra",
        agent: "antigravity",
        displayName: "Example User",
        email: "user@example.com",
        plan: "G1-ULTRA-TIER",
        createdAt: 5,
        lastUsedAt: NOW - 60,
        isActive: true,
        usage: {
          fetchedAt: NOW,
          plan: "G1-ULTRA-TIER",
          windows: [
            {
              key: "gemini-weekly",
              label: "Gemini Models · Weekly Limit",
              remainingPercent: 63,
              unit: "percent",
              resetsAt: NOW + 6 * 86400 + 7 * 3600,
            },
            {
              key: "gemini-5h",
              label: "Gemini Models · Five Hour Limit",
              remainingPercent: 84,
              unit: "percent",
              resetsAt: NOW + 2 * 3600 + 40 * 60,
            },
            {
              key: "claude-weekly",
              label: "Claude and GPT models · Weekly Limit",
              remainingPercent: 99,
              unit: "percent",
              resetsAt: NOW + 6 * 86400 + 11 * 3600,
            },
            {
              key: "claude-5h",
              label: "Claude and GPT models · Five Hour Limit",
              remainingPercent: 100,
              unit: "percent",
              resetsAt: NOW + 5 * 3600,
            },
          ],
        },
      }),
    ],
    live: [
      { agent: "codex", identity: "primary@example.com", accountId: "codex-main", source: "cli" },
      { agent: "claude-code", identity: null, accountId: null, source: "cli" },
      { agent: "cursor", identity: null, accountId: null, source: "cli" },
      { agent: "devin-desktop", identity: null, accountId: null, source: "cli" },
      { agent: "kiro", identity: null, accountId: null, source: "cli" },
      { agent: "antigravity", identity: null, accountId: "ag-ultra", source: "keychain" },
    ],
  };
}

const domain = seed();

/**
 * Devin 的一整屏放不下的账号（32 张）：默认排序「当前优先」下按创建时间从新到旧排，
 * 两张要处理的卡创建得最早，都落在列表末尾——托盘跳过来时得把它们滚进视口。
 * 卡高参差不齐（四个窗口 / 一个窗口 / 只有「暂无额度数据」）：列表只能按估高滚到没量过的行。
 */
function manyDevinRows(): AccountView[] {
  const win = (key: string, label: string): UsageWindow => ({
    key,
    label,
    remainingPercent: 50,
    unit: "percent",
  });
  const tall = {
    fetchedAt: NOW,
    plan: "pro" as const,
    windows: [win("five_hour", "5h"), win("week", "Weekly"), win("auto", "Auto"), win("api", "API")],
  };
  const plain = { fetchedAt: NOW, plan: "pro" as const, windows: [win("five_hour", "5h")] };
  const bare = { fetchedAt: NOW, plan: "pro" as const, windows: [] };
  const rows: AccountView[] = [];
  for (let i = 1; i <= 30; i += 1) {
    rows.push(
      account({
        id: `devin-${String(i).padStart(2, "0")}`,
        agent: "devin-desktop",
        displayName: `Devin ${i}`,
        email: `devin${i}@example.com`,
        plan: "pro",
        createdAt: i + 1,
        usage: i % 5 === 0 ? tall : i % 5 === 1 ? bare : plain,
      }),
    );
  }
  rows.push(
    account({
      id: "devin-reauth",
      agent: "devin-desktop",
      displayName: "Devin Expired",
      email: "expired@devin.example",
      plan: "pro",
      createdAt: 1,
      requiresReauth: true,
    }),
    // 第二张不是额度见底而是读不出读数：额度用完是正常消耗，不算要处理的事（2026-12-07 用户规则）。
    account({
      id: "devin-broken",
      agent: "devin-desktop",
      displayName: "Devin Unreadable",
      email: "unreadable@devin.example",
      plan: "pro",
      createdAt: 0,
      usage: {
        fetchedAt: NOW,
        plan: "pro",
        windows: [],
        error: "usage unavailable: devin loadQuota: HTTP 500",
      },
    }),
  );
  return rows;
}

const calls: Record<string, number> = {
  list: 0,
  reconcile: 0,
  refresh: 0,
  activate: 0,
  remove: 0,
  start: 0,
  finish: 0,
  callback: 0,
  cancel: 0,
  importLocal: 0,
  importToken: 0,
  restart: 0,
};

/** 重渲染脉冲：假桥每次动作边界 +1，读数 JSX 借它重算（普通计数变量不
 * 触发重渲染——波 1 教训的装置版）。 */
const pulse = signal(0);
/** 最近一次调用的参数 dump。 */
const lastCall = signal("none");
/** 最近一条 toast 的按钮文字（没有按钮为 none）：装置不挂 NoticeBand，按钮本身按不到。 */
const toastAction = signal("none");

let activateQueued: ((ok: boolean) => void) | null = null;
let finishQueued: ((ok: boolean) => void) | null = null;
let pendingLogin: LoginStart | null = null;
let lastCallback = "";
let lastToken = "";
let lastStartLogin = "";
let nextRefreshError: string | null = null;
/** 切号后要不要带「重启客户端」的入口：域侧只在要重启才生效的桌面端正开着时才带（D-131）。 */
let offerRestart = false;
let restartQueued: ((result: RestartOutcome | Error) => void) | null = null;
/** 最近一条带按钮的 toast 的那一下：测试经装置动作替用户按。 */
let lastToastAction: (() => void) | null = null;
/** 扣住 start 不放：有的登录（Claude Code）要等几秒才拿得到链接。 */
let holdStart = false;
let startQueued: {
  start: LoginStart;
  resolve: (start: LoginStart) => void;
  reject: (err: string) => void;
} | null = null;

function bump(): void {
  pulse.set(pulse() + 1);
}

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function startInfo(): LoginStart {
  return {
    loginId: "pending-1",
    flow: "local-callback",
    authUrl: "https://auth.example/oauth?redirect_uri=http%3A%2F%2F127.0.0.1%3A1455%2Fcallback",
    userCode: null,
    verificationUri: null,
    intervalSecs: null,
    expiresAt: null,
  };
}

const fakeBridge: AccountsBridge = {
  async list() {
    calls.list += 1;
    bump();
    return clone(domain.rows);
  },
  async reconcile() {
    calls.reconcile += 1;
    bump();
    return clone(domain.live);
  },
  async refresh(id) {
    calls.refresh += 1;
    bump();
    if (nextRefreshError !== null) {
      const err = nextRefreshError;
      nextRefreshError = null;
      throw err;
    }
    const row = domain.rows.find((entry) => entry.id === id);
    return clone(row ?? domain.rows[0]);
  },
  activate(id) {
    calls.activate += 1;
    bump();
    return new Promise<ActivateOutcome>((resolve, reject) => {
      activateQueued = (ok) => {
        if (!ok) {
          reject("switch refused by the client");
          return;
        }
        const agent = domain.rows.find((entry) => entry.id === id)?.agent ?? "codex";
        let previous: string | null = null;
        for (const row of domain.rows) {
          if (row.agent !== agent) continue;
          if (row.isActive) previous = row.id;
          row.isActive = row.id === id;
        }
        domain.live = domain.live.map((entry) =>
          entry.agent === agent ? { ...entry, accountId: id } : entry,
        );
        const target = domain.rows.find((entry) => entry.id === id)!;
        resolve({
          account: clone(target),
          previous,
          target: agent,
          // Antigravity 是唯一取证过「桌面端只在启动时读凭据」的那一家。
          ...(offerRestart && agent === "antigravity"
            ? { clientRestart: { agent, client: "Antigravity" } }
            : {}),
        });
      };
    });
  },
  async remove(id) {
    calls.remove += 1;
    bump();
    domain.rows = domain.rows.filter((entry) => entry.id !== id);
    return null;
  },
  agents() {
    return AGENTS.map((row) => ({ ...row }));
  },
  startLogin(agent, options) {
    calls.start += 1;
    bump();
    lastStartLogin = `${agent}|${JSON.stringify(options ?? null)}`;
    const start = startInfo();
    pendingLogin = start;
    if (!holdStart) return Promise.resolve(clone(start));
    return new Promise<LoginStart>((resolve, reject) => {
      startQueued = { start: clone(start), resolve, reject };
    });
  },
  submitOAuthCallback(loginId, text) {
    calls.callback += 1;
    bump();
    lastCallback = `${loginId}|${text}`;
    return Promise.resolve(null);
  },
  finishLogin(loginId) {
    calls.finish += 1;
    bump();
    void loginId;
    return new Promise<AccountView>((resolve, reject) => {
      finishQueued = (ok) => {
        if (!ok) {
          reject("login was rejected by the provider");
          return;
        }
        const row = account({
          id: "codex-new",
          agent: "codex",
          displayName: "Fresh Login",
          email: "fresh@example.com",
          plan: "team",
          createdAt: 3,
        });
        domain.rows = [...domain.rows, clone(row)];
        resolve(row);
      };
    });
  },
  cancelOAuthLogin(loginId) {
    calls.cancel += 1;
    bump();
    void loginId;
  },
  async importLocal(agent) {
    calls.importLocal += 1;
    bump();
    const row = account({
      id: `${agent}-local`,
      agent,
      displayName: `${agent} (this device)`,
      createdAt: 4,
    });
    domain.rows = [...domain.rows, clone(row)];
    return row;
  },
  async importToken(agent, payload) {
    calls.importToken += 1;
    bump();
    lastToken = `${agent}|${payload}`;
    const row = account({
      id: `${agent}-token`,
      agent,
      displayName: "Token Import",
      createdAt: 5,
      // OpenCode 的粘贴页贴进来的是 API key：域侧建出来的那一行带着种类。
      ...(agent === "opencode" ? { credentialKind: "api-key" as const, displayName: "svc pasted" } : {}),
    });
    domain.rows = [...domain.rows, clone(row)];
    return row;
  },
  // 签到行与动作在 checkIn.test.host.tsx 有自己的装置：这里的账号都没有签到。
  async checkIn() {
    throw new Error("check-in is not part of this fixture");
  },
  async setAutoCheckIn() {
    throw new Error("check-in is not part of this fixture");
  },
  restartClient(id) {
    calls.restart += 1;
    bump();
    lastCall.set(`restart:${id}`);
    // 重启要好几秒：扣住，等装置放行。
    return new Promise<RestartOutcome>((resolve, reject) => {
      restartQueued = (result) => {
        if (result instanceof Error) reject(result.message);
        else resolve(result);
      };
    });
  },
  async useResetCard(): Promise<never> {
    throw new Error("spending a reset card is not part of this fixture");
  },
};

// ---- 装置动作（host 事件通道） ---------------------------------------------------

const VERIFY_ERROR =
  "usage unavailable: antigravity: VALIDATION_REQUIRED: Your current account is not eligible for Antigravity. Verify your account to continue. Alternatively, try signing in with another personal Google account.";
const VERIFY_ACTION = {
  label: "Verify your account",
  url: "https://accounts.google.com/v3/signin/continue?plt=REDACTED",
};

const harnessActions: Record<string, () => void> = {
  "activate-ok": () => activateQueued?.(true),
  "activate-err": () => activateQueued?.(false),
  "restart-offer-on": () => {
    offerRestart = true;
  },
  // 同一家再放一个账号，才有号可切。
  "antigravity-second-account": () => {
    domain.rows = [
      ...domain.rows,
      account({
        id: "ag-second",
        agent: "antigravity",
        displayName: "Second Antigravity",
        email: "second@example.com",
        createdAt: 6,
      }),
    ];
    void state.load();
  },
  "restart-ok": () => restartQueued?.({ restarted: true, reapplied: false, warning: null }),
  "restart-ok-rewritten": () => restartQueued?.({ restarted: true, reapplied: true, warning: null }),
  "restart-did-not-quit": () =>
    restartQueued?.({
      restarted: false,
      reapplied: false,
      warning:
        "Antigravity did not quit within 30 seconds (a confirmation may be open in it); the account is switched, so restart it yourself when you are ready",
    }),
  "restart-err": () => restartQueued?.(new Error("account not found: ag-second")),
  "run-toast-action": () => lastToastAction?.(),
  "cursor-logout": () => {
    domain.rows = domain.rows.map((row) =>
      row.agent === "cursor" ? { ...row, isActive: false } : row,
    );
    domain.live = domain.live.map((row) =>
      row.agent === "cursor" ? { ...row, identity: null, accountId: null } : row,
    );
  },
  "finish-ok": () => finishQueued?.(true),
  "finish-err": () => finishQueued?.(false),
  "start-hold": () => {
    holdStart = true;
  },
  "start-release": () => {
    holdStart = false;
    const queued = startQueued;
    startQueued = null;
    queued?.resolve(queued.start);
  },
  "start-fail": () => {
    holdStart = false;
    const queued = startQueued;
    startQueued = null;
    queued?.reject("no claude command on this machine");
  },
  "loading-on": () => {
    state.loading.set(true);
  },
  "loading-off": () => {
    state.loading.set(false);
  },
  "set-error": () => {
    state.error.set("list load failed from domain");
  },
  "refresh-err-401": () => {
    nextRefreshError = "login required: credential rejected: HTTP 401";
  },
  "refresh-err-403": () => {
    nextRefreshError = "usage unavailable: HTTP 403 Forbidden";
  },
  "zcode-reset-kinds": () => {
    // 一个按类拆开的 ZCode 账号（5 小时 1 张 + 周 4 张）：提示每张卡一行。
    domain.rows = [
      ...domain.rows,
      account({
        id: "zcode-kinds",
        agent: "zcode",
        displayName: "Split Resets",
        email: "split@zcode.example",
        plan: "GLM Coding Max",
        createdAt: 9,
        usage: {
          fetchedAt: NOW,
          plan: "GLM Coding Max",
          windows: [
            { key: "five_hour", label: "5h", remainingPercent: 45, unit: "percent" },
            { key: "week", label: "Weekly", remainingPercent: 88, unit: "percent" },
          ],
          resetCredits: 5,
          resetCreditsExpiresAt: SPLIT_FIVE_HOUR_AT,
          resetCreditKinds: [
            { key: "five_hour", count: 1, expiresAt: SPLIT_FIVE_HOUR_AT, expiresAtPerCard: [SPLIT_FIVE_HOUR_AT] },
            // 真机形状：4 张周卡里 3 张同一秒到期、1 张晚 5 天（同一时刻的并成一行、注明张数）。
            {
              key: "week",
              count: 4,
              expiresAt: SPLIT_WEEK_AT,
              expiresAtPerCard: [
                SPLIT_WEEK_AT,
                SPLIT_WEEK_AT,
                SPLIT_WEEK_AT,
                SPLIT_WEEK_AT + 5 * 86400,
              ],
            },
          ],
        },
      }),
    ];
    void state.load();
  },
  "antigravity-reset-kinds": () => {
    // 一个手里有重置卡的 Antigravity 账号：明细照域层的拆法，按每张卡回满的窗口分四类
    // （真实账号里还没出现过重置卡，形状取自官方客户端内嵌的服务端定义）。原有的那个
    // Antigravity 账号照真实账号现在的样子：汇总读到了，一张也没有，是 0 张。
    const agUltra = domain.rows.find((entry) => entry.id === "ag-ultra");
    if (agUltra?.usage) {
      agUltra.usage = { ...agUltra.usage, resetCredits: 0, resetCreditKinds: [] };
    }
    domain.rows = [
      ...domain.rows,
      account({
        id: "antigravity-banked",
        agent: "antigravity",
        displayName: "Banked Resets",
        email: "banked@example.com",
        plan: "G1-ULTRA-TIER",
        createdAt: 11,
        usage: {
          fetchedAt: NOW,
          plan: "G1-ULTRA-TIER",
          windows: [
            {
              key: "gemini-weekly",
              label: "Gemini Models · Weekly",
              remainingPercent: 89,
              unit: "percent",
              resetsAt: NOW + 6 * 86400 + 18 * 3600,
            },
            {
              key: "gemini-5h",
              label: "Gemini Models · 5h",
              remainingPercent: 88,
              unit: "percent",
              resetsAt: NOW + 4 * 3600 + 32 * 60,
            },
          ],
          resetCredits: 5,
          resetCreditsExpiresAt: SPLIT_FIVE_HOUR_AT,
          resetCreditKinds: [
            {
              key: "five_hour",
              count: 2,
              expiresAt: SPLIT_FIVE_HOUR_AT,
              expiresAtPerCard: [SPLIT_FIVE_HOUR_AT, SPLIT_FIVE_HOUR_AT],
            },
            { key: "week", count: 1, expiresAt: SPLIT_WEEK_AT, expiresAtPerCard: [SPLIT_WEEK_AT] },
            // 两个窗口都回满的那张没有自己的叫法，跟归不了类的一样统称「重置卡」。
            { key: "five_hour+week", count: 1, expiresAt: SPLIT_WEEK_AT, expiresAtPerCard: [SPLIT_WEEK_AT] },
            // 归不了类、也没给到期时刻的那张：只在张数里。
            { key: "unknown", count: 1 },
          ],
        },
      }),
    ];
    void state.load();
  },
  "subscription-expiry": () => {
    // 两个带订阅到期的账号：一个还早（2100-01-01，跨年只写日），一个早已过期（装置 NOW 之后一分钟）。
    const dated = (id: string, subscriptionExpiresAt: number): void => {
      const row = domain.rows.find((entry) => entry.id === id);
      if (row?.usage) row.usage = { ...row.usage, subscriptionExpiresAt };
    };
    dated("codex-main", SPLIT_FIVE_HOUR_AT);
    dated("codex-ultra", NOW + 60);
    void state.load();
  },
  "nameless-account": () => {
    // 一个连邮箱都没拿到的 Kiro 账号：display_name 是 from_login 兜底写的 agent id。
    domain.rows = [
      ...domain.rows,
      account({
        id: "kiro-nameless",
        agent: "kiro",
        displayName: "kiro",
        email: null,
        plan: "pro",
        createdAt: 10,
        usage: { fetchedAt: NOW, plan: "pro", windows: [] },
      }),
    ];
    void state.load();
  },
  "many-devin-accounts": () => {
    domain.rows = [...domain.rows, ...manyDevinRows()];
    void state.load();
  },
  "antigravity-mixed-heights": () => {
    const agErr =
      'usage unavailable: antigravity retrieveUserQuotaSummary: HTTP 403 {\n  "error": {\n    "code": 403,\n    "message": "You do not have a valid license of this product. Please contact your administrator or upgrade your plan to continue using this service.",\n    "status": "PERMISSION_DENIED"\n  }\n}';
    domain.rows = [
      ...domain.rows,
      account({
        id: "ag-err-1",
        agent: "antigravity",
        displayName: "Kodram Dritken",
        email: "dritkenkodram5580@gmail.com",
        createdAt: 4,
        usage: { fetchedAt: NOW, windows: [], error: agErr },
      }),
      account({
        id: "ag-err-2",
        agent: "antigravity",
        displayName: "Dmitri Amran",
        email: "amrandmitri921@gmail.com",
        createdAt: 3,
        usage: { fetchedAt: NOW, windows: [], error: agErr },
      }),
      account({
        id: "ag-pro",
        agent: "antigravity",
        displayName: "Girendar Mukhiya",
        email: "mukhiyagirendar@gmail.com",
        plan: "PRO",
        createdAt: 2,
        usage: {
          fetchedAt: NOW,
          plan: "PRO",
          windows: [
            {
              key: "gemini-weekly",
              label: "Gemini Models · Weekly Limit",
              remainingPercent: 100,
              unit: "percent",
              resetsAt: NOW + 7 * 86400,
            },
            {
              key: "gemini-5h",
              label: "Gemini Models · Five Hour Limit",
              remainingPercent: 100,
              unit: "percent",
              resetsAt: NOW + 5 * 3600,
            },
          ],
        },
      }),
    ];
    void state.load();
  },
  // 真机 2026-12-08：待验证的 Antigravity 账号。原因与入口都是上游给的（链接里的令牌换成了 REDACTED）。
  // 这一页只留它一张：行高由这张卡定，入口来了走了行高怎么变才量得出来。
  "quota-fails-without-a-step": () => {
    domain.rows = [
      ...domain.rows.filter((entry) => entry.agent !== "antigravity"),
      account({
        id: "ag-verify",
        agent: "antigravity",
        displayName: "Needs Verification",
        email: "verify@example.com",
        createdAt: 1,
        usage: { fetchedAt: NOW, windows: [], error: VERIFY_ERROR },
      }),
    ];
    void state.load();
  },
  // 同一张卡、同一次读取，只多了处理入口：读数比较要看得见这一项，卡片才会跟着变。
  "quota-step-arrives": () => {
    const row = domain.rows.find((entry) => entry.id === "ag-verify");
    if (row?.usage) row.usage = { ...row.usage, action: VERIFY_ACTION };
    void state.load();
  },
  "quota-step-leaves": () => {
    const row = domain.rows.find((entry) => entry.id === "ag-verify");
    if (row?.usage) {
      const { action: _gone, ...rest } = row.usage;
      row.usage = rest;
    }
    void state.load();
  },
  // OpenCode 的 API key 账号从外面来到列表里（不动种子，别的用例的计数不受影响）。
  "opencode-key-arrives": () => {
    domain.rows = [...domain.rows, opencodeKey()];
    void state.load();
  },
  // OpenCode 的两种账号一起来到列表里：登录带着档位与付到的期限，API key 那一行两样都没有。
  "opencode-arrives": () => {
    domain.rows = [...domain.rows, opencodeLogin(), opencodeKey()];
    void state.load();
  },
  // DeepSeek 的账号从外面来到列表里：没有窗口，卡上读的是三行金额。
  "deepseek-arrives": () => {
    domain.rows = [...domain.rows, deepseekWallet()];
    void state.load();
  },
  // 同一张卡、同一次读取，只有近 30 天那一行变了：读数比较要看得见金额读数，卡片才会跟着变。
  "deepseek-spends": () => {
    const row = domain.rows.find((entry) => entry.id === "deepseek-wallet");
    if (row?.usage) {
      const readings = row.usage.moneyReadings ?? [];
      row.usage = {
        ...row.usage,
        moneyReadings: readings.map((reading) =>
          reading.key === "recent_spend"
            ? { ...reading, amounts: [{ amount: 2.5, currency: "CNY" }], count: 41 }
            : reading
        ),
      };
    }
    void state.load();
  },
  // 那枚 key 被上游拒了：行上标出凭据失效。
  "opencode-key-expires": () => {
    domain.rows = domain.rows.map((row) =>
      row.id === "opencode-key" ? { ...row, requiresReauth: true } : row,
    );
    void state.load();
  },
  "reauth-opencode-key": () => {
    state.reauth("opencode-key");
  },
  // 托盘跳进账号页（下拉窗顶栏的「N 项需关注」就是这条路）：装置把壳层那一步直接走一遍。
  "jump-devin-reauth": () => {
    focusWorkbenchFromTray("devin-desktop", "devin-reauth", state);
  },
  "jump-devin-broken": () => {
    focusWorkbenchFromTray("devin-desktop", "devin-broken", state);
  },
  // 跳过来的路上那张卡已经没了。
  "jump-devin-gone": () => {
    focusWorkbenchFromTray("devin-desktop", "devin-gone", state);
  },
  // 壳正显示着别的页面：账号页从此按保活页的方式挂（lazy），行冻结在隐藏前的样子。
  "leave-accounts-page": () => {
    lazyPage.set(true);
    setCurrentPage("my_skills");
  },
  "last-call": () => {
    lastCall.set(
      `callback=${lastCallback === "" ? "none" : lastCallback} token=${
        lastToken === "" ? "none" : lastToken
      } pending=${pendingLogin?.loginId ?? "none"} start=${
        lastStartLogin === "" ? "none" : lastStartLogin
      }`,
    );
  },
  reset: () => {
    const fresh = seed();
    domain.rows = fresh.rows;
    domain.live = fresh.live;
    for (const key of Object.keys(calls)) calls[key] = 0;
    lastCallback = "";
    lastToken = "";
    lastStartLogin = "";
    nextRefreshError = null;
    pendingLogin = null;
    activateQueued = null;
    finishQueued = null;
    offerRestart = false;
    restartQueued = null;
    lastToastAction = null;
    toastAction.set("none");
    holdStart = false;
    startQueued = null;
    savedAccountOrder.set({});
    state.accountOrder.set({});
    lastCall.set("none");
    bump();
  },
};

host.on("harness", (data) => {
  const action = (data as { action?: string } | null)?.action;
  if (action !== undefined) harnessActions[action]?.();
});

// ---- 装置 ---------------------------------------------------------------------

// 自动刷新周期与账号排序的持久化在装置里走内存：测试不碰真实 gui_prefs.json（不写
// $HOME），只留「本次会话最后一次保存的值」，由 prefs 读数行断言。
const savedAutoRefreshMs = signal<number | null>(null);
const autoRefreshPrefs: AutoRefreshPrefs = {
  load: () => savedAutoRefreshMs(),
  save: (ms) => savedAutoRefreshMs.set(ms),
};

const savedAccountOrder = signal<AccountOrderMap>({});
const accountOrderPrefs: AccountOrderPrefs = {
  load: () => savedAccountOrder(),
  save: (order) => savedAccountOrder.set(order),
};

const state = createAccountsState(fakeBridge, autoRefreshPrefs, undefined, accountOrderPrefs);
/** 账号页是不是保活页：true 时只有 currentPage 是 accounts 才跟着状态走（同真壳）。 */
const lazyPage = signal(false);

/** 读数行：计数（借 pulse 重算）+ 对话框切面（直接读 state 的 signal）。 */
function Readout(): JSX.Element {
  return (
    <Text testID="host-readout" style={{ fontSize: 10 }}>
      {`list:${calls.list} reconcile:${calls.reconcile} activate:${calls.activate} refresh:${calls.refresh} start:${calls.start} finish:${calls.finish} callback:${calls.callback} cancel:${calls.cancel} import:${calls.importLocal} token:${calls.importToken} dialog:${
        state.add.agent() ?? "closed"
      }:${state.add.step()}:${state.add.busy() ?? "idle"} p:${pulse()} restart:${
        calls.restart
      } offer:${state.restartOffer()?.client ?? "-"}:${
        state.restartOffer()?.busy === true ? "busy" : "idle"
      } action:${toastAction()}`}
    </Text>
  );
}

/** 添加/导入的成功反馈走 notify 频道的 toast（页面横幅只留切换与错误）。
 * 装置把它镜像成文本供 texts() 断言：不挂 NoticeBand——它的卡片盖在页面
 * 顶部，会挡住工具栏按钮的命中测试。 */
function NoticeMirror(): JSX.Element {
  const message = signal("none");
  effect(() =>
    subscribeNotify((request) => {
      message.set(request.message);
      toastAction.set(request.action?.label ?? "none");
      lastToastAction = request.action?.run ?? null;
    }),
  );
  return (
    <Text testID="host-notice" style={{ fontSize: 10 }}>
      {message()}
    </Text>
  );
}

function App(): JSX.Element {
  return (
    <View style={{ position: "relative", display: "flex", flexDirection: "column", height: "100%" }}>
      <Readout />
      <Text testID="host-auto-refresh-pref" style={{ fontSize: 10 }}>
        {`prefs:${savedAutoRefreshMs() ?? "off"}`}
      </Text>
      <Text testID="host-account-order" style={{ fontSize: 10 }}>
        {`order:${Object.entries(savedAccountOrder())
          .map(([agent, ids]) => `${agent}=${ids.join(",")}`)
          .join(";")}`}
      </Text>
      <NoticeMirror />
      <Text testID="host-landing" style={{ fontSize: 10 }}>
        {`reveal:${state.revealAccountId() ?? "-"} agent:${state.selected() ?? "-"} query:${state.searchQuery()} filter:${state.filter()}`}
      </Text>
      <Text testID="host-last" style={{ fontSize: 10 }}>
        {lastCall()}
      </Text>
      <View style={{ display: "flex", flexDirection: "row", flex: 1, minHeight: 0 }}>
        <View style={{ width: 176, padding: 8, flexShrink: 0 }}>
          <AccountsProviderMenu collapsed={false} />
        </View>
        <View style={{ display: "flex", flex: 1, minWidth: 0, minHeight: 0 }}>
          <AccountsWorkbench state={state} lazy={lazyPage()} />
        </View>
      </View>
      <DialogHost />
    </View>
  );
}

export default App;

mount(App);
