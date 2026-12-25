import { currentWindow, Window } from "nsh/desktop";
import { QuotaPopoverSurface, ShellBridge } from "skillstar-native";
import {
  quotaOpen,
  quotaPlacement,
  type QuotaPlacementState,
} from "../services/events";
import { QUOTA_POPOVER_MAX_H, QUOTA_POPOVER_W } from "../services/layout";

/**
 * Declarative tray quota popover window (`WindowKind::Popup`).
 * Opens on demand when the user clicks the tray icon or presses the global
 * shortcut (`alt+shift+q`), auto-hides on blur, and sizes its height to content.
 */
export function QuotaWindow() {
  const applyPlacement = (placement: QuotaPlacementState | null) => {
    if (!placement) return;
    const win = currentWindow();
    const initialY = placement.hasBottom
      ? placement.bottomY - placement.maxHeight
      : placement.originY;
    win.setBounds({ origin: { x: placement.originX, y: initialY } });
  };

  return (
    <Window
      id="quota-popover"
      kind="popup"
      transparent={true}
      movable={false}
      sizeToContent="height"
      closeOnPress={false}
      defaultSize={{ width: QUOTA_POPOVER_W, height: QUOTA_POPOVER_MAX_H }}
      open={quotaOpen()}
      onOpenChange={(event) => {
        if (!event.open) {
          quotaOpen.set(false);
          ShellBridge.dismissAllPopovers();
        }
      }}
      onClosePress={() => {
        void ShellBridge.quotaShareActive().then((active) => {
          if (!active) {
            quotaOpen.set(false);
            ShellBridge.dismissAllPopovers();
          }
        });
      }}
      onBoundsChange={(event) => {
        const placement = quotaPlacement();
        if (!placement || !placement.hasBottom) return;
        const wantedY = placement.bottomY - event.bounds.size.height;
        if (Math.abs(event.bounds.origin.y - wantedY) >= 1) {
          currentWindow().setBounds({ origin: { y: wantedY } });
        }
      }}
    >
      {() => {
        applyPlacement(quotaPlacement());
        return <QuotaPopoverSurface />;
      }}
    </Window>
  );
}
