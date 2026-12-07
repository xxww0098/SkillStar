import { Text, View, computed, type JSX } from "nsh";
import { AgentIcon } from "../../chrome/agentRail";
import { Icon } from "../../chrome/icons";
import { pressTransition } from "../../chrome/motion";
import { Tip } from "../../chrome/tooltip";
import { paletteToken } from "../../services/themeMode";
import { ms } from "./mcpStrings";
import type { McpState } from "./state";
import type { DiscoveredTool, McpAgentTarget, McpTransport } from "./types";

export const TOOL_ROW_H = 32;
/**
 * Two-column tile width inside `<Sheet>` (`352` outer - `24` Sheet pad - `2` Sheet border
 * - `24` Scroll pad - `24` Card pad - `2` Card border = `276px`; `(276 - 6) / 2 = 135`).
 */
const AGENT_TILE_W = 135;

const ROW_CENTER = { display: "flex", flexDirection: "row", alignItems: "center" } as const;
const CENTER = { display: "flex", alignItems: "center", justifyContent: "center" } as const;

export function KeyChip(props: { label: string }): JSX.Element {
  return (
    <View
      style={{
        ...CENTER,
        height: 22,
        paddingHorizontal: 7,
        borderRadius: 6,
        borderWidth: 1,
        borderColor: paletteToken("border_soft"),
        backgroundColor: paletteToken("well"),
      }}
    >
      <Text
        style={{
          fontSize: 10,
          fontFamily: "monospace",
          fontVariant: ["tabular-nums"],
          color: paletteToken("fg_muted"),
          numberOfLines: 1,
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}

export function TinyLink(props: {
  testID: string;
  label: string;
  onPress: () => void;
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      role="button"
      style={{ ...CENTER, height: 22, paddingHorizontal: 6, borderRadius: 6, cursor: "pointer" }}
      hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
      onPress={props.onPress}
    >
      <Text style={{ fontSize: 10, fontWeight: "500", color: paletteToken("fg_muted") }}>
        {props.label}
      </Text>
    </View>
  );
}

export function AgentTile(props: {
  state: McpState;
  agent: () => McpAgentTarget;
  transport: () => McpTransport;
  enabledSet: () => ReadonlySet<string>;
}): JSX.Element {
  const on = computed(() => props.enabledSet().has(props.agent().id));
  const hasConflict = computed(() => {
    const tr = props.transport();
    const a = props.agent();
    return (tr === "sse" && (a.noRemote || a.noSse)) || (tr === "http" && a.noRemote);
  });
  const label = () =>
    props.agent().installed
      ? props.agent().name
      : `${props.agent().name} · ${ms().agentAbsentTag}`;
  const tipText = computed<string>(() => {
    const a = props.agent();
    if (hasConflict()) {
      return a.notes ? `${ms().detailAgentConflict} · ${a.notes}` : ms().detailAgentConflict;
    }
    if (!a.installed) {
      return a.notes
        ? `${a.name} · ${ms().agentAbsentTag} · ${a.notes}`
        : `${a.name} · ${ms().agentAbsentTag}`;
    }
    return a.notes ? `${a.name} · ${a.notes}` : a.name;
  });

  return (
    <View
      testID={`mcp-drawer-agent-${props.agent().id}`}
      role="checkbox"
      accessibilityLabel={label()}
      accessibilityState={{ checked: on() }}
      tooltip={<Tip text={tipText()} />}
      style={{
        ...ROW_CENTER,
        width: AGENT_TILE_W,
        height: 34,
        paddingHorizontal: 8,
        gap: 6,
        borderRadius: 8,
        borderWidth: 1,
        borderColor: on() ? paletteToken("accent_soft_edge") : paletteToken("border_soft"),
        backgroundColor: on() ? paletteToken("accent_soft") : paletteToken("well"),
        cursor: "pointer",
        flexShrink: 0,
      }}
      hoverStyle={{
        backgroundColor: on() ? paletteToken("accent_soft") : paletteToken("panel_hover"),
        borderColor: on() ? paletteToken("accent") : paletteToken("edge"),
      }}
      onPress={() => {
        const s = props.state.selectedServer();
        if (s) void props.state.toggleAgent(s.name, props.agent().id, !on());
      }}
    >
      <AgentIcon id={props.agent().id} size={15} grayscale={!on()} opacity={on() ? 1 : 0.42} />
      <Text
        style={{
          fontSize: 10,
          fontWeight: on() ? "600" : "400",
          color: on() ? paletteToken("fg") : paletteToken("fg_muted"),
          flexShrink: 1,
          minWidth: 0,
          numberOfLines: 2,
          textOverflow: "ellipsis",
        }}
      >
        {props.agent().name}
      </Text>
      <View style={{ flex: 1, minWidth: 0 }} />
      <If when={hasConflict()}>
        <View
          style={{
            width: 6,
            height: 6,
            borderRadius: 3,
            backgroundColor: paletteToken("warn"),
            flexShrink: 0,
          }}
        />
      </If>
      <If when={on()}>
        <Icon name="check" size={12} color={paletteToken("accent_fg")} />
      </If>
    </View>
  );
}

export function ToolDisableRow(props: {
  state: McpState;
  tool: () => DiscoveredTool;
  disabledSet: () => ReadonlySet<string>;
}): JSX.Element {
  const enabled = computed(() => !props.disabledSet().has(props.tool().name));
  return (
    <View
      testID={`mcp-tool-row-${props.tool().name}`}
      role="checkbox"
      accessibilityLabel={props.tool().name}
      accessibilityState={{ checked: enabled() }}
      tooltip={
        props.tool().description
          ? <Tip text={`${props.tool().name}: ${props.tool().description}`} />
          : undefined
      }
      style={{
        ...ROW_CENTER,
        gap: 6,
        height: TOOL_ROW_H,
        paddingHorizontal: 6,
        borderRadius: 6,
        cursor: "pointer",
      }}
      hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
      onPress={() => {
        const s = props.state.selectedServer();
        if (s) void props.state.toggleDisabledTool(s, props.tool().name);
      }}
    >
      <Icon
        name={enabled() ? "squareCheck" : "square"}
        size={13}
        color={enabled() ? paletteToken("accent") : paletteToken("fg_faint")}
      />
      <Text
        style={{
          fontSize: 10,
          fontFamily: "monospace",
          fontWeight: "600",
          color: enabled() ? paletteToken("fg") : paletteToken("fg_faint"),
          flexShrink: 0,
          numberOfLines: 1,
        }}
      >
        {props.tool().name}
      </Text>
      <Text
        style={{
          fontSize: 10,
          color: paletteToken("fg_muted"),
          flexShrink: 1,
          minWidth: 0,
          numberOfLines: 1,
          textOverflow: "ellipsis",
        }}
      >
        {props.tool().description}
      </Text>
    </View>
  );
}

export function FooterButton(props: {
  testID: string;
  label: string;
  icon: "pencil" | "trash";
  danger?: boolean;
  onPress: () => void;
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      role="button"
      style={{
        ...ROW_CENTER,
        justifyContent: "center",
        flex: 1,
        height: 32,
        borderRadius: 8,
        borderWidth: 1,
        borderColor: props.danger ? paletteToken("danger_border") : paletteToken("border"),
        backgroundColor: props.danger ? paletteToken("danger_bg") : paletteToken("card"),
        gap: 6,
        cursor: "pointer",
        ...(props.danger ? pressTransition() : {}),
      }}
      hoverStyle={{
        backgroundColor: props.danger ? paletteToken("danger_hover") : paletteToken("card_hover"),
        borderColor: props.danger ? paletteToken("danger") : paletteToken("edge"),
      }}
      activeStyle={props.danger ? { opacity: 0.88 } : undefined}
      onPress={props.onPress}
    >
      <Icon
        name={props.icon}
        size={13}
        color={props.danger ? paletteToken("danger_fg") : paletteToken("fg")}
      />
      <Text
        style={{
          fontSize: 11,
          fontWeight: props.danger ? "600" : "500",
          color: props.danger ? paletteToken("danger_fg") : paletteToken("fg"),
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}
