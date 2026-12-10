// 左侧 agent 竖排 —— 账号页与侧栏共用的受管 agent 菜单（复用共用 SVG <AgentIcon> +
// 名称 + 账号数），选中态样式与 SkillsNav 对齐（panel_active 底色、细描边和 fg 文字），未选中无底色、hover 加浅底。
//
// 三个信号是本模块的出口：账号页（index/card 栅格）读 railSelected 过滤，
// state 在每次 list 落地时同步 railCounts 与 railAgents；壳的侧栏槽位
// （AccountsProviderMenu，Sidebar.tsx 的 accounts 模式）复用同一批信号读同
// 一份清单——两处永远同源，不各存一份。

import { Text, View, batch, computed, createAnimatedValue, signal, type JSX } from "nsh";
import { AgentIcon } from "../../chrome/agentRail";
import { DRAG_SPRING, DragGrip, dragLiftStyle } from "../../chrome/dragGrip";
import { moveItem, neighborShift, slotTravel, targetIndexByStride } from "../../chrome/dragOrder";
import { glassHover, glassSurface } from "../../chrome/liquidGlass";
import { crossfadeTransition, motionEnabled, navBoxTransition, settleTransition } from "../../chrome/motion";
import { hexAlpha, paletteToken } from "../../services/themeMode";
import { t } from "../../services/translation";
import { noopAgentOrderPrefs, type AgentOrderPrefs } from "./prefs";
import type { AgentRow } from "./types";

const RAIL_ROW_H = 32;
const RAIL_ROW_GAP = 4;
export const RAIL_ROW_STRIDE = RAIL_ROW_H + RAIL_ROW_GAP;

export interface RailIndicatorState {
  visible: boolean;
  slot: number;
  slide: boolean;
}

/**
 * Pure state machine for the accounts rail selection box:
 * - `-1 -> N` (first mount or re-selection): jumps to row N and fades in (no fly-in).
 * - `N -> M` (`N >= 0 && M >= 0`): glides on `transform` (`navBoxTransition`).
 * - `N -> -1`: retains `lastSlot = N` while opacity fades out in place (no teleport to row 0).
 */
export function nextRailIndicator(
  prevIndex: number,
  lastSlot: number,
  nextIndex: number,
): { state: RailIndicatorState; prevIndex: number; lastSlot: number } {
  const slide = prevIndex >= 0 && nextIndex >= 0;
  const slot = nextIndex >= 0 ? nextIndex : lastSlot;
  return {
    state: { visible: nextIndex >= 0, slot, slide },
    prevIndex: nextIndex,
    lastSlot: slot,
  };
}

/** 桥给的受管 agent 行（state.start 写入）。 */
export const railAgents = signal<AgentRow[]>([]);
/** 当前选中的 agent id（左栏与壳侧栏共读）。 */
export const railSelected = signal<string | null>(null);
/** 每个 agent 的账号数（state.load 写入）。 */
export const railCounts = signal<Record<string, number>>({});

let orderPrefs: AgentOrderPrefs = noopAgentOrderPrefs;

/** 账号页创建时绑上偏好实现。测试装置不绑真实现，避免写到本机 gui_prefs.json。 */
export function bindAgentOrderPrefs(prefs: AgentOrderPrefs): void {
  orderPrefs = prefs;
}

/** 松开拖动后的唯一写入口：侧栏和额度下拉窗都走这里，顺序立刻两边一起变。 */
export function commitAgentOrder(next: readonly AgentRow[]): void {
  const rows = next.slice();
  railAgents.set(rows);
  orderPrefs.save(rows.map((row) => row.id));
}

interface RailDrag {
  id: string;
  originY: number;
  dy: number;
  phase: "drag" | "settle";
}

const railDrag = signal<RailDrag | null>(null);
/** 新的按下或另一行开拖时加一，让上一次松手弹簧别把新的会话清掉。 */
let railEpoch = 0;
let stopHeldPan: (() => void) | null = null;

const DOCK_LIFT = 1.1;

function previewShift(id: string): number {
  const session = railDrag();
  if (session === null || session.phase !== "drag") return 0;
  const ids = railAgents();
  const from = ids.findIndex((row) => row.id === session.id);
  const index = ids.findIndex((row) => row.id === id);
  if (from < 0 || index < 0) return 0;
  const target = targetIndexByStride(from, session.dy, RAIL_ROW_STRIDE, ids.length);
  if (id === session.id) return session.dy;
  return neighborShift(index, from, target, RAIL_ROW_STRIDE);
}

/** 松开时的槽位距离。顺序在这里写上；调用方再把剩余的几像素弹簧收进槽里。 */
function dropRailTarget(id: string, dy: number, cancelled: boolean): number {
  const session = railDrag();
  if (session?.id !== id || session.phase !== "drag") return 0;
  const rows = railAgents();
  const from = rows.findIndex((row) => row.id === id);
  const to =
    cancelled || from < 0
      ? from
      : targetIndexByStride(from, dy, RAIL_ROW_STRIDE, rows.length);
  if (!cancelled && from >= 0 && to !== from) commitAgentOrder(moveItem(rows, from, to));
  if (from < 0 || to < 0) return 0;
  return slotTravel(
    rows.map(() => RAIL_ROW_H),
    from,
    to,
    RAIL_ROW_GAP,
  );
}

/**
 * 壳侧栏的 accounts 模式槽位（Sidebar.tsx 已接线）：collapsed 时只留图标。
 * 使用按 id 键控的 <Each> + <If> 保活每行及其 <AgentIcon>，折叠切换不再销毁重建 SVG 纹理。
 */
export function AccountsProviderMenu(props: { collapsed: boolean }): JSX.Element {
  const activeIndex = computed(() => {
    const selected = railSelected();
    if (!selected) return -1;
    return railAgents().findIndex((agent) => agent.id === selected);
  });
  let prevIndex = -1;
  let lastSlot = 0;
  const indicator = computed(() => {
    const step = nextRailIndicator(prevIndex, lastSlot, activeIndex());
    prevIndex = step.prevIndex;
    lastSlot = step.lastSlot;
    return step.state;
  });
  return (
    <View style={{ position: "relative", width: "100%" }}>
      <View
        testID="accounts-rail-box"
        style={{
          position: "absolute",
          left: 0,
          top: 0,
          width: "100%",
          height: RAIL_ROW_H,
          borderRadius: 8,
          borderWidth: 1,
          ...glassSurface("activePill"),
          pointerEvents: "none",
          opacity: indicator().visible ? 1 : 0,
          transform: `translateY(${indicator().slot * RAIL_ROW_STRIDE + (railSelected() === null ? 0 : previewShift(railSelected() ?? ""))}px)`,
          ...(railDrag()?.phase === "drag" && railDrag()?.id !== railSelected()
            ? settleTransition()
            : railDrag() !== null
              ? {}
              : indicator().slide
                ? navBoxTransition()
                : crossfadeTransition()),
        }}
      />
      <View
        onMouseMove={(e) => {
          const session = railDrag();
          if (session === null || session.phase !== "drag" || e.pressedButton !== "left") return;
          const dy = e.pagePosition.y - session.originY;
          if (dy !== session.dy) railDrag.set({ ...session, dy });
        }}
        style={{ display: "flex", flexDirection: "column", gap: RAIL_ROW_GAP, width: "100%" }}
      >
        <Each of={railAgents()} key={(agent) => agent.id}>
          {(agent) => <RailAgentRow agent={agent} collapsed={() => props.collapsed} />}
        </Each>
      </View>
    </View>
  );
}

function RailAgentRow(props: {
  agent: () => AgentRow;
  collapsed: () => boolean;
}): JSX.Element {
  const active = () => railSelected() === props.agent().id;
  const aimed = signal(false);
  const panY = createAnimatedValue(0);
  let swallowPress = false;
  const held = () => railDrag()?.id === props.agent().id;
  const onRowPress = (): void => {
    if (swallowPress) {
      swallowPress = false;
      return;
    }
    railSelected.set(props.agent().id);
  };
  return (
    <View
      style={{
        position: "relative",
        width: "100%",
        height: RAIL_ROW_H,
        zIndex: held() ? 3 : undefined,
        opacity: railDrag()?.phase === "drag" && !held() ? 0.55 : 1,
        transform: held()
          ? [{ translateY: panY }]
          : previewShift(props.agent().id) === 0
            ? undefined
            : `translateY(${previewShift(props.agent().id)}px)`,
        ...(railDrag()?.phase === "drag" && !held() ? settleTransition() : {}),
      }}
    >
      <View
        testID={`rail-${props.agent().id}`}
        role="button"
        accessibilityLabel={props.agent().displayName}
        accessibilityHint={t("accountsPage.reorderHint")}
        accessibilityState={{ selected: active() }}
        pan={{ y: panY }}
        panActivation={{ activeOffsetY: 6, failOffsetX: 16 }}
        desktop={{ windowDrag: false }}
        onMouseEnter={() => aimed.set(true)}
        onMouseLeave={() => aimed.set(false)}
        onPanStart={(e) => {
          stopHeldPan?.();
          stopHeldPan = () => {
            void panY.stop();
          };
          railEpoch += 1;
          railDrag.set({ id: props.agent().id, originY: e.origin.y, dy: 0, phase: "drag" });
        }}
        onPanEnd={(e) => {
          swallowPress = !e.cancelled && Math.abs(e.translation.y) >= 6;
          const dy = e.cancelled ? 0 : e.translation.y;
          const id = props.agent().id;
          let target = 0;
          batch(() => {
            target = dropRailTarget(id, dy, e.cancelled);
            const remainder = motionEnabled() ? dy - target : 0;
            railDrag.set(
              remainder === 0 ? null : { id, originY: 0, dy: 0, phase: "settle" },
            );
          });
          const remainder = motionEnabled() ? dy - target : 0;
          panY.set(remainder);
          if (remainder === 0) return;
          const epoch = railEpoch;
          void panY.spring(0, DRAG_SPRING).then((result) => {
            if (!result.finished || epoch !== railEpoch) return;
            panY.set(0);
            if (railDrag()?.id === id && railDrag()?.phase === "settle") railDrag.set(null);
          });
        }}
        onPress={onRowPress}
        style={{
          position: "relative",
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: props.collapsed() ? "center" : "flex-start",
          gap: props.collapsed() ? 0 : 10,
          width: "100%",
          height: "100%",
          paddingHorizontal: props.collapsed() ? 0 : 10,
          borderRadius: 8,
          backgroundColor: held() ? paletteToken("card") : "transparent",
          cursor: held() ? "grabbing" : aimed() ? "grab" : "pointer",
          ...dragLiftStyle(
            held(),
            DOCK_LIFT,
            `0px 14px 28px ${hexAlpha(paletteToken("scrim"), 0.4)}`,
          ),
        }}
        hoverStyle={active() || held() ? undefined : glassHover("ghost")}
        focusVisibleStyle={{
          outlineWidth: 2,
          outlineColor: paletteToken("accent"),
          outlineOffset: 1,
        }}
      >
        <View
          style={{
            position: "absolute",
            left: 2,
            top: 0,
            bottom: 0,
            width: 8,
            display: props.collapsed() ? "none" : "flex",
            alignItems: "center",
            justifyContent: "center",
            pointerEvents: "none",
          }}
        >
          <DragGrip testID={`rail-grip-${props.agent().id}`} shown={() => aimed() || held()} />
        </View>
        <AgentIcon
          testID={`rail-icon-${props.agent().id}`}
          id={props.agent().id}
          size={props.collapsed() ? 18 : 16}
        />
        <View
          style={{
            display: props.collapsed() ? "none" : "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 10,
            flex: 1,
            minWidth: 0,
          }}
        >
          <Text
            style={{
              flex: 1,
              minWidth: 0,
              numberOfLines: 1,
              textOverflow: "ellipsis",
              fontSize: 12,
              fontWeight: active() ? "600" : "400",
              color: paletteToken(active() ? "fg" : "fg_muted"),
            }}
          >
            {props.agent().displayName}
          </Text>
          <Text
            style={{
              fontSize: 10,
              fontWeight: active() ? "600" : "400",
              fontVariant: "tabular-nums",
              color: paletteToken(active() ? "fg" : "fg_faint"),
            }}
          >
            {String(railCounts()[props.agent().id] ?? 0)}
          </Text>
        </View>
      </View>
    </View>
  );
}
