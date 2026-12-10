import {
  Clipboard,
  Scroll,
  Text,
  View,
  cleanup,
  computed,
  effect,
  signal,
  untracked,
  type JSX,
} from "nsh";
import { Input } from "nsh/base";
import { Pulse } from "../../chrome/feedback";
import { Icon } from "../../chrome/icons";
import { SlideSwitch } from "../../chrome/slideSwitch";
import { BarSegmentSlot, BarSegmented } from "../../chrome/toolbar";
import { Tip } from "../../chrome/tooltip";
import { PAGE_PAD } from "../../layout";
import { glassHover, glassSurface } from "../../chrome/liquidGlass";
import { paletteToken } from "../../services/themeMode";
import { toast } from "../../shell/events";
import {
  CallsFailuresCard,
  CallsSeriesCard,
  CallsServersCard,
  CallsStatsRow,
} from "./callsActivityCards";
import {
  CALLS_REFRESH_MS,
  COL,
  MAX_PORT,
  MIN_PORT,
  PERIODS,
  ROW_CENTER,
  SERIES_H,
  cardSurface,
  periodLabel,
} from "./callsFormat";
import { ms } from "./mcpStrings";
import type { McpState } from "./state";
import type { McpPeriod, McpServerRecord } from "./types";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
const MAX_QUICK_ROUTE_CHIPS = 6;

/**
 * Activity & Router tab: compact single-line router bar, period bar, and either
 * a 3-state actionable onboarding empty state or the call analytics cards.
 */
export function McpCallsView(props: { state: McpState }): JSX.Element {
  const hasCalls = computed(() => (props.state.callsActivity()?.calls ?? 0) > 0);
  const loading = computed(
    () => props.state.callsActivity() === null && props.state.activityLoading(),
  );

  effect(() => {
    const live = props.state.pageActive() && props.state.tab() === "calls";
    if (!live) return;
    untracked(() => {
      void props.state.ensureCallsLoaded();
    });
    const id = setInterval(() => {
      void props.state.refreshCalls();
      void props.state.refreshRouterStatus();
    }, CALLS_REFRESH_MS);
    return () => clearInterval(id);
  });

  return (
    <View
      testID="mcp-calls-view"
      style={{ ...COL, flex: 1, minHeight: 0, width: "100%", overflow: "hidden" }}
    >
      <Scroll
        smoothWheel
        wheelLineHeight={WHEEL_LINE_HEIGHT}
        style={{ flex: 1, minHeight: 0, width: "100%" }}
        contentStyle={{ ...COL, padding: PAGE_PAD, paddingTop: 12, gap: 12 }}
      >
        <RouterStatusBar state={props.state} />
        <CallsPeriodBar state={props.state} />

        <If when={loading()}>
          <CallsSkeleton />
        </If>

        <If when={props.state.callsActivity() !== null && !hasCalls()}>
          <CallsEmptyState state={props.state} />
        </If>

        <If when={hasCalls()}>
          <>
            <CallsStatsRow state={props.state} />
            <CallsSeriesCard state={props.state} />
            <CallsServersCard state={props.state} />
            <If when={(props.state.callsActivity()?.failures.length ?? 0) > 0}>
              <CallsFailuresCard state={props.state} />
            </If>
          </>
        </If>
      </Scroll>
    </View>
  );
}

/** Compact one-line router bar with collapsible port editor. */
function RouterStatusBar(props: { state: McpState }): JSX.Element {
  const portText = signal("");
  const portFocused = signal(false);
  const portOpen = signal(false);
  const copied = signal(false);
  let seededPort: number | null = null;
  let copyTimer: ReturnType<typeof setTimeout> | null = null;

  cleanup(() => {
    if (copyTimer !== null) {
      clearTimeout(copyTimer);
      copyTimer = null;
    }
  });

  effect(() => {
    const status = props.state.routerStatus();
    if (status === null || seededPort === status.port || portFocused()) return;
    seededPort = status.port;
    portText.set(String(status.port));
  });

  const enabled = () => props.state.routerStatus()?.enabled === true;
  const running = () => props.state.routerStatus()?.running === true;
  const busy = () => props.state.routerBusy();

  const pillTone = () => {
    const status = props.state.routerStatus();
    if (status === null) return "idle";
    if (!status.enabled) return "off";
    return status.running ? "on" : "down";
  };
  const pillInk = () => {
    const tone = pillTone();
    if (tone === "on") return paletteToken("ok");
    if (tone === "down") return paletteToken("warn");
    return paletteToken("fg_muted");
  };
  const pillBg = () => {
    const tone = pillTone();
    if (tone === "on") return paletteToken("ok_bg");
    if (tone === "down") return paletteToken("warn_bg");
    return paletteToken("well");
  };
  const pillBorder = () => {
    const tone = pillTone();
    if (tone === "on") return paletteToken("ok_border");
    if (tone === "down") return paletteToken("warn_border");
    return paletteToken("border_soft");
  };
  const pillLabel = () => {
    const status = props.state.routerStatus();
    if (status === null) return "—";
    if (!status.enabled) return ms().callsRouterOff;
    return status.running ? ms().callsRouterOn : ms().callsRouterDown;
  };

  const commitPort = () => {
    const status = props.state.routerStatus();
    if (status === null) return;
    const text = portText().trim();
    if (text.length === 0) {
      portText.set(String(status.port));
      return;
    }
    const port = Number(text);
    if (!Number.isInteger(port) || port < MIN_PORT || port > MAX_PORT) {
      toast(ms().callsRouterPortInvalid, "error");
      portText.set(String(status.port));
      return;
    }
    if (port === status.port) {
      portText.set(String(port));
      portOpen.set(false);
      return;
    }
    void props.state.saveRouterConfig(status.enabled, port).then(() => {
      portOpen.set(false);
    });
  };

  const copyEndpoint = () => {
    const status = props.state.routerStatus();
    if (status === null || status.url.length === 0) return;
    void Clipboard.writeText(status.url).then(() => {
      copied.set(true);
      if (copyTimer !== null) clearTimeout(copyTimer);
      copyTimer = setTimeout(() => {
        copyTimer = null;
        copied.set(false);
      }, 1600);
      toast(ms().callsUrlCopied, "success");
    });
  };

  return (
    <View testID="mcp-calls-status" style={cardSurface()}>
      <View style={{ ...ROW_CENTER, gap: 10 }}>
        <View
          style={{
            ...ROW_CENTER,
            justifyContent: "center",
            width: 30,
            height: 30,
            borderRadius: 8,
            borderWidth: 1,
            borderColor: enabled() ? paletteToken("accent_soft_edge") : paletteToken("border_soft"),
            backgroundColor: enabled() ? paletteToken("accent_soft") : paletteToken("well"),
            flexShrink: 0,
          }}
        >
          <Icon
            name="server"
            size={14}
            color={enabled() ? paletteToken("accent_fg") : paletteToken("fg_muted")}
          />
        </View>

        <Text style={{ fontSize: 12, fontWeight: "600", color: paletteToken("fg"), flexShrink: 0 }}>
          {ms().callsRouterTitle}
        </Text>

        <View
          testID="mcp-calls-state"
          style={{
            ...ROW_CENTER,
            gap: 5,
            height: 22,
            paddingHorizontal: 8,
            borderRadius: 999,
            borderWidth: 1,
            borderColor: pillBorder(),
            backgroundColor: pillBg(),
            flexShrink: 0,
          }}
        >
          <View
            style={{
              width: 6,
              height: 6,
              borderRadius: 3,
              backgroundColor: pillInk(),
              flexShrink: 0,
            }}
          />
          <Text
            style={{
              fontSize: 10,
              fontWeight: "500",
              color: pillInk(),
              numberOfLines: 1,
            }}
          >
            {pillLabel()}
          </Text>
        </View>

        <View
          testID="mcp-calls-copy"
          role="button"
          accessibilityLabel={ms().callsCopyUrl}
          tooltip={<Tip text={ms().callsCopyUrl} />}
          style={{
            ...ROW_CENTER,
            height: 24,
            paddingHorizontal: 8,
            borderRadius: 7,
            borderWidth: 1,
            borderColor: copied() ? paletteToken("ok_border") : paletteToken("border_soft"),
            backgroundColor: copied() ? paletteToken("ok_bg") : paletteToken("well"),
            gap: 5,
            cursor: "pointer",
            flexShrink: 1,
            minWidth: 0,
          }}
          hoverStyle={{
            backgroundColor: copied() ? paletteToken("ok_bg") : paletteToken("panel_hover"),
            borderColor: copied() ? paletteToken("ok_border") : paletteToken("edge"),
          }}
          onPress={copyEndpoint}
        >
          <Text
            testID="mcp-calls-url"
            style={{
              fontSize: 10,
              fontFamily: "monospace",
              fontVariant: ["tabular-nums"],
              color: copied() ? paletteToken("ok") : paletteToken("fg_muted"),
              numberOfLines: 1,
              textOverflow: "ellipsis",
              flexShrink: 1,
              minWidth: 0,
            }}
          >
            {props.state.routerStatus()?.url ?? ""}
          </Text>
          <Icon
            name={copied() ? "check" : "copy"}
            size={11}
            color={copied() ? paletteToken("ok") : paletteToken("fg_muted")}
          />
        </View>

        <View style={{ flex: 1, minWidth: 0 }} />

        <View
          testID="mcp-calls-port-toggle"
          role="button"
          style={{
            ...ROW_CENTER,
            gap: 5,
            height: 26,
            paddingHorizontal: 9,
            borderRadius: 7,
            borderWidth: 1,
            borderColor: portOpen() ? paletteToken("accent_soft_edge") : paletteToken("border"),
            backgroundColor: portOpen() ? paletteToken("accent_soft") : paletteToken("well"),
            cursor: "pointer",
            flexShrink: 0,
          }}
          hoverStyle={{
            backgroundColor: portOpen() ? paletteToken("accent_soft") : paletteToken("panel_hover"),
          }}
          onPress={() => portOpen.set(!portOpen())}
        >
          <Icon
            name="sliders"
            size={12}
            color={portOpen() ? paletteToken("accent_fg") : paletteToken("fg_muted")}
          />
          <Text
            style={{
              fontSize: 10,
              fontWeight: "500",
              fontVariant: ["tabular-nums"],
              color: portOpen() ? paletteToken("accent_fg") : paletteToken("fg_muted"),
            }}
          >
            {`${ms().callsRouterPort} ${props.state.routerStatus()?.port ?? ""}`}
          </Text>
        </View>

        <SlideSwitch
          testID="mcp-calls-toggle"
          checked={enabled()}
          disabled={busy() || props.state.routerStatus() === null}
          accessibilityLabel={ms().callsRouterTitle}
          onChange={(checked) => void props.state.saveRouterConfig(checked, null)}
        />
      </View>

      <If when={portOpen()}>
        <View
          testID="mcp-calls-port-row"
          style={{
            ...ROW_CENTER,
            gap: 8,
            paddingTop: 10,
            borderTopWidth: 1,
            borderTopColor: paletteToken("border_soft"),
          }}
        >
          <Text style={{ fontSize: 10, fontWeight: "500", color: paletteToken("fg_muted") }}>
            {ms().callsRouterPort}
          </Text>
          <Input
            testID="mcp-calls-port"
            value={portText()}
            maxLength={5}
            keyboardType="numeric"
            disabled={busy() || props.state.routerStatus() === null}
            onFocus={() => portFocused.set(true)}
            onBlur={() => portFocused.set(false)}
            onSubmit={() => commitPort()}
            onChange={(e: { value: string }) => portText.set(e.value.replace(/[^0-9]/g, ""))}
            style={{
              width: 80,
              paddingHorizontal: 8,
              paddingVertical: 5,
              fontSize: 11,
              fontFamily: "monospace",
              fontVariant: ["tabular-nums"],
              borderRadius: 8,
              borderWidth: 1,
              ...glassSurface("well"),
              color: paletteToken("fg"),
            }}
          />
          <View
            testID="mcp-calls-port-apply"
            role="button"
            style={{
              ...ROW_CENTER,
              justifyContent: "center",
              height: 28,
              paddingHorizontal: 10,
              borderRadius: 7,
              borderWidth: 1,
              ...glassSurface("primary"),
              cursor: "pointer",
            }}
            hoverStyle={glassHover("primary")}
            onPress={commitPort}
          >
            <Text style={{ fontSize: 10, fontWeight: "600", color: paletteToken("on_accent") }}>
              {ms().callsRouterPortApply}
            </Text>
          </View>
          <Text style={{ fontSize: 10, color: paletteToken("fg_faint"), flex: 1, minWidth: 0 }}>
            {ms().callsRouterPortHint}
          </Text>
        </View>
      </If>

      <If when={props.state.routerStatus() !== null && enabled() && !running()}>
        <Text style={{ fontSize: 10, color: paletteToken("warn") }}>
          {ms().callsRouterDownHint}
        </Text>
      </If>
    </View>
  );
}

/** Period segmented track + routed servers count summary. */
function CallsPeriodBar(props: { state: McpState }): JSX.Element {
  return (
    <View style={{ ...ROW_CENTER, gap: 10 }}>
      <BarSegmented
        testID="mcp-calls-periods"
        slots={PERIODS.map((period) => (
          <BarSegmentSlot
            testID={`mcp-calls-period-${period}`}
            tone="mode"
            label={periodLabel(period)}
            selected={props.state.callsPeriod() === period}
            onPress={() => props.state.setCallsPeriod(period)}
          />
        ))}
      />

      <View style={{ flex: 1, minWidth: 0 }} />

      <If when={props.state.routedServersCount() > 0}>
        <Text
          style={{
            fontSize: 10,
            fontWeight: "500",
            fontVariant: ["tabular-nums"],
            color: paletteToken("fg_muted"),
          }}
        >
          {ms().callsRoutedCount.replace("{n}", String(props.state.routedServersCount()))}
        </Text>
      </If>
    </View>
  );
}

/** Three-state guided empty state: router off -> 0 routed servers -> awaiting traffic. */
function CallsEmptyState(props: { state: McpState }): JSX.Element {
  const routerOn = () => props.state.routerStatus()?.enabled === true;
  const hasRouted = () => props.state.routedServersCount() > 0;
  const compatible = () => props.state.compatibleRouteServers();

  return (
    <View testID="mcp-calls-empty" style={cardSurface()}>
      <If
        when={!routerOn()}
        else={
          <If
            when={!hasRouted()}
            else={
              <View style={{ ...COL, alignItems: "center", gap: 8, paddingVertical: 22 }}>
                <View
                  style={{
                    ...ROW_CENTER,
                    justifyContent: "center",
                    width: 48,
                    height: 48,
                    borderRadius: 999,
                    borderWidth: 1,
                    borderColor: paletteToken("border"),
                    backgroundColor: paletteToken("well"),
                  }}
                >
                  <Icon name="activity" size={20} color={paletteToken("fg_muted")} />
                </View>
                <Text style={{ fontSize: 13, fontWeight: "600", color: paletteToken("fg") }}>
                  {ms().callsEmptyTitle}
                </Text>
                <Text
                  style={{
                    fontSize: 11,
                    lineHeight: 18,
                    color: paletteToken("fg_muted"),
                    textAlign: "center",
                    maxWidth: 420,
                  }}
                >
                  {ms().callsEmptyBody}
                </Text>
              </View>
            }
          >
            <View style={{ ...COL, alignItems: "center", gap: 12, paddingVertical: 20 }}>
              <View
                style={{
                  ...ROW_CENTER,
                  justifyContent: "center",
                  width: 48,
                  height: 48,
                  borderRadius: 999,
                  borderWidth: 1,
                  borderColor: paletteToken("accent_soft_edge"),
                  backgroundColor: paletteToken("accent_soft"),
                }}
              >
                <Icon name="server" size={20} color={paletteToken("accent_fg")} />
              </View>
              <Text style={{ fontSize: 13, fontWeight: "600", color: paletteToken("fg") }}>
                {ms().callsEmptyNoRoutedTitle}
              </Text>
              <If
                when={compatible().length > 0}
                else={
                  <Text
                    style={{
                      fontSize: 11,
                      color: paletteToken("fg_muted"),
                      textAlign: "center",
                      maxWidth: 420,
                    }}
                  >
                    {ms().callsEmptyNoCompatibleHint}
                  </Text>
                }
              >
                <>
                  <View
                    style={{
                      display: "flex",
                      flexDirection: "row",
                      flexWrap: "wrap",
                      justifyContent: "center",
                      gap: 6,
                      maxWidth: 520,
                    }}
                  >
                    <Each of={compatible().slice(0, MAX_QUICK_ROUTE_CHIPS)} key={(s: McpServerRecord) => s.name}>
                      {(srv: () => McpServerRecord) => (
                        <View
                          testID={`mcp-calls-quick-route-${srv().name}`}
                          role="button"
                          style={{
                            ...ROW_CENTER,
                            gap: 5,
                            height: 28,
                            paddingHorizontal: 10,
                            borderRadius: 8,
                            borderWidth: 1,
                            borderColor: paletteToken("border"),
                            backgroundColor: paletteToken("well"),
                            cursor: "pointer",
                          }}
                          hoverStyle={{
                            backgroundColor: paletteToken("panel_hover"),
                            borderColor: paletteToken("accent_soft_edge"),
                          }}
                          onPress={() => void props.state.setServerRoute(srv().name, true)}
                        >
                          <Icon name="plus" size={12} color={paletteToken("accent_fg")} />
                          <Text
                            style={{
                              fontSize: 11,
                              fontFamily: "monospace",
                              fontWeight: "500",
                              color: paletteToken("fg"),
                            }}
                          >
                            {srv().name}
                          </Text>
                        </View>
                      )}
                    </Each>
                  </View>

                  <View
                    testID="mcp-calls-route-all"
                    role="button"
                    style={{
                      ...ROW_CENTER,
                      gap: 6,
                      height: 32,
                      paddingHorizontal: 14,
                      borderRadius: 8,
                      borderWidth: 1,
                      ...glassSurface("primary"),
                      cursor: "pointer",
                    }}
                    hoverStyle={glassHover("primary")}
                    onPress={() => void props.state.enableRoutingForAllCompatible()}
                  >
                    <Icon name="zap" size={13} color={paletteToken("on_accent")} />
                    <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("on_accent") }}>
                      {ms().callsEmptyRouteAllBtn}
                    </Text>
                  </View>
                </>
              </If>
            </View>
          </If>
        }
      >
        <View style={{ ...COL, alignItems: "center", gap: 10, paddingVertical: 22 }}>
          <View
            style={{
              ...ROW_CENTER,
              justifyContent: "center",
              width: 48,
              height: 48,
              borderRadius: 999,
              borderWidth: 1,
              borderColor: paletteToken("accent_soft_edge"),
              backgroundColor: paletteToken("accent_soft"),
            }}
          >
            <Icon name="server" size={20} color={paletteToken("accent_fg")} />
          </View>
          <Text style={{ fontSize: 13, fontWeight: "600", color: paletteToken("fg") }}>
            {ms().callsEmptyRouterOffTitle}
          </Text>
          <Text
            style={{
              fontSize: 11,
              lineHeight: 18,
              color: paletteToken("fg_muted"),
              textAlign: "center",
              maxWidth: 420,
            }}
          >
            {ms().callsRouterSubtitle}
          </Text>
          <View
            testID="mcp-calls-enable-router"
            role="button"
            style={{
              ...ROW_CENTER,
              gap: 6,
              height: 32,
              paddingHorizontal: 14,
              borderRadius: 8,
              borderWidth: 1,
              ...glassSurface("primary"),
              cursor: "pointer",
              marginTop: 4,
            }}
            hoverStyle={glassHover("primary")}
            onPress={() => void props.state.saveRouterConfig(true, null)}
          >
            <Icon name="zap" size={13} color={paletteToken("on_accent")} />
            <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("on_accent") }}>
              {ms().callsEmptyRouterOffBtn}
            </Text>
          </View>
        </View>
      </If>
    </View>
  );
}

function CallsSkeleton(): JSX.Element {
  return (
    <View
      testID="mcp-calls-skeleton"
      accessibilityState={{ busy: true }}
      style={{ ...COL, gap: 10 }}
    >
      <View style={cardSurface()}>
        <Pulse id="mcp-calls-skel-head" style={{ width: "52%", height: 14, borderRadius: 5 }} />
        <Pulse
          id="mcp-calls-skel-body"
          secondary
          style={{ width: "100%", height: 44, borderRadius: 8 }}
        />
      </View>
      <View style={cardSurface()}>
        <Pulse
          id="mcp-calls-skel-series"
          secondary
          style={{ width: "100%", height: SERIES_H, borderRadius: 8 }}
        />
      </View>
    </View>
  );
}
