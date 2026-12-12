// 金额读数（MoneyReading）在账号页的落点。上游记的是钱包与花费、不是周期窗口的账号
// （DeepSeek）卡上读三行：充值余额 / 赠金余额、累计消费、近 30 天花费与请求数——没有百分比，
// 没有重置，也不再是一条点数行。三行怎么从真实回答里来在 ss-accounts 的
// usage/fetch/deepseek.rs；这里钉的是页面这一半：钱怎么写成字、四个面（名片卡、紧凑视图、
// 列表视图、托盘下拉窗）怎么画、只有读数变了的那一次读取能不能到达卡片。
// 纯逻辑直接单测 money.ts；四个面走 moneyReadings.test.host.tsx；三个视图与读数变更走
// accounts.test.host.tsx 的假桥装置。

import { expect, open, test } from "nsh/test";
import { setLocale } from "../../services/locale";
import { t } from "../../services/translation";
import { accountViewEqual, hasQuota } from "./logic";
import { moneyText, readingText, readingsEqual } from "./money";
import type { AccountView, MoneyReading, UsageSnapshot } from "./types";

const HOST = "./moneyReadings.test.host.tsx";
const WORKBENCH = "./accounts.test.host.tsx";
const NOW = 1_763_200_000;

const WALLETS: MoneyReading = {
  key: "wallets",
  label: "Top-up / bonus balance",
  amounts: [
    { amount: 1.66084516, currency: "CNY" },
    { amount: 0.015803, currency: "CNY" },
  ],
};
const TOTAL_SPEND: MoneyReading = {
  key: "total_spend",
  label: "Total spent",
  amounts: [{ amount: 260.46864484, currency: "CNY" }],
};
const RECENT_SPEND: MoneyReading = {
  key: "recent_spend",
  label: "Spent / requests, last 30 days",
  amounts: [{ amount: 0.135, currency: "CNY" }],
  count: 27,
};
const ROWS: MoneyReading[] = [WALLETS, TOTAL_SPEND, RECENT_SPEND];

type App = Awaited<ReturnType<typeof open>>;

function view(usage: UsageSnapshot, over: Partial<AccountView> = {}): AccountView {
  return {
    id: "deepseek-wallet",
    agent: "deepseek",
    displayName: "dev@example.com",
    createdAt: 0,
    requiresReauth: false,
    isActive: false,
    usage,
    ...over,
  };
}

// ---- 纯逻辑 ---------------------------------------------------------------------

test("an amount of money is written to the cent with its currency's sign", () => {
  expect(moneyText(1.66084516, "CNY")).toBe("¥1.66");
  expect(moneyText(0.015803, "CNY")).toBe("¥0.02");
  expect(moneyText(260.46864484, "CNY")).toBe("¥260.47");
  expect(moneyText(2.5, "USD")).toBe("$2.50");
  // 负数带负号；四舍五入到分已经是 0 的负数不挂负号；读不出是破折号。
  expect(moneyText(-3.25, "CNY")).toBe("-¥3.25");
  expect(moneyText(-0.001, "CNY")).toBe("¥0.00");
  expect(moneyText(Number.NaN, "CNY")).toBe("—");
  expect(moneyText(Number.POSITIVE_INFINITY, "USD")).toBe("—");
  // 认不出的币种：前置 ISO 代码，不猜符号。
  expect(moneyText(1.5, "EUR")).toBe("EUR 1.50");
});

test("the three rows read as the user asked for them, in both languages", () => {
  expect(ROWS.map(readingText)).toEqual([
    "充值余额 / 赠金余额: ¥1.66 / ¥0.02",
    "累计消费: ¥260.47",
    "近 30 天花费与请求数: ¥0.14 / 27 次",
  ]);
  setLocale("en");
  try {
    expect(ROWS.map(readingText)).toEqual([
      "Top-up / bonus balance: ¥1.66 / ¥0.02",
      "Total spent: ¥260.47",
      "Spend / requests, last 30 days: ¥0.14 / 27 req",
    ]);
  } finally {
    setLocale("zh-CN");
  }
});

test("a row carries only what the provider gave", () => {
  // 没有请求数就不写请求数：只有一行钱。
  const quiet = { ...RECENT_SPEND, count: null };
  expect(readingText(quiet)).toBe("近 30 天花费与请求数: ¥0.14");
  // 请求数是 0 也照写：这一段确实一次都没用。
  expect(readingText({ ...RECENT_SPEND, amounts: [{ amount: 0, currency: "CNY" }], count: 0 })).toBe(
    "近 30 天花费与请求数: ¥0.00 / 0 次"
  );
  // 页面不认的 key 用上游自己的叫法，不把 key 写到卡上。
  expect(readingText({ key: "coupons", label: "Coupons", amounts: [{ amount: 3, currency: "CNY" }] })).toBe(
    "Coupons: ¥3.00"
  );
});

test("changed readings are a changed reading of the account", () => {
  // 逐列比较：桥每次都给新数组，金额读数只能逐行比；只有读数变了也要算一次变化，否则
  // 唯一写口会把新视图当成「没变」丢掉，卡上的钱停在上一份。
  const before = view({ fetchedAt: NOW, windows: [], moneyReadings: ROWS });
  const sameAgain = view({ fetchedAt: NOW, windows: [], moneyReadings: ROWS.map((row) => ({ ...row })) });
  expect(readingsEqual(ROWS, sameAgain.usage?.moneyReadings)).toBe(true);
  expect(accountViewEqual(before, sameAgain)).toBe(true);

  for (const changed of [
    // 花的钱变了。
    ROWS.map((row) =>
      row.key === "recent_spend"
        ? { ...row, amounts: [{ amount: 2.5, currency: "CNY" }], count: 41 }
        : row
    ),
    // 同一个数换了币种。
    ROWS.map((row) =>
      row.key === "total_spend" ? { ...row, amounts: [{ amount: 260.46864484, currency: "USD" }] } : row
    ),
    // 少了一行、多了一行、换了两行的位置、上游换了叫法。
    ROWS.slice(0, 2),
    [...ROWS, { ...RECENT_SPEND, key: "coupons", label: "Coupons" }],
    [ROWS[1], ROWS[0], ROWS[2]],
    ROWS.map((row) => (row.key === "wallets" ? { ...row, label: "Wallet balance" } : row)),
  ]) {
    expect(readingsEqual(ROWS, changed)).toBe(false);
    expect(accountViewEqual(before, view({ fetchedAt: NOW, windows: [], moneyReadings: changed }))).toBe(false);
  }
  // 没有这一项（旧桥、别的 agent）与没有读数是同一回事。
  expect(readingsEqual(undefined, null)).toBe(true);
  expect(accountViewEqual(view({ fetchedAt: NOW, windows: [] }), view({ fetchedAt: NOW, windows: [] }))).toBe(true);
});

test("readings alone are quota, and no readings is the empty state", () => {
  expect(hasQuota({ fetchedAt: NOW, windows: [], moneyReadings: ROWS })).toBe(true);
  // 一个钱包都没有、用量也读不到：不出空行，走空态。
  expect(hasQuota({ fetchedAt: NOW, windows: [] })).toBe(false);
  expect(hasQuota({ fetchedAt: NOW, windows: [], moneyReadings: [] })).toBe(false);
  expect(hasQuota({ fetchedAt: NOW, windows: [], moneyReadings: null })).toBe(false);
  expect(hasQuota(null)).toBe(false);
});

// ---- 四个面 ---------------------------------------------------------------------

test("the card shows the wallet in large type and the two spends as divided rows under it", async () => {
  const app = await open(HOST, { width: 420, height: 980 });
  await app.waitFor("id:acct-reading-2-value");

  // 三行从上到下：充值余额 / 赠金余额、累计消费、近 30 天花费与请求数。
  const texts = app.texts();
  expect(texts).toContain("充值余额 / 赠金余额:");
  expect(texts).toContain("¥1.66 / ¥0.02");
  expect(texts).toContain("累计消费:");
  expect(texts).toContain("¥260.47");
  expect(texts).toContain("近 30 天花费与请求数:");
  expect(texts).toContain("¥0.14 / 27 次");
  // 钱是钱，不是点数：卡上没有那一条 credits 行。空态那句只在下面那份空快照的内框里。
  expect(app.shows("id:acct-credits")).toBe(false);
  expect(app.count("id:acct-quota-empty")).toBe(1);

  const first = app.layout("id:acct-reading-0")!;
  const second = app.layout("id:acct-reading-1")!;
  const third = app.layout("id:acct-reading-2")!;
  expect(first.y).toBeLessThan(second.y);
  expect(second.y).toBeLessThan(third.y);
  // 头一行是纯积分卡的大字，其余是小字分隔行（隔开的那条线占 5pt 内边距，行更矮）。
  expect(app.spanStyle("id:acct-reading-0 >> text:¥1.66 / ¥0.02")?.fontSize).toBe(14);
  expect(app.spanStyle("id:acct-reading-0 >> text:充值余额 / 赠金余额:")?.fontSize).toBe(11);
  expect(app.spanStyle("id:acct-reading-1 >> text:¥260.47")?.fontSize).toBe(10);
  expect(app.spanStyle("id:acct-reading-2 >> text:¥0.14 / 27 次")?.fontSize).toBe(10);
  expect(first.height).toBeGreaterThan(second.height);
});

test("the compact view keeps each row whole and the list view joins them with its separator", async () => {
  const app = await open(HOST, { width: 420, height: 980 });
  await app.waitFor("id:acct-reading-2-value");
  const texts = app.texts();
  // 紧凑视图：一句读数一个整体，三句都在，不连成一句。
  expect(texts).toContain("充值余额 / 赠金余额: ¥1.66 / ¥0.02");
  expect(texts).toContain("累计消费: ¥260.47");
  expect(texts).toContain("近 30 天花费与请求数: ¥0.14 / 27 次");
  // 列表视图：用「·」把三句连成一句。
  expect(texts).toContain(
    "充值余额 / 赠金余额: ¥1.66 / ¥0.02 · 累计消费: ¥260.47 · 近 30 天花费与请求数: ¥0.14 / 27 次"
  );
});

test("the tray popover reads the three rows in its well and the balance on the alternate row", async () => {
  const app = await open(HOST, { width: 420, height: 980 });
  await app.waitFor("id:quota-reading-2");
  // 内框里三行都在，叫法与读数同名片卡。
  for (const row of [0, 1, 2]) {
    expect(app.shows(`id:quota-reading-${row}`)).toBe(true);
  }
  expect(app.layout("id:quota-reading-0")!.y).toBeLessThan(app.layout("id:quota-reading-1")!.y);
  expect(app.layout("id:quota-reading-1")!.y).toBeLessThan(app.layout("id:quota-reading-2")!.y);
  expect(app.texts()).toContain("¥0.14 / 27 次");
  // 备选账号那一行放不下几行读数：只读钱包余额。
  expect(app.shows("id:quota-alt-reading-wallet")).toBe(true);
  expect(app.texts()).toContain("¥1.66 / ¥0.02");
});

test("an account with nothing to read stays the empty state instead of blank rows", async () => {
  const app = await open(HOST, { width: 420, height: 980 });
  await app.waitFor("id:acct-reading-2-value");
  expect(app.shows("id:nothing-quota")).toBe(true);
  expect(app.texts()).toContain(t("accountsPage.noQuota"));
  // 只有一份空快照的内框里没有任何读数行。
  const nothing = app.layout("id:nothing-quota")!;
  const lastRow = app.layout("id:acct-reading-2")!;
  expect(nothing.y).toBeGreaterThan(lastRow.y);
});

// ---- 三个视图与一次只变了读数的读取 ----------------------------------------------

test("the workbench reads the rows in the grid, the compact and the list view, and follows a changed row", async () => {
  const app = await open(WORKBENCH, { width: 1280, height: 900, platform: "macos" });
  await app.host.send("harness", { action: "deepseek-arrives" });
  await app.waitFor("id:rail-deepseek");
  await app.press("rail-deepseek");
  await app.waitFor("id:acct-reading-2-value");
  expect(app.texts()).toContain("¥1.66 / ¥0.02");
  expect(app.texts()).toContain("¥260.47");
  expect(app.texts()).toContain("¥0.14 / 27 次");

  await app.press("acct-view-compact");
  await app.waitFor("id:acct-readings");
  expect(app.texts()).toContain("近 30 天花费与请求数: ¥0.14 / 27 次");
  expect(app.texts()).not.toContain(t("accountsPage.noQuota"));
  // 紧凑卡片窄：几句各成一体、整句换行，最后一句完整落在卡片里，不被右边裁掉。
  const card = app.layout("id:acct-card-deepseek-wallet")!;
  const first = app.layout("id:acct-card-deepseek-wallet >> text:充值余额 / 赠金余额: ¥1.66 / ¥0.02")!;
  const last = app.layout("id:acct-card-deepseek-wallet >> text:近 30 天花费与请求数: ¥0.14 / 27 次")!;
  expect(last.y).toBeGreaterThan(first.y);
  expect(last.x + last.width).toBeLessThanOrEqual(card.x + card.width);
  const block = app.layout("id:acct-readings")!;
  expect(block.height).toBeGreaterThan(20);
  expect(block.x + block.width).toBeLessThanOrEqual(card.x + card.width);

  await app.press("acct-view-list");
  await app.waitUntil(() =>
    app.texts().some((text) => text.includes("累计消费: ¥260.47 · 近 30 天花费与请求数"))
  );
  expect(app.texts()).toContain(
    "充值余额 / 赠金余额: ¥1.66 / ¥0.02 · 累计消费: ¥260.47 · 近 30 天花费与请求数: ¥0.14 / 27 次"
  );

  // 同一次读取、只换了近 30 天那一行：卡上的数要跟着换（读数比较看得见金额读数）。
  await app.host.send("harness", { action: "deepseek-spends" });
  await app.waitUntil(() => app.texts().some((text) => text.includes("¥2.50 / 41 次")));
  expect(app.texts().some((text) => text.includes("¥0.14 / 27 次"))).toBe(false);
  // 别的两行没动。
  expect(app.texts().some((text) => text.includes("¥1.66 / ¥0.02 · 累计消费: ¥260.47 · 近 30 天花费与请求数: ¥2.50 / 41 次"))).toBe(true);
});
