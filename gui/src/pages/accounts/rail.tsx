// 左侧 agent 竖排 —— 账号页与侧栏共用的受管 agent 菜单（复用共用 SVG <AgentIcon> +
// 名称 + 账号数），选中态样式与 SkillsNav 对齐（panel_active 底色 + 1px accent 边框 +
// accent_fg 文字），未选中无底色、hover 加浅底。
//
// 三个信号是本模块的出口：账号页（index/card 栅格）读 railSelected 过滤，
// state 在每次 list 落地时同步 railCounts 与 railAgents；壳的侧栏槽位
// （AccountsProviderMenu，Sidebar.tsx 的 accounts 模式）复用同一批信号读同
// 一份清单——两处永远同源，不各存一份。

import { Text, View, computed, signal, type JSX } from "nsh";
import { AgentIcon } from "../../chrome/agentRail";
import { crossfadeTransition, navBoxTransition } from "../../chrome/motion";
import { paletteToken } from "../../services/themeMode";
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
          borderColor: paletteToken("accent"),
          backgroundColor: paletteToken("panel_active"),
          pointerEvents: "none",
          opacity: indicator().visible ? 1 : 0,
          transform: `translateY(${indicator().slot * RAIL_ROW_STRIDE}px)`,
          ...(indicator().slide ? navBoxTransition() : crossfadeTransition()),
        }}
      />
      <View style={{ display: "flex", flexDirection: "column", gap: RAIL_ROW_GAP, width: "100%" }}>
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
  return (
    <View
      testID={`rail-${props.agent().id}`}
      role="button"
      accessibilityLabel={props.agent().displayName}
      accessibilityState={{ selected: active() }}
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: props.collapsed() ? "center" : "flex-start",
        gap: props.collapsed() ? 0 : 10,
        width: "100%",
        height: RAIL_ROW_H,
        paddingHorizontal: props.collapsed() ? 0 : 10,
        borderRadius: 8,
        backgroundColor: "transparent",
        cursor: "pointer",
      }}
      hoverStyle={
        active() ? undefined : { backgroundColor: paletteToken("panel_hover") }
      }
      focusVisibleStyle={{
        outlineWidth: 2,
        outlineColor: paletteToken("accent"),
        outlineOffset: 1,
      }}
      onPress={() => railSelected.set(props.agent().id)}
    >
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
            fontSize: 13,
            fontWeight: active() ? "600" : "400",
            color: active() ? paletteToken("accent_fg") : paletteToken("fg"),
          }}
        >
          {props.agent().displayName}
        </Text>
        <Text
          style={{
            fontSize: 11,
            fontWeight: active() ? "600" : "400",
            fontVariant: "tabular-nums",
            color: active() ? paletteToken("accent_fg") : paletteToken("fg_faint"),
          }}
        >
          {String(railCounts()[props.agent().id] ?? 0)}
        </Text>
      </View>
    </View>
  );
}
