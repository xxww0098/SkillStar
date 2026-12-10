// 重置卡行的悬停提示。文案是纯逻辑（resetCardTip），随共享分钟钟重算：剩余时长是
// 墙钟的函数，免得停在上一次刷新时的读数。useResetCardTip 只把分钟钟接上。

import { computed, effect, type Accessor } from "nsh";
import { t, tf } from "../../services/translation";
import { nowSecs, resetCardExpiry, resetState } from "./logic";
import { acquireMinuteClock, minuteNow } from "./minuteClock";
import type { UsageSnapshot } from "./types";

/**
 * 重置卡行的悬停提示，每张卡一行、从上往下，每行是「哪种重置卡：时刻（剩余时长）」。
 * 上游按窗口分类给了卡（ZCode 的 5 小时与周两类）就用类名区分；不分窗口的卡（Codex）
 * 跟周的那类同名，也叫「7d重置卡」。同一账户里的几张可以隔着几周到期，所以每张卡带
 * 自己的时刻：只留最早的那张会把晚到期的藏掉。同一时刻到期的那几张并成一行，行尾以
 * `x3` 注明张数（几行一模一样的只是重复，不写张数又看不出手里的几张怎么分）。每行都
 * 带「重置卡」点明主语（时刻是这张卡的期限，不是额度的重置时刻）。
 * 上游没给过期时刻、或能提示的都已过期时返回 null——那一行就不挂提示。
 */
export function resetCardTip(
  usage: UsageSnapshot | null | undefined,
  nowSecs: number,
): string[] | null {
  const groups = resetCardGroups(usage);
  const tips: string[] = [];
  for (const { label, expiresAtPerCard } of groups) {
    for (const { expiresAt, share } of cardRuns(expiresAtPerCard)) {
      const state = resetState(expiresAt, nowSecs);
      if (state.kind !== "in") continue;
      tips.push(
        share > 1
          ? tf("accountsPage.resetCardExpiresShared", {
              kind: label,
              count: share,
              when: state.when,
              span: state.span,
            })
          : tf("accountsPage.resetCardExpires", { kind: label, when: state.when, span: state.span }),
      );
    }
  }
  return tips.length > 0 ? tips : null;
}

/**
 * 重置卡行悬停提示里这一类卡的叫法：已知窗口 key 用「范围 + 重置卡」。不分窗口的卡
 * （key 为空：上游只发一种）跟周的那类同一个叫法——Codex 的就是周额度的重置卡，两家的
 * 提示读起来才一致；认不得的类别退回「重置卡」。Antigravity 的一张卡可以回满两个窗口，
 * 也可以认不出回满的是哪些限额（域层记 `five_hour+week` / `unknown`）：这两种没有
 * 自己的叫法，也退回「重置卡」。
 *
 * 花卡的确认卡（resetCardFlow.ts）用的是同一个叫法：提示里叫什么，确认时就问什么。
 */
export function resetCardKindLabel(key: string): string {
  if (key === "five_hour") return t("accountsPage.resetCardKindFiveHour");
  if (key === "week" || key === "") return t("accountsPage.resetCardKindWeek");
  return t("accountsPage.resetCardKindAny");
}

/**
 * 要提示的几组卡，一组一个叫法，各带每张卡的过期时刻（Unix 秒，最早的在前）。上游
 * 按窗口分类了就一组一类（没有可用卡的那类不算）；没给明细时只有合计的最早那一张可提示，
 * 按不分窗口的卡叫——带重置卡的各家里，给了数量却不给明细的只有 Codex（ZCode 给了
 * 数量就一定给了明细）。
 */
function resetCardGroups(
  usage: UsageSnapshot | null | undefined,
): { label: string; expiresAtPerCard: number[] }[] {
  const raw = usage?.resetCreditKinds;
  if (!Array.isArray(raw)) {
    const soonest = resetCardExpiry(usage);
    return [
      {
        label: resetCardKindLabel(""),
        expiresAtPerCard: soonest === null ? [] : [soonest],
      },
    ];
  }
  const groups: { label: string; expiresAtPerCard: number[] }[] = [];
  for (const kind of raw) {
    if (kind === null || typeof kind !== "object") continue;
    if (typeof kind.count !== "number" || !Number.isFinite(kind.count) || kind.count <= 0) {
      continue;
    }
    const each = Array.isArray(kind.expiresAtPerCard) ? kind.expiresAtPerCard : [];
    const expiresAtPerCard = each.filter(isStamp).map((stamp) => Math.floor(stamp));
    expiresAtPerCard.sort((a, b) => a - b);
    // 没有逐张的时刻：这一类里能提示的只有最早的那张。
    if (expiresAtPerCard.length === 0 && isStamp(kind.expiresAt)) {
      expiresAtPerCard.push(Math.floor(kind.expiresAt));
    }
    groups.push({ label: resetCardKindLabel(kind.key), expiresAtPerCard });
  }
  return groups;
}

function isStamp(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value) && value > 0;
}

/** 把逐张的时刻并成几行：同一秒到期的几张算一行，`share` 是这一行的张数（时刻已升序）。 */
function cardRuns(expiresAtPerCard: readonly number[]): { expiresAt: number; share: number }[] {
  const runs: { expiresAt: number; share: number }[] = [];
  for (const expiresAt of expiresAtPerCard) {
    const last = runs[runs.length - 1];
    if (last === undefined || last.expiresAt !== expiresAt) {
      runs.push({ expiresAt, share: 1 });
    } else {
      last.share += 1;
    }
  }
  return runs;
}

/** 重置卡提示的各行；没有可提示的过期时刻时为 null，那一行就不挂提示。 */
export function useResetCardTip(
  usage: Accessor<UsageSnapshot | null | undefined>,
): Accessor<string[] | null> {
  const tip = computed(() => {
    void minuteNow();
    return resetCardTip(usage(), nowSecs());
  });
  effect(() => acquireMinuteClock());
  return tip;
}
