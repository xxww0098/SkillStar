import { Clipboard, List, Scroll, Text, View, computed, effect, signal, type JSX } from "nsh";
import { Input } from "nsh/base";
import { Alert } from "../../chrome/alerts";
import { openConfirm } from "../../chrome/dialog";
import { IconSpin } from "../../chrome/feedback";
import { Icon } from "../../chrome/icons";
import { glassHover, glassSurface } from "../../chrome/liquidGlass";
import { DETAIL_BAR_CLOSE, DETAIL_BAR_TILE, detailBarStyle } from "../../chrome/toolbar";
import { SlideSwitch } from "../../chrome/slideSwitch";
import { Tip } from "../../chrome/tooltip";
import { paletteToken } from "../../services/themeMode";
import { t } from "../../services/translation";
import { toast } from "../../shell/events";
import {
  AgentTile,
  FooterButton,
  KeyChip,
  TOOL_ROW_H,
  TinyLink,
  ToolDisableRow,
} from "./detailDrawerParts";
import { ms } from "./mcpStrings";
import type { McpState } from "./state";
import type { DiscoveredTool, McpAgentTarget } from "./types";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
const EMPTY_SET: ReadonlySet<string> = new Set();

/** Tool rows viewport cap inside the Tools & Health card. */
const TOOL_VIEWPORT_H = 166;

const ROW_CENTER = { display: "flex", flexDirection: "row", alignItems: "center" } as const;
const COL = { display: "flex", flexDirection: "column" } as const;
const CENTER = { display: "flex", alignItems: "center", justifyContent: "center" } as const;

const cardSectionStyle = () => ({
  ...COL,
  gap: 10,
  padding: 12,
  borderRadius: 12,
  borderWidth: 1,
  ...glassSurface("well"),
});

/**
 * Detail drawer rendered inside `<Sheet>` (`DETAIL_COLUMN_W = 352`).
 * Ordered by daily frequency: Synced Agents → Test & Tools → Connection & Routing.
 */
export function McpDetailDrawer(props: { state: McpState }): JSX.Element {
  const srv = () => props.state.selectedServer();
  const copied = signal(false);
  let copyResetTimer: ReturnType<typeof setTimeout> | null = null;

  effect(() => {
    void props.state.selectedName();
    copied.set(false);
    if (copyResetTimer !== null) {
      clearTimeout(copyResetTimer);
      copyResetTimer = null;
    }
    return () => {
      if (copyResetTimer !== null) {
        clearTimeout(copyResetTimer);
        copyResetTimer = null;
      }
    };
  });

  const checkRes = computed(() => {
    const s = srv();
    return s ? props.state.probeResults()[s.name] : undefined;
  });
  const isProbing = computed(() => {
    const s = srv();
    return Boolean(s && props.state.isProbing(s.name));
  });
  const endpoint = computed(() => {
    const s = srv();
    if (!s) return "";
    return s.transport === "stdio" ? `${s.command} ${s.args.join(" ")}`.trim() : s.url;
  });
  const keyChips = computed<string[]>(() => {
    const s = srv();
    if (!s) return [];
    return s.transport === "stdio" ? Object.keys(s.env ?? {}) : Object.keys(s.headers ?? {});
  });
  const tools = computed<DiscoveredTool[]>(() => checkRes()?.tools ?? []);
  const enabledAgentSet = computed<ReadonlySet<string>>(() => {
    const s = srv();
    return s && s.agents.length > 0 ? new Set(s.agents) : EMPTY_SET;
  });
  const disabledToolSet = computed<ReadonlySet<string>>(() => {
    const s = srv();
    return s && s.disabledTools.length > 0 ? new Set(s.disabledTools) : EMPTY_SET;
  });
  const routeOn = computed(() => srv()?.route === true && srv()?.transport !== "sse");
  const routeLocked = computed(() => srv()?.transport === "sse");
  const routerOff = computed(() => props.state.routerStatus()?.enabled === false);
  const unsupportedToolsAgents = computed<string[]>(() => {
    const s = srv();
    if (!s || s.agents.length === 0) return [];
    const byId = props.state.agentById();
    return s.agents
      .map((id) => byId.get(id))
      .filter((a): a is McpAgentTarget => Boolean(a && !a.supportsToolsOff))
      .map((a) => a.name);
  });

  const headerSubtitle = () => {
    const tr = (srv()?.transport ?? "stdio").toUpperCase();
    const count = srv()?.agents.length ?? 0;
    const syncText =
      count > 0 ? ms().detailSyncSummary.replace("{n}", String(count)) : ms().rowAgentsNone;
    return `${tr} · ${syncText}`;
  };

  return (
    <View testID="mcp-detail-drawer" style={{ ...COL, flex: 1, minHeight: 0 }}>
      {/* Sticky Header */}
      <View style={detailBarStyle()}>
        <View
          style={{
            ...CENTER,
            width: DETAIL_BAR_TILE,
            height: DETAIL_BAR_TILE,
            borderRadius: 8,
            borderWidth: 1,
            borderColor:
              srv()?.transport === "stdio"
                ? paletteToken("border_soft")
                : paletteToken("accent_soft_edge"),
            backgroundColor:
              srv()?.transport === "stdio" ? paletteToken("well") : paletteToken("accent_soft"),
            flexShrink: 0,
          }}
        >
          <Icon
            name={srv()?.transport === "stdio" ? "terminal" : "globe"}
            size={14}
            color={srv()?.transport === "stdio" ? paletteToken("fg_muted") : paletteToken("accent_fg")}
          />
        </View>
        <View style={{ ...COL, flex: 1, minWidth: 0, gap: 2 }}>
          <Text
            style={{
              fontSize: 14,
              fontWeight: "600",
              fontFamily: "monospace",
              color: paletteToken("fg"),
              numberOfLines: 1,
              textOverflow: "ellipsis",
            }}
          >
            {srv()?.name ?? ""}
          </Text>
          <Text
            style={{
              fontSize: 10,
              fontVariant: ["tabular-nums"],
              color: paletteToken("fg_muted"),
              numberOfLines: 1,
            }}
          >
            {headerSubtitle()}
          </Text>
        </View>
        <SlideSwitch
          testID="mcp-detail-pause-toggle"
          checked={srv()?.paused !== true}
          accessibilityLabel={ms().activeLabel}
          onChange={(checked) => {
            const s = srv();
            if (s) void props.state.togglePaused(s.name, !checked);
          }}
        />
        <View
          testID="mcp-detail-close"
          role="button"
          accessibilityLabel={t("common.close")}
          tooltip={<Tip text={t("common.close")} />}
          style={{
            ...CENTER,
            width: DETAIL_BAR_CLOSE,
            height: DETAIL_BAR_CLOSE,
            borderRadius: 7,
            cursor: "pointer",
            flexShrink: 0,
          }}
          hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
          onPress={() => props.state.selectServer(null)}
        >
          <Icon name="x" size={14} color={paletteToken("fg_muted")} />
        </View>
      </View>

      {/* Single Scroll Body */}
      <Scroll
        smoothWheel
        wheelLineHeight={WHEEL_LINE_HEIGHT}
        style={{ flex: 1, minHeight: 0, width: "100%" }}
        contentStyle={{ ...COL, padding: 12, gap: 12 }}
      >
        <If when={srv()?.paused === true}>
          <Alert tone="warning" message={ms().detailPausedNotice} />
        </If>

        {/* 1. Synced Agents Card (most frequent action) */}
        <View style={cardSectionStyle()}>
          <View style={{ ...ROW_CENTER, gap: 6 }}>
            <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("fg") }}>
              {ms().agentBlockTitle}
            </Text>
            <View
              style={{
                ...CENTER,
                height: 20,
                paddingHorizontal: 6,
                borderRadius: 6,
                backgroundColor: paletteToken("well"),
                borderWidth: 1,
                borderColor: paletteToken("border_soft"),
              }}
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
                {String(srv()?.agents.length ?? 0)}
              </Text>
            </View>
            <View style={{ flex: 1, minWidth: 0 }} />
            <TinyLink
              testID="mcp-agent-all-on"
              label={ms().agentAllOn}
              onPress={() => void props.state.setAllAgents(props.state.filteredAgents(), true)}
            />
            <TinyLink
              testID="mcp-agent-all-off"
              label={ms().agentAllOff}
              onPress={() => void props.state.setAllAgents(props.state.filteredAgents(), false)}
            />
          </View>

          <If when={!props.state.installedOnlyAgents()}>
            <View
              style={{
                ...ROW_CENTER,
                gap: 6,
                height: 30,
                paddingHorizontal: 8,
                borderRadius: 8,
                borderWidth: 1,
                borderColor: paletteToken("border"),
                backgroundColor: paletteToken("well"),
              }}
            >
              <Icon name="search" size={12} color={paletteToken("fg_muted")} />
              <View style={{ flex: 1, minWidth: 0 }}>
                <Input
                  testID="mcp-agent-search"
                  value={props.state.agentQuery()}
                  placeholder={ms().agentSearch}
                  onChange={(e: { value: string }) => props.state.agentQuery.set(e.value)}
                  style={{
                    fontSize: 10,
                    color: paletteToken("fg"),
                    padding: 0,
                    backgroundColor: "transparent",
                    borderWidth: 0,
                  }}
                />
              </View>
            </View>
          </If>

          <If
            when={props.state.filteredAgents().length > 0}
            else={
              <Text style={{ fontSize: 10, color: paletteToken("fg_muted"), paddingVertical: 4 }}>
                {ms().agentNoMatch}
              </Text>
            }
          >
            <View style={{ display: "flex", flexDirection: "row", flexWrap: "wrap", gap: 6 }}>
              <Each of={props.state.filteredAgents()} key={(a: McpAgentTarget) => a.id}>
                {(agent: () => McpAgentTarget) => (
                  <AgentTile
                    state={props.state}
                    agent={agent}
                    transport={() => srv()?.transport ?? "stdio"}
                    enabledSet={enabledAgentSet}
                  />
                )}
              </Each>
            </View>
          </If>

          <View
            style={{
              paddingTop: 6,
              borderTopWidth: 1,
              borderTopColor: paletteToken("border_soft"),
              display: "flex",
              flexDirection: "row",
              justifyContent: "center",
            }}
          >
            <If
              when={props.state.installedOnlyAgents()}
              else={
                <View
                  testID="mcp-agent-scope-installed"
                  role="button"
                  style={{
                    ...ROW_CENTER,
                    gap: 4,
                    height: 24,
                    paddingHorizontal: 8,
                    borderRadius: 6,
                    cursor: "pointer",
                  }}
                  hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
                  onPress={() => {
                    props.state.agentQuery.set("");
                    props.state.installedOnlyAgents.set(true);
                  }}
                >
                  <Text style={{ fontSize: 10, fontWeight: "500", color: paletteToken("fg_muted") }}>
                    {ms().agentShowInstalled}
                  </Text>
                  <Icon name="chevronUp" size={12} color={paletteToken("fg_muted")} />
                </View>
              }
            >
              <View
                testID="mcp-agent-scope-all"
                role="button"
                style={{
                  ...ROW_CENTER,
                  gap: 4,
                  height: 24,
                  paddingHorizontal: 8,
                  borderRadius: 6,
                  cursor: "pointer",
                }}
                hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
                onPress={() => props.state.installedOnlyAgents.set(false)}
              >
                <Text style={{ fontSize: 10, fontWeight: "500", color: paletteToken("fg_muted") }}>
                  {ms().agentShowAll.replace("{n}", String(props.state.agents().length))}
                </Text>
                <Icon name="chevronDown" size={12} color={paletteToken("fg_muted")} />
              </View>
            </If>
          </View>
        </View>

        {/* 2. Test & Tools Card */}
        <View style={cardSectionStyle()}>
          <View style={{ ...ROW_CENTER, gap: 6 }}>
            <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("fg") }}>
              {ms().toolsSectionTitle}
            </Text>
            <If when={isProbing() || checkRes() !== undefined}>
              <View
                style={{
                  ...CENTER,
                  height: 20,
                  paddingHorizontal: 7,
                  borderRadius: 999,
                  borderWidth: 1,
                  borderColor:
                    checkRes()?.ok === true
                      ? paletteToken("ok_border")
                      : checkRes()?.ok === false
                        ? paletteToken("danger_border")
                        : paletteToken("warn_border"),
                  backgroundColor:
                    checkRes()?.ok === true
                      ? paletteToken("ok_bg")
                      : checkRes()?.ok === false
                        ? paletteToken("danger_bg")
                        : paletteToken("warn_bg"),
                  flexShrink: 0,
                }}
              >
                <Text
                  style={{
                    fontSize: 10,
                    fontWeight: "600",
                    fontVariant: ["tabular-nums"],
                    color:
                      checkRes()?.ok === true
                        ? paletteToken("ok")
                        : checkRes()?.ok === false
                          ? paletteToken("danger_fg")
                          : paletteToken("warn"),
                  }}
                >
                  {isProbing()
                    ? ms().probingShort
                    : checkRes()?.ok === true
                      ? `${checkRes()?.tools.length ?? 0} ${ms().toolsUnit} · ${checkRes()?.durationMs ?? 0}ms`
                      : ms().probeFailedLabel}
                </Text>
              </View>
            </If>
            <View style={{ flex: 1, minWidth: 0 }} />
            <View
              testID="mcp-btn-probe"
              role="button"
              accessibilityLabel={ms().btnProbe}
              style={{
                ...ROW_CENTER,
                height: 26,
                paddingHorizontal: 10,
                borderRadius: 7,
                borderWidth: 1,
                borderColor: paletteToken("border"),
                backgroundColor: paletteToken("well"),
                gap: 5,
                cursor: isProbing() ? "default" : "pointer",
                opacity: isProbing() ? 0.65 : 1,
                flexShrink: 0,
              }}
              hoverStyle={
                isProbing()
                  ? undefined
                  : { backgroundColor: paletteToken("panel_hover"), borderColor: paletteToken("edge") }
              }
              onPress={() => {
                const s = srv();
                if (s && !isProbing()) void props.state.runCheck(s.name);
              }}
            >
              <IconSpin
                name="refresh"
                size={12}
                color={paletteToken("fg_muted")}
                spin={isProbing()}
                resetKey={srv()?.name ?? ""}
              />
              <Text style={{ fontSize: 10, fontWeight: "500", color: paletteToken("fg") }}>
                {isProbing() ? ms().probing : ms().btnProbe}
              </Text>
            </View>
          </View>

          <If when={checkRes() === undefined && !isProbing()}>
            <Text style={{ fontSize: 11, lineHeight: 17, color: paletteToken("fg_muted") }}>
              {ms().detailUnprobedHint}
            </Text>
          </If>

          <If
            when={
              unsupportedToolsAgents().length > 0 &&
              ((srv()?.disabledTools.length ?? 0) > 0 || checkRes()?.ok === true)
            }
          >
            <View testID="mcp-detail-tools-unsupported">
              <Alert
                tone="warning"
                message={`${ms().detailToolsUnsupportedHint}${unsupportedToolsAgents().join(", ")}`}
              />
            </View>
          </If>

          <If when={checkRes() !== undefined && checkRes()?.ok === false}>
            <Alert tone="error" message={checkRes()?.error ?? ms().probeFailedLabel} />
          </If>

          <If when={checkRes()?.ok === true}>
            <View style={{ ...COL, gap: 6 }}>
              <If when={Boolean(checkRes()?.serverName)}>
                <Text
                  style={{
                    fontSize: 10,
                    fontFamily: "monospace",
                    fontVariant: ["tabular-nums"],
                    color: paletteToken("fg_muted"),
                  }}
                >
                  {`${checkRes()?.serverName || ""} ${checkRes()?.serverVersion || ""}`.trim()}
                </Text>
              </If>
              <If when={tools().length === 0}>
                <Text style={{ fontSize: 11, color: paletteToken("fg_muted") }}>
                  {ms().detailToolsEmpty}
                </Text>
              </If>
              <If when={tools().length > 0}>
                <View
                  style={{
                    height: Math.min(tools().length * TOOL_ROW_H + 6, TOOL_VIEWPORT_H),
                    borderRadius: 8,
                    borderWidth: 1,
                    borderColor: paletteToken("border_soft"),
                    backgroundColor: paletteToken("well"),
                  }}
                >
                  <List
                    each={tools()}
                    keyExtractor={(tool: DiscoveredTool) => tool.name}
                    estimatedItemSize={TOOL_ROW_H}
                    smoothWheel
                    wheelLineHeight={WHEEL_LINE_HEIGHT}
                    scrollEventThrottle={32}
                    style={{ width: "100%", height: "100%" }}
                    contentStyle={{ padding: 3 }}
                  >
                    {(tool: () => DiscoveredTool) => (
                      <ToolDisableRow state={props.state} tool={tool} disabledSet={disabledToolSet} />
                    )}
                  </List>
                </View>
              </If>
            </View>
          </If>
        </View>

        {/* 3. Connection & Routing Card */}
        <View style={cardSectionStyle()}>
          <View style={{ ...ROW_CENTER, gap: 6 }}>
            <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("fg") }}>
              {ms().detailConnectionTitle}
            </Text>
            <View style={{ flex: 1, minWidth: 0 }} />
            <View
              testID="mcp-detail-copy"
              role="button"
              accessibilityLabel={ms().copyCommand}
              tooltip={<Tip text={ms().copyCommand} />}
              style={{
                ...ROW_CENTER,
                height: 24,
                paddingHorizontal: 8,
                borderRadius: 6,
                borderWidth: 1,
                borderColor: copied() ? paletteToken("ok_border") : paletteToken("border"),
                backgroundColor: copied() ? paletteToken("ok_bg") : paletteToken("well"),
                gap: 4,
                cursor: "pointer",
              }}
              hoverStyle={{
                backgroundColor: copied() ? paletteToken("ok_bg") : paletteToken("panel_hover"),
                borderColor: copied() ? paletteToken("ok_border") : paletteToken("edge"),
              }}
              onPress={() => {
                const text = endpoint();
                if (text.length === 0) return;
                void Clipboard.writeText(text).then(() => {
                  copied.set(true);
                  if (copyResetTimer !== null) clearTimeout(copyResetTimer);
                  copyResetTimer = setTimeout(() => {
                    copyResetTimer = null;
                    copied.set(false);
                  }, 1600);
                  toast(ms().copiedToast, "success");
                });
              }}
            >
              <Icon
                name={copied() ? "check" : "copy"}
                size={11}
                color={copied() ? paletteToken("ok") : paletteToken("fg_muted")}
              />
              <Text
                style={{
                  fontSize: 10,
                  fontWeight: "500",
                  color: copied() ? paletteToken("ok") : paletteToken("fg_muted"),
                }}
              >
                {copied() ? ms().detailCopied : ms().detailCopyCode}
              </Text>
            </View>
          </View>

          <View
            style={{
              paddingHorizontal: 10,
              paddingVertical: 8,
              borderRadius: 8,
              borderWidth: 1,
              borderColor: paletteToken("border_soft"),
              backgroundColor: paletteToken("well"),
            }}
          >
            <Text
              style={{
                fontSize: 10,
                lineHeight: 16,
                fontFamily: "monospace",
                color: paletteToken("fg"),
                numberOfLines: 3,
                textOverflow: "ellipsis",
              }}
            >
              {endpoint()}
            </Text>
          </View>

          <If when={keyChips().length > 0 || (srv()?.startupTimeoutSec ?? 0) > 0}>
            <View style={{ ...ROW_CENTER, flexWrap: "wrap", gap: 5 }}>
              <If when={keyChips().length > 0}>
                <Text style={{ fontSize: 10, fontWeight: "500", color: paletteToken("fg_muted") }}>
                  {srv()?.transport === "stdio" ? ms().detailEnvCount : ms().detailHeadersCount}
                </Text>
              </If>
              <Each of={keyChips()} key={(k: string) => k}>
                {(keyName: () => string) => <KeyChip label={keyName()} />}
              </Each>
              <If when={(srv()?.startupTimeoutSec ?? 0) > 0}>
                <KeyChip label={`timeout ${srv()?.startupTimeoutSec}s`} />
              </If>
            </View>
          </If>

          <View
            style={{
              ...ROW_CENTER,
              gap: 8,
              paddingTop: 8,
              borderTopWidth: 1,
              borderTopColor: paletteToken("border_soft"),
            }}
          >
            <Icon
              name="server"
              size={13}
              color={routeOn() ? paletteToken("accent_fg") : paletteToken("fg_muted")}
            />
            <Text style={{ fontSize: 11, fontWeight: "500", color: paletteToken("fg") }}>
              {ms().callsRouteToggle}
            </Text>
            <View
              testID="mcp-detail-route-pill"
              style={{
                ...ROW_CENTER,
                height: 20,
                paddingHorizontal: 7,
                borderRadius: 6,
                borderWidth: 1,
                borderColor: routeOn()
                  ? paletteToken("accent_soft_edge")
                  : paletteToken("border_soft"),
                backgroundColor: routeOn() ? paletteToken("accent_soft") : paletteToken("well"),
                flexShrink: 0,
              }}
            >
              <Text
                style={{
                  fontSize: 10,
                  fontWeight: "600",
                  color: routeOn() ? paletteToken("accent_fg") : paletteToken("fg_muted"),
                  numberOfLines: 1,
                }}
              >
                {routeOn() ? ms().callsRouteOn : ms().callsRouteOff}
              </Text>
            </View>
            <View style={{ flex: 1, minWidth: 0 }} />
            <SlideSwitch
              testID="mcp-detail-route"
              checked={routeOn()}
              disabled={routeLocked() || props.state.busy()}
              accessibilityLabel={ms().callsRouteToggle}
              onChange={(checked) => {
                const s = srv();
                if (s && !routeLocked()) void props.state.setServerRoute(s.name, checked);
              }}
            />
          </View>

          <If when={routeLocked()}>
            <Text style={{ fontSize: 10, color: paletteToken("fg_faint") }}>
              {ms().callsRouteSseHint}
            </Text>
          </If>

          <If when={routeOn() && routerOff()}>
            <View
              style={{
                display: "flex",
                flexDirection: "row",
                alignItems: "center",
                gap: 8,
                padding: 8,
                borderRadius: 8,
                borderWidth: 1,
                borderColor: paletteToken("warn_border"),
                backgroundColor: paletteToken("warn_bg"),
              }}
            >
              <Text
                style={{
                  flex: 1,
                  minWidth: 0,
                  fontSize: 10,
                  lineHeight: 15,
                  color: paletteToken("warn"),
                }}
              >
                {ms().callsRouteRouterOff}
              </Text>
              <View
                testID="mcp-detail-route-enable-router"
                role="button"
                style={{
                  height: 24,
                  paddingHorizontal: 8,
                  borderRadius: 6,
                  borderWidth: 1,
                  ...glassSurface("primary"),
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  flexShrink: 0,
                  cursor: "pointer",
                }}
                hoverStyle={glassHover("primary")}
                onPress={() => void props.state.saveRouterConfig(true, null)}
              >
                <Text style={{ fontSize: 10, fontWeight: "600", color: paletteToken("on_accent") }}>
                  {ms().enableRouterNowBtn}
                </Text>
              </View>
            </View>
          </If>
        </View>
      </Scroll>

      {/* Sticky Footer */}
      <View
        style={{
          ...ROW_CENTER,
          gap: 8,
          paddingHorizontal: 12,
          paddingVertical: 10,
          borderTopWidth: 1,
          borderTopColor: paletteToken("border"),
          flexShrink: 0,
        }}
      >
        <FooterButton
          testID="mcp-detail-edit"
          label={ms().detailEdit}
          icon="pencil"
          onPress={() => {
            const s = srv();
            if (s) props.state.openEditModal(s);
          }}
        />
        <FooterButton
          testID="mcp-detail-delete"
          label={t("common.delete")}
          icon="trash"
          danger
          onPress={() => {
            const s = srv();
            if (!s) return;
            const targetName = s.name;
            openConfirm({
              title: `${ms().deleteConfirmTitle}: ${targetName}`,
              body: ms().deleteConfirmBody,
              okText: ms().deleteConfirmOk,
              danger: true,
              onOk: () => {
                void props.state.removeServer(targetName);
              },
            });
          }}
        />
      </View>
    </View>
  );
}
