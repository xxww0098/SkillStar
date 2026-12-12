// 卡片左下角的订阅到期读数的测试 —— 纯逻辑（windowPace.ts 的 subscriptionExpiresAt /
// subscriptionText、autoRefresh.ts 的插队）与三个视图的读数（accounts.test.host.tsx 假桥
// 装置的 `subscription-expiry` 动作）。时刻照抄上游：这里只钉「读到哪个数、怎么写」；
// 没有到期日就空着，不拿别的时间顶替。

import { expect, open, test } from "nsh/test";
import { t, tf } from "../../services/translation";
import { pickNextLruAccount, type AutoRefreshSlot } from "./autoRefresh";
import { formatStamp, mergeAccountSnapshots } from "./logic";
import type { AccountView, UsageSnapshot } from "./types";
import { expiryStamp, subscriptionExpiresAt, subscriptionText } from "./windowPace";

const HOST = "./accounts.test.host.tsx";
/** 装置的起始墙钟（Unix 秒），真墙钟下早已过去。 */
const NOW = 1_763_200_000;
/** 2100-01-01 00:00:00 UTC：固定的未来时刻，真墙钟下读数才算得出来。 */
const SUB_AT = 4_102_444_800;

function account(over: Partial<AccountView>): AccountView {
  return {
    id: "x",
    agent: "codex",
    displayName: "x",
    createdAt: NOW - 86400,
    lastUsedAt: NOW - 600,
    requiresReauth: false,
    isActive: false,
    usage: null,
    ...over,
  };
}

function usage(over: Partial<UsageSnapshot>): UsageSnapshot {
  return { fetchedAt: NOW, windows: [], ...over };
}

// ---- 纯逻辑 -----------------------------------------------------------------------

test("subscriptionExpiresAt keeps the one upstream number and drops everything unusable", () => {
  expect(subscriptionExpiresAt(account({ usage: usage({ subscriptionExpiresAt: SUB_AT }) }))).toBe(
    SUB_AT
  );
  // 还没读到额度、或这家上游不报套餐期限：没有到期可读。
  expect(subscriptionExpiresAt(account({ usage: null }))).toBeNull();
  expect(subscriptionExpiresAt(account({ usage: usage({}) }))).toBeNull();
  expect(
    subscriptionExpiresAt(account({ usage: usage({ subscriptionExpiresAt: null }) }))
  ).toBeNull();
  expect(subscriptionExpiresAt(account({ usage: usage({ subscriptionExpiresAt: 0 }) }))).toBeNull();
  expect(
    subscriptionExpiresAt(account({ usage: usage({ subscriptionExpiresAt: Number.NaN }) }))
  ).toBeNull();

  // 只换了到期日的快照也算变了：否则会被唯一写口当成「没变」丢掉，卡片停在旧读数。
  const before = [account({ id: "c1", usage: usage({}) })];
  const renewed = [account({ id: "c1", usage: usage({ subscriptionExpiresAt: SUB_AT }) })];
  const same = [account({ id: "c1", usage: usage({ subscriptionExpiresAt: null }) })];
  expect(mergeAccountSnapshots(before, renewed)[0]).not.toBe(before[0]);
  expect(mergeAccountSnapshots(before, same)[0]).toBe(before[0]);
  expect(mergeAccountSnapshots(renewed, renewed)[0]).toBe(renewed[0]);
});

test("subscriptionText reads the dated stamp and flips to expired once the time passes", () => {
  // 同年到期：与重置卡提示同一枚时间戳，写到分。
  const now = Math.floor(Date.now() / 1000);
  const inThreeDays = now + 3 * 86400;
  expect(subscriptionText(inThreeDays, now)).toBe(
    tf("accountsPage.subscriptionExpires", { date: formatStamp(inThreeDays) })
  );
  // 跨年只写到日。
  expect(subscriptionText(SUB_AT, now)).toBe(
    tf("accountsPage.subscriptionExpires", { date: expiryStamp(SUB_AT, now) })
  );
  expect(expiryStamp(SUB_AT, now)).toMatch(/^\d{4}\/\d{2}\/\d{2}$/);
  // 到了到期时刻读「已过期」，不再写日期。
  expect(subscriptionText(now, now)).toBe(t("accountsPage.subscriptionExpired"));
  expect(subscriptionText(NOW, now)).toBe(t("accountsPage.subscriptionExpired"));
});

test("pickNextLruAccount lets an account whose subscription ran out after its last fetch jump the queue", () => {
  const nowMs = 2_000_000_000;
  const nowSecs = Math.floor(nowMs / 1000);
  const rows = [
    // 10 分钟前刷的，订阅 1 分钟前才到期：快照里的到期日还停在上一期，要插队。
    account({
      id: "lapsed",
      usage: usage({ fetchedAt: nowSecs - 600, subscriptionExpiresAt: nowSecs - 60 }),
    }),
    // 20 秒前刚刷过（到期时刻在刷新之前就已过去）：上游就这么报的，不插队。
    account({
      id: "seen",
      usage: usage({ fetchedAt: nowSecs - 20, subscriptionExpiresAt: nowSecs - 60 }),
    }),
    // 还没到期。
    account({
      id: "ahead",
      usage: usage({ fetchedAt: nowSecs - 600, subscriptionExpiresAt: nowSecs + 600 }),
    }),
  ];
  const slots: Record<string, AutoRefreshSlot> = {
    lapsed: { lastRefreshedAt: nowMs - 1_000, cooldownUntil: null, consecutiveErrors: 0, isForbidden: false },
    seen: { lastRefreshedAt: nowMs - 9_000, cooldownUntil: null, consecutiveErrors: 0, isForbidden: false },
    ahead: { lastRefreshedAt: nowMs - 5_000, cooldownUntil: null, consecutiveErrors: 0, isForbidden: false },
  };
  // 不插队的话轮到 seen（最久没刷）；订阅刚到期的先走。
  expect(pickNextLruAccount(rows, slots, nowMs, new Set())).toBe("lapsed");
  expect(pickNextLruAccount(rows, slots, nowMs, new Set(["lapsed"]))).toBe("seen");
  slots.lapsed.cooldownUntil = nowMs + 30_000;
  expect(pickNextLruAccount(rows, slots, nowMs, new Set())).toBe("seen");
});

// ---- 界面 -------------------------------------------------------------------------

test("the card footer reads the subscription expiry once upstream dates the plan, and stays blank otherwise", async () => {
  const app = await open(HOST, { width: 1280, height: 900 });
  await app.waitFor("id:acct-card-codex-main");
  const dated = tf("accountsPage.subscriptionExpires", { date: expiryStamp(SUB_AT, Math.floor(Date.now() / 1000)) });
  const expired = t("accountsPage.subscriptionExpired");
  /** 操作按钮离卡片右缘多远：底部行左端空着时按钮也该留在右边。 */
  const rightInset = (): number => {
    const card = app.layout("id:acct-card-codex-main")!;
    const remove = app.layout("id:acct-delete-codex-main")!;
    return card.x + card.width - (remove.x + remove.width);
  };

  // 上游没给订阅到期：不出到期读数，也不拿最近使用/创建时间顶替——左下角就是空的。
  expect(app.shows("id:acct-subscription-codex-main")).toBe(false);
  expect(app.shows("id:acct-subscription-codex-ultra")).toBe(false);
  for (const stamp of [NOW - 120, NOW - 3600, NOW - 60]) {
    expect(app.texts()).not.toContain(formatStamp(stamp));
  }
  const blankInset = rightInset();

  await app.host.send("harness", { action: "subscription-expiry" });
  await app.waitFor("id:acct-subscription-codex-main");

  // 网格：到期的读「到期 + 日期」，过期的读「已过期」；按钮不因为左端有了读数而挪动。
  expect(app.texts()).toContain(dated);
  expect(app.texts()).toContain(expired);
  expect(app.shows("id:acct-subscription-codex-ultra")).toBe(true);
  expect(rightInset()).toBe(blankInset);
  expect(blankInset).toBeLessThan(24);

  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  expect(app.shows("id:acct-subscription-codex-main")).toBe(true);
  expect(app.texts()).toContain(dated);
  expect(app.texts()).toContain(expired);

  await app.press("acct-view-list");
  await app.waitFor("id:acct-list-view");
  expect(app.shows("id:acct-subscription-codex-main")).toBe(true);
  expect(app.texts()).toContain(dated);
  expect(app.texts()).toContain(expired);
  // 列表这一列只有一种读数：表头就写「到期」，没有到期日的行空着。
  expect(app.texts()).toContain(t("accountsPage.colSubscription"));
  expect(app.texts().some((line) => line.includes("最近使用"))).toBe(false);
});

test("an OpenCode login wears its tier as the badge and its paid-through date as the expiry; a key has neither", async () => {
  const app = await open(HOST, { width: 1280, height: 900 });
  await app.waitFor("id:acct-card-codex-main");
  await app.host.send("harness", { action: "opencode-arrives" });
  await app.waitFor("id:rail-opencode");
  await app.press("rail-opencode");
  await app.waitFor("id:acct-card-opencode-login");
  await app.waitFor("id:acct-card-opencode-key");
  const dated = tf("accountsPage.subscriptionExpires", { date: expiryStamp(SUB_AT, Math.floor(Date.now() / 1000)) });

  // 登录：档位与期限出自同一份答复。徽标照 Console 自己的叫法大写，到期日与别家同一写法。
  expect(app.shows("id:acct-plan-opencode-login")).toBe(true);
  expect(app.spanStyle("id:acct-plan-opencode-login >> text:GO").fontSize).toBe(10);
  expect(app.shows("id:acct-subscription-opencode-login")).toBe(true);
  expect(app.texts()).toContain(dated);

  // API key：订阅状态那个端点对 key 回 403，两样都读不到——右上角没有徽标，左下角空着。
  expect(app.shows("id:acct-plan-opencode-key")).toBe(false);
  expect(app.shows("id:acct-subscription-opencode-key")).toBe(false);
  expect(app.texts()).toContain("API key");
});
