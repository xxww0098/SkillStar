// 账号页测试 —— 页头 agent 胶囊、工具栏（搜索/三态视图/筛选/排序/全部刷新/隐私）、
// 批量选择条、可关闭横幅、双栏 well 额度卡片与三标签添加对话框。
// 分两半：纯逻辑（logic.ts，直接单测）与页面 UI（accounts.test.host.tsx 假桥装置）。

import { expect, open, test } from "nsh/test";
import { locale } from "../../services/locale";
import { paletteToken } from "../../services/themeMode";
import { t, tf } from "../../services/translation";
import {
  creditText,
  filterAndSortAccounts,
  formatCreditValue,
  formatSpan,
  formatStamp,
  hasQuota,
  isServing,
  loginLine,
  maskAccountText,
  mergeAccountSnapshots,
  overallQuota,
  percentText,
  planOf,
  planKind,
  planLabel,
  remainingTone,
  resetCardCount,
  resetCardExpiry,
  resetState,
  sortAccounts,
  windowChip,
  windowLabel,
  windowOrder,
  type PlanKind,
} from "./logic";
import { resetCardTip } from "./resetCardTip";
import { resetCountdownText, timeLinePercent, windowSpanSecs } from "./windowPace";
import { planColors } from "./card";
import {
  classifyRefreshError,
  computeBackoffMs,
  computeStaggeredDelayMs,
  createAutoRefreshScheduler,
  normalizeAutoRefreshMs,
  pickNextLruAccount,
  pickStaleAccounts,
  type AutoRefreshSlot,
} from "./autoRefresh";
import type { AccountView, UsageSnapshot, UsageWindow } from "./types";

const HOST = "./accounts.test.host.tsx";
/** 装置的起始墙钟（Unix 秒），与 host 的 NOW 同值。 */
const NOW = 1_763_200_000;

function win(over: Partial<UsageWindow>): UsageWindow {
  return { key: "week", label: "Weekly", remainingPercent: 50, unit: "percent", ...over };
}

function account(over: Partial<AccountView>): AccountView {
  return {
    id: "x",
    agent: "codex",
    displayName: "x",
    createdAt: 0,
    requiresReauth: false,
    isActive: false,
    ...over,
  };
}

// ---- 纯逻辑（语义钉死） --------------------------------------------------------

/** 重置卡提示行的固定前缀（类别加冒号）：文案模板里时刻之前的那一段，剩余时长不参与匹配。 */
function tipLinePrefix(kind: string): string {
  const marker = "\u0000";
  return tf("accountsPage.resetCardExpires", { kind, when: marker, span: "" }).split(marker)[0];
}

test("plan badges classify every agent's level vocabulary and fall back to neutral", () => {
  // 顶档：Claude Max、Cursor / Antigravity Ultra、Grok Heavy 同档同色。
  expect(planKind("Ultra")).toBe("ultra");
  expect(planKind("MAX")).toBe("ultra");
  expect(planKind("GLM Coding Max")).toBe("ultra");
  expect(planKind("SuperGrok Heavy")).toBe("ultra");
  expect(planKind("G1-ULTRA-TIER")).toBe("ultra");
  expect(planKind("ULTRA 20X")).toBe("ultra");
  // 次顶：顶档的低倍率版，或 pro 的加量版。
  expect(planKind("G1-ULTRA-LITE-TIER")).toBe("ultra_lite");
  expect(planKind("ULTRA 5X")).toBe("ultra_lite");
  expect(planKind("MAX 5X")).toBe("ultra_lite");
  expect(planKind("KIRO PRO+")).toBe("ultra_lite");
  expect(planKind("PRO_PLUS")).toBe("ultra_lite");
  // pro / plus / lite 家族；Codex 的 Pro 三档 slug 分开上色：5X 降配、20X 满档、50X 顶档。
  expect(planKind(" pro 20x ")).toBe("pro");
  expect(planKind("pro")).toBe("pro");
  expect(planKind("SuperGrok")).toBe("pro");
  expect(planKind("Kiro Pro")).toBe("pro");
  expect(planKind("prolite")).toBe("pro_lite");
  expect(planKind("PRO_LITE")).toBe("pro_lite");
  expect(planKind("pro lite")).toBe("pro_lite");
  expect(planKind("pro 5x")).toBe("pro_lite");
  expect(planKind("promax")).toBe("ultra");
  expect(planKind("Plus")).toBe("plus");
  expect(planKind("X Premium+")).toBe("plus");
  expect(planKind("lite")).toBe("lite");
  expect(planKind("GLM Coding Lite")).toBe("lite");
  expect(planKind("standard-tier")).toBe("lite");
  expect(planKind("Go")).toBe("lite");
  expect(planKind("Go Plus")).toBe("plus");
  // 组织档与免费档。
  expect(planKind("Claude Team")).toBe("team");
  expect(planKind("Go Teams")).toBe("team");
  expect(planKind("Business")).toBe("team");
  expect(planKind("enterprise pro")).toBe("enterprise");
  expect(planKind("ENTERPRISE")).toBe("enterprise");
  expect(planKind("free")).toBe("free");
  expect(planKind("custom")).toBe("none");
  expect(planKind("elite")).toBe("none");
  expect(planKind(null)).toBe("none");
});

test("tier codes share one badge vocabulary and other plans stay verbatim", () => {
  const antigravity = (plan: string) => account({ agent: "antigravity", plan });
  const codex = (plan: string) => account({ agent: "codex", plan });
  expect(planLabel(antigravity("G1-ULTRA-TIER"))).toBe("ULTRA 20X");
  expect(planLabel(antigravity("G1-ULTRA-LITE-TIER"))).toBe("ULTRA 5X");
  // 代号大小写不敏感，表外的代号退回去前缀/后缀的通用归一大写。
  expect(planLabel(antigravity("g1-ultra-lite-tier"))).toBe("ULTRA 5X");
  expect(planLabel(antigravity("G1-PRO-TIER"))).toBe("PRO");
  expect(planLabel(antigravity("standard-tier"))).toBe("STANDARD");
  expect(planLabel(antigravity("FREE"))).toBe("FREE");
  // Codex 的 Pro 三档是三个 slug，各换成带倍率的短名；代号大小写不敏感。
  expect(planLabel(codex("prolite"))).toBe("PRO 5X");
  expect(planLabel(codex("pro"))).toBe("PRO 20X");
  expect(planLabel(codex("promax"))).toBe("PRO 50X");
  expect(planLabel(codex("ProLite"))).toBe("PRO 5X");
  // 表外的 slug 与别家的套餐名不动：同一串代号换了家就不换文案。
  expect(planLabel(codex("plus"))).toBe("plus");
  expect(planLabel(account({ agent: "cursor", plan: "pro" }))).toBe("pro");
  expect(planLabel(account({ agent: "kiro", plan: "promax" }))).toBe("promax");
  expect(planLabel(antigravity(""))).toBe("");
  expect(planLabel(account({ agent: "cursor", plan: "G1-ULTRA-LITE-TIER" }))).toBe(
    "G1-ULTRA-LITE-TIER",
  );
  expect(
    planLabel(
      account({
        agent: "antigravity",
        plan: "G1-ULTRA-TIER",
        usage: { fetchedAt: 0, windows: [], plan: "G1-ULTRA-LITE-TIER" },
      }),
    ),
  ).toBe("ULTRA 5X");
  // 实时读到的档位优先于账号行上的旧值。
  expect(
    planLabel(
      account({
        agent: "codex",
        plan: "pro",
        usage: { fetchedAt: 0, windows: [], plan: "promax" },
      }),
    ),
  ).toBe("PRO 50X");
  // 归一后的两档文案各自落一个色档：20X 与 5X 不再共用一套颜色。
  expect(planKind(planLabel(antigravity("G1-ULTRA-TIER")))).toBe("ultra");
  expect(planKind(planLabel(antigravity("G1-ULTRA-LITE-TIER")))).toBe("ultra_lite");
  // Codex 三档三色：5X 软底、20X 实底、50X 顶档琥珀（同 Claude Max）。
  expect(planKind(planOf(codex("prolite")))).toBe("pro_lite");
  expect(planKind(planOf(codex("pro")))).toBe("pro");
  expect(planKind(planOf(codex("promax")))).toBe("ultra");
});

test("every plan tier paints its own color pair and the Ultra filter keeps both", () => {
  const kinds: PlanKind[] = [
    "ultra",
    "ultra_lite",
    "pro",
    "pro_lite",
    "plus",
    "lite",
    "team",
    "enterprise",
    "free",
  ];
  const pairs = kinds.map((kind) => {
    const colors = planColors(kind);
    return `${colors.bg}/${colors.fg}/${colors.border ?? ""}`;
  });
  expect(new Set(pairs).size).toBe(kinds.length);
  // 无套餐不上色，与 FREE 同档。
  expect(planColors("none")).toEqual(planColors("free"));

  const ultra = account({ id: "ag-20x", agent: "antigravity", plan: "G1-ULTRA-TIER" });
  const lite = account({ id: "ag-5x", agent: "antigravity", plan: "G1-ULTRA-LITE-TIER" });
  const filterBy = (filter: "ultra" | "all") =>
    filterAndSortAccounts([ultra, lite], {
      query: "",
      filter,
      sortBy: "default",
      sortDir: "desc",
      servingId: null,
    });
  expect(filterBy("ultra").map((row) => row.id)).toEqual([ultra.id, lite.id]);
  expect(filterBy("all").length).toBe(2);
});

test("the remaining meter bands at 80/40/10", () => {
  expect(remainingTone(100)).toBe("ok");
  expect(remainingTone(80)).toBe("ok");
  expect(remainingTone(79)).toBe("warn");
  expect(remainingTone(40)).toBe("warn");
  expect(remainingTone(39)).toBe("amber");
  expect(remainingTone(10)).toBe("amber");
  expect(remainingTone(9)).toBe("danger");
  expect(remainingTone(0)).toBe("danger");
  expect(percentText(74.6)).toBe("75%");
  expect(percentText(140)).toBe("100%");
  expect(percentText(-4)).toBe("0%");
});

test("windows order five_hour -> week -> the rest, then credits stay apart", () => {
  const ordered = windowOrder([
    win({ key: "week", label: "Weekly" }),
    win({ key: "opus", label: "Opus" }),
    win({ key: "five_hour", label: "5h" }),
    win({ key: "sonnet", label: "Sonnet" }),
  ]);
  expect(ordered.map((entry) => entry.key)).toEqual(["five_hour", "week", "opus", "sonnet"]);
  expect(windowLabel(win({ key: "five_hour", label: "anything" }))).toBe("5h");
  expect(windowLabel(win({ key: "opus", label: "  " }))).toBe("opus");
  expect(windowChip(win({ used: 13, total: 100, unit: "count" }))).toBe("13/100");
  expect(windowChip(win({ used: 300, total: 1200, unit: "usd-cents" }))).toBe("$3.00/$12.00");
  expect(windowChip(win({ used: 13 }))).toBeNull();
});

test("long grouped window labels compact limit suffixes", () => {
  expect(
    windowLabel(win({ key: "gemini-weekly", label: "Gemini Models · Weekly Limit" })),
  ).toBe("Gemini Models · Weekly");
  expect(
    windowLabel(win({ key: "claude-5h", label: "Claude and GPT models · Five Hour Limit" })),
  ).toBe("Claude and GPT models · 5h");
  expect(windowLabel(win({ key: "prompt", label: "User Prompt credits" }))).toBe(
    "User Prompt credits",
  );
  expect(windowLabel(win({ key: "auto", label: "Auto + Composer" }))).toBe("Auto + Composer");
});

test("a window's span is the real period when upstream gives its start, else a period word", () => {
  const DAY = 86400;
  const start = 1_794_297_600; // 2026-11-10T08:00:00Z
  // 上游给了周期起点：时长是「重置时刻 − 起点」的实数——按月计费的周期 28 到 31 天不等。
  const november = win({
    key: "auto",
    label: "Auto + Composer",
    startsAt: start,
    resetsAt: start + 30 * DAY,
  });
  expect(windowSpanSecs(november)).toBe(30 * DAY);
  // 实际周期压过周期词：标称 30 天的月窗，这一段是 31 天就按 31 天算。
  expect(windowSpanSecs(win({ key: "month", startsAt: start, resetsAt: start + 31 * DAY }))).toBe(
    31 * DAY,
  );
  // 起点不早于重置时刻：不算周期，退回周期词；周期词也没有就不画线。
  expect(windowSpanSecs(win({ key: "week", startsAt: start, resetsAt: start }))).toBe(7 * DAY);
  expect(windowSpanSecs({ ...november, startsAt: november.resetsAt })).toBeNull();
  expect(windowSpanSecs({ ...november, resetsAt: null })).toBeNull();

  expect(windowSpanSecs(win({ key: "five_hour", label: "anything" }))).toBe(5 * 3600);
  expect(windowSpanSecs(win({ key: "week", label: "5h" }))).toBe(7 * 86400);
  expect(windowSpanSecs(win({ key: "month" }))).toBe(30 * 86400);
  // Antigravity 的桶以 bucketId 作 key，周期只在标签里；厂商的复数与数词写法都认。
  expect(windowSpanSecs(win({ key: "gemini-weekly", label: "Gemini Models · Weekly" }))).toBe(
    7 * 86400,
  );
  expect(
    windowSpanSecs(win({ key: "opus", label: "Claude and GPT models · 5h" })),
  ).toBe(5 * 3600);
  expect(windowSpanSecs(win({ key: "x", label: "30 Day Limit" }))).toBe(30 * 86400);
  // 数词与单位连写也认：`claude-5h`、`30d`。
  expect(windowSpanSecs(win({ key: "claude-5h", label: "Claude · Five Hour Limit" }))).toBe(5 * 3600);
  expect(windowSpanSecs(win({ key: "opus", label: "Sonnet · 30d" }))).toBe(30 * 86400);
  // 周期认不出：不猜，这种窗口不画匀速线。
  expect(windowSpanSecs(win({ key: "opus", label: "Opus" }))).toBeNull();
  expect(windowSpanSecs(win({ key: "prompt", label: "User Prompt credits" }))).toBeNull();
});

test("the pace line sits where the window's time puts it, measured from the left edge", () => {
  const now = 1_763_200_000;
  const week = win({ key: "week", resetsAt: now + 95 * 3600 });
  expect(Math.abs(timeLinePercent(week, now)! - (95 / 168) * 100)).toBeLessThan(1e-10);
  // 窗口刚开（甚至重置时刻比整窗还远）钉在右端。
  expect(timeLinePercent(win({ key: "five_hour", resetsAt: now + 5 * 3600 }), now)).toBe(100);
  expect(timeLinePercent(win({ key: "five_hour", resetsAt: now + 9 * 3600 }), now)).toBe(100);
  // 实际周期同理：30 天的订阅周期过去一半，线在一半处。
  const start = now - 15 * 86400;
  expect(
    timeLinePercent(win({ key: "auto", label: "Auto + Composer", startsAt: start, resetsAt: start + 30 * 86400 }), now),
  ).toBe(50);
  // 到了重置时刻线回到右端重新走（下一窗已经开始），不钉在左端；错过整整一窗也照样往后推。
  expect(timeLinePercent(week, now + 95 * 3600)).toBe(100);
  expect(timeLinePercent(week, now + 95 * 3600 + 84 * 3600)).toBe(50);
  expect(Math.abs(timeLinePercent(week, now + 95 * 3600 + 169 * 3600)! - (167 / 168) * 100)).toBeLessThan(1e-10);
  // 周期认不出、没有重置时刻：不画线。
  expect(timeLinePercent(win({ key: "opus", label: "Opus", resetsAt: now + 3600 }), now)).toBeNull();
  expect(timeLinePercent(win({ key: "week", resetsAt: null }), now)).toBeNull();
  expect(timeLinePercent(win({ key: "week" }), now)).toBeNull();
  expect(timeLinePercent(win({ key: "week", resetsAt: 0 }), now)).toBeNull();
});

test("the reset countdown reads the wall clock and flips to reset once it passes", () => {
  const now = 1_763_200_000;
  expect(resetCountdownText(now + 3 * 86400 + 4 * 3600, now)).toBe("3d 4h");
  expect(resetCountdownText(now + 4 * 3600 + 5 * 60, now)).toBe("4h 5m");
  expect(resetCountdownText(now + 30, now)).toBe("1m");
  expect(resetCountdownText(now - 1, now)).toBe(t("accountsPage.resetDone"));
  expect(resetCountdownText(null, now)).toBeNull();
  expect(resetCountdownText(undefined, now)).toBeNull();
  expect(resetCountdownText(0, now)).toBeNull();
});

test("credits read as a value, a dollar amount, or unlimited", () => {
  expect(creditText({ label: "Credits", remaining: 12.5, unlimited: false, unit: "count" })).toEqual({
    unlimited: false,
    text: "12.5",
  });
  expect(creditText({ label: "Credits", unlimited: true, unit: "count" })).toEqual({
    unlimited: true,
    text: "",
  });
  expect(creditText({ label: "Balance", remaining: 300, unlimited: false, unit: "usd-cents" })).toEqual({
    unlimited: false,
    text: "$3.00",
  });
});

test("the reset line counts down and flips to reset once the time passes", () => {
  const now = 1763200000;
  expect(formatSpan(3 * 86400 + 4 * 3600)).toBe("3d 4h");
  expect(formatSpan(31 * 60)).toBe("31m");
  expect(formatSpan(0)).toBe("0m");
  const at = now + 3 * 86400 + 4 * 3600;
  const live = resetState(at, now);
  expect(live.kind).toBe("in");
  if (live.kind === "in") {
    expect(live.span).toBe("3d 4h");
    expect(live.when).toBe(formatStamp(at));
  }
  expect(resetState(now - 1, now).kind).toBe("done");
  expect(resetState(null, now).kind).toBe("none");
  expect(resetState(0, now).kind).toBe("none");
});

test("the serving account sorts first and client reconciliation supersedes the list", () => {
  const rows = [
    account({ id: "a", createdAt: 1 }),
    account({ id: "b", createdAt: 2 }),
    account({ id: "c", createdAt: 3 }),
  ];
  expect(sortAccounts(rows, "c").map((row) => row.id)).toEqual(["c", "a", "b"]);
  expect(sortAccounts(rows, null).map((row) => row.id)).toEqual(["a", "b", "c"]);
  const cached = account({ id: "a", isActive: true });
  const live = { agent: cached.agent, accountId: "b", source: "cli" };
  expect(isServing(cached, undefined)).toBe(true);
  expect(isServing(cached, { ...live, accountId: null })).toBe(false);
  expect(isServing(cached, live)).toBe(false);
  expect(isServing(rows[1], live)).toBe(true);
});

test("privacy masking, overall quota, and filter/sort work together", () => {
  expect(maskAccountText("primary@example.com", true)).toBe("prim***@example.com");
  expect(maskAccountText("primary@example.com", false)).toBe("primary@example.com");
  expect(maskAccountText("Primary Codex", true)).not.toBe("Primary Codex");

  const a = account({
    id: "a",
    displayName: "Alpha",
    email: "alpha@example.com",
    plan: "pro",
    createdAt: 1,
    lastUsedAt: 100,
    usage: {
      fetchedAt: 10,
      windows: [win({ key: "five_hour", remainingPercent: 90 }), win({ remainingPercent: 70 })],
    },
  });
  const b = account({
    id: "b",
    displayName: "Beta",
    email: "beta@example.com",
    plan: "ultra",
    createdAt: 3,
    lastUsedAt: 300,
    usage: {
      fetchedAt: 10,
      windows: [win({ key: "five_hour", remainingPercent: 30 })],
    },
  });
  const c = account({
    id: "c",
    displayName: "Gamma",
    requiresReauth: true,
    createdAt: 2,
    lastUsedAt: 200,
  });

  expect(overallQuota(a)).toBe(80);
  expect(overallQuota(c)).toBe(-1);

  const rows = [a, b, c];
  expect(
    filterAndSortAccounts(rows, {
      query: "beta",
      filter: "all",
      sortBy: "default",
      sortDir: "desc",
      servingId: "a",
    }).map((r) => r.id),
  ).toEqual(["b"]);

  expect(
    filterAndSortAccounts(rows, {
      query: "",
      filter: "reauth",
      sortBy: "default",
      sortDir: "desc",
      servingId: "a",
    }).map((r) => r.id),
  ).toEqual(["c"]);

  expect(
    filterAndSortAccounts(rows, {
      query: "",
      filter: "all",
      sortBy: "quota",
      sortDir: "desc",
      servingId: "b",
    }).map((r) => r.id),
  ).toEqual(["a", "b", "c"]);

  expect(
    filterAndSortAccounts(rows, {
      query: "",
      filter: "all",
      sortBy: "last_used",
      sortDir: "asc",
      servingId: "b",
    }).map((r) => r.id),
  ).toEqual(["a", "c", "b"]);

  expect(
    filterAndSortAccounts(rows, {
      query: "",
      filter: "all",
      sortBy: "created_at",
      sortDir: "desc",
      servingId: "a",
    }).map((r) => r.id),
  ).toEqual(["b", "c", "a"]);
});

test("the login line used by actions prefers email, then provider accountId, then the record id", () => {
  expect(locale()).toBe("zh-CN");
  expect(loginLine(account({ id: "c1", email: "me@example.com", accountId: "u-99" }))).toBe(
    "me@example.com",
  );
  expect(loginLine(account({ id: "c1", email: "  ", accountId: "27741789126905948" }))).toBe(
    "27741789126905948",
  );
  expect(loginLine(account({ id: "c1", email: "  " }))).toBe("c1");
  expect(loginLine(account({ id: "c1" }))).toBe("c1");

  const withAccountId = account({
    id: "c2",
    displayName: "xxww0098",
    accountId: "27741789126905948",
  });
  expect(
    filterAndSortAccounts([withAccountId], {
      query: "27741789",
      filter: "all",
      sortBy: "default",
      sortDir: "desc",
      servingId: null,
    }).map((r) => r.id),
  ).toEqual(["c2"]);
});

test("filterAndSortAccounts honors customOrder on default sort without wiping it under explicit sorts", () => {
  const a = account({
    id: "a",
    displayName: "Alpha",
    createdAt: 10,
    lastUsedAt: 100,
    usage: { fetchedAt: 10, windows: [win({ remainingPercent: 20 })] },
  });
  const b = account({
    id: "b",
    displayName: "Beta",
    createdAt: 20,
    lastUsedAt: 200,
    usage: { fetchedAt: 10, windows: [win({ remainingPercent: 90 })] },
  });
  const c = account({
    id: "c",
    displayName: "Gamma",
    createdAt: 30,
    lastUsedAt: 300,
    usage: { fetchedAt: 10, windows: [win({ remainingPercent: 50 })] },
  });
  const newcomer = account({
    id: "d",
    displayName: "Delta",
    createdAt: 40,
    lastUsedAt: 50,
    usage: { fetchedAt: 10, windows: [win({ remainingPercent: 75 })] },
  });

  // Default desc honors customOrder and appends newcomers sorted by default tie-break.
  expect(
    filterAndSortAccounts([a, b, c, newcomer], {
      query: "",
      filter: "all",
      sortBy: "default",
      sortDir: "desc",
      servingId: "b",
      customOrder: ["c", "a", "b"],
    }).map((r) => r.id),
  ).toEqual(["c", "a", "b", "d"]);

  // Default asc reverses custom order.
  expect(
    filterAndSortAccounts([a, b, c], {
      query: "",
      filter: "all",
      sortBy: "default",
      sortDir: "asc",
      servingId: "b",
      customOrder: ["c", "a", "b"],
    }).map((r) => r.id),
  ).toEqual(["b", "a", "c"]);

  // Explicit sort overrides customOrder cleanly.
  expect(
    filterAndSortAccounts([a, b, c], {
      query: "",
      filter: "all",
      sortBy: "quota",
      sortDir: "desc",
      servingId: "a",
      customOrder: ["c", "a", "b"],
    }).map((r) => r.id),
  ).toEqual(["b", "c", "a"]);

  // Stale customOrder with no matching ids falls back to serving-first default sort.
  expect(
    filterAndSortAccounts([a, b, c], {
      query: "",
      filter: "all",
      sortBy: "default",
      sortDir: "desc",
      servingId: "a",
      customOrder: ["gone-1", "gone-2"],
    }).map((r) => r.id),
  ).toEqual(["a", "c", "b"]);
});

test("formatCreditValue converts credits objects into display text without [object Object]", () => {
  expect(
    formatCreditValue({ label: "Credits", remaining: 12.5, unlimited: false, unit: "count" }, "无限"),
  ).toBe("12.5");
  expect(
    formatCreditValue({ label: "Credits", unlimited: true, unit: "count" }, "无限"),
  ).toBe("无限");
  expect(
    formatCreditValue({ label: "Balance", remaining: 300, unlimited: false, unit: "usd-cents" }, "Unlimited"),
  ).toBe("$3.00");
});

// ---- 页面 UI（假桥装置） --------------------------------------------------------

async function openHost(width = 1280, height = 900) {
  return open(HOST, { width, height });
}

test("left sidebar lists the three agents with counts without duplicate top pills", async () => {
  const app = await openHost();
  await app.waitFor("id:rail-codex");
  expect(app.shows("id:acct-rail")).toBe(false);
  for (const agent of ["codex", "claude-code", "cursor"]) {
    expect(app.shows(`id:rail-${agent}`)).toBe(true);
    expect(app.shows(`id:rail-icon-${agent}`)).toBe(true);
  }
  expect(app.texts()).toContain("Codex");
  expect(app.texts()).toContain("Claude Code");
  expect(app.texts()).toContain("Cursor");
  expect(app.texts()).toContain("2");
  expect(app.texts()).toContain("0");
  expect(app.texts()).toContain("1");
  expect(app.texts()).toContain("primary@example.com");
  expect(app.texts()).toContain("ultra@example.com");
});

test("cards render active pill, ultra/pro badges, meter tones, and card typography", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-card-codex-main");
  await app.waitFor("id:acct-card-codex-ultra");

  expect(app.shows("id:acct-current-codex-main")).toBe(true);
  expect(app.texts()).toContain(t("accountsPage.current"));
  expect(app.shows("id:acct-plan-codex-main")).toBe(true);
  expect(app.shows("id:acct-plan-codex-ultra")).toBe(true);
  expect(app.texts()).toContain("PRO 20X");
  expect(app.texts()).toContain("ULTRA");

  expect(app.shows("id:acct-pct-five_hour")).toBe(true);
  expect(app.shows("id:acct-agent-icon-codex-main")).toBe(true);
  expect(app.shows("id:acct-agent-icon-codex-ultra")).toBe(true);
  const mainCheckbox = app.layout("id:acct-select-codex-main")!;
  const mainIcon = app.layout("id:acct-agent-icon-codex-main")!;
  const mainName = app.layout("id:acct-name-codex-main")!;
  expect(mainIcon.x).toBeGreaterThanOrEqual(mainCheckbox.x + mainCheckbox.width);
  expect(mainIcon.x + mainIcon.width).toBeLessThanOrEqual(mainName.x);
  expect(app.texts()).toContain("92%");
  expect(app.texts()).toContain("75%");
  expect(app.texts()).toContain("25%");
  expect(app.texts()).toContain("12.5");
  expect(app.texts()).toContain("primary@example.com");

  const name = app.spanStyle("text:primary@example.com");
  expect(name.fontSize).toBe(13);
  expect(name.fontWeight).toBe(600);

  const currentStyle = app.spanStyle("id:acct-current-codex-main >> text:当前");
  expect(currentStyle.fontSize).toBe(10);
  expect(currentStyle.fontWeight).toBe(600);
  expect(currentStyle.color.toLowerCase()).toBe((paletteToken("ok") + "ff").toLowerCase());

  const okPercent = app.spanStyle("text:92%");
  expect(okPercent.fontSize).toBe(12);
  expect(okPercent.fontWeight).toBe(700);
  expect(okPercent.color.toLowerCase()).toBe((paletteToken("ok") + "ff").toLowerCase());

  const warnPercent = app.spanStyle("text:75%");
  expect(warnPercent.fontSize).toBe(12);
  expect(warnPercent.color.toLowerCase()).toBe((paletteToken("warn") + "ff").toLowerCase());

  const amberPercent = app.spanStyle("text:25%");
  expect(amberPercent.color.toLowerCase()).toBe((paletteToken("amber") + "ff").toLowerCase());

  const plan = app.spanStyle("text:PRO 20X");
  expect(plan.fontSize).toBe(10);
  expect(plan.fontWeight).toBe(600);

  // 所有窗口统一复用 WindowMeter 收在同一内部圆角矩形内，且左右起点与长度完全一致。
  const mainWell = app.layout("id:acct-quota-codex-main")!;
  const fiveBar = app.layout("id:acct-card-codex-main >> id:acct-meter-five_hour")!;
  const weekBar = app.layout("id:acct-card-codex-main >> id:acct-meter-week")!;
  expect(fiveBar.x).toBeGreaterThan(mainWell.x);
  expect(fiveBar.y).toBeGreaterThan(mainWell.y);
  expect(fiveBar.x + fiveBar.width).toBeLessThan(mainWell.x + mainWell.width);
  expect(weekBar.y + weekBar.height).toBeLessThan(mainWell.y + mainWell.height);
  expect(fiveBar.x).toBe(weekBar.x);
  expect(fiveBar.width).toBe(weekBar.width);
});

/** 额度内框底到删除键顶：设计上只有行距和底栏内边距，多余高度由额度内框吸收，不留空洞。 */
function quotaToActions(app: Awaited<ReturnType<typeof openHost>>, id: string): number {
  const quota = app.layout(`id:acct-quota-${id}`)!;
  const remove = app.layout(`id:acct-delete-${id}`)!;
  return remove.y - (quota.y + quota.height);
}

test("grid cards match height within a row without leaving a hole above the actions", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-card-codex-main");
  await app.waitFor("id:acct-card-codex-ultra");

  const mainGap = quotaToActions(app, "codex-main");
  const ultraGap = quotaToActions(app, "codex-ultra");
  // 同行卡片等高拉伸，多余高度由中段额度内框吸收，两张卡的额度框与底栏按钮齐平且不留空洞。
  expect(app.layout("id:acct-card-codex-ultra")!.height).toBe(
    app.layout("id:acct-card-codex-main")!.height,
  );
  expect(app.layout("id:acct-quota-codex-ultra")!.y).toBe(
    app.layout("id:acct-quota-codex-main")!.y,
  );
  expect(app.layout("id:acct-quota-codex-ultra")!.height).toBe(
    app.layout("id:acct-quota-codex-main")!.height,
  );
  expect(app.layout("id:acct-delete-codex-ultra")!.y).toBe(
    app.layout("id:acct-delete-codex-main")!.y,
  );
  expect(Math.abs(mainGap - ultraGap)).toBeLessThan(4);
  expect(mainGap).toBeGreaterThan(8);
  expect(mainGap).toBeLessThan(36);
  expect(ultraGap).toBeLessThan(36);

  // 单行邮箱主标题对齐：有独立用户名的卡与仅有邮箱的卡头部同高，单卡行保持紧凑。
  const namedInset =
    app.layout("id:acct-quota-codex-main")!.y - app.layout("id:acct-card-codex-main")!.y;
  await app.press("rail-kiro");
  await app.waitFor("id:acct-card-kiro-credits");
  expect(app.shows("id:acct-email-kiro-credits")).toBe(false);
  expect(app.layout("id:acct-card-kiro-credits")!.height).toBeLessThan(200);
  const kiroInset =
    app.layout("id:acct-quota-kiro-credits")!.y - app.layout("id:acct-card-kiro-credits")!.y;
  expect(Math.abs(kiroInset - namedInset)).toBeLessThan(2);
  const kiroGap = quotaToActions(app, "kiro-credits");
  expect(kiroGap).toBeGreaterThan(8);
  expect(kiroGap).toBeLessThan(36);
});

test("an expired login without email falls back to username on the single title line and shows the re-authorize row", async () => {
  const app = await openHost();
  await app.waitFor("id:rail-cursor");
  await app.press("rail-cursor");
  await app.waitFor("id:acct-card-cursor-1");
  expect(app.texts()).toContain(t("accountsPage.reauthNeeded"));
  expect(app.texts()).toContain("Cursor Work");
  expect(app.shows("id:acct-email-cursor-1")).toBe(false);
  expect(app.shows("id:acct-reauth-cursor-1")).toBe(true);
  expect(app.shows("id:acct-quota-error-cursor-1")).toBe(true);
  expect(app.shows("id:acct-plan-cursor-1")).toBe(true);
  expect(app.texts()).toContain("38%");
});

test("switching activates, toasts the switch, and adds no banner", async () => {
  const app = await openHost();
  await app.waitFor("id:rail-cursor");
  await app.press("rail-cursor");
  await app.waitFor("id:acct-switch-cursor-1");
  await app.waitUntil(() => app.texts().some((s) => s.includes("list:1")));
  await app.press("acct-switch-cursor-1");
  await app.waitUntil(() => app.texts().some((s) => s.includes("activate:1")));
  await app.host.send("harness", { action: "activate-ok" });

  await app.waitUntil(() => app.shows("id:acct-current-cursor-1"));
  // 切换成功后状态就地更新，不再冗余重拉 list；正文不插横幅，仅发 toast。
  expect(app.texts().some((s) => s.includes("list:1"))).toBe(true);
  expect(app.texts()).toContain(tf("accountsPage.switchedBanner", { name: "cursor-1" }));
  // 这家的客户端随时读凭据：toast 不带「重启客户端」的按钮（D-131）。
  expect(app.texts().some((s) => s.includes("action:none"))).toBe(true);
  expect(app.shows("id:acct-banner")).toBe(false);

  await app.host.send("harness", { action: "cursor-logout" });
  await app.press("acct-refresh-cursor-1");
  await app.waitUntil(() => !app.shows("id:acct-current-cursor-1"));
});

test("a refused switch keeps the old active mark and reports the domain error", async () => {
  const app = await openHost();
  await app.waitFor("id:rail-cursor");
  await app.press("rail-cursor");
  await app.waitFor("id:acct-switch-cursor-1");
  await app.press("acct-switch-cursor-1");
  await app.host.send("harness", { action: "activate-err" });
  await app.waitUntil(() => app.texts().some((s) => s.includes("switch refused by the client")));
  expect(app.shows("id:acct-current-cursor-1")).toBe(false);
  // 失败留在可关闭的横幅上。
  await app.waitFor("id:acct-banner");
  await app.press("acct-banner-close");
  await app.waitUntil(() => !app.shows("id:acct-banner"));
});

test("claude-code signs in from the oauth tab, and its paste row names the code it is given", async () => {
  const app = await openHost();
  await app.waitFor("id:rail-claude-code");
  await app.press("rail-claude-code");
  await app.waitFor("id:acct-add-claude-code");
  // 空态是一整块虚线面板（占满工具栏以下的窗口高度），不另设页内占位卡。
  expect(app.shows("id:acct-empty")).toBe(true);
  expect(app.texts()).toContain(tf("accountsPage.emptyTitle", { agent: "Claude Code" }));
  expect(app.texts()).toContain(t("accountsPage.emptyHint"));

  await app.press("acct-add-claude-code");
  await app.waitFor("id:acct-add-card");
  // 它的浏览器登录是官方 CLI 自己的：直接落在 OAuth 页，不再说「不提供」。
  await app.waitFor("id:acct-add-oauth");
  const noOauth = tf("accountsPage.noOauthHint", { agent: "Claude Code" });
  expect(app.texts().some((s) => s.includes(noOauth))).toBe(false);
  // 另外两条路（Token / JSON、本地导入）还在页签上。
  expect(app.texts()).toContain(t("accountsPage.tabToken"));
  expect(app.texts()).toContain(t("accountsPage.tabLocal"));

  await app.press("acct-add-oauth");
  await app.waitFor("id:acct-add-waiting");
  // 它收的不只是回调地址，还有授权页给的「授权码#state」：粘贴行照常在。
  await app.waitFor("id:acct-add-callback");
  expect(app.texts()).toContain(t("accountsPage.callbackLabel"));
  expect(app.texts().some((s) => s.includes("start:1"))).toBe(true);

  await app.press("acct-add-cancel");
  await app.waitUntil(() => !app.shows("id:acct-add-card"));
});

test("a start that lands after the dialog moved on is cancelled, not applied to the new one", async () => {
  const app = await openHost();
  await app.host.send("harness", { action: "start-hold" });
  await app.waitFor("id:rail-kiro");
  await app.press("rail-kiro");
  // Kiro 已有账号：从工具栏的「添加账号」进对话框。
  await app.waitFor("id:acct-toolbar-add");
  await app.press("acct-toolbar-add");
  await app.waitFor("id:acct-add-oauth");
  await app.press("acct-add-oauth");
  // start 还没回来：等待段没出现，浏览器也还没打开。
  await app.waitUntil(() => app.texts().some((s) => s.includes("start:1")));
  expect(app.shows("id:acct-add-waiting")).toBe(false);
  expect(app.openedUrls()).toEqual([]);

  // 等不及了：关掉对话框，改给另一家 agent 添加。
  await app.press("acct-add-close");
  await app.waitUntil(() => !app.shows("id:acct-add-card"));
  await app.press("rail-zcode");
  await app.waitFor("id:acct-add-zcode");
  await app.press("acct-add-zcode");
  await app.waitFor("id:acct-add-oauth");

  // 第一次 start 这才回来：它属于已经关掉的那次打开，当场取消，不落进新的对话框。
  await app.host.send("harness", { action: "start-release" });
  await app.waitUntil(() => app.texts().some((s) => s.includes("cancel:1")));
  expect(app.shows("id:acct-add-waiting")).toBe(false);
  expect(app.openedUrls()).toEqual([]);
  expect(app.texts().some((s) => s.includes("finish:0"))).toBe(true);
  // 新对话框还是自己的样子：停在 OAuth 页，按钮可以按。
  expect(app.texts().some((s) => s.includes("dialog:zcode:oauth:idle"))).toBe(true);
  expect(app.shows("id:acct-add-oauth")).toBe(true);

  await app.press("acct-add-close");
  await app.waitUntil(() => !app.shows("id:acct-add-card"));
});

test("a failed start after the dialog moved on leaves no error behind", async () => {
  const app = await openHost();
  await app.host.send("harness", { action: "start-hold" });
  await app.waitFor("id:rail-kiro");
  await app.press("rail-kiro");
  await app.waitFor("id:acct-toolbar-add");
  await app.press("acct-toolbar-add");
  await app.waitFor("id:acct-add-oauth");
  await app.press("acct-add-oauth");
  await app.waitUntil(() => app.texts().some((s) => s.includes("start:1")));

  // 先关掉、再给另一家打开，失败这才回来：新对话框里不该出现那次失败的文案。
  await app.press("acct-add-close");
  await app.waitUntil(() => !app.shows("id:acct-add-card"));
  await app.waitFor("id:rail-cursor");
  await app.press("rail-cursor");
  await app.waitFor("id:acct-toolbar-add");
  await app.press("acct-toolbar-add");
  await app.waitFor("id:acct-add-oauth");
  await app.waitUntil(() => app.texts().some((s) => s.includes("dialog:cursor:oauth:idle")));

  await app.host.send("harness", { action: "start-fail" });
  await app.waitFor("id:acct-add-oauth");
  expect(app.texts().some((s) => s.includes("no claude command on this machine"))).toBe(false);
  expect(app.shows("id:acct-banner")).toBe(false);
  expect(app.texts().some((s) => s.includes("dialog:cursor:oauth:idle"))).toBe(true);

  await app.press("acct-add-close");
  await app.waitUntil(() => !app.shows("id:acct-add-card"));
});

test("the oauth flow waits, takes a pasted callback, and lands the account", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-toolbar-add");
  await app.press("acct-toolbar-add");
  await app.waitFor("id:acct-add-card");
  expect(app.shows("id:acct-add-agent-icon")).toBe(true);
  await app.press("acct-add-oauth");

  await app.waitFor("id:acct-add-waiting");
  expect(app.openedUrls()).toEqual([
    "https://auth.example/oauth?redirect_uri=http%3A%2F%2F127.0.0.1%3A1455%2Fcallback",
  ]);
  expect(app.shows("id:acct-add-open")).toBe(true);
  expect(app.shows("id:acct-add-copy-url")).toBe(true);
  expect(app.shows("id:acct-add-callback")).toBe(true);
  expect(app.texts()).toContain(t("accountsPage.waiting"));

  await app.press("acct-add-callback-submit");
  expect(app.texts()).toContain(t("accountsPage.needCallback"));

  await app.type("id:acct-add-callback", "http://127.0.0.1:1455/callback?code=abc");
  await app.press("acct-add-callback-submit");
  await app.waitUntil(() => app.texts().some((s) => s.includes("callback:1")));
  await app.host.send("harness", { action: "finish-ok" });

  await app.waitUntil(() => !app.shows("id:acct-add-card"));
  expect(app.texts()).toContain(t("accountsPage.added"));
  // 成功反馈只走 toast，不再插一条页面横幅把列表顶下去。
  expect(app.shows("id:acct-banner")).toBe(false);
  await app.waitUntil(() => app.shows("id:acct-card-codex-new"));
});

test("closing the oauth dialog cancels the pending login", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-toolbar-add");
  await app.press("acct-toolbar-add");
  await app.waitFor("id:acct-add-oauth");
  await app.press("acct-add-oauth");
  await app.waitFor("id:acct-add-waiting");
  await app.press("acct-add-cancel");
  await app.waitUntil(() => !app.shows("id:acct-add-card"));
  await app.waitUntil(() => app.texts().some((s) => s.includes("cancel:1")));
});

test("local import and token import tabs both add an account", async () => {
  const app = await openHost();
  await app.waitFor("id:rail-cursor");
  await app.press("rail-cursor");
  await app.waitFor("id:acct-toolbar-add");
  await app.press("acct-toolbar-add");
  await app.waitFor("id:acct-tab-local");
  await app.press("acct-tab-local");
  await app.waitFor("id:acct-add-local");
  await app.press("acct-add-local");
  await app.waitUntil(() => app.shows("id:acct-card-cursor-local"));
  expect(app.texts()).toContain(t("accountsPage.importedLocal"));
  expect(app.shows("id:acct-banner")).toBe(false);

  await app.press("acct-toolbar-add");
  await app.waitFor("id:acct-add-token");
  await app.press("acct-add-token");
  await app.waitFor("id:acct-add-token-input");
  await app.press("acct-add-token-submit");
  expect(app.texts()).toContain(t("accountsPage.needToken"));
  await app.type("id:acct-add-token-input", "sk-token-1");
  await app.press("acct-add-token-submit");
  await app.waitUntil(() => app.shows("id:acct-card-cursor-token"));
  expect(app.texts()).toContain(t("accountsPage.importedToken"));
  expect(app.shows("id:acct-banner")).toBe(false);
  await app.host.send("harness", { action: "last-call" });
  await app.waitUntil(() =>
    app.texts().some((text) => text.includes("token=cursor|sk-token-1")),
  );
});

test("toolbar search, clear filters, privacy masking, and 3-way view switcher work", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-card-codex-main");
  expect(app.shows("id:acct-grid-view")).toBe(true);

  await app.type("id:acct-search-input", "nonexistent");
  await app.waitFor("id:acct-no-match");
  await app.press("acct-clear-filters");
  await app.waitFor("id:acct-card-codex-main");

  await app.press("acct-toolbar-privacy");
  await app.waitUntil(() => app.texts().includes("prim***@example.com"));
  expect(app.texts()).not.toContain("Primary Codex");
  expect(app.texts()).not.toContain("primary@example.com");

  await app.press("acct-toolbar-privacy");
  await app.waitUntil(() => app.texts().includes("primary@example.com"));
  expect(app.texts()).not.toContain("Primary Codex");

  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  expect(app.texts()).toContain("primary@example.com");
  await app.press("acct-view-list");
  await app.waitFor("id:acct-list-view");
  expect(app.texts()).toContain("primary@example.com");
  await app.press("acct-view-grid");
  await app.waitFor("id:acct-grid-view");
});

/** 这张卡此刻在屏幕上，且没被滚动视口裁掉。 */
function cardInView(app: Awaited<ReturnType<typeof open>>, cardId: string): boolean {
  const card = app.layout(`id:acct-card-${cardId}`);
  return card !== null && !card.clipped;
}

/** 这张卡整个落在它的列表视口里（布局取整到整点，留 1pt 余量）。 */
function expectCardInsideView(
  app: Awaited<ReturnType<typeof open>>,
  cardId: string,
  viewId: string,
): void {
  const card = app.layout(`id:acct-card-${cardId}`)!;
  const view = app.layout(`id:${viewId}`)!;
  expect(card !== null && view !== null).toBe(true);
  expect(card.clipped).toBe(false);
  expect(card.y).toBeGreaterThanOrEqual(view.y - 1);
  expect(card.y + card.height).toBeLessThanOrEqual(view.y + view.height + 1);
}

/** 落地之后装置的状态读数：没有等着落地的请求，停在这家 agent 上，搜索词与筛选都清了。 */
const LANDED = "reveal:- agent:devin-desktop query: filter:all";

test("a jump from the tray lands on the card that needs attention: search and filter cleared, its row in view", async () => {
  const app = await openHost(1280, 760);
  await app.waitFor("id:acct-card-codex-main");
  await app.host.send("harness", { action: "many-devin-accounts" });

  // 搜索框里留着只匹配 Codex 的词。不清掉，Devin 的卡全在「无匹配」后面。
  await app.type("id:acct-search-input", "Primary");
  await app.waitUntil(() => !app.shows("id:acct-card-codex-ultra"));

  // 网格视图：换 agent、清搜索词，再把排在末尾的那张卡滚进视口。
  await app.host.send("harness", { action: "jump-devin-reauth" });
  await app.waitUntil(() => cardInView(app, "devin-reauth"));
  expect(app.value("id:acct-search-input")).toBe("");
  expect(app.shows("id:acct-no-match")).toBe(false);
  expect(app.shows("id:acct-card-codex-main")).toBe(false);
  expect(app.texts()).toContain(LANDED);
  expectCardInsideView(app, "devin-reauth", "acct-grid-view");

  // 同一家 agent、筛选正卡在「需重新授权」上：跳到另一张卡时筛选要复位，不然那张卡不显示。
  await app.press("id:acct-filter-trigger");
  await app.waitFor("id:acct-filter-opt-reauth");
  await app.press("id:acct-filter-opt-reauth");
  await app.waitUntil(() => !app.shows("id:acct-card-devin-30"));
  await app.host.send("harness", { action: "jump-devin-broken" });
  await app.waitUntil(() => cardInView(app, "devin-broken"));
  expect(app.texts()).toContain(LANDED);
  expect(app.texts()).toContain(tf("accountsPage.filterAll", { count: 32 }));
  expectCardInsideView(app, "devin-broken", "acct-grid-view");

  // 列表视图与紧凑视图各自接同一份请求：列表一行一张卡，目标在最后一行。
  await app.press("acct-view-list");
  await app.waitFor("id:acct-list-view");
  expect(cardInView(app, "devin-broken")).toBe(false);
  await app.host.send("harness", { action: "jump-devin-broken" });
  await app.waitUntil(() => cardInView(app, "devin-broken"));
  expectCardInsideView(app, "devin-broken", "acct-list-view");

  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  expect(cardInView(app, "devin-broken")).toBe(false);
  await app.host.send("harness", { action: "jump-devin-broken" });
  await app.waitUntil(() => cardInView(app, "devin-broken"));
  expectCardInsideView(app, "devin-broken", "acct-compact-view");

  // 跳过来的路上那张卡已经没了：请求照样交回，不留着挡下一次换 agent 回顶。
  await app.host.send("harness", { action: "jump-devin-gone" });
  await app.waitUntil(() => app.texts().includes(LANDED));
  await app.press("rail-codex");
  await app.waitFor("id:acct-card-codex-main");
  await app.press("rail-devin-desktop");
  await app.waitUntil(() => cardInView(app, "devin-30"));
  expect(cardInView(app, "devin-broken")).toBe(false);
});

test("a jump from the tray still finds the card while the accounts page is hidden behind another page", async () => {
  const app = await openHost(1280, 760);
  await app.waitFor("id:acct-card-codex-main");
  await app.host.send("harness", { action: "many-devin-accounts" });

  // 点托盘角标时账号页多半不是当前页：它是保活页，行还冻结在上次的 Codex 上。
  // 选中 Agent 与切页必须一起落地，视图才会按新的 Agent 找那张卡。
  await app.host.send("harness", { action: "leave-accounts-page" });
  await app.host.send("harness", { action: "jump-devin-broken" });

  await app.waitUntil(() => cardInView(app, "devin-broken"));
  expect(app.shows("id:acct-card-codex-main")).toBe(false);
  expect(app.texts()).toContain(LANDED);
  expectCardInsideView(app, "devin-broken", "acct-grid-view");
});

test("selection bar selects all, toggles the selection off, and batch deletes after confirmation", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-selection-bar");
  await app.press("acct-select-all");
  await app.waitFor("id:acct-selected-count");
  expect(app.texts()).toContain(tf("accountsPage.selectedCount", { count: 2 }));

  await app.press("acct-select-all");
  await app.waitUntil(() => !app.shows("id:acct-selected-count"));

  await app.press("acct-select-codex-ultra");
  await app.waitFor("id:acct-batch-delete");
  await app.press("acct-batch-delete");
  await app.waitFor("id:dialog-confirm-ok");
  await app.press("dialog-confirm-ok");

  await app.waitUntil(() => !app.shows("id:acct-card-codex-ultra"));
  expect(app.shows("id:acct-card-codex-main")).toBe(true);
  // 单卡（这里只勾了一张）成功同样是 toast，正文不插横幅。
  expect(app.texts()).toContain(`${t("common.delete")} ${t("common.done")}`);
  expect(app.shows("id:acct-banner")).toBe(false);
});

test("batch delete reports its count in a toast, not a page banner", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-selection-bar");
  await app.press("acct-select-all");
  await app.waitFor("id:acct-selected-count");
  await app.press("acct-batch-delete");
  await app.waitFor("id:dialog-confirm-ok");
  await app.press("dialog-confirm-ok");
  await app.waitUntil(() => app.texts().includes(tf("accountsPage.batchDeleted", { count: 2 })));
  expect(app.shows("id:acct-banner")).toBe(false);
});

test("capability-driven non-oauth agent shows brand icon, loading skeleton, and local source metadata", async () => {
  const app = await openHost();
  await app.waitFor("id:rail-devin-desktop");
  await app.press("rail-devin-desktop");
  await app.waitFor("id:acct-add-devin-desktop");
  expect(app.shows("id:acct-empty")).toBe(true);
  expect(app.shows("id:acct-empty-icon-devin-desktop")).toBe(true);
  expect(app.texts()).toContain(tf("accountsPage.emptyTitle", { agent: "Devin Desktop" }));

  // 加载骨架（AccountsSkeletonGrid）与空态互斥切换
  await app.host.send("harness", { action: "loading-on" });
  await app.waitFor("id:acct-skeleton");
  expect(app.shows("id:acct-empty")).toBe(false);
  await app.host.send("harness", { action: "loading-off" });
  await app.waitUntil(() => !app.shows("id:acct-skeleton"), { timeout: 2000 });
  expect(app.shows("id:acct-empty")).toBe(true);

  // supportsOauth=false 的任何新增 agent 均直达 local Tab 且渲染 backend localSource
  await app.press("acct-add-devin-desktop");
  await app.waitFor("id:acct-add-card");
  expect(app.shows("id:acct-add-local")).toBe(true);
  expect(app.texts()).toContain(
    tf("accountsPage.localSourcePath", { source: "Devin Desktop state.vscdb" }),
  );

  await app.press("acct-tab-oauth");
  await app.waitFor("id:acct-add-oauth");
  expect(app.texts()).toContain(tf("accountsPage.noOauthHint", { agent: "Devin Desktop" }));
});

test("credits-only accounts format cleanly in compact and list views without [object Object]", async () => {
  const app = await openHost();
  await app.waitFor("id:rail-kiro");
  await app.press("rail-kiro");
  await app.waitFor("id:acct-card-kiro-credits");

  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  expect(app.texts()).toContain("Credits 12.5");
  expect(app.texts().some((line) => line.includes("[object Object]"))).toBe(false);

  await app.press("acct-view-list");
  await app.waitFor("id:acct-list-view");
  expect(app.texts()).toContain("Credits · 12.5");
  expect(app.texts().some((line) => line.includes("[object Object]"))).toBe(false);
});

test("antigravity grouped quota windows render compacted labels cleanly across grid, compact, and list views", async () => {
  const app = await openHost();
  await app.waitFor("id:rail-antigravity");
  await app.press("rail-antigravity");
  await app.waitFor("id:acct-card-ag-ultra");

  const expectedLabels = [
    "Gemini Models · Weekly",
    "Gemini Models · 5h",
    "Claude and GPT models · Weekly",
    "Claude and GPT models · 5h",
  ];
  const expectedPercents = ["63%", "84%", "99%", "100%"];

  expect(app.shows("id:acct-plan-ag-ultra")).toBe(true);
  expect(app.shows("id:acct-agent-icon-ag-ultra")).toBe(true);
  expect(app.layout("id:acct-agent-icon-ag-ultra")!.x).toBeLessThan(
    app.layout("id:acct-name-ag-ultra")!.x,
  );
  expect(app.texts()).toContain("user@example.com");
  expect(app.texts()).toContain("ULTRA 20X");
  expect(app.texts()).not.toContain("G1-ULTRA-TIER");
  for (const label of expectedLabels) {
    expect(app.texts()).toContain(label);
  }
  for (const pct of expectedPercents) {
    expect(app.texts()).toContain(pct);
  }
  const agWell = app.layout("id:acct-quota-ag-ultra")!;
  const agBars = ["gemini-weekly", "gemini-5h", "claude-weekly", "claude-5h"].map(
    (k) => app.layout(`id:acct-card-ag-ultra >> id:acct-meter-${k}`)!,
  );
  for (const bar of agBars) {
    expect(bar.x).toBeGreaterThan(agWell.x);
    expect(bar.x + bar.width).toBeLessThan(agWell.x + agWell.width);
    expect(bar.y).toBeGreaterThan(agWell.y);
    expect(bar.y + bar.height).toBeLessThan(agWell.y + agWell.height);
    expect(bar.x).toBe(agBars[0]!.x);
    expect(bar.width).toBe(agBars[0]!.width);
  }

  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  expect(app.shows("id:acct-agent-icon-ag-ultra")).toBe(true);
  expect(app.layout("id:acct-agent-icon-ag-ultra")!.x).toBeLessThan(
    app.layout("id:acct-name-ag-ultra")!.x,
  );
  expect(app.texts()).toContain("user@example.com");
  expect(app.texts()).toContain("ULTRA 20X");
  for (const label of expectedLabels) {
    expect(app.texts()).toContain(label);
  }
  for (const pct of expectedPercents) {
    expect(app.texts()).toContain(pct);
  }

  await app.press("acct-view-list");
  await app.waitFor("id:acct-list-view");
  expect(app.shows("id:acct-agent-icon-ag-ultra")).toBe(true);
  expect(app.layout("id:acct-agent-icon-ag-ultra")!.x).toBeLessThan(
    app.layout("id:acct-name-ag-ultra")!.x,
  );
  expect(app.texts()).toContain("user@example.com");
  expect(app.texts()).toContain("ULTRA 20X");
  for (const label of expectedLabels) {
    expect(app.texts()).toContain(label);
  }
  for (const pct of expectedPercents) {
    expect(app.texts()).toContain(pct);
  }
});

test("staggered auto-refresh computes dynamic step with min-gap floor and jitter", () => {
  expect(computeStaggeredDelayMs(30_000, 2, { jitterRatio: 0 })).toBe(15_000);
  expect(computeStaggeredDelayMs(30_000, 20, { minGapMs: 2_000, jitterRatio: 0 })).toBe(2_000);
  expect(computeStaggeredDelayMs(30_000, 2, { jitterRatio: 0.15, random: () => 1 })).toBe(17_250);
  expect(computeStaggeredDelayMs(30_000, 2, { jitterRatio: 0.15, random: () => 0 })).toBe(12_750);
});

test("only the offered cycles are valid saved auto-refresh intervals", () => {
  expect(normalizeAutoRefreshMs(null)).toBe(null);
  expect(normalizeAutoRefreshMs(30_000)).toBe(30_000);
  expect(normalizeAutoRefreshMs(900_000)).toBe(900_000);
  // 手改过文件、或旧版本存下的选项表里没有的周期：按关闭处理，不猜。
  expect(normalizeAutoRefreshMs(45_000)).toBe(null);
  expect(normalizeAutoRefreshMs(0)).toBe(null);
});

test("staggered auto-refresh picks LRU eligible account and skips cooling/reauth/in-flight", () => {
  const now = 1_000_000;
  const rows = [
    account({ id: "a" }),
    account({ id: "b" }),
    account({ id: "c", requiresReauth: true }),
  ];
  const slots: Record<string, AutoRefreshSlot> = {
    a: { lastRefreshedAt: now - 5_000, cooldownUntil: null, consecutiveErrors: 0, isForbidden: false },
    b: { lastRefreshedAt: now - 10_000, cooldownUntil: null, consecutiveErrors: 0, isForbidden: false },
  };
  expect(pickNextLruAccount(rows, slots, now, new Set())).toBe("b");
  expect(pickNextLruAccount(rows, slots, now, new Set(["b"]))).toBe("a");
  slots.b.cooldownUntil = now + 30_000;
  expect(pickNextLruAccount(rows, slots, now, new Set())).toBe("a");
  expect(classifyRefreshError("HTTP 429 Too Many Requests")).toBe("rate_limited");
  expect(classifyRefreshError("403 Forbidden")).toBe("transient");
  expect(classifyRefreshError("login required: credential rejected: HTTP 401")).toBe("auth_required");
  expect(classifyRefreshError("401 Unauthorized")).toBe("auth_required");
  expect(classifyRefreshError("network timeout")).toBe("transient");
});

test("pickNextLruAccount lets an account whose window reset after its last fetch jump the queue", () => {
  const nowMs = 2_000_000_000;
  const nowSecs = Math.floor(nowMs / 1000);
  const rows = [
    // 10 分钟前刷的，窗口 1 分钟前才重置：快照里的剩余率是上一窗的旧值，要插队。
    account({
      id: "due",
      usage: { fetchedAt: nowSecs - 600, windows: [win({ key: "five_hour", resetsAt: nowSecs - 60 })] },
    }),
    // 20 秒前刚刷过（重置时刻在刷新之前就已过去）：上游就这么报的，不插队。
    account({
      id: "seen",
      usage: { fetchedAt: nowSecs - 20, windows: [win({ key: "five_hour", resetsAt: nowSecs - 60 })] },
    }),
    // 窗口还没到期。
    account({
      id: "ahead",
      usage: { fetchedAt: nowSecs - 600, windows: [win({ key: "five_hour", resetsAt: nowSecs + 600 })] },
    }),
  ];
  const slots: Record<string, AutoRefreshSlot> = {
    due: { lastRefreshedAt: nowMs - 1_000, cooldownUntil: null, consecutiveErrors: 0, isForbidden: false },
    seen: { lastRefreshedAt: nowMs - 9_000, cooldownUntil: null, consecutiveErrors: 0, isForbidden: false },
    ahead: { lastRefreshedAt: nowMs - 5_000, cooldownUntil: null, consecutiveErrors: 0, isForbidden: false },
  };
  // 不插队的话轮到 seen（最久没刷）；有窗口刚重置的先走。
  expect(pickNextLruAccount(rows, slots, nowMs, new Set())).toBe("due");
  // 插队的在途：其余照旧按 LRU。
  expect(pickNextLruAccount(rows, slots, nowMs, new Set(["due"]))).toBe("seen");
  // 插队的还在冷却里：同样跳过它。
  slots.due.cooldownUntil = nowMs + 30_000;
  expect(pickNextLruAccount(rows, slots, nowMs, new Set())).toBe("seen");
});

test("pickStaleAccounts selects expired or unfetched accounts", () => {
  const nowMs = 2_000_000_000;
  const nowSecs = Math.floor(nowMs / 1000);
  const rows = [
    account({ id: "fresh", usage: { fetchedAt: nowSecs - 20, windows: [] } }),
    account({ id: "stale-snap", usage: { fetchedAt: nowSecs - 120, windows: [] } }),
    account({ id: "unfetched", usage: null }),
    account({ id: "reauth", requiresReauth: true, usage: null }),
  ];
  const slots: Record<string, AutoRefreshSlot> = {
    "stale-snap": {
      lastRefreshedAt: nowMs - 10_000,
      cooldownUntil: null,
      consecutiveErrors: 0,
      isForbidden: false,
    },
  };
  // stale-snap 内存刷新时刻仅过 10s，不再重复补刷；unfetched 尚无快照需补刷。
  expect(pickStaleAccounts(rows, slots, nowMs, new Set(), 60)).toEqual(["unfetched"]);
  expect(pickStaleAccounts(rows, {}, nowMs, new Set(), 60)).toEqual(["stale-snap", "unfetched"]);
});

test("computeBackoffMs applies exponential backoff capped at 10m for both transient and rate-limited errors", () => {
  expect([1, 2, 3, 4, 5, 6, 7, 8].map((n) => computeBackoffMs("transient", n))).toEqual([
    15_000,
    30_000,
    60_000,
    120_000,
    240_000,
    480_000,
    600_000,
    600_000,
  ]);
  expect([1, 2, 3, 4, 5].map((n) => computeBackoffMs("rate_limited", n))).toEqual([
    60_000,
    120_000,
    240_000,
    480_000,
    600_000,
  ]);
});

test("pickNextLruAccount advances past failed attempts using lastAttemptedAt so healthy accounts are not starved", () => {
  const nowMs = 2_000_000_000;
  const rows = [
    account({ id: "a", usage: { fetchedAt: 1_000, windows: [] } }),
    account({ id: "b", usage: { fetchedAt: 1_100, windows: [] } }),
  ];
  const slots: Record<string, AutoRefreshSlot> = {
    a: {
      lastRefreshedAt: null,
      lastAttemptedAt: 1_500_000,
      cooldownUntil: nowMs - 1_000,
      consecutiveErrors: 1,
      isForbidden: false,
    },
  };
  expect(pickNextLruAccount(rows, slots, nowMs, new Set())).toBe("b");

  slots.b = {
    lastRefreshedAt: 1_600_000,
    lastAttemptedAt: 1_600_000,
    cooldownUntil: null,
    consecutiveErrors: 0,
    isForbidden: false,
  };
  expect(pickNextLruAccount(rows, slots, nowMs, new Set())).toBe("a");
});

test("auto-refresh scheduler survives single-account in-flight and schedules wakeups across full cooldown", () => {
  let savedMs: number | null = 30_000;
  let inFlight: string[] = [];
  const rows = [account({ id: "solo", usage: { fetchedAt: 1_000, windows: [] } })];
  const scheduler = createAutoRefreshScheduler({
    prefs: {
      load: () => savedMs,
      save: (ms) => {
        savedMs = ms;
      },
    },
    getCandidates: () => rows,
    getInFlightIds: () => inFlight,
    onTickAccount: async () => {},
    jitterRatio: 0,
  });

  try {
    scheduler.reschedule();
    const initialTick = scheduler.nextTickAt();
    expect(initialTick).not.toBeNull();

    inFlight = ["solo"];
    scheduler.reschedule();
    expect(scheduler.nextTickAt()).toBe(initialTick);

    inFlight = [];
    const t0 = Date.now();
    scheduler.markError("solo", "network timeout", t0);
    const slot1 = scheduler.slots().solo;
    expect(slot1.consecutiveErrors).toBe(1);
    expect(slot1.cooldownUntil).toBe(t0 + 15_000);
    expect(slot1.lastAttemptedAt).toBe(t0);
    expect(scheduler.nextTickAt()).not.toBeNull();

    const t1 = t0 + 15_000;
    scheduler.markError("solo", "network timeout", t1);
    scheduler.markError("solo", "network timeout", t1 + 1);
    const slot3 = scheduler.slots().solo;
    expect(slot3.consecutiveErrors).toBe(3);
    expect(slot3.cooldownUntil).toBe(t1 + 1 + 60_000);
    expect(scheduler.nextTickAt()).not.toBeNull();
    expect(scheduler.nextTickAt()!).toBeGreaterThanOrEqual(slot3.cooldownUntil!);

    scheduler.markRefreshed("solo", t1 + 2);
    const recovered = scheduler.slots().solo;
    expect(recovered.consecutiveErrors).toBe(0);
    expect(recovered.cooldownUntil).toBeNull();
    expect(scheduler.nextTickAt()).not.toBeNull();
  } finally {
    scheduler.dispose();
  }
});

test("auto-refresh toolbar menu toggles interval and shows global multi-agent staggered preview", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-auto-refresh-trigger");
  expect(app.texts()).toContain(t("accountsPage.autoRefreshOff"));
  // 装置初始未设周期 = 关闭；选了周期后保存。
  expect(app.texts()).toContain("prefs:off");

  await app.press("acct-auto-refresh-trigger");
  await app.waitFor("id:acct-auto-refresh-panel");
  await app.press("acct-auto-refresh-opt-30000");
  await app.waitUntil(() => !app.shows("id:acct-auto-refresh-panel"));
  expect(app.texts()).toContain(tf("accountsPage.autoRefreshLabel", { label: "30 秒" }));
  expect(app.texts()).toContain("prefs:30000");

  await app.press("acct-auto-refresh-trigger");
  await app.waitFor("id:acct-auto-refresh-preview");
  // 全库 5 张卡里除 cursor-1 (requiresReauth) 外共 4 张可用，30s / 4 ≈ 8s 步进。
  expect(app.texts()).toContain(tf("accountsPage.autoRefreshPreview", { count: 4, step: 8 }));

  await app.press("acct-auto-refresh-opt-off");
  await app.waitUntil(() => !app.shows("id:acct-auto-refresh-panel"));
  expect(app.texts()).toContain(t("accountsPage.autoRefreshOff"));
  expect(app.texts()).toContain("prefs:off");
});

test("codex reset card count normalizes in logic and renders across grid, compact, and list views", async () => {
  expect(resetCardCount(null)).toBeNull();
  expect(resetCardCount({ fetchedAt: 1, windows: [], resetCredits: -1 })).toBeNull();
  expect(resetCardCount({ fetchedAt: 1, windows: [], resetCredits: 0 })).toBe(0);
  expect(resetCardCount({ fetchedAt: 1, windows: [], resetCredits: 2.9 })).toBe(2);
  expect(hasQuota({ fetchedAt: 1, windows: [], resetCredits: 2 })).toBe(true);
  expect(hasQuota({ fetchedAt: 1, windows: [], resetCredits: null })).toBe(false);

  const prev = [
    account({ id: "c1", usage: { fetchedAt: 10, windows: [], resetCredits: 2 } }),
  ];
  const same = [
    account({ id: "c1", usage: { fetchedAt: 10, windows: [], resetCredits: 2 } }),
  ];
  const changed = [
    account({ id: "c1", usage: { fetchedAt: 10, windows: [], resetCredits: 1 } }),
  ];
  expect(mergeAccountSnapshots(prev, same)[0]).toBe(prev[0]);
  expect(mergeAccountSnapshots(prev, changed)[0]).not.toBe(prev[0]);

  const app = await openHost();
  await app.waitFor("id:acct-card-codex-main");
  expect(app.shows("id:acct-reset-cards")).toBe(true);
  expect(app.texts()).toContain(`${t("accountsPage.resetCards")}:`);
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 2 }));
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 0 }));

  await app.press("acct-view-compact");
  await app.waitFor("id:acct-compact-view");
  expect(app.shows("id:acct-reset-cards")).toBe(true);
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 2 }));
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 0 }));

  await app.press("acct-view-list");
  await app.waitFor("id:acct-list-view");
  expect(app.shows("id:acct-reset-cards")).toBe(true);
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 2 }));
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 0 }));
});

test("the reset card tip dates each codex card, and only when the provider dates its cards", async () => {
  const now = NOW;
  const usage = (over: Partial<UsageSnapshot>): UsageSnapshot => ({
    fetchedAt: 1,
    windows: [],
    resetCredits: 2,
    ...over,
  });
  const line = (kind: string, at: number, span: string) =>
    tf("accountsPage.resetCardExpires", { kind, when: formatStamp(at), span });
  const prefix = (kind: string) => tipLinePrefix(kind);

  // 上游没给过期时刻（或给了个非法的）：没有提示。
  expect(resetCardExpiry(null)).toBeNull();
  expect(resetCardExpiry(usage({}))).toBeNull();
  expect(resetCardExpiry(usage({ resetCreditsExpiresAt: 0 }))).toBeNull();
  expect(resetCardExpiry(usage({ resetCreditsExpiresAt: now + 3600 }))).toBe(now + 3600);

  // Codex 的卡不分窗口，但就是周额度的重置卡：跟 ZCode 的周卡同一个叫法，只有合计的
  // 时刻时是一行，记最早过期的那张与剩余时长，不写「最快」。
  const week = t("accountsPage.resetCardKindWeek");
  const expiresAt = now + 86400 + 3600;
  expect(resetCardTip(usage({ resetCreditsExpiresAt: expiresAt }), now)).toEqual([
    line(week, expiresAt, "1d 1h"),
  ]);
  // 上游逐张给了时刻（Codex 真机上两张隔两周）：一张一行，早的在前——只留最早的那张
  // 会把第二张藏掉。
  const later = now + 14 * 86400 + 3600;
  expect(
    resetCardTip(
      usage({
        resetCreditKinds: [{ key: "", count: 2, expiresAt, expiresAtPerCard: [later, expiresAt] }],
      }),
      now,
    ),
  ).toEqual([line(week, expiresAt, "1d 1h"), line(week, later, "14d 1h")]);
  // 已经过期：那一行不挂提示。
  expect(resetCardTip(usage({ resetCreditsExpiresAt: now - 1 }), now)).toBeNull();
  expect(resetCardTip(usage({}), now)).toBeNull();

  // 过期时刻变了也要换卡（否则提示停在旧时刻）。
  const prev = [account({ id: "c1", usage: usage({ fetchedAt: 10, resetCreditsExpiresAt: 100 }) })];
  const moved = [
    account({ id: "c1", usage: usage({ fetchedAt: 10, resetCreditsExpiresAt: 200 }) }),
  ];
  const same = [account({ id: "c1", usage: usage({ fetchedAt: 10, resetCreditsExpiresAt: 100 }) })];
  expect(mergeAccountSnapshots(prev, same)[0]).toBe(prev[0]);
  expect(mergeAccountSnapshots(prev, moved)[0]).not.toBe(prev[0]);

  // 卡片上：悬停「N 张」胶囊出提示（提示是桌面上的悬停气泡，装置按桌面平台打开）。
  const app = await open(HOST, { width: 1280, height: 900, platform: "macos" });
  await app.waitFor("id:acct-card-codex-main");
  await app.hover("id:acct-card-codex-main >> id:acct-reset-cards");
  const codexPrefix = prefix(week);
  await app.waitUntil(() =>
    app
      .texts()
      .some((text) => text.startsWith(codexPrefix) && text.includes(formatStamp(4_102_444_800))),
  );
  // 第二张卡自己的那一行也在（装置给的两张隔着 13 天），两张各说各的时刻。
  expect(
    app
      .texts()
      .some(
        (text) =>
          text.startsWith(codexPrefix) &&
          text.includes(formatStamp(4_102_444_800 + 13 * 86400 + 3600)),
      ),
  ).toBe(true);
});

test("the reset card tip splits by the window the cards reset", async () => {
  const now = NOW;
  const fiveHourAt = now + 3600 + 43 * 60;
  const weekAt = now + 16 * 86400 + 3 * 3600;
  const split: UsageSnapshot = {
    fetchedAt: 1,
    windows: [],
    resetCredits: 5,
    resetCreditsExpiresAt: fiveHourAt,
    resetCreditKinds: [
      { key: "five_hour", count: 1, expiresAt: fiveHourAt },
      { key: "week", count: 4, expiresAt: weekAt },
    ],
  };
  const line = (kind: string, at: number, span: string) =>
    tf("accountsPage.resetCardExpires", { kind, when: formatStamp(at), span });
  const prefix = (kind: string) => tipLinePrefix(kind);
  const fiveHour = t("accountsPage.resetCardKindFiveHour");
  const week = t("accountsPage.resetCardKindWeek");

  // 一类一行、从上往下：「类别：时刻（剩余时长）」，各记这一类里最早过期的那张。
  expect(resetCardTip(split, now)).toEqual([
    line(fiveHour, fiveHourAt, "1h 43m"),
    line(week, weekAt, "16d 3h"),
  ]);
  // 5 小时那张过期了：那一行消失，周的照常；周也过期后不再挂提示。
  expect(resetCardTip(split, fiveHourAt)).toEqual([
    line(week, weekAt, formatSpan(weekAt - fiveHourAt)),
  ]);
  expect(resetCardTip(split, weekAt)).toBeNull();
  // 上游分了类，只是手里一张能用的都没有：不退回合计的那一行。
  expect(resetCardTip({ ...split, resetCreditKinds: [] }, now)).toBeNull();

  // 同一类的几张也可以不同天到期（真机形状：4 张周卡里 3 张同一秒、1 张晚 5 天）：
  // 每张卡自己的时刻都带出来，早的在前；同一时刻到期的那几张并成一行，行尾写 x 加张数。
  const laterWeekAt = weekAt + 5 * 86400;
  const sharedLine = (kind: string, count: number, at: number, span: string) =>
    tf("accountsPage.resetCardExpiresShared", { kind, count, when: formatStamp(at), span });
  // 并成的行和不并的行只差行尾的 x3：张数写在最后，不挪进行首的类别名里。
  expect(sharedLine(week, 3, weekAt, "16d 3h")).toBe(`${line(week, weekAt, "16d 3h")}x3`);
  const each: UsageSnapshot = {
    ...split,
    resetCreditKinds: [
      { key: "five_hour", count: 1, expiresAt: fiveHourAt, expiresAtPerCard: [fiveHourAt] },
      {
        key: "week",
        count: 4,
        expiresAt: weekAt,
        expiresAtPerCard: [laterWeekAt, weekAt, weekAt, weekAt],
      },
    ],
  };
  expect(resetCardTip(each, now)).toEqual([
    line(fiveHour, fiveHourAt, "1h 43m"),
    sharedLine(week, 3, weekAt, "16d 3h"),
    line(week, laterWeekAt, "21d 3h"),
  ]);
  // 3 张一起到期的那一行到点就整行消失，晚 5 天的那张还在。
  expect(resetCardTip(each, weekAt)).toEqual([line(week, laterWeekAt, "5d")]);
  // 逐张时刻里的脏数不算；一个合法的都没有就只看这一类最早的那张。
  expect(
    resetCardTip(
      {
        ...split,
        resetCreditKinds: [
          { key: "week", count: 2, expiresAt: weekAt, expiresAtPerCard: [0, -1, Number.NaN] },
        ],
      },
      now,
    ),
  ).toEqual([line(week, weekAt, "16d 3h")]);
  expect(
    resetCardTip(
      {
        ...split,
        resetCreditKinds: [{ key: "week", count: 2, expiresAt: null, expiresAtPerCard: [0] }],
      },
      now,
    ),
  ).toBeNull();

  // 明细里的脏数据：数量不合法的那类不算，没给时刻的那类不出行，认不得的类别退回「重置卡」。
  expect(
    resetCardTip(
      {
        ...split,
        resetCreditKinds: [
          { key: "week", count: 0, expiresAt: weekAt },
          { key: "five_hour", count: 2.9, expiresAt: fiveHourAt },
          { key: "week", count: 3, expiresAt: null },
        ],
      },
      now,
    ),
  ).toEqual([line(fiveHour, fiveHourAt, "1h 43m")]);
  expect(
    resetCardTip(
      { ...split, resetCreditKinds: [{ key: "month", count: 2, expiresAt: weekAt }] },
      now,
    ),
  ).toEqual([line(t("accountsPage.resetCardKindAny"), weekAt, "16d 3h")]);

  // Antigravity 的卡按它回满的窗口叫。两个窗口都回满的（`five_hour+week`）与归不了类的
  // （`unknown`）没有自己的叫法：跟认不得的类别一样统称「重置卡」，不另造类名。
  const any = t("accountsPage.resetCardKindAny");
  expect(
    resetCardTip(
      {
        ...split,
        resetCreditKinds: [
          {
            key: "five_hour",
            count: 2,
            expiresAt: fiveHourAt,
            expiresAtPerCard: [fiveHourAt, fiveHourAt],
          },
          { key: "week", count: 1, expiresAt: weekAt, expiresAtPerCard: [weekAt] },
          { key: "five_hour+week", count: 1, expiresAt: weekAt, expiresAtPerCard: [weekAt] },
          { key: "unknown", count: 1, expiresAt: laterWeekAt, expiresAtPerCard: [laterWeekAt] },
        ],
      },
      now,
    ),
  ).toEqual([
    sharedLine(fiveHour, 2, fiveHourAt, "1h 43m"),
    line(week, weekAt, "16d 3h"),
    line(any, weekAt, "16d 3h"),
    line(any, laterWeekAt, "21d 3h"),
  ]);

  // 明细变了也要换卡（否则提示停在旧的类）。
  const prev = [account({ id: "c1", usage: split })];
  const same = [
    account({
      id: "c1",
      usage: { ...split, resetCreditKinds: split.resetCreditKinds!.map((kind) => ({ ...kind })) },
    }),
  ];
  const moved = [
    account({
      id: "c1",
      usage: {
        ...split,
        resetCreditKinds: [
          { key: "five_hour", count: 1, expiresAt: fiveHourAt },
          { key: "week", count: 3, expiresAt: weekAt },
        ],
      },
    }),
  ];
  expect(mergeAccountSnapshots(prev, same)[0]).toBe(prev[0]);
  expect(mergeAccountSnapshots(prev, moved)[0]).not.toBe(prev[0]);
  // 逐张的时刻变了也算变（哪怕合计、最早都没动）：少了一张卡，提示要跟着少一行。
  const withEach = [account({ id: "c1", usage: each })];
  const eachSame = [
    account({
      id: "c1",
      usage: {
        ...each,
        resetCreditKinds: each.resetCreditKinds!.map((kind) => ({
          ...kind,
          expiresAtPerCard: [...kind.expiresAtPerCard!],
        })),
      },
    }),
  ];
  expect(mergeAccountSnapshots(withEach, eachSame)[0]).toBe(withEach[0]);
  const eachMoved = [
    account({
      id: "c1",
      usage: {
        ...each,
        resetCreditKinds: [
          each.resetCreditKinds![0],
          { key: "week", count: 4, expiresAt: weekAt, expiresAtPerCard: [weekAt, weekAt, laterWeekAt] },
        ],
      },
    }),
  ];
  expect(mergeAccountSnapshots(withEach, eachMoved)[0]).not.toBe(withEach[0]);

  // 卡片上：悬停「N 张」胶囊出三行提示，从上往下是 5 小时 1 张、周的 3 张、周的 1 张。
  // 装置给的是 2100 年的固定时刻（真墙钟下才算得出来），剩余时长随墙钟走，所以只钉类名。
  const app = await open(HOST, { width: 1280, height: 900, platform: "macos" });
  await app.host.send("harness", { action: "zcode-reset-kinds" });
  await app.waitFor("id:rail-zcode");
  await app.press("rail-zcode");
  await app.waitFor("id:acct-card-zcode-kinds");
  await app.hover("id:acct-card-zcode-kinds >> id:acct-reset-cards");
  await app.waitUntil(() => app.texts().some((text) => text.startsWith(prefix(fiveHour))));
  // 装置的时刻是固定的（2100 年），周的两行靠各自的日子分得开；并成一行的那行行尾是 x3。
  const weekHead = `${prefix(week)}${formatStamp(4_102_444_800 + 16 * 86400 + 3 * 3600)}`;
  const laterWeekHead = `${prefix(week)}${formatStamp(4_102_444_800 + 21 * 86400 + 3 * 3600)}`;
  await app.waitUntil(() => app.texts().some((text) => text.startsWith(weekHead)));
  expect(app.texts().some((text) => text.startsWith(laterWeekHead))).toBe(true);
  // 并成一行的那行行尾是 x3；单独一张的那行不带。
  expect(app.texts().some((text) => text.startsWith(weekHead) && text.endsWith("x3"))).toBe(true);
  expect(
    app.texts().some((text) => text.startsWith(laterWeekHead) && text.endsWith("x3")),
  ).toBe(false);
  // 三行在同一个气泡里竖排（隔着 2px 行距），左缘对齐。选择器的正则以斜杠收尾，而
  // 时刻戳里有一个：正则里用 `.` 顶替它。
  const escape = (text: string) =>
    text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/\//g, ".");
  const rows = [prefix(fiveHour), weekHead, laterWeekHead].map((head) =>
    app.layout(`text:/^${escape(head)}/`),
  );
  for (const row of rows) expect(row).not.toBeNull();
  for (let index = 1; index < rows.length; index += 1) {
    const gap = rows[index]!.y - rows[index - 1]!.y - rows[index - 1]!.height;
    expect(gap).toBeGreaterThanOrEqual(0);
    expect(gap).toBeLessThanOrEqual(3);
    expect(rows[index]!.x).toBe(rows[index - 1]!.x);
  }
});

test("antigravity reset cards count what the cards refill, and a read with none says zero", async () => {
  const app = await open(HOST, { width: 1280, height: 900, platform: "macos" });
  await app.host.send("harness", { action: "antigravity-reset-kinds" });
  await app.waitFor("id:rail-antigravity");
  await app.press("rail-antigravity");
  await app.waitFor("id:acct-card-antigravity-banked");
  await app.waitFor("id:acct-card-ag-ultra");

  // 汇总读到了、一张也没有的账号：那一行还在，写的是 0 张（与 Codex 的 0 张同一处理）。
  expect(app.shows("id:acct-reset-cards")).toBe(true);
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 0 }));
  expect(app.texts()).toContain(tf("accountsPage.resetCardsCount", { count: 5 }));

  // 手里有的卡一行都不藏：5 小时的两张并成一行、行尾注明张数，周的、两个窗口都回满的
  // 各一行；后一种没有自己的叫法，跟归不了类的一样统称「重置卡」。归不了类的那张没有
  // 到期时刻，只在张数里。装置的时刻是固定的，剩余时长不钉，只钉类名与次序。
  await app.hover("id:acct-card-antigravity-banked >> id:acct-reset-cards");
  const order = [
    t("accountsPage.resetCardKindFiveHour"),
    t("accountsPage.resetCardKindWeek"),
    t("accountsPage.resetCardKindAny"),
  ];
  const prefixes = order.map((kind) => tipLinePrefix(kind));
  const tips = () =>
    app.texts().filter((text) => prefixes.some((prefix) => text.startsWith(prefix)));
  await app.waitUntil(() => tips().length >= 3);
  expect(tips().map((text) => prefixes.findIndex((prefix) => text.startsWith(prefix)))).toEqual([
    0, 1, 2,
  ]);
  expect(tips()[0]!.endsWith("x2")).toBe(true);
});

test("a reset card kind's tip line leaves on the minute clock once its card lapses", async () => {
  const prefix = (kind: string) => tipLinePrefix(kind);
  const fiveHour = t("accountsPage.resetCardKindFiveHour");
  const week = t("accountsPage.resetCardKindWeek");
  // 手动时钟拨到 5 小时那张卡过期前一小时（装置的时刻固定在 2100-01-01）。
  const start = new Date(4_102_444_800_000 - 3600_000);
  const app = await open(HOST, {
    width: 1280,
    height: 900,
    platform: "macos",
    clock: { time: start },
  });
  await app.host.send("harness", { action: "zcode-reset-kinds" });
  await app.waitFor("id:rail-zcode");
  await app.press("rail-zcode");
  await app.waitFor("id:acct-card-zcode-kinds");
  await app.hover("id:acct-card-zcode-kinds >> id:acct-reset-cards");
  await app.waitUntil(() => app.texts().some((text) => text.startsWith(prefix(fiveHour))));
  expect(app.texts().some((text) => text.startsWith(prefix(week)))).toBe(true);

  // 5 小时那张过期了：气泡还开着，只是少了那一行；周的还在。
  await app.clock!.runFor(3600_000 + 60_000);
  await app.waitUntil(() => !app.texts().some((text) => text.startsWith(prefix(fiveHour))));
  expect(app.texts().some((text) => text.startsWith(prefix(week)))).toBe(true);
});

test("kiro idc and zcode bigmodel login options are forwarded and supportsOauth=false button is disabled", async () => {
  const app = await openHost();
  await app.waitFor("id:rail-kiro");
  await app.press("rail-kiro");
  await app.waitFor("id:acct-toolbar-add");
  await app.press("acct-toolbar-add");
  await app.waitFor("id:acct-oauth-modes");

  await app.press("acct-oauth-mode-idc");
  await app.waitFor("id:acct-idc-region");
  await app.type("id:acct-idc-region", "eu-west-1");
  await app.type("id:acct-idc-start-url", "https://d-123.awsapps.com/start");
  await app.press("acct-add-oauth");
  await app.waitFor("id:acct-add-waiting");
  await app.host.send("harness", { action: "last-call" });
  await app.waitUntil(() =>
    app
      .texts()
      .some((s) =>
        s.includes('start=kiro|{"leg":"idc","idcRegion":"eu-west-1","idcStartUrl":"https://d-123.awsapps.com/start"}'),
      ),
  );
  await app.press("acct-add-cancel");
  await app.waitUntil(() => !app.shows("id:acct-add-card"));

  await app.press("rail-zcode");
  await app.waitFor("id:acct-add-zcode");
  await app.press("acct-add-zcode");
  await app.waitFor("id:acct-oauth-modes");
  await app.press("acct-oauth-mode-bigmodel");
  await app.press("acct-add-oauth");
  await app.waitFor("id:acct-add-waiting");
  await app.host.send("harness", { action: "last-call" });
  await app.waitUntil(() =>
    app.texts().some((s) => s.includes('start=zcode|{"provider":"bigmodel"}')),
  );
  await app.press("acct-add-cancel");
  await app.waitUntil(() => !app.shows("id:acct-add-card"));

  // 夹具把 devin-desktop 写成 supportsOauth=false，用来盖住「没有浏览器登录」这条界面。
  // 产品里的 Devin 已经走浏览器 PKCE；这里只钉住按钮不可点、不会发出登录。
  await app.press("rail-devin-desktop");
  await app.waitFor("id:acct-add-devin-desktop");
  await app.press("acct-add-devin-desktop");
  await app.waitFor("id:acct-tab-oauth");
  await app.press("acct-tab-oauth");
  await app.waitFor("id:acct-add-oauth");
  await expect(app.press("acct-add-oauth")).rejects.toThrow(/disabled/i);
  expect(app.shows("id:acct-add-waiting")).toBe(false);
  expect(app.texts().some((s) => s.includes("start:2"))).toBe(true);
});

test("oauth finishLogin rejection clears waiting state and ErrorBanner dismiss clears error", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-toolbar-add");
  await app.press("acct-toolbar-add");
  await app.waitFor("id:acct-add-oauth");
  await app.press("acct-add-oauth");
  await app.waitFor("id:acct-add-waiting");

  await app.host.send("harness", { action: "finish-err" });
  await app.waitUntil(() => !app.shows("id:acct-add-waiting"));
  expect(app.shows("id:acct-add-oauth")).toBe(true);
  expect(app.texts()).toContain("login was rejected by the provider");

  await app.press("acct-add-close");
  await app.waitUntil(() => !app.shows("id:acct-add-card"));

  await app.host.send("harness", { action: "set-error" });
  await app.waitFor("id:acct-error");
  expect(app.texts()).toContain("list load failed from domain");
  await app.press("acct-error-close");
  await app.waitUntil(() => !app.shows("id:acct-error"));
});

test("manual card refresh marks reauth on AuthRequired 401 and keeps 403 non-reauth", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-card-codex-main");

  await app.host.send("harness", { action: "refresh-err-403" });
  await app.press("acct-refresh-codex-main");
  await app.waitFor("id:acct-banner");
  expect(app.texts()).toContain(`${t("common.refresh")}: usage unavailable: HTTP 403 Forbidden`);
  expect(app.shows("id:acct-reauth-codex-main")).toBe(false);

  await app.host.send("harness", { action: "refresh-err-401" });
  await app.press("acct-refresh-codex-main");
  await app.waitFor("id:acct-reauth-codex-main");
  expect(app.shows("id:acct-reauth-codex-main")).toBe(true);
});

// ---- 切号后的「重启客户端」（D-131） --------------------------------------------

/** 切到 Antigravity 的另一个账号，而它的桌面端正开着：切换成功就留下「重启客户端」的入口。 */
async function openWithRestartOffer(): Promise<Awaited<ReturnType<typeof openHost>>> {
  const app = await openHost();
  await app.host.send("harness", { action: "restart-offer-on" });
  await app.host.send("harness", { action: "antigravity-second-account" });
  await app.waitFor("id:rail-antigravity");
  await app.press("rail-antigravity");
  await app.waitFor("id:acct-switch-ag-second");
  await app.press("acct-switch-ag-second");
  await app.host.send("harness", { action: "activate-ok" });
  await app.waitUntil(() =>
    app.texts().some((s) => s.includes(`action:${t("accountsPage.restartClient")}`)),
  );
  return app;
}

test("a switch to a client that only reads its credential at launch offers a restart, and nothing restarts by itself", async () => {
  const app = await openWithRestartOffer();
  // 切换成功的 toast 多说半句、带上按钮；正文照样不插横幅，客户端也没被碰。
  expect(app.texts()).toContain(
    tf("accountsPage.switchedNeedsRestart", {
      name: "second@example.com",
      client: "Antigravity",
    }),
  );
  expect(app.shows("id:acct-banner")).toBe(false);
  expect(app.texts().some((s) => s.includes("restart:0 offer:Antigravity:idle"))).toBe(true);
});

test("the toast button restarts the client, holds the action lock meanwhile, and reports it back", async () => {
  const app = await openWithRestartOffer();
  await app.host.send("harness", { action: "run-toast-action" });
  await app.waitUntil(() => app.texts().some((s) => s.includes("restart:1 ")));
  // 重启在途：一条留着的进度 toast，入口转成在途。
  expect(app.texts()).toContain(tf("accountsPage.restartingClient", { client: "Antigravity" }));
  expect(app.texts().some((s) => s.includes("offer:Antigravity:busy"))).toBe(true);
  // 在途时别的切换不放行：空窗里那一遍核对会按这次切的账号重写凭据。
  await app.press("acct-switch-ag-ultra");
  expect(app.texts().some((s) => s.includes("activate:1 "))).toBe(true);

  await app.host.send("harness", { action: "restart-ok" });
  await app.waitUntil(() => app.texts().some((s) => s.includes("offer:-:idle")));
  expect(app.texts()).toContain(tf("accountsPage.clientRestarted", { client: "Antigravity" }));
  expect(app.shows("id:acct-banner")).toBe(false);
});

test("a restart that had to write the account again says so", async () => {
  const app = await openWithRestartOffer();
  await app.host.send("harness", { action: "run-toast-action" });
  await app.waitUntil(() => app.texts().some((s) => s.includes("restart:1 ")));
  await app.host.send("harness", { action: "restart-ok-rewritten" });
  await app.waitUntil(() => app.texts().some((s) => s.includes("offer:-:idle")));
  expect(app.texts()).toContain(
    tf("accountsPage.clientRestartedRewritten", { client: "Antigravity" }),
  );
});

test("a client that did not quit is reported in the banner, the switch stands, and the offer is dropped", async () => {
  const app = await openWithRestartOffer();
  await app.host.send("harness", { action: "run-toast-action" });
  await app.waitUntil(() => app.texts().some((s) => s.includes("restart:1 ")));
  await app.host.send("harness", { action: "restart-did-not-quit" });
  await app.waitFor("id:acct-banner");
  expect(app.texts()).toContain(
    `${t("accountsPage.restartClient")}: Antigravity did not quit within 30 seconds (a confirmation may be open in it); the account is switched, so restart it yourself when you are ready`,
  );
  expect(app.texts().some((s) => s.includes("offer:-:idle"))).toBe(true);
  // 账号还是切过去的那一个：重启不成不回滚切号。
  expect(app.shows("id:acct-current-ag-second")).toBe(true);
  await app.press("acct-banner-close");
  await app.waitUntil(() => !app.shows("id:acct-banner"));
});

test("a restart the domain refuses is reported in the banner", async () => {
  const app = await openWithRestartOffer();
  await app.host.send("harness", { action: "run-toast-action" });
  await app.waitUntil(() => app.texts().some((s) => s.includes("restart:1 ")));
  await app.host.send("harness", { action: "restart-err" });
  await app.waitFor("id:acct-banner");
  expect(app.texts()).toContain(
    `${t("accountsPage.restartClient")}: account not found: ag-second`,
  );
});
