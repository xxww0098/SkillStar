// 签到行与签到动作的无头测试装置（accounts.test.host.tsx 同款样板）：有签到的一家
// （Qoder CN）五个账号各带着一种答案，外加一个没有签到的 Codex 账号作对照。假桥按脚本
// 回答签到，读数 signal 在假桥调用点直接 set（普通计数变量不触发重渲染）。
// 不触文件系统、不打真网、不写 $HOME。

import { Text, View, effect, host, mount, signal, type JSX } from "nsh";
import { subscribeNotify } from "../../shell/events";
import { AccountsWorkbench } from "./index";
import { AccountsProviderMenu } from "./rail";
import { createAccountsState } from "./state";
import type { AccountsBridge } from "./bridge";
import type { AutoRefreshPrefs } from "./prefs";
import type { AccountView, AgentLive, AgentRow, CheckInOutcome, CheckInState } from "./types";

const AGENTS: AgentRow[] = [
  { id: "codex", displayName: "Codex", supportsOauth: true, localSource: "~/.codex/auth.json" },
  {
    id: "qoder-cn",
    displayName: "Qoder CN",
    supportsOauth: true,
    localSource: "~/.qoder-cn/qoder_oauth_creds.json",
  },
];

/** 起始墙钟（Unix 秒）：测试文件 open 的手动时钟从同一时刻走（整分，分钟钟一拨就翻）。 */
const T0 = 1_763_200_000;
const HOUR = 3600;

function account(over: Partial<AccountView>): AccountView {
  return {
    id: "x",
    agent: "qoder-cn",
    displayName: "x",
    email: null,
    plan: "Pro",
    createdAt: 0,
    lastUsedAt: null,
    requiresReauth: false,
    isActive: false,
    usage: {
      fetchedAt: T0,
      plan: "Pro",
      windows: [
        {
          key: "credits",
          label: "Credits",
          remainingPercent: 40,
          used: 1200,
          total: 2000,
          unit: "count",
        },
      ],
    },
    supportsCheckIn: true,
    autoCheckIn: false,
    checkIn: null,
    ...over,
  };
}

function answer(outcome: CheckInOutcome, over: Partial<CheckInState> = {}): CheckInState {
  return { outcome, at: T0 - 60, askAgainAt: T0 + 23 * HOUR, ...over };
}

function seed(): AccountView[] {
  return [
    account({
      id: "codex-main",
      agent: "codex",
      displayName: "Codex Only",
      plan: "plus",
      supportsCheckIn: false,
    }),
    // 已经领过（在官方客户端里领的也算）。
    account({ id: "qoder-done", displayName: "Checked In", checkIn: answer("done", { credit: 100 }) }),
    // 从没问过。
    account({ id: "qoder-pending", displayName: "Not Asked", checkIn: null }),
    account({
      id: "qoder-failed",
      displayName: "Refused",
      checkIn: answer("failed", {
        askAgainAt: T0 + 1800,
        message: "usage unavailable: HTTP 403 forbidden",
      }),
    }),
    account({
      id: "qoder-none",
      displayName: "No Campaign",
      autoCheckIn: true,
      checkIn: answer("unavailable", { askAgainAt: T0 + 1800 }),
    }),
    // 答案两分钟后就过期：分钟钟翻过去，读数要自己变。
    account({
      id: "qoder-stale",
      displayName: "Runs Out Soon",
      checkIn: answer("done", { credit: 100, askAgainAt: T0 + 120 }),
    }),
  ];
}

const LIVE: AgentLive[] = [
  { agent: "codex", identity: null, accountId: null, source: "cli" },
  { agent: "qoder-cn", identity: null, accountId: null, source: "cli" },
];

let rows = seed();

const calls = { checkIn: 0, auto: 0, refresh: 0, list: 0 };
/** 重渲染脉冲：假桥每次动作边界 +1，读数 JSX 借它重算。 */
const pulse = signal(0);
/** 最近一次调用。 */
const lastCall = signal("none");

/** 下一次签到怎么回答：一条写好的答案，或者一个桥层面的报错。 */
let next: CheckInState | null = null;
let nextError: string | null = null;
/** 扣住签到不放：有的测试要看在途时胶囊是否锁住。 */
let hold = false;
let held: (() => void) | null = null;

function bump(): void {
  pulse.set(pulse() + 1);
}

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function rowOf(id: string): AccountView {
  return clone(rows.find((row) => row.id === id)!);
}

/** 一次签到询问：照域侧的规矩，问到的答案落回账号再交回视图。 */
async function ask(id: string): Promise<AccountView> {
  const error = nextError;
  const scripted = next;
  nextError = null;
  next = null;
  if (error !== null) throw error;
  if (hold) {
    await new Promise<void>((resolve) => {
      held = resolve;
    });
  }
  const now = Math.floor(Date.now() / 1000);
  rows = rows.map((row) =>
    row.id === id && scripted !== null ? { ...row, checkIn: { ...scripted, at: now } } : row,
  );
  return rowOf(id);
}

const fakeBridge: AccountsBridge = {
  async list() {
    calls.list += 1;
    bump();
    return clone(rows);
  },
  async reconcile() {
    return clone(LIVE);
  },
  async refresh(id) {
    calls.refresh += 1;
    bump();
    lastCall.set(`refresh:${id}`);
    return rowOf(id);
  },
  async activate(id) {
    rows = rows.map((row) => ({ ...row, isActive: row.id === id }));
    return { account: rowOf(id), previous: null, target: "qoder-cn" };
  },
  async remove(id) {
    rows = rows.filter((row) => row.id !== id);
    return null;
  },
  agents() {
    return AGENTS.map((row) => ({ ...row }));
  },
  async startLogin(): Promise<never> {
    throw new Error("login is not part of this fixture");
  },
  async submitOAuthCallback() {
    return null;
  },
  async finishLogin(): Promise<never> {
    throw new Error("login is not part of this fixture");
  },
  cancelOAuthLogin() {},
  async importLocal(): Promise<never> {
    throw new Error("import is not part of this fixture");
  },
  async importToken(): Promise<never> {
    throw new Error("import is not part of this fixture");
  },
  async checkIn(id) {
    calls.checkIn += 1;
    bump();
    lastCall.set(`checkin:${id}`);
    return ask(id);
  },
  async setAutoCheckIn(id, enabled) {
    calls.auto += 1;
    bump();
    lastCall.set(`auto:${id}:${enabled}`);
    rows = rows.map((row) => (row.id === id ? { ...row, autoCheckIn: enabled } : row));
    // 打开时域侧立刻签一次（照域侧的规矩：这一次算在开关的调用里，不另记一次「签到」）；
    // 答案还有效的账号这一下不发请求。
    const current = rows.find((row) => row.id === id)?.checkIn;
    const due = enabled && (current == null || Math.floor(Date.now() / 1000) >= current.askAgainAt);
    return due ? ask(id) : rowOf(id);
  },
  async restartClient(): Promise<never> {
    throw new Error("a client restart is not part of this fixture");
  },
  async useResetCard(): Promise<never> {
    throw new Error("spending a reset card is not part of this fixture");
  },
};

// ---- 装置动作（host 事件通道） ---------------------------------------------------

const harnessActions: Record<string, () => void> = {
  "next-claimed": () => {
    next = answer("claimed", { credit: 100 });
  },
  "next-claimed-streak": () => {
    next = answer("claimed", { credit: 100, streak: 52 });
  },
  "next-done": () => {
    next = answer("done", { credit: 100 });
  },
  "next-failed": () => {
    next = answer("failed", { message: "usage unavailable: HTTP 403 forbidden" });
  },
  "next-none": () => {
    next = answer("unavailable");
  },
  "next-notyet": () => {
    next = answer("not_yet");
  },
  "next-err": () => {
    nextError = "usage unavailable: HTTP 500";
  },
  "checkin-hold": () => {
    hold = true;
  },
  "checkin-release": () => {
    hold = false;
    const queued = held;
    held = null;
    queued?.();
  },
  load: () => {
    void state.load();
  },
  reset: () => {
    rows = seed();
    calls.checkIn = 0;
    calls.auto = 0;
    calls.refresh = 0;
    calls.list = 0;
    next = null;
    nextError = null;
    hold = false;
    held = null;
    lastCall.set("none");
    bump();
  },
};

host.on("harness", (data) => {
  const action = (data as { action?: string } | null)?.action;
  if (action !== undefined) harnessActions[action]?.();
});

// ---- 装置 ---------------------------------------------------------------------

const autoRefreshPrefs: AutoRefreshPrefs = {
  load: () => null,
  save: () => {},
};

const state = createAccountsState(fakeBridge, autoRefreshPrefs);

/** 读数行：调用计数（借 pulse 重算）+ 最近一次调用。 */
function Readout(): JSX.Element {
  return (
    <Text testID="host-readout" style={{ fontSize: 10 }}>
      {`checkin:${calls.checkIn} auto:${calls.auto} refresh:${calls.refresh} list:${
        calls.list
      } last:${lastCall()}:${pulse()}`}
    </Text>
  );
}

/** 成功与提示走 notify 频道的 toast：镜像成文本供断言（不挂 NoticeBand，它的卡片会挡住命中测试）。 */
function NoticeMirror(): JSX.Element {
  const message = signal("none");
  effect(() => subscribeNotify((request) => message.set(`${request.tone}:${request.message}`)));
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
      <NoticeMirror />
      <View style={{ display: "flex", flexDirection: "row", flex: 1, minHeight: 0 }}>
        <View style={{ width: 176, padding: 8, flexShrink: 0 }}>
          <AccountsProviderMenu collapsed={false} />
        </View>
        <View style={{ display: "flex", flex: 1, minWidth: 0, minHeight: 0 }}>
          <AccountsWorkbench state={state} />
        </View>
      </View>
    </View>
  );
}

export default App;

mount(App);
