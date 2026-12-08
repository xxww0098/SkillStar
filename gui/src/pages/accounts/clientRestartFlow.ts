// 切号后的「重启客户端」（D-131）：state.ts 只把它接进 AccountsState，与签到同款。
// 画出来的入口有两处——主窗里是切换成功那条 toast 上的按钮（这里发），托盘下拉窗里是
// 一条带按钮的提示条（读 restartOffer，quotaPopover.tsx）。
//
// 切号只写凭据、不碰客户端进程（D-121）。桌面端只在启动时读凭据的那一家正开着时，切换
// 成功后给一个现成的入口；不点，什么都不会发生，入口到点自己走。
//
// 重启期间占着单动作锁：域侧会在客户端退净后的空窗里按「这次切的账号」再核对一遍凭据，
// 期间再切别的账号会被它盖回去，所以没收场之前不放行别的切换（与切换、删除、签到同一把锁）。

import { signal, type Signal } from "nsh";
import { t, tf } from "../../services/translation";
import { publishToast } from "../../shell/events";
import type { AccountsBridge } from "./bridge";
import type { BannerState } from "./state";
import type { RestartOffer, RestartOutcome } from "./types";

/** 切换成功、带「重启客户端」按钮的那条 toast：同一家再切一次就原地换文案。 */
export const RESTART_OFFER_KEY = "accounts-restart-offer";
/**
 * 入口留多久。成功 toast 默认只留 3 秒，这里多留一会儿，够看懂提示再决定点不点；
 * toast 自己的计时在鼠标悬停、键盘焦点落在按钮上时暂停，下拉窗那条不暂停。
 */
export const RESTART_OFFER_TTL_MS = 15_000;
/** 重启在途的那条 toast。 */
const PROGRESS_KEY = "accounts-restart";

/** 还没处理的那次「重启客户端」入口。 */
export interface RestartOfferState {
  /** 要重启谁的客户端：这个账号的。 */
  readonly accountId: string;
  /** 提示里怎么称呼这个客户端。 */
  readonly client: string;
  /** 重启正在进行。 */
  readonly busy: boolean;
}

/** 页面用的重启客户端动作。 */
export interface RestartActions {
  /**
   * 切号成功后调用（`activate` 的成功分支）：要重启才生效的桌面端正开着，就把成功提示
   * 换成带按钮的那条。`name` 是切过去的账号名，页面已经按隐私开关打码。
   */
  offerRestart(id: string, offer: RestartOffer, name: string): void;
  /** 重启这个账号的桌面端，让它读到切好的账号。 */
  restartClient(id: string): void;
  /** 收掉入口（下拉窗提示条的关闭钮）。 */
  dismissRestartOffer(): void;
  /** 此刻的入口；null 为没有。 */
  readonly restartOffer: Signal<RestartOfferState | null>;
}

export function createRestartActions(deps: {
  bridge: AccountsBridge;
  /** 单动作在途的账号 id（与切换、删除、签到同一把锁）。 */
  busyId: Signal<string | null>;
  batchBusy: Signal<"delete" | null>;
  status: Signal<string | null>;
  banner: Signal<BannerState | null>;
  /** 成功的短通知：成功一律走 toast。 */
  succeed(message: string): void;
}): RestartActions {
  const offer = signal<RestartOfferState | null>(null);
  let expiry: ReturnType<typeof setTimeout> | null = null;

  function clearExpiry(): void {
    if (expiry !== null) clearTimeout(expiry);
    expiry = null;
  }

  function fail(message: string): void {
    deps.status.set(message);
    deps.banner.set({ tone: "error", text: message });
  }

  /** 重启怎么收的场。`client` 是入口上称呼它的名字：入口已经收掉时也还说得清是谁。 */
  function settle(outcome: RestartOutcome, client: string): void {
    const warning = (outcome.warning ?? "").trim();
    if (outcome.restarted && warning === "") {
      deps.succeed(
        outcome.reapplied
          ? tf("accountsPage.clientRestartedRewritten", { client })
          : tf("accountsPage.clientRestarted", { client }),
      );
      return;
    }
    // 回是回来了、可账号那一侧没核对过去，或者干脆没回来：都要用户自己看一眼，
    // 所以进错误横幅（域侧那句话已经说了是哪一种）。
    fail(`${t("accountsPage.restartClient")}: ${warning || t("common.failed")}`);
  }

  function restart(id: string, client: string): void {
    if (deps.busyId() !== null || deps.batchBusy() !== null) return;
    clearExpiry();
    offer.set({ accountId: id, client, busy: true });
    deps.busyId.set(id);
    publishToast({
      tone: "info",
      message: tf("accountsPage.restartingClient", { client }),
      kind: "progress",
      pending: true,
      replaceKey: PROGRESS_KEY,
    });
    void deps.bridge
      .restartClient(id)
      .then(
        (outcome) => settle(outcome, client),
        (err) => fail(`${t("accountsPage.restartClient")}: ${String(err)}`),
      )
      .finally(() => {
        deps.busyId.set(null);
        offer.set(null);
      });
  }

  return {
    restartOffer: offer,
    offerRestart(id, offerInfo, name) {
      clearExpiry();
      offer.set({ accountId: id, client: offerInfo.client, busy: false });
      // 与 `succeed` 同一次收场：状态行照写、错误横幅让位，只是 toast 带上按钮、
      // 多说半句。
      deps.status.set(tf("accountsPage.switchedBanner", { name }));
      deps.banner.set(null);
      publishToast({
        tone: "success",
        message: tf("accountsPage.switchedNeedsRestart", { name, client: offerInfo.client }),
        replaceKey: RESTART_OFFER_KEY,
        ttlMs: RESTART_OFFER_TTL_MS,
        action: {
          label: t("accountsPage.restartClient"),
          run: () => restart(id, offerInfo.client),
        },
      });
      // 只收下拉窗那条；toast 按自己的计时走（悬停时会暂停）。
      expiry = setTimeout(() => {
        expiry = null;
        if (offer()?.busy !== true) offer.set(null);
      }, RESTART_OFFER_TTL_MS);
    },
    restartClient(id) {
      const current = offer();
      restart(id, current !== null && current.accountId === id ? current.client : "");
    },
    dismissRestartOffer() {
      clearExpiry();
      if (offer()?.busy !== true) offer.set(null);
    },
  };
}
