// 金额读数（MoneyReading）的纯逻辑：一笔钱怎么写成字、一行的叫法与值、两份读数怎么比相等。
// 上游记的是钱包与花费、不是周期窗口时（DeepSeek），域层给的是这样几行：卡上没有百分比，
// 也没有重置。除叫法经 t() 取（跟语言走）外没有副作用，调用方放在 computed 或 JSX 表达式里读。

import { t, tf } from "../../services/translation";
import type { MoneyReading, UsageSnapshot } from "./types";

/** 认得的币种写符号，别的前置 ISO 代码。 */
const CURRENCY_SYMBOLS: ReadonlyMap<string, string> = new Map([
  ["CNY", "¥"],
  ["USD", "$"],
]);

/** 域层的 key → 页面自己的叫法；页面不认的 key 用上游给的 label。 */
const READING_LABEL_KEYS: ReadonlyMap<string, string> = new Map([
  ["wallets", "accountsPage.readingWallets"],
  ["total_spend", "accountsPage.readingTotalSpend"],
  ["recent_spend", "accountsPage.readingRecentSpend"],
]);

const NO_READINGS: readonly MoneyReading[] = [];

/** 一笔钱写到分、四舍五入：`¥1.66`；负数带负号，读不出是 `—`。 */
export function moneyText(amount: number, currency: string): string {
  if (!Number.isFinite(amount)) return "—";
  const body = Math.abs(amount).toFixed(2);
  // 四舍五入到分已经是 0 的负数不挂负号：`-¥0.00` 读起来像欠钱。
  const sign = amount < 0 && body !== "0.00" ? "-" : "";
  const symbol = CURRENCY_SYMBOLS.get(currency);
  return symbol === undefined ? `${sign}${currency} ${body}` : `${sign}${symbol}${body}`;
}

/** 一行读数的叫法。 */
export function readingLabel(reading: MoneyReading): string {
  const key = READING_LABEL_KEYS.get(reading.key);
  return key === undefined ? reading.label : t(key);
}

/**
 * 一行读数的值：几笔钱用「 / 」隔开（钱包那一行先是充值余额，再是赠金余额），带请求数的
 * 接在后面——`¥1.66 / ¥0.02`、`¥0.14 / 27 次`。
 */
export function readingValue(reading: MoneyReading): string {
  const money = reading.amounts
    .map((amount) => moneyText(amount.amount, amount.currency))
    .join(" / ");
  const count = reading.count;
  if (count === null || count === undefined || !Number.isFinite(count)) return money;
  return `${money} / ${tf("accountsPage.readingRequests", { count })}`;
}

/** 一行读数写成一句：`叫法: 值`。 */
export function readingText(reading: MoneyReading): string {
  return `${readingLabel(reading)}: ${readingValue(reading)}`;
}

/** 快照上的金额读数；没有就是同一枚空数组。 */
export function readingRows(usage: UsageSnapshot | null | undefined): readonly MoneyReading[] {
  const rows = usage?.moneyReadings;
  return rows === null || rows === undefined ? NO_READINGS : rows;
}

/** 两份读数是否相同：桥每次都给新数组，只能逐行比（key、叫法、几笔钱、请求数）。 */
export function readingsEqual(
  a: readonly MoneyReading[] | null | undefined,
  b: readonly MoneyReading[] | null | undefined
): boolean {
  if ((a ?? null) === (b ?? null)) return true;
  if (!a || !b || a.length !== b.length) return false;
  return a.every((row, index) => {
    const other = b[index];
    return (
      row.key === other.key &&
      row.label === other.label &&
      (row.count ?? null) === (other.count ?? null) &&
      row.amounts.length === other.amounts.length &&
      row.amounts.every(
        (amount, position) =>
          amount.amount === other.amounts[position].amount &&
          amount.currency === other.amounts[position].currency
      )
    );
  });
}
