// 独立无边框系统状态栏 / 托盘额度弹出窗视图：启动后静默预热并保持挂载（keep-alive），
// 收起时仅调用 WindowRef.hide() 而不销毁原生窗口，避免每次点击触发平台层新建窗口与
// 250ms first_frame 首帧等待延迟。
// 注意：无边框（frame="none"）透明窗口必须显式设 backdrop="none"，避免 macOS
// NSVisualEffectView 铺满矩形窗口底板导致四角露出直角灰边。
// 长截图不在这扇窗上出图：另有按需挂载、从不上屏的后台截图窗（trayQuotaShotWindow.tsx），
// 弹出窗不为了截图拉伸。

import { ErrorBoundary, effect, keymap, signal, type JSX, type Signal } from "nsh";
import { Window, isAvailable as isDesktopAvailable } from "nsh/desktop";
import { Settings } from "skillstar-gui/native";
import { sharedAccountsState } from "../pages/accounts";
import { QuotaPopoverPanel } from "../pages/accounts/quotaPopover";
import {
  QUOTA_POPOVER_ESTIMATED_H,
  QUOTA_POPOVER_W,
} from "../pages/accounts/quotaPopoverLogic";
import { qt } from "../pages/accounts/quotaPopoverStrings";
import {
  quotaShotBusy,
  quotaShotCopied,
  quotaShotNotice,
  quotaShotRendering,
  quotaShotWorking,
  shareQuotaLongShot,
} from "./quotaLongShot";
import { ShellErrorFallback } from "./Shell";
import {
  bindPopupWindowRef,
  closeTrayQuotaPopover,
  focusWorkbenchFromTray,
  trayPopoverBlurCloses,
  trayPopoverOpen,
  trayPopoverOrigin,
  trayPopoverTookFocus,
  trayPopupWarm,
  watchTrayPopoverOutsideClick,
} from "./residentWindow";
import { QuotaShotWindow } from "./trayQuotaShotWindow";
import { trayQuotaEnabled } from "./trayQuotaPrefs";

/**
 * 托盘的额度弹出窗与它的后台截图窗。展开的分组由这里持有、两扇窗共用一份：截图窗里是
 * 另一块面板实例，弹出窗里展开的备选账号也要进长图。
 */
export function TrayQuotaWindow(): JSX.Element {
  const expandedAgent = signal<string | null>(null);
  return (
    <>
      <TrayQuotaPopoverWindow expandedAgent={expandedAgent} />
      <QuotaShotWindow
        state={sharedAccountsState}
        expandedAgent={expandedAgent}
        open={quotaShotRendering()}
      />
    </>
  );
}

function insidePressGuardsBlur(): boolean {
  if (typeof Settings.popoverPressGuardsBlur !== "function") return false;
  try {
    return Settings.popoverPressGuardsBlur();
  } catch {
    return false;
  }
}

function TrayQuotaPopoverWindow(props: { expandedAgent: Signal<string | null> }): JSX.Element {
  /** 展开或折叠会改窗高；窗高落地前后的那次失焦不算用户离开。 */
  let lastExpandToggleAt = 0;
  const expandToggleSettled = (): boolean => Date.now() - lastExpandToggleAt > 1000;
  effect(() => {
    if (!trayPopoverOpen()) return;
    const stopEscape = keymap.bind("escape", () => {
      closeTrayQuotaPopover(false);
    });
    const stopOutside = watchTrayPopoverOutsideClick();
    return () => {
      stopEscape();
      stopOutside();
    };
  });

  return (
    <If when={isDesktopAvailable && trayQuotaEnabled() && (trayPopupWarm() || trayPopoverOpen())}>
      <Window
        id="quota-popover"
        kind="popup"
        open={trayQuotaEnabled()}
        activate={false}
        title={qt("quotaPopover.title")}
        frame="none"
        transparent
        backdrop="none"
        shadow
        resizable={false}
        minimizable={false}
        maximizable={false}
        taskbar={false}
        closeOnPress={false}
        closeOnEscape={false}
        closeOnBlur={false}
        level="aboveDock"
        defaultSize={{ width: QUOTA_POPOVER_W, height: QUOTA_POPOVER_ESTIMATED_H }}
        sizeToContent="height"
        defaultPosition={trayPopoverOrigin()}
        ref={(win) => {
          bindPopupWindowRef(win);
        }}
        onClosePress={() => {
          closeTrayQuotaPopover(false);
        }}
        onOpenChange={(event) => {
          if (!event.open) {
            bindPopupWindowRef(null);
            trayPopoverOpen.set(false);
          }
        }}
        onFocusChange={(event) => {
          // 只有「带键盘的呈现」（应用在前台、present 走 focus）才把失焦当成用户离开。
          // 后台唤起走 show()，面板本来就不是 key：按一下面板 AppKit 会先让它成为 key
          // 再立刻辞去，那一下不是「点外面」。那扇窗的收起由外点监听（其它 App / 桌面 /
          // 主窗口）和 lifecycle（回到 SkillStar）负责，这里不再看失焦。
          if (
            trayPopoverBlurCloses({
              focused: event.focused,
              open: trayPopoverOpen(),
              tookFocus: trayPopoverTookFocus(),
              expandSettled: expandToggleSettled(),
              pressGuardsBlur: insidePressGuardsBlur(),
            })
          ) {
            closeTrayQuotaPopover(true);
          }
        }}
      >
        <ErrorBoundary
          fallback={(error, reset) => (
            <ShellErrorFallback error={error} onReset={reset} compact />
          )}
        >
          <QuotaPopoverPanel
            state={sharedAccountsState}
            inPopupWindow
            active={trayPopoverOpen()}
            expandedAgent={props.expandedAgent}
            shareBusy={quotaShotBusy()}
            shareWorking={quotaShotWorking()}
            shareCopied={quotaShotCopied()}
            notice={quotaShotNotice()}
            onShareLongShot={() => {
              void shareQuotaLongShot();
            }}
            onOpenWorkbench={(agentId, accountId) => focusWorkbenchFromTray(agentId, accountId)}
            onOpenAdd={(agentId) => {
              const fallback =
                agentId ??
                sharedAccountsState.selected() ??
                sharedAccountsState.agents()[0]?.id ??
                "codex";
              focusWorkbenchFromTray(fallback);
              sharedAccountsState.openAdd(fallback);
            }}
            onReauthAccount={(accountId) => {
              const target = sharedAccountsState
                .accounts()
                .find((row) => row.id === accountId);
              focusWorkbenchFromTray(target?.agent);
              sharedAccountsState.reauth(accountId);
            }}
            onUseResetCard={(accountId) => {
              const target = sharedAccountsState
                .accounts()
                .find((row) => row.id === accountId);
              // 花卡要先过确认卡，确认卡只画在主窗：收起下拉窗、拉起主窗，在那里问。
              focusWorkbenchFromTray(target?.agent);
              sharedAccountsState.requestUseResetCard(accountId);
            }}
            onExpandedChange={() => {
              lastExpandToggleAt = Date.now();
            }}
          />
        </ErrorBoundary>
      </Window>
    </If>
  );
}
