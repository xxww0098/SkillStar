// 花掉重置卡的测试——入口只在能花、手里有卡的地方出，确认之后才花，花完的读数怎么落地。
// 上游怎么收场、怎么重读在 ss-accounts 的 reset_card 模块；这里只管页面：纯逻辑
// （resetCardFlow.ts）直接单测，渲染走 resetCard.test.host.tsx。

import { expect, open, test } from "nsh/test";
import { paletteToken } from "../../services/themeMode";
import { t, tf } from "../../services/translation";
import { defaultResetCard, usableResetCards } from "./resetCardFlow";
import { applyAccountPatches, mergeAccountSnapshots } from "./logic";
import type { AccountView, UsageSnapshot } from "./types";

const HOST = "./resetCard.test.host.tsx";
/** 装置的起始墙钟（Unix 秒），与 host 的 T0 同值。 */
const T0 = 1_763_200_000;

type App = Awaited<ReturnType<typeof open>>;

const USE = t("accountsPage.resetCardUse");
const FIVE = t("accountsPage.resetCardKindFiveHour");
const WEEK = t("accountsPage.resetCardKindWeek");
const SPENT_WEEK = tf("accountsPage.resetCardSpent", { kind: WEEK });

function view(over: Partial<AccountView>): AccountView {
  return {
    id: "x",
    agent: "codex",
    displayName: "x",
    createdAt: 0,
    requiresReauth: false,
    isActive: false,
    usage: null,
    ...over,
  };
}

function cards(count: number, kinds?: UsageSnapshot["resetCreditKinds"]): UsageSnapshot {
  return { fetchedAt: T0, windows: [], resetCredits: count, resetCreditKinds: kinds };
}

function twoWindows(five: number, weekly: number): UsageSnapshot {
  return {
    fetchedAt: T0,
    windows: [
      { key: "five_hour", label: "5h", remainingPercent: five, unit: "percent" },
      { key: "week", label: "Weekly", remainingPercent: weekly, unit: "percent" },
    ],
  };
}

/** 等读数行带上这段（计数是普通变量，要借脉冲重算才上屏）。 */
async function readout(app: App, fragment: string): Promise<void> {
  await app.waitUntil(() => app.texts().some((text) => text.includes(fragment)));
}

function readoutHas(app: App, fragment: string): boolean {
  return app.texts().some((text) => text.includes(fragment));
}

function toastIs(app: App, tone: string, message: string): boolean {
  return app.texts().includes(`${tone}:${message}`);
}

/** 警告形态的确认卡：按下去的那颗是危险色底（与删除账号、卸载同一套），不是主色按钮。 */
function expectWarningConfirm(app: App): void {
  const ok = app.viewStyle("id:dialog-confirm-ok");
  expect(ok?.backgroundColor?.toLowerCase()).toBe(
    (paletteToken("danger_bg") + "ff").toLowerCase(),
  );
}

/** 工作台某张卡里的「N 张」。 */
function count(card: string): string {
  return `id:acct-card-${card} >> id:acct-reset-cards`;
}

/** 托盘下拉窗某一家主卡里的「N 张」。 */
function trayCount(agent: string): string {
  return `id:quota-group-${agent} >> id:quota-reset-cards-count`;
}

async function openApp(): Promise<App> {
  const app = await open(HOST, { width: 1280, height: 900 });
  await app.waitFor("id:acct-card-codex-main");
  return app;
}

async function openAgent(app: App, agent: "zcode" | "antigravity"): Promise<void> {
  await app.waitFor(`id:rail-${agent}`);
  await app.press(`rail-${agent}`);
  await app.waitFor(`id:acct-card-${agent === "zcode" ? "zcode-main" : "agy-main"}`);
}

/** 点「N 张」、在确认卡上按「使用」。 */
async function confirmUse(app: App, entry: string): Promise<void> {
  await app.press(entry);
  await app.waitFor("id:dialog-confirm-ok");
  await app.press("dialog-confirm-ok");
}

// ---- 纯逻辑（resetCardFlow.ts） ---------------------------------------------------

test("only an agent that can spend offers its cards, one entry per kind that still has one", () => {
  // 这家不能花卡：有卡也不出。没有读数、没有账号同理。
  expect(usableResetCards(view({ usage: cards(3) }))).toEqual([]);
  expect(usableResetCards(view({ supportsResetCard: true, usage: null }))).toEqual([]);
  expect(usableResetCards(view({ supportsResetCard: true }))).toEqual([]);
  expect(usableResetCards(null)).toEqual([]);
  expect(usableResetCards(undefined)).toEqual([]);

  // 按类分的两种：一类一条，叫法与悬停提示同一个；没有可用卡的那类不出。
  expect(
    usableResetCards(
      view({
        supportsResetCard: true,
        usage: cards(5, [
          { key: "five_hour", count: 2 },
          { key: "week", count: 3 },
          { key: "week", count: 0 },
        ]),
      }),
    ),
  ).toEqual([
    { key: "five_hour", label: FIVE, count: 2 },
    { key: "week", label: WEEK, count: 3 },
  ]);

  // 只有合计：那一级就是仅有的一种，不分窗口，跟周的那类同名。
  expect(usableResetCards(view({ supportsResetCard: true, usage: cards(2) }))).toEqual([
    { key: "", label: WEEK, count: 2 },
  ]);
  // 明细里一条能用的都没有、合计却大于 0：同样当成不分窗口的一种，花哪一张由上游挑。
  expect(
    usableResetCards(view({ supportsResetCard: true, usage: cards(1, []) })),
  ).toEqual([{ key: "", label: WEEK, count: 1 }]);

  // 一张都没有。
  expect(usableResetCards(view({ supportsResetCard: true, usage: cards(0) }))).toEqual([]);
  expect(
    usableResetCards(
      view({ supportsResetCard: true, usage: { fetchedAt: T0, windows: [] } }),
    ),
  ).toEqual([]);
});

test("with two kinds the card that refills the emptier window is the one asked about first", () => {
  const two = [
    { key: "five_hour", label: FIVE, count: 2 },
    { key: "week", label: WEEK, count: 2 },
  ];
  expect(defaultResetCard(view({ usage: twoWindows(87, 88) }), two)).toBe("five_hour");
  expect(defaultResetCard(view({ usage: twoWindows(40, 12) }), two)).toBe("week");
  // 剩得一样多、读不到窗口：按次序的第一种。
  expect(defaultResetCard(view({ usage: twoWindows(50, 50) }), two)).toBe("five_hour");
  expect(defaultResetCard(view({ usage: null }), two)).toBe("five_hour");
  // 只有一种就问那一种；一种都没有时没有可问的。
  expect(defaultResetCard(view({ usage: twoWindows(87, 88) }), [{ key: "", label: WEEK, count: 1 }])).toBe("");
  expect(defaultResetCard(view({ usage: null }), [])).toBe("");
});

test("an account that only started or stopped being able to spend still counts as a change", () => {
  const before = view({});
  const able = view({ supportsResetCard: true });
  // 这一列不在比较里的话，写口会把只换了这一位的落地当成「没变」丢掉，卡上的读数换不成入口。
  expect(mergeAccountSnapshots([before], [able])[0]).toBe(able);
  expect(applyAccountPatches([before], new Map([["x", able]]))[0]).toBe(able);
  // 没换就是没换：保留原对象。
  const restated = view({ supportsResetCard: false });
  expect(applyAccountPatches([before], new Map([["x", restated]]))[0]).toBe(before);
});

// ---- 页面（resetCard.test.host.tsx） ---------------------------------------------

test("the count is an entry only where the agent can spend and a card is left", async () => {
  const app = await openApp();
  // 能花、手里有卡：是一颗按钮。
  expect(app.accessibility(count("codex-main"))?.role).toBe("button");
  // 读数自己就是按钮的全部文字：标签把动作和张数一起说。
  expect(app.accessibility(count("codex-main"))?.label).toBe(
    `${USE}: ${tf("accountsPage.resetCardsCount", { count: 2 })}`,
  );
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 2 }));

  await openAgent(app, "zcode");
  expect(app.accessibility(count("zcode-main"))?.role).toBe("button");
  // 手里一张能用的都没有：读数还在，不是按钮。
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 0 }));
  expect(app.accessibility(count("zcode-empty"))?.role ?? null).toBeNull();

  await openAgent(app, "antigravity");
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 3 }));
  expect(app.accessibility(count("agy-main"))?.role ?? null).toBeNull();
  // 只读的读数按不动：没有可按的视图，不出确认卡，也没问上游。
  await expect(app.press(count("agy-main"))).rejects.toMatchObject({
    code: "ERR_NSH_TEST_NOT_FOUND",
  });
  expect(app.shows("id:dialog-confirm-card")).toBe(false);
  expect(readoutHas(app, "use:0 refresh:0")).toBe(true);
});

test("confirming spends one card, lands the refilled reading and toasts; cancelling spends nothing", async () => {
  const app = await openApp();
  await app.press(count("codex-main"));
  await app.waitFor("id:dialog-confirm-ok");
  // 用掉不退：出的是警告形态，不是普通确认卡。
  expectWarningConfirm(app);
  // 确认卡点名是哪一种、手里几张；到这一步还没有问上游。不分窗口的卡（只有合计）回满哪个
  // 窗口由上游定，正文只说「把额度回满」。
  expect(app.texts()).toContain(tf("accountsPage.resetCardUseTitle", { kind: WEEK }));
  expect(
    app.texts(),
  ).toContain(tf("accountsPage.resetCardUseBodyAny", { kind: WEEK, count: 2 }));
  expect(readoutHas(app, "use:0 refresh:0")).toBe(true);

  await app.press("dialog-confirm-cancel");
  await app.waitUntil(() => !app.shows("id:dialog-confirm-card"));
  expect(readoutHas(app, "use:0 refresh:0")).toBe(true);
  expect(app.texts()).toContain("0%");

  await confirmUse(app, count("codex-main"));
  await app.waitUntil(() => toastIs(app, "success", SPENT_WEEK));
  // 不分窗口的卡由桥原样交给域层（key 是空串）。花完带回的读数落地：周额度回满、少了一张卡；
  // 成功走 toast，正文不插横幅。
  expect(readoutHas(app, "last:use:codex-main:any")).toBe(true);
  expect(readoutHas(app, "use:1 refresh:0 ")).toBe(true);
  expect(app.texts()).toContain("100%");
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 1 }));
  expect(app.shows("id:acct-banner")).toBe(false);
  expect(app.shows("id:dialog-confirm-card")).toBe(false);
});

test("two kinds ask which one first, with the emptier window's card chosen", async () => {
  const app = await openApp();
  await openAgent(app, "zcode");
  await app.press(count("zcode-main"));
  await app.waitFor("id:dialog-confirm-ok");
  // 先选用哪一种的那张卡同样是警告形态。
  expectWarningConfirm(app);
  expect(app.texts()).toContain(t("accountsPage.resetCardUsePickTitle"));
  expect(app.texts()).toContain(t("accountsPage.resetCardUsePickBody"));
  // 5 小时那个窗口剩得少（87% 对 88%）：先选中它的卡。
  expect(app.accessibility("id:reset-card-option-five_hour")?.selected).toBe(true);
  expect(app.accessibility("id:reset-card-option-week")?.selected).toBe(false);
  expect(readoutHas(app, "use:0 ")).toBe(true);

  await app.press("reset-card-option-week");
  expect(app.accessibility("id:reset-card-option-five_hour")?.selected).toBe(false);
  expect(app.accessibility("id:reset-card-option-week")?.selected).toBe(true);
  await app.press("dialog-confirm-ok");
  await app.waitUntil(() => toastIs(app, "success", SPENT_WEEK));
  // 花的是选中的那一种。
  expect(readoutHas(app, "last:use:zcode-main:week")).toBe(true);
  expect(readoutHas(app, "use:1 ")).toBe(true);
});

test("a refusal from upstream is told, not raised", async () => {
  const app = await openApp();
  const cases: [string, string][] = [
    ["next-nothing", t("accountsPage.resetCardNothingToReset")],
    ["next-no-credit", t("accountsPage.resetCardNoCredit")],
    ["next-already", t("accountsPage.resetCardAlreadyUsed")],
    ["next-unconfirmed", tf("accountsPage.resetCardUnconfirmed", { kind: WEEK })],
  ];
  for (const [action, message] of cases) {
    await app.host.send("harness", { action });
    await confirmUse(app, count("codex-main"));
    await app.waitUntil(() => toastIs(app, "info", message));
    expect(app.shows("id:acct-banner")).toBe(false);
  }
  expect(readoutHas(app, "use:4 ")).toBe(true);
  // 卡没花：读数照旧。
  expect(app.texts()).toContain("0%");
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 2 }));
});

test("a card spent whose reading did not come back keeps the old numbers and says why", async () => {
  const app = await openApp();
  await app.host.send("harness", { action: "next-stale" });
  await confirmUse(app, count("codex-main"));
  await app.waitUntil(() =>
    toastIs(
      app,
      "info",
      tf("accountsPage.resetCardSpentStale", {
        kind: WEEK,
        reason: "usage unavailable: HTTP 500",
      }),
    ),
  );
  // 卡花了：不算调用失败，不插横幅。
  expect(readoutHas(app, "use:1 ")).toBe(true);
  expect(app.shows("id:acct-banner")).toBe(false);
});

test("an error from the bridge is a failed action", async () => {
  const app = await openApp();
  await app.host.send("harness", { action: "next-err" });
  await confirmUse(app, count("codex-main"));
  await app.waitFor("id:acct-banner");
  expect(app.texts()).toContain(`${USE}: usage unavailable: HTTP 403 forbidden`);
  // 没人答复过花没花：不报成功，也不报哪一种收场。
  expect(app.texts().some((text) => /^(success|info):/.test(text))).toBe(false);
  expect(app.texts()).toContain("0%");
});

test("while a card is being spent the entry is locked and another press is dropped", async () => {
  const app = await openApp();
  await app.host.send("harness", { action: "use-hold" });
  await confirmUse(app, count("codex-main"));
  await readout(app, "last:use:codex-main:any");
  // 这张卡的入口锁住。
  expect(app.enabled(count("codex-main"))).toBe(false);
  expect(app.accessibility(count("codex-main"))?.disabled).toBe(true);
  await expect(app.press(count("codex-main"))).rejects.toMatchObject({
    code: "ERR_NSH_TEST_DISABLED",
  });
  // 另一张卡的看着能按，但与切换、删除同一把单动作锁，按下去不出确认卡。
  expect(app.enabled(count("codex-points"))).toBe(true);
  await app.press(count("codex-points"));
  expect(app.shows("id:dialog-confirm-card")).toBe(false);
  expect(readoutHas(app, "use:1 ")).toBe(true);

  await app.host.send("harness", { action: "use-release" });
  await app.waitUntil(() => toastIs(app, "success", SPENT_WEEK));
  expect(app.enabled(count("codex-main"))).toBe(true);
});

test("the list view and the compact view carry the same entry, the extras line included", async () => {
  const app = await openApp();
  await app.press("acct-view-list");
  await app.waitFor("id:acct-list-view");
  await app.waitFor(count("codex-points"));
  expect(app.accessibility(count("codex-main"))?.role).toBe("button");
  // 只有点数与重置卡的那一行：读数还在一行里，重置卡那一段是入口。
  expect(app.accessibility(count("codex-points"))?.role).toBe("button");
  expect(app.texts()).toContain(`${t("accountsPage.resetCards")}`);
  await confirmUse(app, count("codex-points"));
  await app.waitUntil(() => toastIs(app, "success", SPENT_WEEK));
  expect(readoutHas(app, "last:use:codex-points:any")).toBe(true);
  // 只读的那家在这个视图里同样只有读数。
  await openAgent(app, "antigravity");
  await app.waitFor(count("agy-main"));
  expect(app.accessibility(count("agy-main"))?.role ?? null).toBeNull();

  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  await app.waitFor(count("agy-main"));
  expect(app.accessibility(count("agy-main"))?.role ?? null).toBeNull();
  await app.press("rail-codex");
  await app.waitFor(count("codex-main"));
  expect(app.accessibility(count("codex-main"))?.role).toBe("button");
  expect(app.accessibility(count("codex-points"))?.role ?? null).toBeNull();
  await confirmUse(app, count("codex-main"));
  await app.waitUntil(() => toastIs(app, "success", SPENT_WEEK));
  expect(readoutHas(app, "last:use:codex-main:any")).toBe(true);
  expect(readoutHas(app, "use:2 ")).toBe(true);
});

test("the tray popover hands the press to the workbench, where the confirm card lives", async () => {
  const app = await openApp();
  await app.host.send("harness", { action: "popover" });
  await app.waitFor("id:quota-popover-panel");
  expect(app.accessibility(trayCount("codex"))?.role).toBe("button");
  // 只读的那家：读数在，不是按钮，按不动，也不交棒。
  expect(app.accessibility(trayCount("antigravity"))?.role ?? null).toBeNull();
  await expect(app.press(trayCount("antigravity"))).rejects.toMatchObject({
    code: "ERR_NSH_TEST_NOT_FOUND",
  });
  expect(readoutHas(app, "last:none")).toBe(true);
  expect(app.shows("id:acct-page")).toBe(false);

  await app.press(trayCount("codex"));
  // 回到工作台，确认卡在那里等着；还没问上游。
  await app.waitFor("id:acct-page");
  await app.waitFor("id:dialog-confirm-ok");
  expect(readoutHas(app, "last:popover:codex-main")).toBe(true);
  expect(readoutHas(app, "use:0 ")).toBe(true);
  await app.press("dialog-confirm-ok");
  await app.waitUntil(() => toastIs(app, "success", SPENT_WEEK));
  expect(readoutHas(app, "last:use:codex-main:any")).toBe(true);
});

test("the long shot carries the reading with no entry", async () => {
  const app = await openApp();
  await app.host.send("harness", { action: "shot" });
  await app.waitFor("id:quota-popover-long");
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 2 }));
  expect(app.accessibility(trayCount("codex"))?.role ?? null).toBeNull();
  await expect(app.press(trayCount("codex"))).rejects.toMatchObject({
    code: "ERR_NSH_TEST_NOT_FOUND",
  });
  expect(readoutHas(app, "last:none")).toBe(true);
  expect(app.shows("id:dialog-confirm-card")).toBe(false);
});
