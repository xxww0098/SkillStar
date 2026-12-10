// 一维列表拖动控制器（createListDrag）的无头装置：三行不等高的最小列表，上面挂一行
// 调试读数——行序、是否在拖、最近一次落点、各行槽位的位移（跟手的行记 `pan`）。
// 装置的拖动步骤只驱动 pan，不发按着按钮的移动（真机上 LeftMouseDragged 会发），
// 所以开一条 `list-drag` 通道：测试把那条移动补发给控制器的 onMouseMove。
// 不触文件系统、不打真网、不写 $HOME。

import { Text, View, host, mount, signal, type JSX } from "nsh";
import { moveItem } from "./dragOrder";
import { createListDrag, type ListDrag } from "./listDrag";

export const ROW_GAP = 8;
const HEIGHTS: Record<string, number> = { a: 50, b: 70, c: 40 };

/** 行 id（显示顺序）与最近一次落点（`from>to`；没落过是空串）。 */
const ids = signal<string[]>(["a", "b", "c"]);
const moves = signal("");
let drag: ListDrag | null = null;

host.on("list-drag", (data) => {
  const payload = (data ?? {}) as { x?: number; y?: number; button?: "left" | null };
  drag?.onMouseMove({
    pressedButton: payload.button === null ? null : "left",
    pagePosition: { x: payload.x ?? 0, y: payload.y ?? 0 },
  });
});

function readout(controller: ListDrag): string {
  const shiftText = (id: string): string => {
    const transform = controller.slotWrapStyle(id).transform;
    return typeof transform === "string" ? transform : transform === undefined ? "-" : "pan";
  };
  const dragging = controller.handleFor(ids()[0] ?? "")?.anyDragging() ?? false;
  return [
    ids().join(","),
    dragging ? "dragging" : "idle",
    moves() || "-",
    ids().map((id) => `${id}:${shiftText(id)}`).join(" "),
  ].join("|");
}

function reset(): void {
  ids.set(["a", "b", "c"]);
  moves.set("");
}

function App(): JSX.Element {
  const controller = createListDrag({
    ids: () => ids(),
    onReorder: () => (from, to) => {
      ids.set(moveItem(ids(), from, to));
      moves.set(`${from}>${to}`);
    },
    gap: ROW_GAP,
  });
  drag = controller;
  return (
    <View style={{ display: "flex", flexDirection: "column", padding: 20, width: 360 }}>
      <Text testID="readout" style={{ fontSize: 10 }}>
        {readout(controller)}
      </Text>
      {/* 同一测试文件的多个 test 共享模块态：「重置」钮把装置拨回初值。 */}
      <View
        testID="list-reset"
        role="button"
        onPress={reset}
        style={{
          alignSelf: "flex-start",
          paddingHorizontal: 8,
          paddingVertical: 4,
          borderWidth: 1,
          borderColor: "#888888",
          cursor: "pointer",
        }}
      >
        <Text style={{ fontSize: 10 }}>reset</Text>
      </View>
      <View
        testID="list"
        onMouseMove={controller.onMouseMove}
        style={{ display: "flex", flexDirection: "column", gap: ROW_GAP }}
      >
        <Each of={ids()} key={(id) => id}>
          {(id) => <DragRow id={id()} drag={controller} />}
        </Each>
      </View>
    </View>
  );
}

function DragRow(props: { id: string; drag: ListDrag }): JSX.Element {
  const controller = props.drag;
  const reorder = controller.handleFor(props.id);
  const held = (): boolean => reorder?.held() ?? false;
  return (
    <View
      testID={`slot-${props.id}`}
      onLayout={(e) => controller.recordHeight(props.id, e.bounds.size.height)}
      style={{ width: "100%", ...controller.slotWrapStyle(props.id) }}
    >
      <View style={{ width: "100%", ...controller.slotLiftStyle(props.id) }}>
        <View
          testID={`row-${props.id}`}
          role="button"
          accessibilityState={{ selected: held() }}
          pan={reorder != null ? reorder.pan : undefined}
          panActivation={reorder != null ? reorder.panActivation : undefined}
          onPanStart={reorder != null ? reorder.onPanStart : undefined}
          onPanEnd={reorder != null ? reorder.onPanEnd : undefined}
          style={{
            height: HEIGHTS[props.id],
            width: "100%",
            alignItems: "center",
            justifyContent: "center",
            borderWidth: 1,
            borderColor: "#888888",
            backgroundColor: "#2a2a30",
            cursor: reorder == null ? "pointer" : held() ? "grabbing" : "grab",
          }}
        >
          <Text style={{ fontSize: 12, color: "#eeeeee" }}>
            {props.id}
          </Text>
        </View>
      </View>
    </View>
  );
}

export default App;

mount(App);
