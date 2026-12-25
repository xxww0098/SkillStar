import { View, platform } from "nsh";
import { SHELL_GAP, TRAFFIC_LIGHT_LANE_MACOS } from "../services/layout";
import { isBandHidden, railCollapsed } from "../services/events";

/**
 * Window drag gutters along the top edge and between the sidebar and workspace.
 * Hidden while a modal owns the window.
 */
export function CaptionGutters() {
  const isMac = platform.os === "macos";

  return (
    <View
      style={{
        pointerEvents: "box-none",
        position: "absolute",
        top: 0,
        left: 0,
        right: 0,
        height: isBandHidden() ? 0 : SHELL_GAP,
        display: isBandHidden() ? "none" : "flex",
      }}
    >
      <View
        testID="caption-top-drag"
        desktop={{ windowDrag: true }}
        style={{
          flex: 1,
          marginLeft: isMac ? 76 : 0,
          marginRight: isMac ? 0 : 138,
        }}
      />
      <View
        desktop={{ windowDrag: true }}
        style={{
          position: "absolute",
          top: SHELL_GAP,
          left: SHELL_GAP + (railCollapsed() ? 56 : 180),
          width: SHELL_GAP,
          height: TRAFFIC_LIGHT_LANE_MACOS,
        }}
      />
    </View>
  );
}
