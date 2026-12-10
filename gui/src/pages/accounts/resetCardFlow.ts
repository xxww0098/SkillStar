// 花掉一张重置卡的判读与页面动作（与 checkInFlow.ts 同款：state.ts 只把它接进 AccountsState）；
// 「N 张」那一枚画在 resetCard.tsx。
//
// 入口只有用户点的那一下，点了先过共享确认卡（破坏性动作不自绘遮罩；花掉不退）：一种卡能花就
// 直接确认那一种，两种都能花（ZCode 的 5 小时与周）先在确认卡里选一种。花完的视图由域层带回
// （它已经重读过额度），与刷新走同一条落地。
//
// 上游的答复（花掉了、没等到、三种回绝）是用户刚才按的那一下的结果，一律报一条 toast；只有没
// 问到上游（桥报错）才按调用失败处理。

import { signal, type Signal } from "nsh";
import { openConfirm } from "../../chrome/dialog";
import { t, tf } from "../../services/translation";
import { toast } from "../../shell/events";
import type { AccountsBridge } from "./bridge";
import { resetCardCount } from "./logic";
import { resetCardKindLabel } from "./resetCardTip";
import { resetCardKindPickerField } from "./resetCard";
import type { BannerState } from "./state";
import type { AccountView, UseResetCardOutcome } from "./types";

/** 这张卡此刻能花的一种卡：一类一条。 */
export interface UsableResetCard {
  /** 域层 `ResetCardKind.key`（five_hour / week，不分窗口的是空串）：花卡时原样交给桥。 */
  key: string;
  /** 确认卡与提示里的叫法（「5h重置卡」「7d重置卡」「重置卡」），与悬停提示同一个。 */
  label: string;
  count: number;
}

/**
 * 能花的几种卡，按域层给的次序（5 小时在前、周在后）。这家不能花卡（账号的
 * `supportsResetCard`，如只读的 Antigravity）、或一张能用的都没有时是空。
 * 没有明细、或明细里一条能用的都没有时（Codex 带时刻的端点没读到），只要合计大于 0，
 * 那一级就是它仅有的一种，不分窗口：花哪一张由上游挑。
 */
export function usableResetCards(account: AccountView | null | undefined): UsableResetCard[] {
  if (account?.supportsResetCard !== true) return [];
  const usage = account.usage;
  if (!usage) return [];
  const raw = usage.resetCreditKinds;
  const kinds: UsableResetCard[] = Array.isArray(raw)
    ? raw.flatMap((kind): UsableResetCard[] => {
        if (kind === null || typeof kind !== "object") return [];
        if (typeof kind.count !== "number" || !Number.isFinite(kind.count) || kind.count <= 0) return [];
        return [
          {
            key: typeof kind.key === "string" ? kind.key : "",
            label: resetCardKindLabel(typeof kind.key === "string" ? kind.key : ""),
            count: Math.floor(kind.count),
          },
        ];
      })
    : [];
  if (kinds.length > 0) return kinds;
  const total = resetCardCount(usage);
  return total !== null && total > 0
    ? [{ key: "", label: resetCardKindLabel(""), count: total }]
    : [];
}

/**
 * 两种都能花时先选中哪一种：它回满的那个窗口剩得最少的那种。对不上窗口、或剩得一样多，
 * 就按次序的第一种。
 */
export function defaultResetCard(
  account: AccountView | null | undefined,
  cards: readonly UsableResetCard[],
): string {
  const windows = account?.usage?.windows ?? [];
  const left = (card: UsableResetCard): number => {
    const window = windows.find((entry) => entry.key === card.key);
    return typeof window?.remainingPercent === "number"
      ? window.remainingPercent
      : Number.POSITIVE_INFINITY;
  };
  let best = cards[0];
  for (const card of cards.slice(1)) {
    if (best === undefined || left(card) < left(best)) best = card;
  }
  return best?.key ?? "";
}

/** 确认卡的正文：花哪一种，回满哪个额度。 */
function useBody(card: UsableResetCard): string {
  const fills = {
    five_hour: t("accountsPage.resetCardUseBodyFiveHour"),
    week: t("accountsPage.resetCardUseBodyWeek"),
  } as Record<string, string>;
  const template = fills[card.key] ?? t("accountsPage.resetCardUseBodyAny");
  return template.replace("{{kind}}", card.label).replace("{{count}}", String(card.count));
}

/** 页面用的花卡动作。 */
export interface ResetCardActions {
  /**
   * 点了「N 张」那枚：确认之后才花。一张能用的都没有、或这家不能花卡时什么都不做
   * （入口本来就不该出现，这里是最后一道）。
   */
  requestUseResetCard(id: string): void;
}

export function createResetCardActions(deps: {
  bridge: AccountsBridge;
  /** 账号表：点的时候现查那张卡还能花哪几种。 */
  accounts: Signal<AccountView[]>;
  /** 单动作在途的账号 id（与切换、删除、签到同一把锁）。 */
  busyId: Signal<string | null>;
  batchBusy: Signal<"delete" | null>;
  status: Signal<string | null>;
  banner: Signal<BannerState | null>;
  /** 成功的短通知：成功一律走 toast。 */
  succeed(message: string): void;
  /** 花卡带回的视图与刷新同一条落地：记一次读取结果，再就地更新。 */
  landAccount(updated: AccountView): void;
  /** 没问到上游就失败了：与刷新失败同一条落地（读数失败的记档、要重授权的翻标记）。 */
  failAccount(accountId: string, err: unknown): void;
  /** 等这一张在途的刷新落地：花之前先等，刷新带回的旧读数才盖不到花完的新读数上。 */
  settleRefresh(accountId: string): Promise<void>;
}): ResetCardActions {
  const locked = () => deps.busyId() !== null || deps.batchBusy() !== null;

  function fail(message: string): void {
    deps.status.set(message);
    deps.banner.set({ tone: "error", text: message });
  }

  function announce(outcome: UseResetCardOutcome, label: string): void {
    switch (outcome.result) {
      case "spent":
        // 卡花了，额度却没读回数字：读数还是花之前的，说一声，等下一次刷新跟上。
        if (outcome.note) {
          toast(
            tf("accountsPage.resetCardSpentStale", { kind: label, reason: outcome.note }),
            "info",
          );
        } else {
          deps.succeed(tf("accountsPage.resetCardSpent", { kind: label }));
        }
        return;
      case "unconfirmed":
        toast(tf("accountsPage.resetCardUnconfirmed", { kind: label }), "info");
        return;
      case "nothing_to_reset":
        toast(t("accountsPage.resetCardNothingToReset"), "info");
        return;
      case "no_credit":
        toast(t("accountsPage.resetCardNoCredit"), "info");
        return;
      default:
        toast(t("accountsPage.resetCardAlreadyUsed"), "info");
    }
  }

  function spend(id: string, key: string, label: string): void {
    if (locked()) return;
    deps.busyId.set(id);
    void deps
      .settleRefresh(id)
      .then(() => deps.bridge.useResetCard(id, key))
      .then(
        (outcome) => {
          if (outcome?.account && typeof outcome.account.id === "string") {
            deps.landAccount(outcome.account);
          }
          announce(outcome, label);
        },
        (err) => {
          fail(`${t("accountsPage.resetCardUse")}: ${String(err)}`);
          deps.failAccount(id, err);
        },
      )
      .finally(() => {
        deps.busyId.set(null);
      });
  }

  return {
    requestUseResetCard(id) {
      if (locked()) return;
      const account = deps.accounts().find((row) => row.id === id);
      const cards = usableResetCards(account);
      if (cards.length === 0) return;
      const chosen = signal(defaultResetCard(account, cards));
      const single = cards.length === 1 ? cards[0] : undefined;
      openConfirm({
        title: single
          ? tf("accountsPage.resetCardUseTitle", { kind: single.label })
          : t("accountsPage.resetCardUsePickTitle"),
        body: single ? useBody(single) : t("accountsPage.resetCardUsePickBody"),
        fields: single ? undefined : resetCardKindPickerField(cards, chosen),
        okText: t("accountsPage.resetCardUseOk"),
        // 警告形态：卡用掉不退，是不可逆的事，按钮走危险色（与删除账号、卸载同一套）。
        danger: true,
        onOk: () => {
          const key = chosen();
          spend(id, key, cards.find((card) => card.key === key)?.label ?? resetCardKindLabel(key));
        },
      });
    },
  };
}
