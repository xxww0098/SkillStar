// 花掉重置卡的无头测试装置（checkIn.test.host.tsx 同款样板）：能花卡的两家（Codex 只有合计、
// ZCode 按类分两种）各带着账号，外加一家只读的（Antigravity）与手里没卡的作对照；再有一个
// 只有点数与重置卡的账号走「合计的那一行」。假桥按脚本回答花卡，读数 signal 在假桥调用点直接
// set（普通计数变量不触发重渲染）。工作台与托盘下拉窗共用一份 state，装置动作在几个面之间切换。
// 不触文件系统、不打真网、不写 $HOME。

import { Text, View, effect, host, mount, signal, type JSX } from "nsh";
import { DialogHost } from "../../chrome/dialog";
import { subscribeNotify } from "../../shell/events";
import { paletteToken, setThemeMode } from "../../services/themeMode";
import { AccountsWorkbench } from "./index";
import { QuotaPopoverPanel } from "./quotaPopover";
import { AccountsProviderMenu } from "./rail";
import { createAccountsState } from "./state";
import type { AccountsBridge } from "./bridge";
import type { AutoRefreshPrefs } from "./prefs";
import type {
  AccountView,
  AgentLive,
  AgentRow,
  ResetCardResult,
  UseResetCardOutcome,
} from "./types";

const AGENTS: AgentRow[] = [
  { id: "codex", displayName: "Codex", supportsOauth: true, localSource: "~/.codex/auth.json" },
  { id: "zcode", displayName: "ZCode", supportsOauth: true, localSource: "~/.zcode/auth.json" },
  {
    id: "antigravity",
    displayName: "Antigravity",
    supportsOauth: true,
    localSource: "~/.antigravity/accounts.json",
  },
];

/** 起始墙钟（Unix 秒）。 */
const T0 = 1_763_200_000;
const DAY = 86400;

const CREDITS = { label: "可用积分", remaining: 30876.67, unlimited: false, unit: "count" } as const;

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

function fiveHour(remainingPercent: number) {
  return { key: "five_hour", label: "5h", remainingPercent, unit: "percent" } as const;
}

function week(remainingPercent: number) {
  return { key: "week", label: "Weekly", remainingPercent, unit: "percent" } as const;
}

function seed(): AccountView[] {
  let createdAt = T0;
  const fresh = (over: Partial<AccountView>): AccountView => account({ createdAt: createdAt--, ...over });
  return [
    // 只有合计、没有明细：花哪一张由上游挑，确认卡里只有一种。
    fresh({
      id: "codex-main",
      displayName: "Codex Main",
      plan: "pro",
      supportsResetCard: true,
      usage: {
        fetchedAt: T0,
        plan: "pro",
        windows: [week(0)],
        credits: { ...CREDITS },
        resetCredits: 2,
        resetCreditsExpiresAt: T0 + 6 * DAY,
      },
    }),
    // 没有窗口读数、只有点数与重置卡：紧凑卡与列表行走合计的那一行。
    fresh({
      id: "codex-points",
      displayName: "Codex Points",
      supportsResetCard: true,
      usage: { fetchedAt: T0, windows: [], credits: { ...CREDITS }, resetCredits: 1 },
    }),
    // 按类分的两种卡：确认卡里先选用哪一种。
    fresh({
      id: "zcode-main",
      agent: "zcode",
      displayName: "ZCode Main",
      plan: "max",
      supportsResetCard: true,
      usage: {
        fetchedAt: T0,
        windows: [fiveHour(87), week(88)],
        resetCredits: 4,
        resetCreditKinds: [
          { key: "five_hour", count: 2, expiresAtPerCard: [T0 + 10 * DAY] },
          { key: "week", count: 2 },
        ],
      },
    }),
    // 手里一张能用的都没有：读数在，入口不在。
    fresh({
      id: "zcode-empty",
      agent: "zcode",
      displayName: "ZCode Empty",
      supportsResetCard: true,
      usage: {
        fetchedAt: T0,
        windows: [fiveHour(60)],
        resetCredits: 0,
        resetCreditKinds: [],
      },
    }),
    // 这家不能花卡：只有读数与到期时刻。
    fresh({
      id: "agy-main",
      agent: "antigravity",
      displayName: "Antigravity Main",
      usage: {
        fetchedAt: T0,
        windows: [fiveHour(12), week(40)],
        resetCredits: 3,
        resetCreditKinds: [{ key: "five_hour+week", count: 3 }],
      },
    }),
  ];
}

const LIVE: AgentLive[] = AGENTS.map((row) => ({
  agent: row.id,
  identity: null,
  accountId: null,
  source: "cli",
}));

let rows = seed();

const calls = { use: 0, list: 0, refresh: 0 };
/** 重渲染脉冲：假桥每次动作边界 +1，读数 JSX 借它重算。 */
const pulse = signal(0);
/** 最近一次调用。 */
const lastCall = signal("none");

/** 下一次花卡怎么收场；没脚本时照常花掉。 */
let next: { result: ResetCardResult; note?: string; stale?: boolean } | null = null;
let nextError: string | null = null;
/** 扣住花卡不放：有的测试要看在途时入口是否锁住。 */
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

/**
 * 照域侧花完之后重读回来的样子：花哪一种，它回满的那个窗口回到 100%，那一类少一张。
 * 不分窗口的卡（key 为空）回满全部窗口。读数没读回来时（stale）数字照旧，只带上原因。
 */
function spentRow(row: AccountView, window: string, note: string | undefined, stale: boolean): AccountView {
  const usage = row.usage;
  if (usage === null || usage === undefined) return row;
  if (stale) {
    return { ...row, usage: { ...usage, fetchedAt: usage.fetchedAt + 1, error: note ?? null } };
  }
  const refilled = usage.windows.map((entry) =>
    window === "" || entry.key === window ? { ...entry, remainingPercent: 100 } : entry,
  );
  const kinds = Array.isArray(usage.resetCreditKinds)
    ? usage.resetCreditKinds.map((kind) =>
        window === "" || kind.key === window ? { ...kind, count: kind.count - 1 } : kind,
      )
    : usage.resetCreditKinds;
  return {
    ...row,
    usage: {
      ...usage,
      fetchedAt: usage.fetchedAt + 1,
      windows: refilled,
      resetCredits: Math.max(0, (usage.resetCredits ?? 0) - 1),
      resetCreditKinds: kinds,
    },
  };
}

async function useResetCard(id: string, window: string): Promise<UseResetCardOutcome> {
  calls.use += 1;
  lastCall.set(`use:${id}:${window === "" ? "any" : window}`);
  const scripted = next;
  const error = nextError;
  next = null;
  nextError = null;
  if (error !== null) throw error;
  if (hold) {
    await new Promise<void>((resolve) => {
      held = resolve;
    });
  }
  bump();
  const row = rows.find((entry) => entry.id === id);
  if (row === undefined) throw new Error("no such account");
  const result = scripted?.result ?? "spent";
  const spent = result === "spent";
  rows = rows.map((entry) =>
    entry.id === id && spent
      ? spentRow(entry, window, scripted?.note, scripted?.stale === true)
      : entry,
  );
  return { account: rowOf(id), result, note: spent ? (scripted?.note ?? null) : null };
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
    return { account: rowOf(id), previous: null, target: "codex" };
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
  async checkIn(): Promise<never> {
    throw new Error("check-in is not part of this fixture");
  },
  async setAutoCheckIn(): Promise<never> {
    throw new Error("check-in is not part of this fixture");
  },
  async restartClient(): Promise<never> {
    throw new Error("a client restart is not part of this fixture");
  },
  useResetCard,
};

// ---- 装置动作（host 事件通道） ---------------------------------------------------

/** 现在显示哪个面：账号工作台、托盘的额度下拉窗，或截长图的那扇窗。 */
const surface = signal<"workbench" | "popover" | "shot">("workbench");

const harnessActions: Record<string, () => void> = {
  "next-spent": () => {
    next = { result: "spent" };
  },
  "next-stale": () => {
    next = { result: "spent", stale: true, note: "usage unavailable: HTTP 500" };
  },
  "next-unconfirmed": () => {
    next = { result: "unconfirmed" };
  },
  "next-nothing": () => {
    next = { result: "nothing_to_reset" };
  },
  "next-no-credit": () => {
    next = { result: "no_credit" };
  },
  "next-already": () => {
    next = { result: "already_redeemed" };
  },
  "next-err": () => {
    nextError = "usage unavailable: HTTP 403 forbidden";
  },
  "use-hold": () => {
    hold = true;
  },
  "use-release": () => {
    hold = false;
    const queued = held;
    held = null;
    queued?.();
  },
  load: () => {
    void state.load();
  },
  popover: () => {
    surface.set("popover");
  },
  shot: () => {
    surface.set("shot");
  },
  "theme-paper": () => {
    setThemeMode("paper");
  },
  "theme-current": () => {
    setThemeMode("current");
  },
  reset: () => {
    rows = seed();
    calls.use = 0;
    calls.list = 0;
    calls.refresh = 0;
    next = null;
    nextError = null;
    hold = false;
    held = null;
    lastCall.set("none");
    surface.set("workbench");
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
      {`use:${calls.use} refresh:${calls.refresh} list:${calls.list} last:${lastCall()}:${pulse()}`}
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

function Popover(props: { capturing: boolean }): JSX.Element {
  effect(() => {
    state.start();
    state.reconcileLive();
  });
  return (
    <View style={{ display: "flex", flexDirection: "column", padding: 12 }}>
      <QuotaPopoverPanel
        state={state}
        active={true}
        capturing={props.capturing}
        shareBusy={false}
        onShareLongShot={() => {}}
        onOpenWorkbench={() => {}}
        onOpenAdd={() => {}}
        onReauthAccount={() => {}}
        onUseResetCard={(id) => {
          // 照托盘窗宿主（shell/trayQuotaWindow.tsx）的做法：确认卡只画在主窗，先回工作台再问。
          // 截长图那扇窗本不该走到这里：真宿主不给这个回调，装置给了才看得出有没有漏。
          lastCall.set(`${props.capturing ? "shot" : "popover"}:${id}`);
          bump();
          if (!props.capturing) {
            surface.set("workbench");
            state.requestUseResetCard(id);
          }
        }}
      />
    </View>
  );
}

function App(): JSX.Element {
  return (
    <View
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "column",
        height: "100%",
        // 铺页面底色：切到浅色主题出图时，页面与确认卡是同一套主题。
        backgroundColor: paletteToken("bg"),
      }}
    >
      <Readout />
      <NoticeMirror />
      <If when={surface() === "workbench"} else={<Popover capturing={surface() === "shot"} />}>
        <View style={{ display: "flex", flexDirection: "row", flex: 1, minHeight: 0 }}>
          <View style={{ width: 176, padding: 8, flexShrink: 0 }}>
            <AccountsProviderMenu collapsed={false} />
          </View>
          <View style={{ display: "flex", flex: 1, minWidth: 0, minHeight: 0 }}>
            <AccountsWorkbench state={state} />
          </View>
        </View>
      </If>
      <DialogHost />
    </View>
  );
}

export default App;

mount(App);
