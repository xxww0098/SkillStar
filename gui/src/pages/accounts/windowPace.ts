// 额度窗口的时间节拍（纯逻辑，无 signal、无 DOM）——窗口周期时长、匀速线位置与
// 牌上读数（重置倒计时 / 到期日），以及卡片左下角的订阅到期读数。进度条怎么画在
// chrome/meter.tsx，用量怎么接在 usageMeter.tsx。与 logic.ts 同一纪律：不读 signal，
// 可以直接单测。
// 时刻只认上游给的那一个数（resetsAt / subscriptionExpiresAt）：这里只做换算与格式化，
// 不替上游推算日期。

import { t, tf } from "../../services/translation";
import { clampPercent, formatSpan, formatStamp, windowLabel } from "./logic";
import type { AccountView, UsageWindow } from "./types";

const HOUR = 3600;
const DAY = 24 * HOUR;

/** 周期词归一：复数、单数与英文数词并成一种写法。 */
const CANONICAL_WORDS: Record<string, string> = {
  hour: "h",
  hours: "h",
  week: "w",
  weekly: "w",
  month: "mo",
  monthly: "mo",
  day: "d",
  days: "d",
  five: "5",
  seven: "7",
  thirty: "30",
};

/** 厂商文案里跟在周期后面的状态词，匹配前先剥掉。 */
const STATUS_WORDS: ReadonlySet<string> = new Set(["remaining", "left", "available", "limit", "quota"]);

/** 归一后的周期词组 → 标称时长（秒）。 */
const PERIOD_SPANS: [string, number][] = [
  ["5 h", 5 * HOUR],
  ["w", 7 * DAY],
  ["7 d", 7 * DAY],
  ["mo", 30 * DAY],
  ["30 d", 30 * DAY],
];

function tokensOf(raw: string): string[] {
  // 字母与数字分开成词：`five_hour`、`claude-5h`、`30 Day` 归一后是同一组周期词。
  const words = raw.toLowerCase().match(/[a-z]+|\d+/g) ?? [];
  return words.map((word) => CANONICAL_WORDS[word] ?? word);
}

/** 词组以某个周期收尾时给它的时长；结尾的状态词不算。 */
function periodAt(tokens: string[]): number | null {
  let end = tokens.length;
  while (end > 0 && STATUS_WORDS.has(tokens[end - 1])) end -= 1;
  for (const [name, span] of PERIOD_SPANS) {
    const parts = name.split(" ");
    const start = end - parts.length;
    if (start >= 0 && parts.every((part, index) => tokens[start + index] === part)) return span;
  }
  return null;
}

/**
 * 窗口的实际时长：上游同时给了起点与重置时刻时，两者之差就是这一窗的真实长度。
 * 按月计费的周期是 28 到 31 天不等，而 Cursor 的三个窗口（`Auto + Composer` / `API` /
 * `Total`）挂在同一个订阅周期上，key 里没有周期词可认——全靠这一对时间。缺起点、或
 * 起点不早于重置时刻时给 null。
 */
function exactSpanSecs(window: UsageWindow): number | null {
  const { resetsAt, startsAt } = window;
  if (!resetsAt || !startsAt || startsAt >= resetsAt) return null;
  return resetsAt - startsAt;
}

/**
 * 窗口时长：上游给了实际周期就用它；没有再按标称周期推——先认 key（`five_hour` /
 * `week` / `month`），再认标签里的周期词（`Gemini · Weekly` 按周算——Antigravity 的桶以
 * bucketId 作 key，周期只在标签里）。都认不出时给 null，这种窗口不画匀速线。
 */
export function windowSpanSecs(window: UsageWindow): number | null {
  return (
    exactSpanSecs(window) ??
    periodAt(tokensOf(window.key)) ??
    periodAt(tokensOf(windowLabel(window)))
  );
}

/**
 * 到期类窗口：额度到期作废、不会重来（如 Kiro 的奖励额度与试用期、按份到期的资源包）。
 * 它的 `resetsAt` 是上游给的到期时刻——重置类窗口到了终点有下一窗，它没有。
 */
export function isExpiring(window: UsageWindow): boolean {
  return window.expiring === true;
}

/** 窗口终点（重置时刻或到期时刻）；上游没给就是 null。 */
function windowEndsAt(window: UsageWindow): number | null {
  const resetsAt = window.resetsAt;
  if (resetsAt === null || resetsAt === undefined || resetsAt <= 0) return null;
  return resetsAt;
}

/**
 * 匀速线的位置（0..=100，自轨道左端量起）：剩余时间占窗口时长的比例。窗口刚开在
 * 右端，随时间匀速左移，到了重置时刻回到右端重新走——下一窗已经开始。刷新带回新
 * 快照之前，剩余率与「已重置」的牌都还是上一窗的。
 * 到期类窗口没有下一窗：到了到期时刻线就不画了，等刷新带走这一行。
 * 时长认不出或没有终点时刻时给 null，不画线。线怎么叠到条上、落到倒计时牌底下时
 * 怎么画，是 chrome/meter.tsx 的 MeterLine 自己的事，这里只给时间位置。
 */
export function timeLinePercent(window: UsageWindow, nowSecs: number): number | null {
  const span = windowSpanSecs(window);
  const resetsAt = windowEndsAt(window);
  if (span === null || resetsAt === null) return null;
  if (isExpiring(window) && nowSecs >= resetsAt) return null;
  // 上一窗早已过去：按同样的时长往后推，找到此刻所在的那一窗的重置时刻。
  const cycles = Math.floor((nowSecs - resetsAt) / span);
  const nextReset = nowSecs < resetsAt ? resetsAt : resetsAt + (cycles + 1) * span;
  return clampPercent(((nextReset - nowSecs) / span) * 100);
}

/** 重置倒计时文案；没有重置时刻给 null，已过重置时刻显示「已重置」（剩余率是上一窗的旧值）。 */
export function resetCountdownText(
  resetsAt: number | null | undefined,
  nowSecs: number
): string | null {
  if (resetsAt === null || resetsAt === undefined || resetsAt <= 0) return null;
  const remaining = resetsAt - nowSecs;
  return remaining <= 0 ? t("accountsPage.resetDone") : formatSpan(remaining);
}

/**
 * 到期日的牌面写法：与此刻同一年就写到分（`12/09 10:18`，与重置卡提示同一枚
 * 时间戳）；跨年只写到日（`2027/12/01`）——隔着大半年的到期，几点几分没有意义，
 * 年份才有。
 */
export function expiryStamp(expiresAt: number, nowSecs: number): string {
  const expires = new Date(expiresAt * 1000);
  if (expires.getFullYear() === new Date(nowSecs * 1000).getFullYear()) {
    return formatStamp(expiresAt);
  }
  const pad2 = (value: number): string => String(value).padStart(2, "0");
  return `${expires.getFullYear()}/${pad2(expires.getMonth() + 1)}/${pad2(expires.getDate())}`;
}

/**
 * 牌上的读数：重置类窗口是倒计时，过了重置时刻读「已重置」；到期类窗口是上游给的
 * 到期日，过了到期时刻读「已过期」——它不会重来。没有可读的终点给 null，不画牌。
 */
export function plateText(window: UsageWindow, nowSecs: number): string | null {
  const endsAt = windowEndsAt(window);
  if (endsAt === null) return null;
  if (!isExpiring(window)) return resetCountdownText(endsAt, nowSecs);
  return endsAt <= nowSecs ? t("accountsPage.windowExpired") : expiryStamp(endsAt, nowSecs);
}

/**
 * 账号的订阅到期时刻（Unix 秒）：快照里的 `subscriptionExpiresAt`，照抄上游给的那一个数。
 * 没有（这家上游不报套餐期限、还没读到额度，或账号没有套餐）、或不是可用的数，就是
 * null——卡片那一格空着，不拿别的时间顶替。
 */
export function subscriptionExpiresAt(account: AccountView): number | null {
  const at = account.usage?.subscriptionExpiresAt;
  return typeof at === "number" && Number.isFinite(at) && at > 0 ? at : null;
}

/**
 * 订阅到期的读数（卡片左下角）：到期日沿用牌面的写法（`expiryStamp`），前面带「到期」；
 * 过了到期时刻读「已过期」。
 */
export function subscriptionText(expiresAt: number, nowSecs: number): string {
  if (expiresAt <= nowSecs) return t("accountsPage.subscriptionExpired");
  return tf("accountsPage.subscriptionExpires", { date: expiryStamp(expiresAt, nowSecs) });
}

