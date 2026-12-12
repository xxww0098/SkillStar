// 全局账号额度下拉窗单测与交互测试：覆盖纯逻辑（分组过滤、备选排序、异常聚合、
// 多显示器边界夹紧定位）、偏好存储桥接，以及面板展开切号 / 隐私脱敏 / 全库刷新 / 空态引导。

import { expect, open, test, type App } from "nsh/test";
import { t, tf } from "../../services/translation";
import {
  seedTrayQuotaPrefs,
  setTrayQuotaEnabled,
  trayQuotaEnabled,
  type TrayQuotaPrefsBridge,
  type TrayQuotaPrefsDto,
} from "../../shell/trayQuotaPrefs";
import {
  QUOTA_POPOVER_BODY_MAX_H,
  QUOTA_POPOVER_MAX_H,
  QUOTA_POPOVER_W,
  accountNeedsAttention,
  buildPopoverAgentGroups,
  computeTrayPopoverOrigin,
  countPopoverAlerts,
  firstPopoverAlert,
} from "./quotaPopoverLogic";
import { qt, qtf } from "./quotaPopoverStrings";
import { maskAccountText } from "./logic";
import type { AccountView, AgentLive, AgentRow, UsageSnapshot, UsageWindow } from "./types";

const HOST = "./quotaPopover.test.host.tsx";

function makeAccount(over: Partial<AccountView>): AccountView {
  return {
    id: "acct-1",
    agent: "codex",
    displayName: "Dev",
    email: "dev@example.com",
    plan: "pro",
    createdAt: 100,
    lastUsedAt: null,
    requiresReauth: false,
    isActive: false,
    usage: null,
    ...over,
  };
}

/** 顶栏分享按钮此刻露的字形：转圈帧 / 呼吸帧 / 勾，都没有就是分享那枚。 */
function shareGlyph(app: App): "spin" | "pulse" | "done" | "share" {
  if (app.shows("id:quota-popover-share-shot-spin")) return "spin";
  if (app.shows("id:quota-popover-share-shot-pulse")) return "pulse";
  if (app.shows("id:quota-popover-share-shot-done")) return "done";
  return "share";
}

/** 分享按钮的不透明度，按整数百分比：原生过的是 f32，0.45 读回来差一点点。 */
function shareOpacity(app: App): number {
  return Math.round((app.viewStyle("id:quota-popover-share-shot")?.opacity ?? 0) * 100);
}

test("buildPopoverAgentGroups keeps configured or live agents only and sorts alternates by quota desc", () => {
  const agents: AgentRow[] = [
    { id: "codex", displayName: "Codex" },
    { id: "grok", displayName: "Grok" },
    { id: "cursor", displayName: "Cursor" },
  ];
  const accounts: AccountView[] = [
    makeAccount({
      id: "cx-serving",
      agent: "codex",
      isActive: true,
      usage: {
        fetchedAt: 1000,
        windows: [{ key: "five_hour", label: "5h", remainingPercent: 55, unit: "percent" }],
      },
    }),
    makeAccount({
      id: "cx-alt-low",
      agent: "codex",
      createdAt: 1,
      usage: {
        fetchedAt: 1000,
        windows: [{ key: "five_hour", label: "5h", remainingPercent: 25, unit: "percent" }],
      },
    }),
    makeAccount({
      id: "cx-alt-high",
      agent: "codex",
      createdAt: 2,
      usage: {
        fetchedAt: 1000,
        windows: [{ key: "five_hour", label: "5h", remainingPercent: 95, unit: "percent" }],
      },
    }),
  ];
  const live: AgentLive[] = [
    { agent: "codex", identity: "dev@example.com", accountId: "cx-serving", source: "cli" },
    { agent: "grok", identity: null, accountId: null, source: "cli" },
    { agent: "cursor", identity: "local@cursor.sh", accountId: null, source: "vscdb" },
  ];

  const groups = buildPopoverAgentGroups(agents, accounts, live);
  // Grok 既无入库账号也无本机登录，自动隐藏不产生空行。
  expect(groups.map((g) => g.agentId)).toEqual(["codex", "cursor"]);
  expect(groups[0].primary?.id).toBe("cx-serving");
  expect(groups[0].primaryServing).toBe(true);
  expect(groups[0].customAccountOrder).toBe(false);
  expect(groups[0].alternates.map((a) => a.id)).toEqual(["cx-alt-high", "cx-alt-low"]);
  expect(groups[1].primary).toBeNull();
  expect(groups[1].customAccountOrder).toBe(false);
  expect(groups[1].untrackedIdentity).toBe("local@cursor.sh");
});

test("buildPopoverAgentGroups applies saved custom account order while keeping serving account primary", () => {
  const agents: AgentRow[] = [{ id: "codex", displayName: "Codex" }];
  const accounts: AccountView[] = [
    makeAccount({
      id: "cx-serving",
      agent: "codex",
      isActive: true,
      createdAt: 1,
      usage: {
        fetchedAt: 1000,
        windows: [{ key: "five_hour", label: "5h", remainingPercent: 55, unit: "percent" }],
      },
    }),
    makeAccount({
      id: "cx-alt-low",
      agent: "codex",
      createdAt: 2,
      usage: {
        fetchedAt: 1000,
        windows: [{ key: "five_hour", label: "5h", remainingPercent: 25, unit: "percent" }],
      },
    }),
    makeAccount({
      id: "cx-alt-high",
      agent: "codex",
      createdAt: 3,
      usage: {
        fetchedAt: 1000,
        windows: [{ key: "five_hour", label: "5h", remainingPercent: 95, unit: "percent" }],
      },
    }),
    makeAccount({
      id: "cx-newcomer",
      agent: "codex",
      createdAt: 4,
      usage: {
        fetchedAt: 1000,
        windows: [{ key: "five_hour", label: "5h", remainingPercent: 75, unit: "percent" }],
      },
    }),
  ];
  const live: AgentLive[] = [
    { agent: "codex", identity: "dev@example.com", accountId: "cx-serving", source: "cli" },
  ];

  // Serving account stays primary; saved order puts cx-alt-low ahead of cx-alt-high; newcomer appends at end.
  const ordered = buildPopoverAgentGroups(agents, accounts, live, {
    codex: ["cx-serving", "cx-alt-low", "cx-alt-high"],
  });
  expect(ordered[0].primary?.id).toBe("cx-serving");
  expect(ordered[0].customAccountOrder).toBe(true);
  expect(ordered[0].alternates.map((a) => a.id)).toEqual([
    "cx-alt-low",
    "cx-alt-high",
    "cx-newcomer",
  ]);

  // When nothing is serving, primary picks the first account in custom order.
  const noServing = buildPopoverAgentGroups(agents, accounts, [{ agent: "codex", accountId: null, source: "cli" }], {
    codex: ["cx-alt-low", "cx-serving", "cx-alt-high"],
  });
  expect(noServing[0].primary?.id).toBe("cx-alt-low");
  expect(noServing[0].alternates.map((a) => a.id)).toEqual([
    "cx-serving",
    "cx-alt-high",
    "cx-newcomer",
  ]);

  // Stale ids that match no stored account keep customAccountOrder false.
  const stale = buildPopoverAgentGroups(agents, accounts, live, { codex: ["deleted-id"] });
  expect(stale[0].customAccountOrder).toBe(false);
  expect(stale[0].alternates.map((a) => a.id)).toEqual([
    "cx-alt-high",
    "cx-newcomer",
    "cx-alt-low",
  ]);
});

test("a client logout or external switch supersedes an older active account row", () => {
  const saved = makeAccount({ id: "old", agent: "cursor", isActive: true });
  const other = makeAccount({ id: "new", agent: "cursor" });
  const group = (live: AgentLive[]) => buildPopoverAgentGroups([], [saved, other], live)[0];
  expect(group([]).primaryServing).toBe(true);
  expect(group([{ agent: "cursor", accountId: null, source: "client" }]).primaryServing).toBe(false);
  expect(group([{ agent: "cursor", accountId: "new", source: "client" }]).primary?.id).toBe("new");
});

test("countPopoverAlerts counts account trouble (reauth, an unreadable quota), never a spent quota", () => {
  const agents: AgentRow[] = [
    { id: "codex", displayName: "Codex" },
    { id: "claude-code", displayName: "Claude Code" },
  ];
  const healthyGroups = buildPopoverAgentGroups(
    agents,
    [
      makeAccount({
        id: "cx",
        agent: "codex",
        isActive: true,
        usage: {
          fetchedAt: 100,
          windows: [
            { key: "five_hour", label: "5h", remainingPercent: 88, unit: "percent" },
            { key: "week", label: "Weekly", remainingPercent: 18, unit: "percent" },
          ],
        },
      }),
    ],
    [],
  );
  expect(countPopoverAlerts(healthyGroups)).toBe(0);

  // 2026-12-07 真机：ZCode 的 5 小时窗口剩 2%、Qoder CN 的积分归零。额度用完是正常消耗，
  // 窗口一重置就回来，不占「需关注」——用户当天看到这两家被标成「2 项需关注」后定的口径。
  const spentGroups = buildPopoverAgentGroups(
    agents,
    [
      makeAccount({
        id: "cx",
        agent: "codex",
        isActive: true,
        usage: {
          fetchedAt: 100,
          windows: [
            { key: "five_hour", label: "5h", remainingPercent: 2, unit: "percent" },
            { key: "credits", label: "Credits", remainingPercent: 0, unit: "percent" },
          ],
        },
      }),
    ],
    [],
  );
  expect(countPopoverAlerts(spentGroups)).toBe(0);

  const reauthGroups = buildPopoverAgentGroups(
    agents,
    [
      makeAccount({
        id: "cc",
        agent: "claude-code",
        isActive: true,
        requiresReauth: true,
      }),
    ],
    [],
  );
  expect(countPopoverAlerts(reauthGroups)).toBe(1);

  // 读不出读数、调度器自己好不了的失败是账号异常：占 1。
  const unreadableGroups = buildPopoverAgentGroups(
    agents,
    [
      makeAccount({
        id: "cc",
        agent: "claude-code",
        isActive: true,
        usage: { fetchedAt: 100, windows: [], error: "usage unavailable: HTTP 403" },
      }),
    ],
    [],
  );
  expect(countPopoverAlerts(unreadableGroups)).toBe(1);
});

test("a transient read failure on top of the last good numbers is not an alert", () => {
  // 2026-12-06 真机：本机代理拒连，反重力这一次读取失败，卡上仍是上一次的读数。
  const transient =
    "provider temporarily unavailable: antigravity loadCodeAssist: request failed: error sending request for url (https://daily-cloudcode-pa.googleapis.com/v1internal:loadCodeAssist): client error (Connect): tunnel error: failed to create underlying connection: tcp connect error: Connection refused (os error 61)";
  const snapshot = (over: Partial<UsageSnapshot>): UsageSnapshot => ({
    fetchedAt: 100,
    windows: [],
    ...over,
  });
  const account = (usage: UsageSnapshot): AccountView => makeAccount({ usage });
  const windows: UsageWindow[] = [
    { key: "week", label: "Gemini Models · Weekly", remainingPercent: 83, unit: "percent" },
  ];

  // 瞬时失败 + 还显示着上次读数：不算（调度器自己会重试）。
  expect(accountNeedsAttention(account(snapshot({ windows, error: transient })))).toBe(false);
  // 卡上只有点数可显示，同样是「还有读数」。
  expect(
    accountNeedsAttention(
      account(
        snapshot({
          credits: { label: "可用积分", remaining: 5, unlimited: false, unit: "count" },
          error: transient,
        }),
      ),
    ),
  ).toBe(false);
  // 瞬时失败 + 没有读数可显示：照旧算。
  expect(accountNeedsAttention(account(snapshot({ error: transient })))).toBe(true);
  // 自己不会好的失败（4xx、解析不了）：有读数也算。
  expect(
    accountNeedsAttention(
      account(snapshot({ windows, error: "usage unavailable: antigravity loadCodeAssist: HTTP 403" })),
    ),
  ).toBe(true);
  // 需重新授权不被瞬时失败盖掉。
  expect(accountNeedsAttention(makeAccount({ requiresReauth: true }))).toBe(true);
  // 额度用完本身不算（窗口剩 0% / 点数归零都是正常消耗），叠着一次还有读数的瞬时失败也不算。
  const spent: UsageWindow[] = [
    { key: "five_hour", label: "5h", remainingPercent: 0, unit: "percent" },
  ];
  expect(accountNeedsAttention(account(snapshot({ windows: spent })))).toBe(false);
  expect(accountNeedsAttention(account(snapshot({ windows: spent, error: transient })))).toBe(false);
  expect(
    accountNeedsAttention(
      account(
        snapshot({
          credits: { label: "可用积分", remaining: 0, unlimited: false, unit: "count" },
        }),
      ),
    ),
  ).toBe(false);
  expect(accountNeedsAttention(account(snapshot({ windows })))).toBe(false);
  expect(accountNeedsAttention(null)).toBe(false);

  // 顶栏胶囊按 Agent 计：反重力那次抖动不占数，读不出读数的那家占 1。
  const groups = buildPopoverAgentGroups(
    [
      { id: "antigravity", displayName: "Antigravity" },
      { id: "codex", displayName: "Codex" },
    ],
    [
      makeAccount({ id: "ag", agent: "antigravity", usage: snapshot({ windows, error: transient }) }),
      makeAccount({ id: "cx", agent: "codex", usage: snapshot({ error: transient }) }),
    ],
    [],
  );
  expect(countPopoverAlerts(groups)).toBe(1);
});

test("firstPopoverAlert is the first group needing attention in list order, and nothing when all is well", () => {
  const agents: AgentRow[] = [
    { id: "codex", displayName: "Codex" },
    { id: "claude-code", displayName: "Claude Code" },
    { id: "antigravity", displayName: "Antigravity" },
  ];
  const healthy = makeAccount({
    id: "cx",
    agent: "codex",
    usage: { fetchedAt: 1, windows: [] },
  });
  const reauth = makeAccount({ id: "cc", agent: "claude-code", requiresReauth: true });
  const broken = makeAccount({
    id: "ag",
    agent: "antigravity",
    usage: {
      fetchedAt: 1,
      windows: [],
      error: "usage unavailable: antigravity loadCodeAssist: HTTP 403",
    },
  });

  expect(firstPopoverAlert(buildPopoverAgentGroups(agents, [healthy], []))).toBeNull();

  // 两项时落到列表里排在前的那一家（不是账号数组里的第一个，也不是最靠后的 agent），带着它主账号的 id。
  const groups = buildPopoverAgentGroups(agents, [broken, reauth, healthy], []);
  expect(countPopoverAlerts(groups)).toBe(2);
  expect(firstPopoverAlert(groups)?.agentId).toBe("claude-code");
  expect(firstPopoverAlert(groups)?.primary?.id).toBe("cc");
  expect(firstPopoverAlert(groups)?.agentName).toBe("Claude Code");
});

test("computeTrayPopoverOrigin centers below macOS menu bar and above Windows taskbar within display bounds", () => {
  const display = { origin: { x: 0, y: 25 }, size: { width: 1440, height: 875 } };
  // macOS 右侧靠近屏幕边缘的图标：自动向左夹紧防溢出右边界。
  const macOrigin = computeTrayPopoverOrigin({
    trayBounds: { origin: { x: 1380, y: 0 }, size: { width: 28, height: 24 } },
    visibleBounds: display,
    panelWidth: QUOTA_POPOVER_W,
    panelHeight: 400,
    platform: "macos",
  });
  expect(macOrigin.x).toBe(1440 - QUOTA_POPOVER_W - 8);
  expect(macOrigin.y).toBe(30);

  // Windows 右下角通知区托盘图标：弹出窗向上展开，底边停在屏幕安全边距 8pt 处（1040 - 8 = 1032）。
  const winDisplay = { origin: { x: 0, y: 0 }, size: { width: 1920, height: 1040 } };
  const winOrigin = computeTrayPopoverOrigin({
    trayBounds: { origin: { x: 1760, y: 1044 }, size: { width: 24, height: 24 } },
    visibleBounds: winDisplay,
    panelWidth: QUOTA_POPOVER_W,
    panelHeight: 400,
    platform: "windows",
  });
  expect(winOrigin.x).toBe(1920 - QUOTA_POPOVER_W - 8);
  expect(winOrigin.y).toBe(1040 - 400 - 8);
  expect(winOrigin.y + 400).toBe(1032);
});

test("trayQuotaPrefs bridge persists enabled switch without side effects", () => {
  let saved: TrayQuotaPrefsDto = { enabled: false };
  const bridge: TrayQuotaPrefsBridge = {
    load: () => ({ ...saved }),
    save: (next) => {
      saved = { ...next };
    },
  };
  seedTrayQuotaPrefs(bridge);
  expect(trayQuotaEnabled()).toBe(false);

  setTrayQuotaEnabled(true, bridge);
  expect(saved).toEqual({ enabled: true });
});

test("dragging a quota card header reorders that agent and leaves hidden agents in place", async () => {
  const app = await open(HOST, { width: 420, height: 720, platform: "macos" });
  await app.waitUntil(() => app.shows("id:quota-group-codex") && app.shows("id:agent-order"));
  expect(app.texts()).toContain("codex,claude-code,cursor,antigravity,grok,zcode");
  expect(app.viewStyle("id:quota-grip-codex")?.opacity).toBe(0);
  await app.hover("id:quota-group-codex");
  expect(app.viewStyle("id:quota-grip-codex")?.opacity).toBe(1);

  await app.drag("id:quota-group-head-codex", { y: 800 });
  await app.waitUntil(() =>
    app.texts().includes("claude-code,cursor,codex,antigravity,grok,zcode"),
  );
  expect(app.shows("id:quota-group-codex")).toBe(true);
  // 拖动本身不算一次点击：松手不能把备选抽屉打开。
  expect(app.shows("id:quota-alternates-codex")).toBe(false);

  // 拖完再点同一张卡的展开按钮必须能展开：拖动已让平台取消那次按下，不能再吞掉下一次点击。
  await app.press("id:quota-group-expand-codex");
  await app.waitUntil(() => app.shows("id:quota-alternates-codex"));
});

test("popover renders active groups, expands alternates sorted by quota, switches, masks, and refreshes", async () => {
  const app = await open(HOST, { width: 420, height: 640 });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));
  // Grok 无账号且未登录，不应渲染空卡片。
  expect(app.shows("id:quota-group-grok")).toBe(false);
  // Cursor 本机已登录但未入库，展示纳管引导。
  expect(app.shows("id:quota-untracked-cursor")).toBe(true);
  // Claude Code 登录失效，顶部汇总 1 项需关注，且原位渲染重授权按钮。
  expect(app.shows("id:quota-popover-alerts")).toBe(true);
  expect(app.shows("id:quota-reauth-cc-expired")).toBe(true);

  // 点击 Codex 标题栏展开 2 个备选账号，且配额高的 ultra@openai.example 排在 low@openai.example 之前；
  // 卡片头行在图标右侧直接显示单行邮箱优先标识，不显示 Agent 名称；
  // 展开备选列表时，主品牌卡片自身的宽高与背景尺寸保持严格固定，备选抽屉独立渲染在主卡外下方。
  const cardBefore = app.layout("id:quota-group-codex")!;
  const backdropBefore = app.layout("id:quota-backdrop-codex")!;
  await app.press("id:quota-group-head-codex");
  await app.waitUntil(() => app.shows("id:quota-alternates-codex"));
  const cardAfter = app.layout("id:quota-group-codex")!;
  const backdropAfter = app.layout("id:quota-backdrop-codex")!;
  const alternatesLayout = app.layout("id:quota-alternates-codex")!;
  expect(cardAfter.width).toBe(cardBefore.width);
  expect(cardAfter.height).toBe(cardBefore.height);
  expect(backdropAfter.width).toBe(backdropBefore.width);
  expect(backdropAfter.height).toBe(backdropBefore.height);
  expect(alternatesLayout.y).toBeGreaterThanOrEqual(cardAfter.y + cardAfter.height);
  const textsBefore = app.texts();
  expect(textsBefore).not.toContain("Codex");
  expect(textsBefore).not.toContain("Claude Code");
  expect(textsBefore).not.toContain("Cursor");
  expect(textsBefore.indexOf("alice@openai.example")).toBeGreaterThanOrEqual(0);
  expect(textsBefore.indexOf("ultra@openai.example")).toBeLessThan(
    textsBefore.indexOf("low@openai.example"),
  );

  // 点击切换至 ultra@openai.example：主槽立即切换为新在役账号。
  await app.press("id:quota-switch-cx-full");
  await app.waitUntil(() => app.texts().some((s) => s.includes("switched:cx-full")));
  expect(app.texts()).toContain("ultra@openai.example");

  // 开启隐私脱敏：邮箱同步打码。
  await app.press("id:quota-popover-privacy");
  await app.waitUntil(() => !app.texts().includes("ultra@openai.example"));

  // 点击全库刷新：刷新全部 4 张入库卡。
  await app.press("id:quota-popover-refresh-all");
  await app.waitUntil(() => app.texts().some((s) => s.includes("refreshes:4")));

  // 重置为旧时间戳快照后触发展开补刷：自动静默刷新 3 张可用卡（跳过需重授权的 cc-expired），再次触发不再重复请求。
  await app.host.send("popover-harness", { cmd: "reset" });
  await app.waitUntil(() => app.texts().some((s) => s.includes("refreshes:0")));
  await app.host.send("popover-harness", { cmd: "refresh-stale" });
  await app.waitUntil(() => app.texts().some((s) => s.includes("refreshes:3")));
  await app.host.send("popover-harness", { cmd: "refresh-stale" });
  expect(app.texts().some((s) => s.includes("refreshes:3"))).toBe(true);

  // 清空账号后切换至空态引导并可跳转工作台。
  await app.host.send("popover-harness", { cmd: "clear-all" });
  await app.waitUntil(() => app.shows("id:quota-popover-empty"));
  await app.press("id:quota-popover-empty-cta");
  await app.waitUntil(() => app.texts().some((s) => s.includes("workbench:all")));
});

test("tray and workbench share the auto-refresh menu and selection", async () => {
  const app = await open(HOST, { width: 1000, height: 720, platform: "macos" });
  await app.host.send("popover-harness", { cmd: "show-toolbar" });
  await app.waitFor("id:acct-auto-refresh-trigger");

  const trayTrigger = "id:quota-popover-auto-trigger";
  const trayAdd = "id:quota-popover-add";
  expect(app.layout(trayTrigger)?.height).toBe(24);
  expect(app.layout(trayTrigger)?.height).toBe(app.layout(trayAdd)?.height);
  expect(app.layout("id:acct-auto-refresh-trigger")?.height).toBe(32);
  expect(app.viewStyle(trayTrigger)?.backgroundColor).toBe(
    app.viewStyle(trayAdd)?.backgroundColor,
  );
  const initialLabel = tf("accountsPage.autoRefreshLabel", {
    label: tf("accountsPage.autoRefreshMin", { n: 2 }),
  });
  expect(app.spanStyle(`${trayTrigger} >> text:${initialLabel}`)?.color).toBe("#c2c1c7ff");

  await app.press("id:quota-popover-auto-trigger");
  await app.waitFor("id:quota-popover-auto-panel");
  expect(app.viewStyle(trayTrigger)?.backgroundColor).toBe("#201e25ff");
  for (const option of ["off", 30_000, 60_000, 120_000, 300_000, 900_000]) {
    expect(app.shows(`id:quota-popover-auto-opt-${option}`)).toBe(true);
  }
  // 打开仍是装置的 2 分钟，3 个可用账号的预估步进为 40 秒。
  expect(app.texts()).toContain(tf("accountsPage.autoRefreshPreview", { count: 3, step: 40 }));
  await app.press("id:quota-popover-auto-opt-30000");
  await app.waitUntil(() => !app.shows("id:quota-popover-auto-panel"));
  expect(app.viewStyle(trayTrigger)?.backgroundColor).toBe(
    app.viewStyle(trayAdd)?.backgroundColor,
  );
  const short = tf("accountsPage.autoRefreshLabel", {
    label: tf("accountsPage.autoRefreshSec", { n: 30 }),
  });
  expect(app.texts().filter((text) => text === short).length).toBe(2);
  expect(app.texts()).toContain("log:idle refreshes:0");

  await app.press("id:acct-auto-refresh-trigger");
  await app.press("id:acct-auto-refresh-opt-off");
  await app.waitUntil(() => !app.shows("id:acct-auto-refresh-panel"));
  expect(app.texts().filter((text) => text === t("accountsPage.autoRefreshOff")).length).toBe(2);
  expect(
    app.spanStyle(`${trayTrigger} >> text:${t("accountsPage.autoRefreshOff")}`)?.color,
  ).toBe("#a4a3aaff");

  // 隐藏托盘也收起菜单，重新打开仍保留工作台的设置。
  await app.press("id:quota-popover-auto-trigger");
  expect(app.shows("id:quota-popover-auto-preview")).toBe(false);
  await app.host.send("popover-harness", { cmd: "set-active", active: false });
  await app.host.send("popover-harness", { cmd: "set-active", active: true });
  expect(app.shows("id:quota-popover-auto-trigger")).toBe(true);
  expect(app.shows("id:quota-popover-auto-panel")).toBe(false);
});

test("a short tray can scroll to the last auto-refresh interval", async () => {
  const app = await open(HOST, { width: 365, height: 245, platform: "macos" });
  await app.host.send("popover-harness", { cmd: "local-only" });
  await app.waitUntil(
    () => app.shows("id:quota-untracked-cursor") && !app.shows("id:quota-group-codex"),
  );
  await app.press("id:quota-popover-auto-trigger");
  await app.waitFor("id:quota-popover-auto-panel");

  const last = "id:quota-popover-auto-opt-900000";
  expect(app.layout(last)?.clipped).toBe(true);
  await app.scroll("id:quota-popover-auto-scroll", 250);
  expect(app.layout(last)?.clipped).toBe(false);
  await app.press(last);
  await app.waitUntil(() => !app.shows("id:quota-popover-auto-panel"));
  expect(app.texts()).toContain(tf("accountsPage.autoRefreshLabel", {
    label: tf("accountsPage.autoRefreshMin", { n: 15 }),
  }));
});

test("the alerts pill opens the workbench on the first agent that needs attention", async () => {
  // 提示是桌面上的悬停气泡，装置按桌面平台打开。
  const app = await open(HOST, { width: 420, height: 640, platform: "macos" });
  await app.waitUntil(() => app.shows("id:quota-popover-alerts"));

  // 悬停点名落到哪一家：只有 Claude Code 登录失效。
  await app.hover("id:quota-popover-alerts");
  await app.waitUntil(() =>
    app.texts().some((s) =>
      s.includes(qtf("quotaPopover.alertsJump", { name: "Claude Code" })),
    ),
  );

  // 点下去带着 agent 与它主账号卡的 id：Codex 排在列表最前面但没问题，落到的不是它。
  await app.press("id:quota-popover-alerts");
  await app.waitUntil(() => app.texts().some((s) => s.includes("workbench:claude-code:cc-expired")));
});

test("with several alerts the pill names the one it lands on and the total, then lands on the first", async () => {
  const app = await open(HOST, { width: 420, height: 640, platform: "macos" });
  await app.host.send("popover-harness", { cmd: "set-two-alerts" });
  await app.waitUntil(() =>
    app.texts().some((s) => s.includes(qtf("quotaPopover.alertsCount", { count: 2 }))),
  );

  await app.hover("id:quota-popover-alerts");
  await app.waitUntil(() =>
    app.texts().some((s) =>
      s.includes(qtf("quotaPopover.alertsJumpMany", { name: "Claude Code", count: 2 })),
    ),
  );

  await app.press("id:quota-popover-alerts");
  await app.waitUntil(() => app.texts().some((s) => s.includes("workbench:claude-code:cc-expired")));
});

test("a spent quota never raises the alerts pill", async () => {
  const app = await open(HOST, { width: 420, height: 640 });
  await app.waitUntil(() => app.shows("id:quota-popover-alerts"));

  // 「额度没了不需要关注，账号异常才需要」：5 小时窗口剩 2%、另一家积分归零，账号本身都没问题。
  // 读数照常显示，顶栏不出「需关注」——原先按「任一窗口低于 10%」计数时这里是 2 项。
  await app.host.send("popover-harness", { cmd: "set-spent" });
  await app.waitUntil(
    () => app.shows("id:quota-group-zcode") && app.shows("id:quota-group-grok"),
  );
  await app.waitUntil(
    () => app.texts().some((s) => s.includes("2%")) && app.texts().some((s) => s.includes("0%")),
  );
  expect(app.shows("id:quota-popover-alerts")).toBe(false);
  expect(app.shows("id:quota-group-codex")).toBe(false);
});

/** 面板高度：测试装置用 ref 量面板外层包裹框，回填到 popover-panel-h 文本。 */
async function panelHeight(
  app: Awaited<ReturnType<typeof open>>,
  tag: string,
): Promise<number> {
  await app.host.send("popover-harness", { cmd: "measure", tag });
  const prefix = `h:${tag}:`;
  let text = "";
  await app.waitUntil(() => {
    text = app.texts().find((line) => line.startsWith(prefix)) ?? "";
    return text.length > 0;
  });
  return Number(text.slice(prefix.length));
}

test("popover body is a scroll box for every group count and never clips the card list", async () => {
  const app = await open(HOST, { width: 420, height: 640 });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));

  // 单组（内容远低于视口上限）：照样挂 <Scroll>，而视口收缩到内容高度，面板不留空白。
  await app.host.send("popover-harness", { cmd: "set-single" });
  await app.waitUntil(
    () => app.shows("id:quota-group-codex") && !app.shows("id:quota-group-antigravity"),
  );
  expect(app.shows("id:quota-popover-scroll")).toBe(true);
  const single = await panelHeight(app, "single");
  expect(single).toBeGreaterThan(0);
  expect(single).toBeLessThan(QUOTA_POPOVER_BODY_MAX_H);

  // 五组长卡片（与真机下拉窗同构）：面板停在上限内，列表交给 <Scroll> 滚动，
  // 不再出现「按组数阈值决定挂不挂滚动容器」时被 overflow:hidden 裁掉且滚轮无处可滚。
  await app.host.send("popover-harness", { cmd: "set-tall" });
  await app.waitUntil(() => app.shows("id:quota-group-zcode"));
  expect(app.shows("id:quota-popover-scroll")).toBe(true);
  const tall = await panelHeight(app, "tall");
  expect(tall).toBe(QUOTA_POPOVER_MAX_H);
  // 滚轮、触控板与拖动共用同一段滚动范围：列表能拖动滚到底，滚轮就有处可滚。
  await app.scroll("id:quota-popover-scroll", 200);
});

test("header offers the long screenshot in place of the workbench entry, and the footer keeps the workbench", async () => {
  const app = await open(HOST, { width: 420, height: 640 });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));

  // 顶栏最右不再是「打开工作台」（底栏已有），改为「分享长截图」。
  expect(app.shows("id:quota-popover-open-workbench")).toBe(false);
  expect(app.shows("id:quota-popover-share-shot")).toBe(true);
  expect(app.shows("id:quota-popover-footer-workbench")).toBe(true);

  expect(app.enabled("id:quota-popover-share-shot")).toBe(true);
  await app.press("id:quota-popover-share-shot");
  await app.waitUntil(() => app.texts().some((s) => s.includes("share:requested")));

  // 出图中：字形还是分享那枚，明暗呼吸，按钮不可再按。不换成 loader 转圈——转圈读作
  // 紧挨着的刷新键。
  const share = "id:quota-popover-share-shot";
  await app.host.send("popover-harness", { cmd: "set-share-phase", phase: "working" });
  expect(app.enabled(share)).toBe(false);
  await app.waitFor("id:quota-popover-share-shot-pulse");
  // 等过 loader 那 300ms 的延迟再断言：换回转圈的话，转圈帧这时已经在了。
  await app.wait(400);
  expect(shareGlyph(app)).toBe("pulse");
  // 呼吸本身就是忙碌的样子：按钮不按禁用置灰（置灰到一半就快看不见了）。
  expect(shareOpacity(app)).toBe(100);

  // 写进剪贴板了：换成勾，呼吸收起；勾也不置灰。
  await app.host.send("popover-harness", { cmd: "set-share-phase", phase: "copied" });
  await app.waitFor("id:quota-popover-share-shot-done");
  expect(shareGlyph(app)).toBe("done");
  expect(shareOpacity(app)).toBe(100);
  expect(app.enabled(share)).toBe(false);

  // 勾停够了、分享面板还开着：换回分享那枚，静止、按禁用置灰。
  await app.host.send("popover-harness", { cmd: "set-share-phase", phase: "waiting" });
  await app.waitUntil(() => shareGlyph(app) === "share");
  expect(shareOpacity(app)).toBe(45);
  expect(app.enabled(share)).toBe(false);

  // 流程结束：按钮恢复可按。
  await app.host.send("popover-harness", { cmd: "set-share-phase", phase: "idle" });
  expect(shareOpacity(app)).toBe(100);
  expect(app.enabled(share)).toBe(true);
});

test("reduced motion leaves the sharing glyph still, dimmed like a disabled button", async () => {
  const app = await open(HOST, { width: 420, height: 640, reducedMotion: true });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));
  expect(shareOpacity(app)).toBe(100);

  // 出图中：字形不呼吸也不转，只剩禁用的置灰能说明它忙。
  await app.host.send("popover-harness", { cmd: "set-share-phase", phase: "working" });
  await app.waitFor("id:quota-popover-share-shot-pulse");
  expect(shareGlyph(app)).toBe("pulse");
  expect(shareOpacity(app)).toBe(45);
  expect(app.enabled("id:quota-popover-share-shot")).toBe(false);

  // 写进剪贴板后的勾是静止的确认，不是动画：照常亮着。
  await app.host.send("popover-harness", { cmd: "set-share-phase", phase: "copied" });
  await app.waitFor("id:quota-popover-share-shot-done");
  expect(shareGlyph(app)).toBe("done");
  expect(shareOpacity(app)).toBe(100);
});

test("capture mode lays the whole card list out without a scroll box, then restores it", async () => {
  const app = await open(HOST, { width: 420, height: 640 });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));
  await app.host.send("popover-harness", { cmd: "set-tall" });
  await app.waitUntil(() => app.shows("id:quota-group-zcode"));

  // 常态：列表在滚动盒里，面板停在上限。
  expect(app.shows("id:quota-popover-scroll")).toBe(true);
  expect(await panelHeight(app, "tall")).toBe(QUOTA_POPOVER_MAX_H);

  // 截长模式：不挂滚动盒、不设高度上限，整张列表摊开（原生拍整窗才拍得全）。
  // 分享出去的图只有额度卡：顶栏、底栏和弹出窗外框都不在。
  await app.host.send("popover-harness", { cmd: "set-capturing", active: true });
  await app.waitUntil(() => app.shows("id:quota-popover-long"));
  expect(app.shows("id:quota-popover-scroll")).toBe(false);
  expect(app.shows("id:quota-popover-footer")).toBe(false);
  expect(app.shows("id:quota-popover-share-shot")).toBe(false);
  expect(app.shows("id:quota-popover-add")).toBe(false);
  expect(app.texts()).not.toContain(qt("quotaPopover.title"));
  expect(app.texts()).not.toContain(qt("quotaPopover.workbenchShort"));
  expect(app.shows("id:quota-group-codex")).toBe(true);
  const panel = app.layout("id:quota-popover-panel")!;
  const list = app.layout("id:quota-popover-long")!;
  expect([list.x, list.y, list.width]).toEqual([panel.x, panel.y, panel.width]);
  const long = await panelHeight(app, "long");
  expect(long).toBeGreaterThan(QUOTA_POPOVER_MAX_H);

  // 退出截长模式：滚动盒、顶栏和底栏回来，面板回到上限。
  await app.host.send("popover-harness", { cmd: "set-capturing", active: false });
  await app.waitUntil(() => app.shows("id:quota-popover-scroll"));
  expect(app.shows("id:quota-popover-long")).toBe(false);
  expect(app.shows("id:quota-popover-footer")).toBe(true);
  expect(app.shows("id:quota-popover-share-shot")).toBe(true);
  expect(app.texts()).toContain(qt("quotaPopover.title"));
  expect(await panelHeight(app, "restored")).toBe(QUOTA_POPOVER_MAX_H);
});

test("capture mode hides every account identity, whatever the privacy switch says", async () => {
  const app = await open(HOST, { width: 420, height: 640 });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));
  // 主卡、展开的备选行、本机已登录未入库的身份各有一处；隐私开关没开，常态下都是原样。
  await app.press("id:quota-group-head-codex");
  await app.waitUntil(() => app.shows("id:quota-alternates-codex"));
  const raw = [
    "alice@openai.example",
    "low@openai.example",
    "ultra@openai.example",
    "claude@work.example",
    "local-only@cursor.example",
  ];
  for (const text of raw) expect(app.texts()).toContain(text);

  // 截长模式是给分享出去的长图用的：一律打码，不看隐私开关。
  await app.host.send("popover-harness", { cmd: "set-capturing", active: true });
  await app.waitUntil(() => app.shows("id:quota-popover-long"));
  for (const text of raw) {
    expect(app.texts().some((line) => line.includes(text))).toBe(false);
    expect(app.texts()).toContain(maskAccountText(text, true));
  }

  // 退出截长模式：身份回来——隐私开关是用户的，截图没动它。
  await app.host.send("popover-harness", { cmd: "set-capturing", active: false });
  await app.waitUntil(() => app.shows("id:quota-popover-scroll"));
  for (const text of raw) expect(app.texts()).toContain(text);
});

test("two panels sharing one expanded group expand together, and the capture one masks its rows", async () => {
  const app = await open(HOST, { width: 420, height: 1400 });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));
  // 第二块面板是后台截图窗那一块的替身（截长、打码）。挂上来时两块都收着。
  await app.host.send("popover-harness", { cmd: "set-twin", active: true });
  await app.waitUntil(() => app.count("id:quota-group-codex") === 2);
  expect(app.count("id:quota-alternates-codex")).toBe(0);

  // 共用的那份展开态一变，两块一起展开：弹出窗那块原样，截图那块打码。
  await app.host.send("popover-harness", { cmd: "expand", agent: "codex" });
  await app.waitUntil(() => app.count("id:quota-alternates-codex") === 2);
  expect(app.texts()).toContain("ultra@openai.example");
  expect(app.texts()).toContain(maskAccountText("ultra@openai.example", true));

  await app.host.send("popover-harness", { cmd: "expand" });
  await app.waitUntil(() => app.count("id:quota-alternates-codex") === 0);
});

test("right-clicking a quota card on desktop opens the native context menu and copies identity", async () => {
  const app = await open(HOST, { width: 420, height: 640, platform: "macos" });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));

  await app.rightClick("id:quota-group-codex");
  const menu = app.menu();
  expect(menu).not.toBeNull();
  const labels = (menu ?? []).map((entry) => entry.label);
  expect(labels).toContain("当前");
  expect(labels).toContain("刷新");
  expect(labels).toContain("复制账号标识");
  expect(labels).toContain("打开账号工作台");

  await app.chooseMenuItem("复制账号标识");
  await app.waitUntil(() => app.clipboard() === "alice@openai.example");
});

test("hidden popover pauses shared-state tracking while preserving keep-alive until reopened", async () => {
  const app = await open(HOST, { width: 420, height: 640 });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));

  await app.host.send("popover-harness", { cmd: "set-active", active: false });
  await app.host.send("popover-harness", { cmd: "set-tall" });
  await new Promise((resolve) => setTimeout(resolve, 40));

  expect(app.shows("id:quota-group-codex")).toBe(true);
  expect(app.shows("id:quota-group-zcode")).toBe(false);

  await app.host.send("popover-harness", { cmd: "set-active", active: true });
  await app.waitUntil(() => app.shows("id:quota-group-zcode"));
});

test("popover displays codex reset card count when present", async () => {
  const app = await open(HOST, { width: 420, height: 640 });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));
  expect(app.shows("id:quota-reset-cards")).toBe(true);
  expect(app.texts()).toContain(t("accountsPage.resetCards"));
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 2 }));
});

test("popover shows zcode reset cards the same way codex does", async () => {
  const app = await open(HOST, { width: 420, height: 640 });
  await app.host.send("popover-harness", { cmd: "set-tall" });
  await app.waitUntil(() => app.shows("id:quota-group-zcode"));
  expect(app.shows("id:quota-reset-cards")).toBe(true);
  expect(app.texts()).toContain(t("accountsPage.resetCards"));
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 4 }));
});

test("popover splits the zcode reset card tip by the window the cards reset", async () => {
  // 提示是桌面上的悬停气泡，装置按桌面平台打开。
  const app = await open(HOST, { width: 420, height: 640, platform: "macos" });
  await app.host.send("popover-harness", { cmd: "set-split" });
  await app.waitUntil(() => app.shows("id:quota-group-zcode"));
  // 行上还是合计的张数；悬停出的提示一类一行，各说各的类。
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 4 }));
  await app.hover("id:quota-group-zcode >> id:quota-reset-cards");
  // 行的固定前缀（类别加冒号）：文案模板里时刻之前的那一段，剩余时长不参与匹配。
  const template = t("accountsPage.resetCardExpires");
  const prefix = (kindKey: string) =>
    template.slice(0, template.indexOf("{{when}}")).replace("{{kind}}", t(kindKey));
  await app.waitUntil(() =>
    app.texts().some((text) => text.startsWith(prefix("accountsPage.resetCardKindFiveHour"))),
  );
  expect(
    app.texts().some((text) => text.startsWith(prefix("accountsPage.resetCardKindWeek"))),
  ).toBe(true);
});

test("popover renders dismissible error feedback on switch and refresh failures without exceeding max height", async () => {
  const app = await open(HOST, { width: 420, height: 640 });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));

  // Switch failure inside popover shows error banner and dismisses cleanly.
  await app.press("id:quota-group-head-codex");
  await app.waitUntil(() => app.shows("id:quota-alternates-codex"));
  await app.host.send("popover-harness", { cmd: "fail-activate" });
  await app.press("id:quota-switch-cx-full");
  await app.waitFor("id:quota-popover-error");
  expect(app.texts().some((s) => s.includes("switch denied by client"))).toBe(true);
  await app.press("id:quota-popover-error-close");
  await app.waitUntil(() => !app.shows("id:quota-popover-error"));

  // Refresh failure shows retryable error banner and dismisses cleanly.
  await app.host.send("popover-harness", { cmd: "fail-refresh" });
  await app.press("id:quota-refresh-expanded-cx-active");
  await app.waitFor("id:quota-popover-error");
  expect(app.texts().some((s) => s.includes("quota endpoint 503"))).toBe(true);
  expect(app.shows("id:quota-popover-error-retry")).toBe(true);
  await app.press("id:quota-popover-error-close");
  await app.waitUntil(() => !app.shows("id:quota-popover-error"));

  // Tall list with active error stays within QUOTA_POPOVER_MAX_H and keeps footer visible.
  await app.host.send("popover-harness", { cmd: "set-tall" });
  await app.waitUntil(() => app.shows("id:quota-group-zcode"));
  await app.host.send("popover-harness", { cmd: "set-error" });
  await app.waitFor("id:quota-popover-error");
  expect(app.shows("id:quota-popover-footer")).toBe(true);
  const tallWithError = await panelHeight(app, "tall-err");
  expect(tallWithError).toBeLessThanOrEqual(QUOTA_POPOVER_MAX_H);
});

test("popup glass layout keeps max height, scrolling, theme switching, and capture fallback intact", async () => {
  const app = await open(HOST, { width: 420, height: 640, platform: "macos" });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));

  await app.host.send("popover-harness", { cmd: "set-popup-window", active: true });
  await app.host.send("popover-harness", { cmd: "set-theme", mode: "current" });
  const darkIdentity = app.spanStyle("id:quota-group-codex >> text:alice@openai.example")?.color;
  const darkWorkbench = app.spanStyle("id:quota-popover-footer >> text:工作台")?.color;
  expect(app.viewStyle("id:quota-group-codex")?.backgroundColor).toBe("#15161dff");
  const autoLabel = tf("accountsPage.autoRefreshLabel", {
    label: tf("accountsPage.autoRefreshMin", { n: 2 }),
  });
  expect(app.spanStyle(`id:quota-popover-auto-trigger >> text:${autoLabel}`)?.color).toBe(
    "#c2c1c7ff",
  );
  expect(darkIdentity).toBe("#ffffffff");
  expect(darkWorkbench).toBe("#9ec2ffff");

  await app.press("id:quota-group-head-codex");
  await app.waitUntil(() => app.shows("id:quota-alternates-codex"));

  expect(app.viewStyle("id:quota-group-codex")?.backgroundColor).toBe("#15161dff");
  await app.host.send("popover-harness", { cmd: "set-theme", mode: "paper" });
  expect(app.viewStyle("id:quota-group-codex")?.backgroundColor).toBe("#15161dff");
  expect(app.shows("id:quota-alternates-codex")).toBe(true);
  await app.host.send("popover-harness", { cmd: "set-theme", mode: "current" });

  await app.host.send("popover-harness", { cmd: "set-tall" });
  await app.waitUntil(() => app.shows("id:quota-group-zcode"));
  expect(await panelHeight(app, "glass-dark")).toBe(QUOTA_POPOVER_MAX_H);
  await app.scroll("id:quota-popover-scroll", 160);
  expect(app.spanStyle("id:quota-group-codex >> text:xie@openai.example")?.color).toBe(
    darkIdentity,
  );
  expect(app.spanStyle("id:quota-popover-footer >> text:工作台")?.color).toBe(darkWorkbench);
  expect(app.viewStyle("id:quota-group-codex")?.backgroundColor).toBe("#15161dff");

  // 浅色主题下外围顶底栏切换为浅色 token，但各家额度卡保持恒定专属品牌暗色温。
  await app.host.send("popover-harness", { cmd: "set-theme", mode: "paper" });
  expect(await panelHeight(app, "glass-light")).toBe(QUOTA_POPOVER_MAX_H);
  expect(app.spanStyle("id:quota-group-codex >> text:xie@openai.example")?.color).toBe(
    darkIdentity,
  );
  expect(app.spanStyle("id:quota-popover-footer >> text:工作台")?.color).toBe("#205f9fff");
  expect(app.spanStyle(`id:quota-popover-auto-trigger >> text:${autoLabel}`)?.color).toBe(
    "#414147ff",
  );
  expect(app.viewStyle("id:quota-group-codex")?.backgroundColor).toBe("#15161dff");
  expect(app.viewStyle("id:quota-group-antigravity")?.backgroundColor).toBe("#121a2eff");
  expect(app.viewStyle("id:quota-group-zcode")?.backgroundColor).toBe("#0e2029ff");

  // Switching to capturing mode drops floating glass clipping and expands full list cleanly.
  await app.host.send("popover-harness", { cmd: "set-capturing", active: true });
  await app.waitUntil(() => app.shows("id:quota-popover-long"));
  expect(await panelHeight(app, "glass-capture")).toBeGreaterThan(QUOTA_POPOVER_MAX_H);
  const maskedTall = maskAccountText("xie@openai.example", true);
  expect(app.spanStyle(`id:quota-group-codex >> text:${maskedTall}`)?.color).toBe(darkIdentity);
});

test("a switch to a client that only reads its credential at launch leaves a restart strip in the popover", async () => {
  const app = await open(HOST, { width: 420, height: 640 });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));
  // 平常没有这条：入口只在切号之后、而且那家桌面端正开着时才有。
  expect(app.shows("id:quota-popover-restart")).toBe(false);

  // 从下拉窗切号：成功 toast（和它上面的按钮）不进这扇窗，入口留成一条带按钮的提示条。
  await app.host.send("popover-harness", { cmd: "set-antigravity-pair" });
  await app.waitFor("id:quota-group-head-antigravity");
  await app.press("id:quota-group-head-antigravity");
  await app.waitFor("id:quota-alternates-antigravity");
  await app.press("id:quota-switch-ag-second");
  await app.waitUntil(() => app.texts().some((s) => s.includes("switched:ag-second")));
  await app.waitFor("id:quota-popover-restart");
  expect(app.texts()).toContain(tf("accountsPage.restartHint", { client: "Antigravity" }));
  expect(app.texts()).toContain(t("accountsPage.restartClient"));
  // 提示条不占满高度：列表高的面板照样停在视口上限内。
  expect(await panelHeight(app, "with-restart")).toBeLessThanOrEqual(QUOTA_POPOVER_MAX_H);

  // 按「重启客户端」：域侧还在重启时按钮转圈，提示条留着；收场后入口收掉。
  await app.press("id:quota-popover-restart-button");
  await app.waitUntil(() => app.texts().some((s) => s.includes("restart:ag-second")));
  expect(app.shows("id:quota-popover-restart")).toBe(true);
  expect(app.texts()).not.toContain(t("accountsPage.restartClient"));
  await app.host.send("popover-harness", { cmd: "restart-ok" });
  await app.waitUntil(() => !app.shows("id:quota-popover-restart"));

  // 重启失败：原因进错误条（可关），入口不再留。
  await app.press("id:quota-switch-ag-tall");
  await app.waitFor("id:quota-popover-restart");
  await app.press("id:quota-popover-restart-button");
  await app.waitUntil(() => app.texts().some((s) => s.includes("restart:ag-tall")));
  await app.host.send("popover-harness", { cmd: "restart-fail" });
  await app.waitFor("id:quota-popover-error");
  await app.waitUntil(() => !app.shows("id:quota-popover-restart"));
  expect(
    app.texts().some((s) =>
      s.includes(`${t("accountsPage.restartClient")}: Antigravity refused to quit: Not authorized`),
    ),
  ).toBe(true);
  await app.press("id:quota-popover-error-close");
  await app.waitUntil(() => !app.shows("id:quota-popover-error"));

  // 再切一次，用关闭钮收掉；截长图也不带它。
  await app.press("id:quota-switch-ag-second");
  await app.waitFor("id:quota-popover-restart");
  await app.host.send("popover-harness", { cmd: "set-capturing", active: true });
  await app.waitUntil(() => !app.shows("id:quota-popover-restart"));
  await app.host.send("popover-harness", { cmd: "set-capturing", active: false });
  await app.waitFor("id:quota-popover-restart");
  await app.press("id:quota-popover-restart-close");
  await app.waitUntil(() => !app.shows("id:quota-popover-restart"));
});

test("dock quota card wraps progress bars in a rounded well inside popup glass mode", async () => {
  const app = await open(HOST, { width: 420, height: 640, platform: "macos" });
  await app.waitUntil(() => app.shows("id:quota-well-cx-active"));

  await app.host.send("popover-harness", { cmd: "set-popup-window", active: true });
  await app.host.send("popover-harness", { cmd: "set-theme", mode: "current" });
  const darkWellBg = app.viewStyle("id:quota-well-cx-active")?.backgroundColor;
  expect(darkWellBg?.toLowerCase()).toMatch(/^#08080d/);

  const checkInset = () => {
    const well = app.layout("id:quota-well-cx-active")!;
    const meter = app.layout("id:acct-meter-five_hour")!;
    expect(meter.x).toBeGreaterThan(well.x);
    expect(meter.y).toBeGreaterThan(well.y);
    expect(meter.x + meter.width).toBeLessThan(well.x + well.width);
    expect(meter.y + meter.height).toBeLessThan(well.y + well.height);
  };
  checkInset();

  await app.host.send("popover-harness", { cmd: "set-theme", mode: "paper" });
  expect(app.viewStyle("id:quota-well-cx-active")?.backgroundColor).toBe(darkWellBg);
  checkInset();

  await app.host.send("popover-harness", { cmd: "set-capturing", active: true });
  await app.waitUntil(() => app.shows("id:quota-popover-long"));
  expect(app.viewStyle("id:quota-well-cx-active")?.backgroundColor).toBe(darkWellBg);
  checkInset();
});

test("dragging an expanded alternate row reorders standby accounts, stays synced with workbench, and hides grips in capture mode", async () => {
  const app = await open(HOST, { width: 420, height: 640, platform: "macos" });
  await app.waitUntil(() => app.shows("id:quota-group-codex"));

  await app.press("id:quota-group-head-codex");
  await app.waitUntil(() => app.shows("id:quota-alternates-codex"));
  expect(app.texts()).toContain(qt("quotaPopover.alternatesHeader"));
  expect(app.texts().indexOf("ultra@openai.example")).toBeLessThan(
    app.texts().indexOf("low@openai.example"),
  );

  // 六点手柄平时透明，悬停备选行后淡入。
  expect(app.viewStyle("id:quota-alt-grip-cx-low")?.opacity).toBe(0);
  await app.hover("id:quota-alt-cx-low");
  expect(app.viewStyle("id:quota-alt-grip-cx-low")?.opacity).toBe(1);

  // 向上拖动 cx-low（low@openai.example）到 cx-full（ultra@openai.example）上面。
  await app.drag("id:quota-alt-cx-low", { y: -60 });
  await app.waitUntil(
    () => app.texts().indexOf("low@openai.example") < app.texts().indexOf("ultra@openai.example"),
  );
  expect(app.texts()).toContain(qt("quotaPopover.alternatesHeaderCustom"));
  expect(app.texts()).toContain("cardOrder:codex=cx-active,cx-low,cx-full");

  // 截长模式保留自定义顺序并隐藏拖拽手柄。
  await app.host.send("popover-harness", { cmd: "set-capturing", active: true });
  await app.waitUntil(() => app.shows("id:quota-popover-long"));
  expect(app.shows("id:quota-alt-grip-cx-low")).toBe(false);
  const lowMasked = maskAccountText("low@openai.example", true);
  const ultraMasked = maskAccountText("ultra@openai.example", true);
  expect(app.texts().indexOf(lowMasked)).toBeLessThan(app.texts().indexOf(ultraMasked));

  // 退出截长模式，备选行右侧切号按钮依然可点击生效。
  await app.host.send("popover-harness", { cmd: "set-capturing", active: false });
  await app.waitUntil(() => app.shows("id:quota-popover-scroll"));
  await app.press("id:quota-switch-cx-low");
  await app.waitUntil(() => app.texts().some((s) => s.includes("switched:cx-low")));

  // 重置后模拟从工作台侧改序：托盘下拉窗立刻同步新顺序。
  await app.host.send("popover-harness", { cmd: "reset" });
  await app.waitUntil(() => app.shows("id:quota-alternates-codex"));
  await app.waitUntil(
    () => app.texts().indexOf("ultra@openai.example") < app.texts().indexOf("low@openai.example"),
  );
  await app.host.send("popover-harness", { cmd: "reorder-from-workbench" });
  await app.waitUntil(
    () => app.texts().indexOf("low@openai.example") < app.texts().indexOf("ultra@openai.example"),
  );
  expect(app.texts()).toContain(qt("quotaPopover.alternatesHeaderCustom"));
});
