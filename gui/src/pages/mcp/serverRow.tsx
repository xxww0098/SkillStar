import { Text, View, computed, type JSX } from "nsh";
import { AgentIcon } from "../../chrome/agentRail";
import { Icon } from "../../chrome/icons";
import { glassHover, glassSurface } from "../../chrome/liquidGlass";
import { pressScaleStyle } from "../../chrome/motion";
import { SlideSwitch } from "../../chrome/slideSwitch";
import { Tip } from "../../chrome/tooltip";
import { PAGE_PAD } from "../../layout";
import { paletteToken } from "../../services/themeMode";
import { ms } from "./mcpStrings";
import type { McpState } from "./state";
import type { McpAgentTarget, McpServerRecord } from "./types";

/** Maximum inline agent toggle buttons shown on a server row. */
const QUICK_SLOTS = 4;

/**
 * One managed server row (68px detached 14px-radius card).
 * Shows identity + semantic badges on the left, and one-click inline agent
 * toggles + master power switch on the right.
 */
export function McpServerRow(props: {
  state: McpState;
  server: () => McpServerRecord;
  isFirst: () => boolean;
  isLast: () => boolean;
}): JSX.Element {
  const name = () => props.server().name;
  const selected = computed(() => props.state.selectedName() === name());
  const checked = computed(() => props.state.selectedSet().has(name()));
  const probeRes = computed(() => props.state.probeResults()[name()]);
  const isProbing = computed(() => props.state.isProbing(name()));
  const enabledSet = computed(() => new Set(props.server().agents));

  const endpoint = computed(() => {
    const cur = props.server();
    return cur.transport === "stdio"
      ? `${cur.command} ${cur.args.join(" ")}`.trim()
      : cur.url;
  });

  const allQuickCandidates = computed<McpAgentTarget[]>(() => {
    const quick = props.state.quickAgents();
    const byId = props.state.agentById();
    const seen = new Set(quick.map((a) => a.id));
    const extras: McpAgentTarget[] = [];
    for (const id of props.server().agents) {
      if (seen.has(id)) continue;
      const target = byId.get(id);
      if (target) {
        seen.add(id);
        extras.push(target);
      }
    }
    const merged = [...quick, ...extras];
    if (merged.length <= QUICK_SLOTS) return merged;
    const enabled = enabledSet();
    return [
      ...merged.filter((a) => enabled.has(a.id)),
      ...merged.filter((a) => !enabled.has(a.id)),
    ];
  });

  const visibleSlots = computed<McpAgentTarget[]>(() =>
    allQuickCandidates().slice(0, QUICK_SLOTS),
  );
  const overflowCount = computed(() =>
    Math.max(0, allQuickCandidates().length - visibleSlots().length),
  );

  const statusLabel = () => {
    if (isProbing()) return ms().probingShort;
    const res = probeRes();
    if (!res) return "";
    if (!res.ok) return ms().probeFailedLabel;
    return `${res.tools.length} ${ms().toolsUnit}`;
  };

  return (
    <View
      testID={`mcp-card-${name()}`}
      role="button"
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 12,
        height: 68,
        marginHorizontal: PAGE_PAD,
        marginBottom: props.isLast() ? 0 : 10,
        paddingHorizontal: 14,
        borderRadius: 14,
        borderWidth: 1,
        ...glassSurface(selected() ? "cardSelected" : "card"),
        overflow: "hidden",
        cursor: "pointer",
      }}
      hoverStyle={glassHover(selected() ? "cardSelected" : "card")}
      onPress={() => {
        if (props.state.selectionMode()) {
          props.state.toggleSelectServer(name());
        } else {
          props.state.selectServer(name());
        }
      }}
    >
      <If when={props.state.selectionMode()}>
        <View
          testID={`mcp-row-check-${name()}`}
          role="checkbox"
          accessibilityState={{ checked: checked() }}
          accessibilityLabel={name()}
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            width: 18,
            height: 18,
            flexShrink: 0,
            cursor: "pointer",
          }}
        >
          <Icon
            name={checked() ? "squareCheck" : "square"}
            size={16}
            color={checked() ? paletteToken("accent") : paletteToken("fg_muted")}
          />
        </View>
      </If>

      <View
        style={{
          width: 36,
          height: 36,
          borderRadius: 10,
          borderWidth: 1,
          borderColor:
            props.server().transport === "stdio"
              ? paletteToken("border_soft")
              : paletteToken("accent_soft_edge"),
          backgroundColor:
            props.server().transport === "stdio" ? paletteToken("well") : paletteToken("accent_soft"),
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          flexShrink: 0,
          opacity: props.server().paused ? 0.5 : 1,
        }}
      >
        <Icon
          name={props.server().transport === "stdio" ? "terminal" : "globe"}
          size={15}
          color={
            props.server().transport === "stdio" ? paletteToken("fg_muted") : paletteToken("accent_fg")
          }
        />
      </View>

      <View style={{ display: "flex", flexDirection: "column", flex: 1, minWidth: 0, gap: 3 }}>
        <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 6, minWidth: 0 }}>
          <Text
            style={{
              fontSize: 13,
              fontWeight: "600",
              fontFamily: "monospace",
              color: props.server().paused ? paletteToken("fg_muted") : paletteToken("fg"),
              numberOfLines: 1,
              textOverflow: "ellipsis",
              flexShrink: 1,
              minWidth: 0,
            }}
          >
            {name()}
          </Text>

          <If when={props.server().route}>
            <View
              testID={`mcp-route-badge-${name()}`}
              tooltip={<Tip text={ms().callsRouteBadgeTip} />}
              style={{
                display: "flex",
                flexDirection: "row",
                alignItems: "center",
                gap: 4,
                height: 20,
                paddingHorizontal: 6,
                borderRadius: 6,
                borderWidth: 1,
                borderColor: paletteToken("accent_soft_edge"),
                backgroundColor: paletteToken("accent_soft"),
                flexShrink: 0,
              }}
            >
              <Icon name="server" size={10} color={paletteToken("accent_fg")} />
              <Text style={{ fontSize: 10, fontWeight: "600", color: paletteToken("accent_fg") }}>
                {ms().callsRouteBadge}
              </Text>
            </View>
          </If>

          <If when={isProbing() || probeRes() !== undefined}>
            <StatusChip
              name={name()}
              label={statusLabel()}
              probing={isProbing()}
              ok={probeRes()?.ok === true}
              onPress={() => props.state.selectServer(name())}
            />
          </If>

          <If when={props.server().paused === true}>
            <View
              style={{
                paddingHorizontal: 6,
                height: 20,
                borderRadius: 6,
                borderWidth: 1,
                borderColor: paletteToken("warn_border"),
                backgroundColor: paletteToken("warn_bg"),
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                flexShrink: 0,
              }}
            >
              <Text style={{ fontSize: 10, fontWeight: "500", color: paletteToken("warn") }}>
                {ms().pausedLabel}
              </Text>
            </View>
          </If>
        </View>

        <Text
          style={{
            fontSize: 11,
            fontFamily: "monospace",
            color: paletteToken("fg_muted"),
            numberOfLines: 1,
            textOverflow: "ellipsis",
          }}
        >
          {endpoint()}
        </Text>
      </View>

      <RowAgentToggles
        state={props.state}
        serverName={name}
        slots={visibleSlots}
        enabledSet={enabledSet}
        overflow={overflowCount}
      />

      <SlideSwitch
        testID={`mcp-pause-${name()}`}
        checked={!props.server().paused}
        accessibilityLabel={name()}
        onChange={(checked) => void props.state.togglePaused(name(), !checked)}
      />
    </View>
  );
}

/** Probe verdict pill shown inline once probed or while probing. */
function StatusChip(props: {
  name: string;
  label: string;
  probing: boolean;
  ok: boolean;
  onPress: () => void;
}): JSX.Element {
  const dotColor = () => {
    if (props.probing) return paletteToken("warn");
    return props.ok ? paletteToken("ok") : paletteToken("danger");
  };
  const pillBg = () => {
    if (props.probing) return paletteToken("warn_bg");
    return props.ok ? paletteToken("ok_bg") : paletteToken("danger_bg");
  };
  const pillBorder = () => {
    if (props.probing) return paletteToken("warn_border");
    return props.ok ? paletteToken("ok_border") : paletteToken("danger_border");
  };
  const textColor = () => {
    if (props.probing) return paletteToken("warn");
    return props.ok ? paletteToken("ok") : paletteToken("danger_fg");
  };

  return (
    <View
      testID={`mcp-status-${props.name}`}
      role="button"
      accessibilityLabel={props.label}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 5,
        height: 20,
        paddingHorizontal: 7,
        borderRadius: 6,
        borderWidth: 1,
        borderColor: pillBorder(),
        backgroundColor: pillBg(),
        cursor: "pointer",
        flexShrink: 0,
      }}
      hoverStyle={{ opacity: 0.85 }}
      onPress={props.onPress}
    >
      <View
        style={{
          width: 6,
          height: 6,
          borderRadius: 3,
          backgroundColor: dotColor(),
          flexShrink: 0,
        }}
      />
      <Text
        style={{
          fontSize: 10,
          fontWeight: "500",
          fontVariant: ["tabular-nums"],
          color: textColor(),
          numberOfLines: 1,
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}

/**
 * Interactive one-click agent sync toggles right on the row (up to 4 slots + "+N").
 * Active agents use warm accent highlight; inactive agents stay muted until clicked.
 */
function RowAgentToggles(props: {
  state: McpState;
  serverName: () => string;
  slots: () => McpAgentTarget[];
  enabledSet: () => ReadonlySet<string>;
  overflow: () => number;
}): JSX.Element {
  return (
    <If
      when={props.slots().length > 0}
      else={
        <Text
          style={{
            fontSize: 10,
            color: paletteToken("fg_faint"),
            paddingHorizontal: 6,
            flexShrink: 0,
          }}
        >
          {ms().rowAgentsNone}
        </Text>
      }
    >
      <View
        testID={`mcp-row-agents-${props.serverName()}`}
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 4,
          flexShrink: 0,
        }}
      >
        <Each of={props.slots()} key={(a: McpAgentTarget) => a.id}>
          {(agent: () => McpAgentTarget) => (
            <RowAgentSlot
              state={props.state}
              serverName={props.serverName}
              agent={agent}
              enabled={() => props.enabledSet().has(agent().id)}
            />
          )}
        </Each>
        <If when={props.overflow() > 0}>
          <View
            role="button"
            style={{
              height: 24,
              paddingHorizontal: 6,
              borderRadius: 6,
              borderWidth: 1,
              borderColor: paletteToken("border_soft"),
              backgroundColor: paletteToken("well"),
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              cursor: "pointer",
              flexShrink: 0,
            }}
            hoverStyle={{ backgroundColor: paletteToken("panel_hover"), borderColor: paletteToken("edge") }}
            onPress={() => props.state.selectServer(props.serverName())}
          >
            <Text
              style={{
                fontSize: 10,
                fontWeight: "600",
                fontFamily: "monospace",
                fontVariant: ["tabular-nums"],
                color: paletteToken("fg_muted"),
              }}
            >
              {`+${props.overflow()}`}
            </Text>
          </View>
        </If>
      </View>
    </If>
  );
}

function RowAgentSlot(props: {
  state: McpState;
  serverName: () => string;
  agent: () => McpAgentTarget;
  enabled: () => boolean;
}): JSX.Element {
  return (
    <View
      testID={`mcp-row-agent-${props.serverName()}-${props.agent().id}`}
      role="checkbox"
      accessibilityLabel={ms().rowAgentToggleTip.replace("{name}", props.agent().name)}
      accessibilityState={{ checked: props.enabled() }}
      tooltip={<Tip text={ms().rowAgentToggleTip.replace("{name}", props.agent().name)} />}
      style={{
        width: 28,
        height: 28,
        borderRadius: 8,
        borderWidth: 1,
        borderColor: props.enabled() ? paletteToken("accent_soft_edge") : "transparent",
        backgroundColor: props.enabled() ? paletteToken("accent_soft") : "transparent",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        cursor: "pointer",
        flexShrink: 0,
      }}
      hoverStyle={
        props.enabled()
          ? { borderColor: paletteToken("accent") }
          : {
              backgroundColor: paletteToken("panel_hover"),
              borderColor: paletteToken("border_soft"),
            }
      }
      activeStyle={pressScaleStyle(0.92)}
      onPress={() =>
        void props.state.toggleAgent(props.serverName(), props.agent().id, !props.enabled())
      }
    >
      <AgentIcon
        id={props.agent().id}
        size={16}
        grayscale={!props.enabled()}
        opacity={props.enabled() ? 1 : 0.42}
        testID={`mcp-row-agent-icon-${props.serverName()}-${props.agent().id}`}
      />
    </View>
  );
}
