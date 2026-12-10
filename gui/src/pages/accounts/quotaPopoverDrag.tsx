// 额度下拉窗的卡片拖动。顺序写回侧栏那一份（commitAgentOrder），
// 没画出来的 Agent 留在原来的邻居旁边。手势只挂在卡片标题上，
// 正文仍把竖向拖动让给外层 Scroll。

import { View, batch, createAnimatedValue, signal, type AnimatedValue, type JSX } from "nsh";
import { DRAG_SPRING, dragLiftStyle } from "../../chrome/dragGrip";
import {
  neighborShift,
  slotTravel,
  targetIndexByCenters,
  targetIndexByStride,
  type DragSlot,
} from "../../chrome/dragOrder";
import { motionEnabled, motionTransition } from "../../chrome/motion";
import { hexAlpha, paletteToken } from "../../services/themeMode";
import { applyVisibleMove } from "./agentOrder";
import type { PopoverAgentGroup } from "./quotaPopoverLogic";
import { commitAgentOrder, railAgents } from "./rail";

const QUOTA_LIFT = 1.03;

export const QUOTA_GROUP_GAP = 7;
const FALLBACK_STRIDE = 160;

export interface QuotaReorderHandle {
  panY: AnimatedValue;
  /** 按下到收进槽位之前都算拿着，手柄保持可见。 */
  held: () => boolean;
  onPanStart: (event: { origin: { x: number; y: number } }) => void;
  onPanEnd: (event: { cancelled: boolean; translation: { x: number; y: number } }) => void;
}

interface DragSession {
  id: string;
  originY: number;
  dy: number;
  phase: "drag" | "settle";
}

export function DraggableQuotaGroups(props: {
  groups: () => readonly PopoverAgentGroup[];
  enabled: () => boolean;
  renderGroup: (
    group: () => PopoverAgentGroup,
    reorder: QuotaReorderHandle | null,
  ) => JSX.Element;
}): JSX.Element {
  const drag = signal<DragSession | null>(null);
  const measures = new Map<string, DragSlot>();
  let stopHeldPan: (() => void) | null = null;

  const shiftOf = (id: string): number => {
    const session = drag();
    if (session === null || session.phase !== "drag" || session.id === id) return 0;
    const visible = props.groups().map((group) => group.agentId);
    const from = visible.indexOf(session.id);
    const index = visible.indexOf(id);
    if (from < 0 || index < 0) return 0;
    const slots = visible.map((agentId) => measures.get(agentId));
    const origin = slots[from];
    if (origin === undefined || origin.height <= 0) return 0;
    const target = slots.every((slot) => slot !== undefined && slot.height > 0)
      ? targetIndexByCenters(slots as DragSlot[], from, session.dy)
      : targetIndexByStride(from, session.dy, FALLBACK_STRIDE, visible.length);
    return neighborShift(index, from, target, origin.height + QUOTA_GROUP_GAP);
  };

  const finish = (id: string, dy: number, cancelled: boolean): number => {
    const session = drag();
    if (session?.id !== id || session.phase !== "drag") return 0;
    const agents = railAgents();
    const visible = props.groups().map((group) => group.agentId);
    const from = visible.indexOf(id);
    const slots = visible.map((agentId) => measures.get(agentId));
    const measured = slots.every(
      (slot): slot is DragSlot => slot !== undefined && slot.height > 0,
    );
    const to =
      cancelled || from < 0
        ? from
        : measured
          ? targetIndexByCenters(slots, from, dy)
          : targetIndexByStride(from, dy, FALLBACK_STRIDE, visible.length);
    if (!cancelled && from >= 0 && to !== from) {
      commitAgentOrder(applyVisibleMove(agents, visible, from, to));
    }
    if (from < 0 || to < 0) return 0;
    return measured
      ? slotTravel(
          slots.map((slot) => slot?.height ?? 0),
          from,
          to,
          QUOTA_GROUP_GAP,
        )
      : (to - from) * FALLBACK_STRIDE;
  };

  return (
    <View
      onMouseMove={(event) => {
        const session = drag();
        if (session === null || session.phase !== "drag" || event.pressedButton !== "left") return;
        const dy = event.pagePosition.y - session.originY;
        if (dy !== session.dy) drag.set({ ...session, dy });
      }}
      style={{
        display: "flex",
        flexDirection: "column",
        gap: QUOTA_GROUP_GAP,
        width: "100%",
      }}
    >
      <Each of={props.groups()} key={(group) => group.agentId}>
        {(group) => (
          <QuotaDragSlot
            group={group}
            enabled={props.enabled}
            dragging={() => drag()?.id === group().agentId}
            sliding={() => drag()?.phase === "drag" && drag()?.id !== group().agentId}
            shift={() => shiftOf(group().agentId)}
            onMeasure={(id, slot) => {
              measures.set(id, slot);
            }}
            onDragStart={(id, originY, stop) => {
              stopHeldPan?.();
              stopHeldPan = stop;
              drag.set({ id, originY, dy: 0, phase: "drag" });
            }}
            onDragEnd={(id, dy, cancelled) => {
              let target = 0;
              batch(() => {
                target = finish(id, dy, cancelled);
                const remainder = motionEnabled() ? dy - target : 0;
                drag.set(
                  remainder === 0 ? null : { id, originY: 0, dy: 0, phase: "settle" },
                );
              });
              return motionEnabled() ? dy - target : 0;
            }}
            onSettleDone={(id) => {
              if (drag()?.id === id && drag()?.phase === "settle") drag.set(null);
            }}
            render={props.renderGroup}
          />
        )}
      </Each>
    </View>
  );
}

function QuotaDragSlot(props: {
  group: () => PopoverAgentGroup;
  enabled: () => boolean;
  dragging: () => boolean;
  sliding: () => boolean;
  shift: () => number;
  onMeasure: (id: string, slot: DragSlot) => void;
  onDragStart: (id: string, originY: number, stop: () => void) => void;
  onDragEnd: (id: string, dy: number, cancelled: boolean) => number;
  onSettleDone: (id: string) => void;
  render: (
    group: () => PopoverAgentGroup,
    reorder: QuotaReorderHandle | null,
  ) => JSX.Element;
}): JSX.Element {
  const panY = createAnimatedValue(0);
  let epoch = 0;
  const handle: QuotaReorderHandle = {
    panY,
    held: () => props.dragging(),
    onPanStart: (event) => {
      epoch += 1;
      props.onDragStart(props.group().agentId, event.origin.y, () => {
        void panY.stop();
      });
    },
    onPanEnd: (event) => {
      const dy = event.cancelled ? 0 : event.translation.y;
      const id = props.group().agentId;
      const remainder = props.onDragEnd(id, dy, event.cancelled);
      panY.set(remainder);
      if (remainder === 0) return;
      const token = epoch;
      void panY.spring(0, DRAG_SPRING).then((result) => {
        if (!result.finished || token !== epoch) return;
        panY.set(0);
        props.onSettleDone(id);
      });
    },
  };
  return (
    <View
      onLayout={(event) => {
        props.onMeasure(props.group().agentId, {
          top: event.bounds.origin.y,
          height: event.bounds.size.height,
        });
      }}
      style={{
        width: "100%",
        position: "relative",
        zIndex: props.dragging() ? 2 : undefined,
        transform: props.dragging()
          ? [{ translateY: panY }]
          : props.shift() === 0
            ? undefined
            : `translateY(${props.shift()}px)`,
        ...(props.sliding() ? motionTransition() : {}),
      }}
    >
      <View
        style={{
          width: "100%",
          ...dragLiftStyle(
            props.dragging(),
            QUOTA_LIFT,
            `0px 8px 18px ${hexAlpha(paletteToken("scrim"), 0.28)}`,
          ),
        }}
      >
        {props.render(props.group, props.enabled() ? handle : null)}
      </View>
    </View>
  );
}
