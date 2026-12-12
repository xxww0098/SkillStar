// 托盘额度弹出窗「分享长截图」的编排：后台截图窗挂起并撑到整高 → 原生把它拍成 PNG →
// 自动复制到剪贴板 → 系统分享面板 → 放行并收起弹出窗。
//
// 出图在后台完成：截图窗（trayQuotaShotWindow.tsx）从不上屏，用户正看着的弹出窗全程停在
// 常态布局；长图里的账号身份一律打码。
//
// 剪贴板是无条件的一步：点一下就能去别处粘贴，不依赖分享面板弹不弹得出来。
//
// 截图与分享期间用 trayPopoverPinned 拦住失焦 / 外点 / Escape 的自动收起：分享面板是
// 锚在弹出窗上的另一个窗口，弹出窗一收它就跟着没了。分享面板走完（用户选定服务或直接
// 关掉）才收起弹出窗；失败则留着面板，把原因写在面板内的提示条上。

import { Clipboard, signal } from "nsh";
import { QuotaShot } from "skillstar-gui/native";
import { qt } from "../pages/accounts/quotaPopoverStrings";
import { closeTrayQuotaPopover, trayPopoverPinned } from "./residentWindow";
import { waitQuotaShotLaidOut } from "./trayQuotaShotWindow";

/** 后台截图窗挂载中（从点下分享到图拍完）：弹出窗那边挂出那一扇，它自己不上屏。 */
export const quotaShotRendering = signal(false);
/** 分享流程进行中（从点下分享到分享面板关掉）：顶栏分享按钮不可再按。 */
export const quotaShotBusy = signal(false);
/** 出图并写剪贴板进行中（从点下分享到剪贴板写完）：顶栏分享按钮呼吸。 */
export const quotaShotWorking = signal(false);
/** 长截图已写进剪贴板：顶栏分享按钮换成勾，停满 COPIED_MS 后换回。 */
export const quotaShotCopied = signal(false);
/** 面板内的短提示（已复制到剪贴板 / 失败原因）；null 为无。 */
export const quotaShotNotice = signal<{ text: string; tone: "info" | "error" } | null>(null);

/** 提示条停留时长（毫秒）：够读完一行，也不挡下一次操作。 */
const NOTICE_MS = 2600;
let noticeTimer: ReturnType<typeof setTimeout> | null = null;

/**
 * 写进剪贴板后那枚勾停留的时长（毫秒）：与 MCP 调用页的复制钮同一个节奏。流程比它
 * 先结束（分享面板没弹出来，或用户随手关掉）也照常停满——勾是对「已复制」的确认。
 */
export const COPIED_MS = 1600;
let copiedTimer: ReturnType<typeof setTimeout> | null = null;

function showNotice(text: string, tone: "info" | "error"): void {
  quotaShotNotice.set({ text, tone });
  if (noticeTimer !== null) clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => {
    noticeTimer = null;
    quotaShotNotice.set(null);
  }, NOTICE_MS);
}

/** 勾挂上去并开始计时；之前那枚还没停满就被顶替。 */
function showCopied(): void {
  if (copiedTimer !== null) clearTimeout(copiedTimer);
  quotaShotCopied.set(true);
  copiedTimer = setTimeout(() => {
    copiedTimer = null;
    quotaShotCopied.set(false);
  }, COPIED_MS);
}

/** 立刻收掉那枚勾（新一轮分享从呼吸开始，不接着上一轮的确认）。 */
function clearCopied(): void {
  if (copiedTimer !== null) {
    clearTimeout(copiedTimer);
    copiedTimer = null;
  }
  quotaShotCopied.set(false);
}

/** 编排用到的五条外部能力：默认接原生与 nsh，测试换成假实现。 */
export interface QuotaShotDeps {
  /** 长截图与系统分享是否可用（当前只有 macOS）。 */
  supported(): boolean;
  /**
   * 等后台截图窗挂载并把面板撑到整高：原生拍的是窗口，没撑到位就拍，图会断在开头
   * 那一截。
   */
  laidOut(): Promise<void>;
  /** 把后台截图窗整块拍成 PNG，返回 `data:image/png;base64,…`。 */
  capture(): Promise<{ dataUri: string }>;
  /** 把图写进系统剪贴板。 */
  copy(dataUri: string): Promise<void>;
  /** 用系统分享面板分享一张图；选定服务或关掉面板后落定。 */
  share(dataUri: string): Promise<boolean>;
}

const NATIVE_DEPS: QuotaShotDeps = {
  supported: () => QuotaShot.supported(),
  laidOut: () => waitQuotaShotLaidOut(),
  capture: async () => (await QuotaShot.captureShot()) as { dataUri: string },
  copy: (dataUri) => Clipboard.writeImage(dataUri),
  share: (dataUri) => QuotaShot.shareImage(dataUri),
};

/**
 * 一轮长截图分享：后台出图 → 复制到剪贴板 → 系统分享面板。分享面板走完才收起弹出窗；
 * 平台不支持、出图失败或两条出路都走不通时，把原因写在面板内的提示条上。
 */
export async function runQuotaLongShot(deps: QuotaShotDeps): Promise<void> {
  if (quotaShotBusy()) return;
  quotaShotBusy.set(true);
  if (noticeTimer !== null) {
    clearTimeout(noticeTimer);
    noticeTimer = null;
  }
  quotaShotNotice.set(null);
  // 上一轮的勾还没停满就又点：收掉它，这一轮从呼吸开始。
  clearCopied();
  quotaShotWorking.set(true);
  let shared = false;
  trayPopoverPinned.set(true);
  try {
    if (!deps.supported()) {
      showNotice(qt("quotaPopover.shareUnsupported"), "error");
      return;
    }
    quotaShotRendering.set(true);
    await deps.laidOut();
    const shot = await deps.capture();
    // 图到手就收窗：后面的复制与分享用不着它，不让它跟着账号状态空转。
    quotaShotRendering.set(false);
    // 先落剪贴板：这一步无条件执行，用户点完就能去别处粘贴。
    let copied = false;
    try {
      await deps.copy(shot.dataUri);
      copied = true;
      showCopied();
      showNotice(qt("quotaPopover.shareCopied"), "info");
    } catch {
      // 剪贴板写不进去：还有系统分享面板这条路。
    }
    // 图已在手，呼吸到此为止：剩下的时间是用户在分享面板里选。
    quotaShotWorking.set(false);
    try {
      await deps.share(shot.dataUri);
      shared = true;
    } catch {
      // 分享面板起不来：图已经在剪贴板里；剪贴板也没写进去才报失败。
      if (!copied) showNotice(qt("quotaPopover.shareFailed"), "error");
    }
  } catch {
    showNotice(qt("quotaPopover.shareFailed"), "error");
  } finally {
    quotaShotRendering.set(false);
    quotaShotWorking.set(false);
    trayPopoverPinned.set(false);
    quotaShotBusy.set(false);
    if (shared) closeTrayQuotaPopover(false);
  }
}

/** 顶栏「分享长截图」按钮接的就是这一条（真实原生能力）。 */
export function shareQuotaLongShot(): Promise<void> {
  return runQuotaLongShot(NATIVE_DEPS);
}
