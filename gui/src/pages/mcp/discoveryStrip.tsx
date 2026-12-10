import { List, Text, View, computed, type JSX } from "nsh";
import { AgentIcon } from "../../chrome/agentRail";
import { RotatingChevron } from "../../chrome/feedback";
import { Icon } from "../../chrome/icons";
import { glassHover, glassSurface } from "../../chrome/liquidGlass";
import { Tip } from "../../chrome/tooltip";
import { PAGE_PAD } from "../../layout";
import { paletteToken } from "../../services/themeMode";
import { ms } from "./mcpStrings";
import type { McpState } from "./state";
import type { FoundServer } from "./types";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
/** Agent names the collapsed strip names before it falls back to "and N more". */
const NAMED_AGENTS = 2;
/** Height budget of the expanded list: up to 3 rows + padding, capped at 120px. */
const FOUND_VIEWPORT_H = 120;

/**
 * Unmanaged entries discovered in existing agent configs. Offers one-click
 * "Import All" when multiple entries exist, or per-row Import / Remove.
 */
export function McpDiscoveryStrip(props: { state: McpState }): JSX.Element {
  const items = () => props.state.filteredFound();
  const agentsNamed = computed<string[]>(() => {
    const seen = new Set<string>();
    const names: string[] = [];
    for (const f of items()) {
      if (!seen.has(f.agentName)) {
        seen.add(f.agentName);
        names.push(f.agentName);
      }
    }
    return names;
  });

  const headerSuffix = () => {
    if (items().length === 0) return ms().foundEmptyHint;
    const names = agentsNamed();
    if (names.length === 0) return ms().discoveryLosslessHint;
    const listed = `${ms().foundAgentsPrefix} ${names.slice(0, NAMED_AGENTS).join(" · ")}${
      names.length > NAMED_AGENTS ? `${ms().foundMoreAgents}${names.length - NAMED_AGENTS}` : ""
    }`;
    return `${listed} · ${ms().discoveryLosslessHint}`;
  };

  return (
    <View
      testID="mcp-found-banner"
      style={{
        marginHorizontal: PAGE_PAD,
        borderRadius: 14,
        borderWidth: 1,
        ...glassSurface("card"),
        borderColor: paletteToken("accent_soft_edge"),
        overflow: "hidden",
      }}
    >
      <View
        tooltip={<Tip text={ms().unmanagedSubtitle} />}
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
          height: 40,
          paddingLeft: 12,
          paddingRight: 10,
        }}
      >
        <Icon name="scan" size={14} color={paletteToken("accent")} />
        <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("fg"), flexShrink: 0 }}>
          {ms().foundLabel}
        </Text>
        <View
          style={{
            height: 20,
            minWidth: 20,
            paddingHorizontal: 6,
            borderRadius: 6,
            backgroundColor: paletteToken("accent_soft"),
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            flexShrink: 0,
          }}
        >
          <Text
            style={{
              fontSize: 10,
              fontWeight: "600",
              fontFamily: "monospace",
              fontVariant: ["tabular-nums"],
              color: paletteToken("accent_fg"),
            }}
          >
            {`${items().length}`}
          </Text>
        </View>
        <Text
          style={{
            flex: 1,
            minWidth: 0,
            fontSize: 10,
            color: paletteToken("fg_muted"),
            numberOfLines: 1,
            textOverflow: "ellipsis",
          }}
        >
          {headerSuffix()}
        </Text>

        <If when={items().length > 1}>
          <SmallAction
            testID="mcp-adopt-all"
            label={ms().adoptAllBtn}
            primary
            disabled={props.state.busy()}
            onPress={() => void props.state.importAllFound()}
          />
        </If>

        <View
          testID="mcp-found-toggle"
          role="button"
          accessibilityState={{ expanded: props.state.foundOpen() }}
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 4,
            height: 26,
            paddingHorizontal: 8,
            borderRadius: 7,
            borderWidth: 1,
            ...glassSurface("well"),
            cursor: "pointer",
            flexShrink: 0,
          }}
          hoverStyle={glassHover("well")}
          onPress={() => props.state.setFoundOpen(!props.state.foundOpen())}
        >
          <Text style={{ fontSize: 10, fontWeight: "500", color: paletteToken("fg") }}>
            {props.state.foundOpen() ? ms().foundCollapse : ms().foundExpand}
          </Text>
          <RotatingChevron
            open={props.state.foundOpen()}
            base="down"
            size={11}
            color={paletteToken("fg_muted")}
          />
        </View>
      </View>

      <If when={props.state.foundOpen()}>
        <If
          when={items().length > 0}
          else={
            <View
              style={{
                borderTopWidth: 1,
                borderTopColor: paletteToken("border_soft"),
                paddingHorizontal: 12,
                paddingVertical: 8,
              }}
            >
              <Text style={{ fontSize: 10, color: paletteToken("fg_muted") }}>
                {ms().foundEmptyHint}
              </Text>
            </View>
          }
        >
          <View
            style={{
              height: Math.min(items().length * 36 + 8, FOUND_VIEWPORT_H),
              maxHeight: FOUND_VIEWPORT_H,
              borderTopWidth: 1,
              borderTopColor: paletteToken("border_soft"),
            }}
          >
            <List
              each={items()}
              keyExtractor={(f: FoundServer) => `${f.agentId}::${f.server.name}`}
              estimatedItemSize={36}
              smoothWheel
              wheelLineHeight={WHEEL_LINE_HEIGHT}
              scrollEventThrottle={32}
              style={{ width: "100%", height: "100%" }}
              contentStyle={{ padding: 4 }}
            >
              {(f: () => FoundServer) => <FoundRow state={props.state} found={f} />}
            </List>
          </View>
        </If>
      </If>
    </View>
  );
}

function FoundRow(props: { state: McpState; found: () => FoundServer }): JSX.Element {
  return (
    <View
      testID={`mcp-found-${props.found().agentId}-${props.found().server.name}`}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 8,
        height: 36,
        paddingLeft: 8,
        paddingRight: 4,
        borderRadius: 8,
      }}
      hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
    >
      <AgentIcon id={props.found().agentId} size={15} />
      <Text
        style={{
          fontSize: 12,
          fontWeight: "600",
          fontFamily: "monospace",
          color: paletteToken("fg"),
          flexShrink: 1,
          minWidth: 0,
          numberOfLines: 1,
          textOverflow: "ellipsis",
        }}
      >
        {props.found().server.name}
      </Text>
      <Text
        style={{
          fontSize: 10,
          color: paletteToken("fg_muted"),
          flexShrink: 0,
          numberOfLines: 1,
        }}
      >
        {`${props.found().agentName} · ${props.found().server.transport.toUpperCase()}`}
      </Text>
      <View style={{ flex: 1, minWidth: 0 }} />
      <SmallAction
        testID={`mcp-adopt-${props.found().agentId}-${props.found().server.name}`}
        label={ms().adoptBtn}
        primary
        onPress={() =>
          void props.state.importFound(props.found().agentId, props.found().server.name)
        }
      />
      <SmallAction
        testID={`mcp-drop-found-${props.found().agentId}-${props.found().server.name}`}
        label={ms().dropFoundBtn}
        onPress={() =>
          void props.state.removeFound(props.found().agentId, props.found().server.name)
        }
      />
    </View>
  );
}

function SmallAction(props: {
  testID: string;
  label: string;
  primary?: boolean;
  disabled?: boolean;
  onPress: () => void;
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      role="button"
      accessibilityState={{ disabled: props.disabled === true }}
      style={{
        height: 26,
        paddingHorizontal: 10,
        borderRadius: 7,
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        flexShrink: 0,
        opacity: props.disabled ? 0.5 : 1,
        cursor: props.disabled ? "default" : "pointer",
        borderWidth: 1,
        borderColor: props.primary ? paletteToken("accent") : paletteToken("border"),
        backgroundColor: props.primary ? paletteToken("accent") : "transparent",
      }}
      hoverStyle={
        props.disabled
          ? undefined
          : {
              backgroundColor: props.primary
                ? paletteToken("accent_hover")
                : paletteToken("panel_hover"),
              borderColor: props.primary ? paletteToken("accent_hover") : paletteToken("edge"),
            }
      }
      onPress={() => {
        if (!props.disabled) props.onPress();
      }}
    >
      <Text
        style={{
          fontSize: 10,
          fontWeight: props.primary ? "600" : "500",
          color: props.primary ? paletteToken("on_accent") : paletteToken("fg_muted"),
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}
