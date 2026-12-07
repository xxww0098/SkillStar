// 额度长截图的后台截图窗：点「分享长截图」时按需挂载（quotaLongShot.ts 的 quotaShotRendering），
// 从不上屏。窗里是同一枚 QuotaPopoverPanel 的截长模式：只有额度卡，不带顶栏、底栏和外框，
// 账号身份一律打码。用户正看着的弹出窗全程停在常态布局，不再为了截图拉伸。原生按窗口标题
// 找到这一扇拍照
// （gui/native/src/quota_shot.rs），拍完卸载。

import { ErrorBoundary, View, cleanup, type JSX, type Signal, type ViewRef } from "nsh";
import { Window, type WindowRef } from "nsh/desktop";
import { QuotaPopoverPanel } from "../pages/accounts/quotaPopover";
import {
  QUOTA_POPOVER_ESTIMATED_H,
  QUOTA_POPOVER_W,
} from "../pages/accounts/quotaPopoverLogic";
import type { AccountsState } from "../pages/accounts/state";

/**
 * 截图窗的标题，原生靠它认出这一扇（gui/native/src/quota_shot.rs 的 `SHOT_WINDOW_TITLE`），
 * 两处要对上。无边框窗口的标题不上屏，只是一个内部记号。
 */
export const QUOTA_SHOT_WINDOW_TITLE = "skillstar-quota-long-shot";

/** 等截图窗撑到整高的上限；到点照常往下走，由截图去报「长截图失败」。 */
const LAID_OUT_MAX_MS = 250;
/** 一帧最多等这么久：没有显示帧的时候（无头环境、窗口不在屏）不把流程挂住。 */
const FRAME_MAX_MS = 80;

/** 截图窗的原生句柄与窗里面板的根节点；窗口挂载期间有值。 */
let shotWindow: WindowRef | null = null;
let shotPanel: ViewRef | null = null;
/** 截图窗里的面板画挂了：宁可报失败，也不把一张空图分享出去。 */
let shotBroken = false;

function nextFrame(): Promise<void> {
  return new Promise<void>((resolve) => {
    let done = false;
    const finish = (): void => {
      if (done) return;
      done = true;
      resolve();
    };
    requestAnimationFrame(() => finish());
    setTimeout(finish, FRAME_MAX_MS);
  });
}

/**
 * 等后台截图窗把面板撑到整高，是截图前的一步。截长布局靠 sizeToContent 撑高窗口：面板量到
 * 的高度是目标，原生回报的窗口内容区高度是进度——两边要相等，没撑到位就拍，图会断在开头
 * 那一截（内容比窗口的初始高度矮时，底部则会多出一截空白）。窗口要等挂载落地才有句柄；
 * 没有原生窗口（无头环境）或到点没等到都照常放行，不让钉住的弹出窗挂在等待里。窗里的
 * 面板画挂了则 reject，由编排报失败。
 */
export async function waitQuotaShotLaidOut(): Promise<void> {
  const deadline = Date.now() + LAID_OUT_MAX_MS;
  while (Date.now() < deadline) {
    const win = shotWindow;
    const panel = shotPanel;
    if (win !== null && panel !== null) {
      const measured = await panel.measure();
      const want = measured?.bounds.size.height ?? 0;
      const state = win.state();
      const has = state?.contentBounds.size.height ?? 0;
      if (want > 0 && Math.abs(has - want) <= 1) break;
    }
    await nextFrame();
  }
  // 撑高之后让这一轮布局落完再拍。
  await nextFrame();
  if (shotBroken) throw new Error("the quota shot panel failed to render");
}

function ShotContent(props: {
  state: AccountsState;
  expandedAgent: Signal<string | null>;
}): JSX.Element {
  cleanup(() => {
    shotWindow = null;
    shotPanel = null;
  });
  return (
    <ErrorBoundary
      fallback={() => {
        shotBroken = true;
        return null;
      }}
    >
      <View
        ref={(node) => {
          shotPanel = node;
        }}
      >
        {/* 这一扇碰不到：回调都是空的，面板在窗里只管画。 */}
        <QuotaPopoverPanel
          state={props.state}
          inPopupWindow
          active
          capturing
          expandedAgent={props.expandedAgent}
          onOpenWorkbench={() => {}}
          onOpenAdd={() => {}}
          onReauthAccount={() => {}}
        />
      </View>
    </ErrorBoundary>
  );
}

export function QuotaShotWindow(props: {
  state: AccountsState;
  /** 与弹出窗共用的展开分组：弹出窗里展开的备选账号也进长图。 */
  expandedAgent: Signal<string | null>;
  /** 后台截图窗挂载中（`quotaShotRendering`）。 */
  open: boolean;
}): JSX.Element {
  return (
    <If when={props.open}>
      <Window
        id="quota-shot"
        kind="popup"
        title={QUOTA_SHOT_WINDOW_TITLE}
        activate={false}
        frame="none"
        transparent
        backdrop="none"
        taskbar={false}
        defaultSize={{ width: QUOTA_POPOVER_W, height: QUOTA_POPOVER_ESTIMATED_H }}
        sizeToContent="height"
        ref={(win) => {
          shotWindow = win;
          shotBroken = false;
          // 一开就藏（与弹出窗的静默预热同一做法）：hide() 只是 orderOut，视图树照常布局与
          // 绘制，拍得到；不赶在首帧前藏好，nsh 会把它当新窗口 orderFront，屏幕上闪一下。
          win.hide();
        }}
      >
        <ShotContent state={props.state} expandedAgent={props.expandedAgent} />
      </Window>
    </If>
  );
}
