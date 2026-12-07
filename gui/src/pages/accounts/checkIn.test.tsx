// 签到行与签到动作的测试——四种读法、两枚胶囊、在途锁与提示。
// 上游怎么判读、怎么留档在 ss-accounts 的 checkin 模块；这里只管页面：纯逻辑
// （checkInFlow.ts）直接单测，渲染走 checkIn.test.host.tsx（可拨手动时钟）。

import { expect, open, test } from "nsh/test";
import { t, tf } from "../../services/translation";
import { checkInFace, checkInLine } from "./checkInFlow";
import { applyAccountPatches, mergeAccountSnapshots } from "./logic";
import type { AccountView, CheckInOutcome, CheckInState } from "./types";

const HOST = "./checkIn.test.host.tsx";
/** 装置的起始墙钟（Unix 秒），与 host 的 T0 同值。 */
const T0 = 1_763_200_000;
const MIN = 60_000;

type App = Awaited<ReturnType<typeof open>>;

const DONE = `${t("accountsPage.checkInDone")} +100`;
const STREAKED = `${DONE} · ${tf("accountsPage.checkInStreak", { n: 52 })}`;
const PENDING = t("accountsPage.checkInPending");
const FAILED = t("accountsPage.checkInFailed");
const NONE = t("accountsPage.checkInNone");

function state(over: Partial<CheckInState>): CheckInState {
  return { outcome: "done", at: T0 - 60, askAgainAt: T0 + 3600, ...over };
}

function view(over: Partial<AccountView>): AccountView {
  return {
    id: "q-1",
    agent: "qoder-cn",
    displayName: "x",
    createdAt: 0,
    requiresReauth: false,
    isActive: false,
    supportsCheckIn: true,
    autoCheckIn: false,
    checkIn: null,
    ...over,
  };
}

/** 打开装置（手动时钟）并切到有签到的那一家。手动时钟下页面自己那次延时的首载不会跑，
 * 所以由装置直接触发装载。 */
async function openApp(): Promise<App> {
  const app = await open(HOST, { width: 1280, height: 900, clock: { time: T0 * 1000 } });
  await app.host.send("harness", { action: "load" });
  return app;
}

async function openQoder(): Promise<App> {
  const app = await openApp();
  await app.waitFor("id:rail-qoder-cn");
  await app.press("rail-qoder-cn");
  await app.waitFor("id:acct-checkin-qoder-done");
  return app;
}

/** 等读数行带上这段（计数是普通变量，要借脉冲重算才上屏）。 */
async function readout(app: App, fragment: string): Promise<void> {
  await app.waitUntil(() => app.texts().some((text) => text.includes(fragment)));
}

function toastIs(app: App, tone: string, message: string): boolean {
  return app.texts().includes(`${tone}:${message}`);
}

// ---- 纯逻辑（checkInFlow.ts） ---------------------------------------------------

test("the row reads the account's last answer; one that ran out reads as not checked in", () => {
  // 从没问过。
  expect(checkInFace(null, T0)).toEqual({ kind: "pending" });
  expect(checkInFace(undefined, T0)).toEqual({ kind: "pending" });

  expect(checkInFace(state({ outcome: "done", credit: 100 }), T0)).toEqual({
    kind: "done",
    credit: 100,
    streak: null,
  });
  expect(checkInFace(state({ outcome: "claimed" }), T0)).toEqual({
    kind: "done",
    credit: null,
    streak: null,
  });
  // 连签照上游的数带出来；说了 0 的当没说。
  expect(checkInFace(state({ outcome: "done", credit: 100, streak: 52 }), T0)).toEqual({
    kind: "done",
    credit: 100,
    streak: 52,
  });
  for (const streak of [0, null, undefined]) {
    expect(
      checkInFace(state({ outcome: "done", credit: 100, streak }), T0),
    ).toEqual({ kind: "done", credit: 100, streak: null });
  }
  expect(checkInFace(state({ outcome: "failed", message: "HTTP 403" }), T0)).toEqual({
    kind: "failed",
    message: "HTTP 403",
  });
  expect(checkInFace(state({ outcome: "unavailable" }), T0)).toEqual({ kind: "none" });
  expect(checkInFace(state({ outcome: "not_yet" }), T0)).toEqual({ kind: "pending" });

  // 过了有效期，昨天签过也不算今天签过：每一种答案一律读回「未签」。
  const outcomes: CheckInOutcome[] = ["done", "claimed", "failed", "unavailable", "not_yet"];
  for (const outcome of outcomes) {
    const runningOut = state({ outcome, askAgainAt: T0 + 60 });
    expect(checkInFace(runningOut, T0 + 60)).toEqual({ kind: "pending" });
    expect(checkInFace(runningOut, T0 + 59)).toEqual(checkInFace(state({ outcome }), T0));
  }
});

test("the line names the state and carries the credit only when the provider gave one", () => {
  expect(checkInLine({ kind: "done", credit: 100, streak: null })).toBe(DONE);
  expect(checkInLine({ kind: "done", credit: 12.5, streak: null })).toBe(
    `${t("accountsPage.checkInDone")} +12.5`,
  );
  expect(checkInLine({ kind: "done", credit: 0.1 * 3, streak: null })).toBe(
    `${t("accountsPage.checkInDone")} +0.3`,
  );
  expect(checkInLine({ kind: "done", credit: null, streak: null })).toBe(
    t("accountsPage.checkInDone"),
  );
  // 连签接在数额后面；上游没数（读法里已经是空的）就不接。
  expect(checkInLine({ kind: "done", credit: 100, streak: 52 })).toBe(STREAKED);
  expect(checkInLine({ kind: "done", credit: null, streak: 7 })).toBe(
    `${t("accountsPage.checkInDone")} · ${tf("accountsPage.checkInStreak", { n: 7 })}`,
  );
  expect(checkInLine({ kind: "pending" })).toBe(PENDING);
  expect(checkInLine({ kind: "failed", message: null })).toBe(FAILED);
  expect(checkInLine({ kind: "none" })).toBe(NONE);
});

test("a landed check-in answer counts as a change at the account write gate", () => {
  // 账号状态的唯一写口靠逐列比较判断「变没变」；签到几列不在比较里的话，只换了答案的
  // 落地会被整条丢掉，卡上的读数停在上一份答案。
  const before = view({});
  const same = view({});
  expect(mergeAccountSnapshots([before], [same])[0]).toBe(before);
  expect(applyAccountPatches([before], new Map([["q-1", same]]))[0]).toBe(before);

  const answered = view({ checkIn: state({ outcome: "claimed", credit: 100 }) });
  expect(mergeAccountSnapshots([before], [answered])[0]).toBe(answered);
  expect(applyAccountPatches([before], new Map([["q-1", answered]]))[0]).toBe(answered);

  const switched = view({ autoCheckIn: true });
  expect(applyAccountPatches([before], new Map([["q-1", switched]]))[0]).toBe(switched);

  // 答案逐字段一样就是没变：缺省的数额与原因按空比，不因 undefined 与 null 的写法算成两种。
  const asked = view({ checkIn: state({ outcome: "done", credit: 100 }) });
  const restated = view({ checkIn: { ...state({ outcome: "done" }), credit: 100, message: undefined } });
  expect(mergeAccountSnapshots([asked], [restated])[0]).toBe(asked);
  const restatedStreak = view({
    checkIn: { ...state({ outcome: "done" }), credit: 100, streak: null },
  });
  expect(applyAccountPatches([asked], new Map([["q-1", restatedStreak]]))[0]).toBe(asked);

  // 只换了连签天数也算一次变化：这一列不在比较里的话，读数会停在「今日已签到 +100」，
  // 上游报的连签永远出不来。
  const streaked = view({ checkIn: state({ outcome: "done", credit: 100, streak: 52 }) });
  expect(mergeAccountSnapshots([asked], [streaked])[0]).toBe(streaked);
  expect(applyAccountPatches([asked], new Map([["q-1", streaked]]))[0]).toBe(streaked);
  const unbroken = view({ checkIn: state({ outcome: "done", credit: 100, streak: 0 }) });
  expect(applyAccountPatches([asked], new Map([["q-1", unbroken]]))[0]).toBe(unbroken);
});

// ---- 页面（checkIn.test.host.tsx） ---------------------------------------------

test("an agent with a check-in shows the row in each state; an agent without one shows no row", async () => {
  const app = await openApp();
  await app.waitFor("id:acct-card-codex-main");
  expect(app.shows("id:acct-checkin-codex-main")).toBe(false);
  expect(app.texts()).not.toContain(t("accountsPage.checkInAuto"));

  await app.waitFor("id:rail-qoder-cn");
  await app.press("rail-qoder-cn");
  await app.waitFor("id:acct-checkin-qoder-done");
  for (const line of [DONE, PENDING, FAILED, NONE]) {
    expect(app.texts()).toContain(line);
  }
  // 失败的原因不占行：只收在提示里。
  expect(app.texts().some((text) => text.includes("HTTP 403 forbidden"))).toBe(false);
});

test("the check-in pill is offered only where there is something to ask for", async () => {
  const app = await openQoder();
  expect(app.shows("id:acct-checkin-press-qoder-pending")).toBe(true);
  expect(app.shows("id:acct-checkin-press-qoder-failed")).toBe(true);
  // 已签、没有活动：没什么可领的，只留自动开关。
  expect(app.shows("id:acct-checkin-press-qoder-done")).toBe(false);
  expect(app.shows("id:acct-checkin-press-qoder-none")).toBe(false);
  for (const id of ["done", "pending", "failed", "none", "stale"]) {
    expect(app.shows(`id:acct-checkin-auto-qoder-${id}`)).toBe(true);
  }
});

test("pressing check-in asks again, lands the answer, toasts, and refreshes the quota once", async () => {
  const app = await openQoder();
  await app.host.send("harness", { action: "next-claimed" });
  await app.press("acct-checkin-press-qoder-pending");

  await readout(app, "refresh:qoder-pending");
  expect(app.texts().some((text) => text.includes("checkin:1 auto:0 refresh:1"))).toBe(true);
  // 领到了：读数换成已签（三条已签里多了它这一条），签到胶囊收起，成功走 toast，正文不插横幅。
  expect(app.shows("id:acct-checkin-press-qoder-pending")).toBe(false);
  expect(app.texts().filter((text) => text === DONE).length).toBe(3);
  await app.waitUntil(() => toastIs(app, "success", DONE));
  expect(app.shows("id:acct-banner")).toBe(false);
});

test("a refused claim stays on the row as a failure and raises the banner", async () => {
  const app = await openQoder();
  await app.host.send("harness", { action: "next-failed" });
  await app.press("acct-checkin-press-qoder-failed");

  await app.waitFor("id:acct-banner");
  expect(app.texts()).toContain(`${FAILED}: usage unavailable: HTTP 403 forbidden`);
  await readout(app, "checkin:1");
  // 没领到就没有成功通知，也不刷额度；签到胶囊还在，可以再试。
  expect(app.texts().some((text) => text.startsWith("success:"))).toBe(false);
  expect(app.texts().some((text) => text.includes("checkin:1 auto:0 refresh:0"))).toBe(true);
  expect(app.shows("id:acct-checkin-press-qoder-failed")).toBe(true);
});

test("an error from the bridge is a failed action, not a failed check-in", async () => {
  const app = await openQoder();
  await app.host.send("harness", { action: "next-err" });
  await app.press("acct-checkin-press-qoder-pending");

  await app.waitFor("id:acct-banner");
  expect(app.texts()).toContain(`${t("accountsPage.checkInAction")}: usage unavailable: HTTP 500`);
  // 行上的读数没动：没人答复过，仍是「今日未签到」。
  expect(app.shows("id:acct-checkin-press-qoder-pending")).toBe(true);
  expect(app.enabled("id:acct-checkin-press-qoder-pending")).toBe(true);
});

test("no campaign and not open yet are told, not raised", async () => {
  const app = await openQoder();
  await app.host.send("harness", { action: "next-none" });
  await app.press("acct-checkin-press-qoder-pending");
  await app.waitUntil(() => toastIs(app, "info", NONE));
  expect(app.shows("id:acct-banner")).toBe(false);
  expect(app.shows("id:acct-checkin-press-qoder-pending")).toBe(false);

  await app.host.send("harness", { action: "next-notyet" });
  await app.press("acct-checkin-press-qoder-failed");
  await app.waitUntil(() => toastIs(app, "info", t("accountsPage.checkInNotYet")));
  expect(app.shows("id:acct-banner")).toBe(false);
  // 行上照旧读「未签」：还没到点也是一种没签，胶囊留着。
  expect(app.texts().filter((text) => text === PENDING).length).toBe(1);
  expect(app.shows("id:acct-checkin-press-qoder-failed")).toBe(true);
});

test("turning automatic check-in on asks at once; turning it off only clears the switch", async () => {
  const app = await openQoder();
  await app.host.send("harness", { action: "next-done" });
  await app.press("acct-checkin-auto-qoder-pending");
  await app.waitUntil(() => toastIs(app, "success", t("accountsPage.checkInAutoOn")));

  // 打开那一下就签了：这一次算在开关的调用里，没有另发一次「签到」。
  expect(app.texts().some((text) => text.includes("checkin:0 auto:1"))).toBe(true);
  expect(app.texts().some((text) => text.includes("last:auto:qoder-pending:true"))).toBe(true);
  expect(app.texts().filter((text) => text === DONE).length).toBe(3);
  expect(app.shows("id:acct-checkin-press-qoder-pending")).toBe(false);

  await app.press("acct-checkin-auto-qoder-pending");
  await app.waitUntil(() => toastIs(app, "success", t("accountsPage.checkInAutoOff")));
  // 关掉只清位：不再问上游，上一次的答案还留着。
  expect(app.texts().some((text) => text.includes("checkin:0 auto:2"))).toBe(true);
  expect(app.texts().filter((text) => text === DONE).length).toBe(3);
  expect(app.shows("id:acct-checkin-press-qoder-pending")).toBe(false);
});

test("turning it on for an account whose answer still holds asks nothing", async () => {
  const app = await openQoder();
  await app.press("acct-checkin-auto-qoder-done");
  await readout(app, "auto:qoder-done:true");
  await app.waitUntil(() => toastIs(app, "success", t("accountsPage.checkInAutoOn")));
  expect(app.texts().some((text) => text.includes("checkin:0 auto:1"))).toBe(true);
});

test("while a check-in is in flight both pills are locked and a second press is dropped", async () => {
  const app = await openQoder();
  await app.host.send("harness", { action: "next-claimed" });
  await app.host.send("harness", { action: "checkin-hold" });
  await app.press("acct-checkin-press-qoder-pending");
  await readout(app, "checkin:qoder-pending");

  // 这张卡自己的两枚胶囊锁住；另一张卡的看着能按，但与切换、删除同一把单动作锁，
  // 按下去不发请求。
  expect(app.enabled("id:acct-checkin-auto-qoder-pending")).toBe(false);
  await expect(app.press("acct-checkin-auto-qoder-pending")).rejects.toThrow(/disabled/i);
  await app.press("acct-checkin-press-qoder-failed");
  await app.press("acct-checkin-auto-qoder-done");
  expect(app.texts().some((text) => text.includes("checkin:1 auto:0"))).toBe(true);
  expect(app.shows("id:acct-banner")).toBe(false);

  await app.host.send("harness", { action: "checkin-release" });
  await app.waitUntil(() => toastIs(app, "success", DONE));
  expect(app.enabled("id:acct-checkin-auto-qoder-pending")).toBe(true);
});

test("an answer that runs out turns back into not checked in on the minute clock", async () => {
  const app = await openQoder();
  // 两分钟后过期的那条：此刻还读「已签」，没有签到胶囊。
  expect(app.shows("id:acct-checkin-press-qoder-stale")).toBe(false);

  // 没有任何数据变化，只拨钟：过了有效期，读数自己翻成「未签」，签到胶囊出来。
  await app.clock!.runFor(3 * MIN);
  await app.waitFor("id:acct-checkin-press-qoder-stale");
  expect(app.texts().filter((text) => text === DONE).length).toBe(1);
  expect(app.texts().some((text) => text.includes("checkin:0 auto:0"))).toBe(true);
});

test("the list view carries the same row; so does the compact view", async () => {
  const app = await openQoder();
  await app.press("acct-view-list");
  await app.waitFor("id:acct-list-view");
  await app.waitFor("id:acct-checkin-press-qoder-pending");
  expect(app.texts().some((text) => text.includes("checkin:0 auto:0"))).toBe(true);

  await app.host.send("harness", { action: "next-claimed" });
  await app.press("acct-checkin-press-qoder-pending");
  await app.waitUntil(() => toastIs(app, "success", DONE));
  expect(app.shows("id:acct-checkin-press-qoder-pending")).toBe(false);

  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  await app.waitFor("id:acct-checkin-qoder-done");
  // 紧凑卡上是同一枚行：几种读数都在，自动开关都在；刚领过的那张没有签到胶囊，已签的没有。
  for (const line of [DONE, FAILED, NONE]) {
    expect(app.texts()).toContain(line);
  }
  expect(app.texts()).not.toContain(PENDING);
  for (const id of ["done", "pending", "failed", "none", "stale"]) {
    expect(app.shows(`id:acct-checkin-auto-qoder-${id}`)).toBe(true);
  }
  expect(app.shows("id:acct-checkin-press-qoder-pending")).toBe(false);
  expect(app.shows("id:acct-checkin-press-qoder-failed")).toBe(true);
  // 没有签到的客户端在紧凑视图里也不出行。
  expect(app.shows("id:acct-checkin-codex-main")).toBe(false);
});

test("the compact view's pills do the same work", async () => {
  const app = await openQoder();
  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  await app.waitFor("id:acct-checkin-press-qoder-pending");

  // 签到：答案落回这张紧凑卡，额度跟着静默刷一次。
  await app.host.send("harness", { action: "next-claimed" });
  await app.press("acct-checkin-press-qoder-pending");
  await readout(app, "refresh:qoder-pending");
  await app.waitUntil(() => toastIs(app, "success", DONE));
  expect(app.shows("id:acct-checkin-press-qoder-pending")).toBe(false);
  expect(app.texts().some((text) => text.includes("checkin:1 auto:0 refresh:1"))).toBe(true);

  // 自动开关：答案还有效的账号打开时不发请求。
  await app.press("acct-checkin-auto-qoder-done");
  await app.waitUntil(() => toastIs(app, "success", t("accountsPage.checkInAutoOn")));
  expect(app.texts().some((text) => text.includes("checkin:1 auto:1"))).toBe(true);
});

test("a streak the provider counted follows the credit on the row and in the toast", async () => {
  const app = await openQoder();
  await app.host.send("harness", { action: "next-claimed-streak" });
  await app.press("acct-checkin-press-qoder-pending");

  await app.waitUntil(() => toastIs(app, "success", STREAKED));
  expect(app.texts()).toContain(STREAKED);
  // 别的行照旧：上游没数连签的，读数后面什么都不接。
  expect(app.texts().filter((text) => text === DONE).length).toBe(2);
});
