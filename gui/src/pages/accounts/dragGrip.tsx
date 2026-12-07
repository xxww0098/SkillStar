// 六个点的拖动手柄。不接指针：手势落在包着它的那一行上。
// 平时透明，鼠标停在那一行上、或这一行正在被拖时才淡入。

import { View, type JSX, type ViewStyle } from "nsh";
import { crossfadeTransition, motionEnabled, settleTransition } from "../../chrome/motion";
import { paletteToken } from "../../services/themeMode";

/** 与 `EASE_SPRING`（`spring(1480, 46)`）同一组物理参数，给松手后的剩余距离用。 */
export const DRAG_SPRING = { stiffness: 1480, damping: 46 } as const;

function GripDot(): JSX.Element {
  return (
    <View
      style={{
        width: 2,
        height: 2,
        borderRadius: 1,
        backgroundColor: paletteToken("fg_muted"),
      }}
    />
  );
}

export function DragGrip(props: { testID?: string; shown: () => boolean }): JSX.Element {
  return (
    <View
      testID={props.testID}
      style={{
        width: 8,
        height: 14,
        opacity: props.shown() ? 1 : 0,
        flexShrink: 0,
        display: "flex",
        flexDirection: "column",
        justifyContent: "space-between",
        pointerEvents: "none",
        ...crossfadeTransition(),
      }}
    >
      <View style={{ display: "flex", flexDirection: "row", justifyContent: "space-between" }}>
        <GripDot />
        <GripDot />
      </View>
      <View style={{ display: "flex", flexDirection: "row", justifyContent: "space-between" }}>
        <GripDot />
        <GripDot />
      </View>
      <View style={{ display: "flex", flexDirection: "row", justifyContent: "space-between" }}>
        <GripDot />
        <GripDot />
      </View>
    </View>
  );
}

/** 被拖的那一层：放大与阴影。缩放走弹簧，阴影瞬时切换。减少动态效果时不放大。 */
export function dragLiftStyle(held: boolean, scale: number, shadow: string): ViewStyle {
  return {
    transform: held && motionEnabled() ? `scale(${scale})` : "scale(1)",
    boxShadow: held ? shadow : "none",
    ...settleTransition(),
  };
}
