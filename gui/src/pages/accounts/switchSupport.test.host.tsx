// 「能不能切号」的无头测试装置（checkIn.test.host.tsx 同款样板）：一家能切的
// （Codex）与一家切不了的（WorkBuddy，登录由客户端自己保管）各带着账号，两家都读不到
// 在役。工作台与托盘下拉窗共用一份 state，装置动作在两个面之间切换。
// 不触文件系统、不打真网、不写 $HOME。

import { Text, View, effect, host, mount, signal, type JSX } from "nsh";
import { subscribeNotify } from "../../shell/events";
import { AccountsWorkbench } from "./index";
import { QuotaPopoverPanel } from "./quotaPopover";
import { AccountsProviderMenu } from "./rail";
import { createAccountsState } from "./state";
import type { AccountsBridge } from "./bridge";
import type { AutoRefreshPrefs } from "./prefs";
import type { AccountView, ActivateOutcome, AgentLive, AgentRow } from "./types";

const AGENTS: AgentRow[] = [
  { id: "codex", displayName: "Codex", supportsOauth: true, localSource: "~/.codex/auth.json" },
  {
    id: "workbuddy",
    displayName: "Workbuddy CN",
    supportsOauth: true,
    localSource: "CodeBuddyExtension auth/workbuddy-desktop.info",
  },
];

/** 起始墙钟（Unix 秒）。 */
const T0 = 1_763_200_000;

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
    usage: {
      fetchedAt: T0,
      windows: [{ key: "five_hour", label: "5h", remainingPercent: 80, unit: "percent" }],
    },
    supportsSwitch: true,
    ...over,
  };
}

function seed(): AccountView[] {
  return [
    account({ id: "codex-main", displayName: "Codex Main" }),
    account({
      id: "codex-alt",
      displayName: "Codex Backup",
      usage: {
        fetchedAt: T0,
        windows: [{ key: "five_hour", label: "5h", remainingPercent: 50, unit: "percent" }],
      },
    }),
    // 手写的「切不了」的两行（域侧现在每一家都能切）：只验页面怎么读这一位。
    account({
      id: "wb-main",
      agent: "workbuddy",
      displayName: "MR. XIE",
      supportsSwitch: false,
    }),
    account({
      id: "wb-alt",
      agent: "workbuddy",
      displayName: "Backup Buddy",
      supportsSwitch: false,
      usage: {
        fetchedAt: T0,
        windows: [{ key: "five_hour", label: "5h", remainingPercent: 40, unit: "percent" }],
      },
    }),
  ];
}

const LIVE: AgentLive[] = [
  { agent: "codex", identity: null, accountId: null, source: "cli" },
  // WorkBuddy 客户端开着凭据保护：读不到它在服务谁，哪张卡都不是「当前」。
  { agent: "workbuddy", identity: null, accountId: null, source: "cli" },
];

let rows = seed();

const calls = { activate: 0, list: 0 };
/** 重渲染脉冲：假桥每次动作边界 +1，读数 JSX 借它重算（普通计数变量不触发重渲染）。 */
const pulse = signal(0);

function bump(): void {
  pulse.set(pulse() + 1);
}

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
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
    bump();
    return clone(rows.find((row) => row.id === id)!);
  },
  async activate(id) {
    calls.activate += 1;
    bump();
    const agent = rows.find((row) => row.id === id)?.agent ?? "codex";
    let previous: string | null = null;
    rows = rows.map((row) => {
      if (row.agent !== agent) return row;
      if (row.isActive) previous = row.id;
      return { ...row, isActive: row.id === id };
    });
    const account = clone(rows.find((row) => row.id === id)!);
    const outcome: ActivateOutcome = { account, previous, target: agent };
    return outcome;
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
  async useResetCard(): Promise<never> {
    throw new Error("spending a reset card is not part of this fixture");
  },
};

// ---- 装置动作（host 事件通道） ---------------------------------------------------

/** 现在显示哪个面：账号工作台，或托盘的额度下拉窗。 */
const surface = signal<"workbench" | "popover">("workbench");

const harnessActions: Record<string, () => void> = {
  load: () => {
    void state.load();
  },
  popover: () => {
    surface.set("popover");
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

/** 读数行：调用计数（借 pulse 重算）。 */
function Readout(): JSX.Element {
  return (
    <Text testID="host-readout" style={{ fontSize: 10 }}>
      {`activate:${calls.activate} list:${calls.list}:${pulse()}`}
    </Text>
  );
}

/** 成功反馈走 notify 频道的 toast：镜像成文本供断言（不挂 NoticeBand，它的卡片会挡住命中测试）。 */
function NoticeMirror(): JSX.Element {
  const message = signal("none");
  effect(() => subscribeNotify((request) => message.set(`${request.tone}:${request.message}`)));
  return (
    <Text testID="host-notice" style={{ fontSize: 10 }}>
      {message()}
    </Text>
  );
}

function Popover(): JSX.Element {
  effect(() => {
    state.start();
    state.reconcileLive();
  });
  return (
    <View style={{ display: "flex", flexDirection: "column", padding: 12 }}>
      <QuotaPopoverPanel
        state={state}
        active={true}
        capturing={false}
        shareBusy={false}
        onShareLongShot={() => {}}
        onOpenWorkbench={() => {}}
        onOpenAdd={() => {}}
        onReauthAccount={() => {}}
      />
    </View>
  );
}

function App(): JSX.Element {
  return (
    <View style={{ position: "relative", display: "flex", flexDirection: "column", height: "100%" }}>
      <Readout />
      <NoticeMirror />
      <If when={surface() === "workbench"} else={<Popover />}>
        <View style={{ display: "flex", flexDirection: "row", flex: 1, minHeight: 0 }}>
          <View style={{ width: 176, padding: 8, flexShrink: 0 }}>
            <AccountsProviderMenu collapsed={false} />
          </View>
          <View style={{ display: "flex", flex: 1, minWidth: 0, minHeight: 0 }}>
            <AccountsWorkbench state={state} />
          </View>
        </View>
      </If>
    </View>
  );
}

export default App;

mount(App);
