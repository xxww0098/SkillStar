// 签到的判读与页面动作（与 addFlow.ts 同款：state.ts 只把它接进 AccountsState）；
// 画出来的那一行在 checkIn.tsx。
//
// 卡上读什么只看账号上的 checkIn 与自动开关：答案过了 askAgainAt 就不再作数，读回「未签」
// （自动签到开着时，唤醒一分钟内就会换上新答案）。点「签到」每次都重问一遍——用户要的是
// 此刻的事实；领到了就顺带静默刷一次额度，让新领的数额马上出来。
//
// 上游已经答复的失败是一次失败的签到（卡片读 checkIn），是用户刚才按的那一下，所以再报
// 一条错误横幅；只有没问到上游（桥报错）才按调用失败处理。

import type { Signal } from "nsh";
import { t, tf } from "../../services/translation";
import { toast } from "../../shell/events";
import type { AccountsBridge } from "./bridge";
import { nowSecs } from "./logic";
import type { BannerState } from "./state";
import type { AccountView, CheckInState } from "./types";

/** 卡上那一行的四种读法。 */
export type CheckInFace =
  | { kind: "done"; credit: number | null; streak: number | null }
  | { kind: "pending" }
  | { kind: "failed"; message: string | null }
  | { kind: "none" };

/** 答案到此刻还作不作数：从没问过、或已经过了有效期的，都读回「未签」。 */
export function checkInFace(state: CheckInState | null | undefined, now: number): CheckInFace {
  if (state == null || now >= state.askAgainAt) return { kind: "pending" };
  switch (state.outcome) {
    case "claimed":
    case "done":
      return {
        kind: "done",
        credit: typeof state.credit === "number" ? state.credit : null,
        // 连签照上游的数：没数、或数的是 0，都不写。
        streak:
          typeof state.streak === "number" && state.streak > 0 ? state.streak : null,
      };
    case "failed":
      return { kind: "failed", message: state.message ?? null };
    case "unavailable":
      return { kind: "none" };
    default:
      return { kind: "pending" };
  }
}

/** 领到的数额写成 +100 / +12.5；上游没说就不带。 */
function creditSuffix(credit: number | null): string {
  if (credit === null || !(credit > 0)) return "";
  const text = Number.isInteger(credit)
    ? String(credit)
    : credit.toFixed(2).replace(/\.?0+$/, "");
  // 小到两位小数都写不出来的数额，写 0，不写一个光秃秃的加号。
  return ` +${text === "" ? "0" : text}`;
}

/** 连签写成「 · 连续 52 天」；上游没数、或数的是 0，就不带。 */
function streakSuffix(streak: number | null): string {
  return streak === null ? "" : ` · ${tf("accountsPage.checkInStreak", { n: streak })}`;
}

/** 那一行的读数：今日已签到 +100 · 连续 52 天 / 今日未签到 / 签到失败 / 暂无签到活动。 */
export function checkInLine(face: CheckInFace): string {
  switch (face.kind) {
    case "done":
      return `${t("accountsPage.checkInDone")}${creditSuffix(face.credit)}${streakSuffix(
        face.streak,
      )}`;
    case "failed":
      return t("accountsPage.checkInFailed");
    case "none":
      return t("accountsPage.checkInNone");
    default:
      return t("accountsPage.checkInPending");
  }
}

function failureLine(message: string | null | undefined): string {
  const label = t("accountsPage.checkInFailed");
  const reason = (message ?? "").trim();
  return reason.length > 0 ? `${label}: ${reason}` : label;
}

/** 页面用的两个签到动作。 */
export interface CheckInActions {
  /** 现在问一遍并领今天的签到。 */
  checkIn(id: string): void;
  /** 开或关自动签到；打开时域侧会立刻签一次。 */
  setAutoCheckIn(id: string, enabled: boolean): void;
}

export function createCheckInActions(deps: {
  bridge: AccountsBridge;
  /** 单动作在途的账号 id（与切换、删除同一把锁）。 */
  busyId: Signal<string | null>;
  batchBusy: Signal<"delete" | null>;
  status: Signal<string | null>;
  banner: Signal<BannerState | null>;
  /** 成功的短通知：成功一律走 toast。 */
  succeed(message: string): void;
  /** 账号落地的唯一写口。 */
  patchAccount(updated: AccountView): void;
  /** 静默刷一次额度；要等动作收场、放开单动作锁之后才跑得动。 */
  refreshQuota(id: string): void;
}): CheckInActions {
  function fail(message: string): void {
    deps.status.set(message);
    deps.banner.set({ tone: "error", text: message });
  }

  /** 一次动作：拿到新视图就地落地；`settled` 报提示，并可以留一件收场后再做的事。 */
  function run(
    id: string,
    label: string,
    call: () => Promise<AccountView>,
    settled: (view: AccountView) => (() => void) | null,
  ): void {
    if (deps.busyId() !== null || deps.batchBusy() !== null) return;
    deps.busyId.set(id);
    let after: (() => void) | null = null;
    void call()
      .then(
        (view) => {
          if (view && typeof view.id === "string") deps.patchAccount(view);
          after = settled(view);
        },
        (err) => fail(`${label}: ${String(err)}`),
      )
      .finally(() => {
        deps.busyId.set(null);
        after?.();
      });
  }

  /** 领到了：收场后刷一次额度，新领的数额才会上卡。 */
  function refreshIfClaimed(view: AccountView): (() => void) | null {
    return view.checkIn?.outcome === "claimed" ? () => deps.refreshQuota(view.id) : null;
  }

  return {
    checkIn(id) {
      run(
        id,
        t("accountsPage.checkInAction"),
        () => deps.bridge.checkIn(id),
        (view) => {
          const face = checkInFace(view.checkIn, nowSecs());
          if (face.kind === "failed") {
            fail(failureLine(face.message));
          } else if (face.kind === "none") {
            // 没领到也不算错：读数行照常说清楚是哪一种，这里只补一声。
            toast(checkInLine(face), "info");
          } else if (face.kind === "pending") {
            // 上游说还没到点就说还没到点，别只把卡上那句「未签」再念一遍。
            toast(
              view.checkIn?.outcome === "not_yet"
                ? t("accountsPage.checkInNotYet")
                : checkInLine(face),
              "info",
            );
          } else {
            deps.succeed(checkInLine(face));
          }
          return refreshIfClaimed(view);
        },
      );
    },
    setAutoCheckIn(id, enabled) {
      run(
        id,
        t("accountsPage.checkInAuto"),
        () => deps.bridge.setAutoCheckIn(id, enabled),
        (view) => {
          if (!enabled) {
            deps.succeed(t("accountsPage.checkInAutoOff"));
            return null;
          }
          // 打开那一刻就签了一次：签砸了要说，这一下是用户刚按的。
          if (view.checkIn?.outcome === "failed") {
            fail(failureLine(view.checkIn.message));
            return null;
          }
          deps.succeed(t("accountsPage.checkInAutoOn"));
          return refreshIfClaimed(view);
        },
      );
    },
  };
}
