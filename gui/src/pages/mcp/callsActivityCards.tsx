import { Text, View, computed, signal, type JSX } from "nsh";
import { RotatingChevron } from "../../chrome/feedback";
import { Icon } from "../../chrome/icons";
import { Tip } from "../../chrome/tooltip";
import { paletteToken } from "../../services/themeMode";
import { ms } from "./mcpStrings";
import type { McpState } from "./state";
import type { McpCallPoint, McpFailure, McpServerActivity, McpToolActivity } from "./types";
import {
  COL,
  ROW_CENTER,
  SERIES_H,
  bucketLabel,
  cardSurface,
  deltaText,
  rateText,
  relativeLabel,
} from "./callsFormat";

/** Totals of the window: calls, failures (with rate), P50 and P95. */
export function CallsStatsRow(props: { state: McpState }): JSX.Element {
  const act = () => props.state.callsActivity();
  const calls = () => act()?.calls ?? 0;
  const failed = () => act()?.failed ?? 0;
  const prevCalls = () => act()?.prevCalls ?? 0;
  const prevFailed = () => act()?.prevFailed ?? 0;

  return (
    <View style={{ ...ROW_CENTER, alignItems: "stretch", gap: 10 }}>
      <StatCard
        testID="mcp-calls-stat-calls"
        label={ms().callsStatCalls}
        value={() => String(calls())}
        sub={() => `${ms().callsDeltaPrefix} ${deltaText(calls(), prevCalls())}`}
        tone={() => "muted"}
      />
      <StatCard
        testID="mcp-calls-stat-failed"
        label={ms().callsStatFailed}
        value={() => String(failed())}
        sub={() => `${ms().callsRateSuffix} ${rateText(failed(), calls())} · ${deltaText(
          failed(),
          prevFailed(),
        )}`}
        tone={() => (failed() > 0 ? "danger" : "muted")}
      />
      <StatCard
        testID="mcp-calls-stat-p50"
        label={ms().callsStatP50}
        value={() => `${act()?.p50Ms ?? 0}ms`}
        sub={() => ms().callsP50Hint}
        tone={() => "muted"}
      />
      <StatCard
        testID="mcp-calls-stat-p95"
        label={ms().callsStatP95}
        value={() => `${act()?.p95Ms ?? 0}ms`}
        sub={() => ms().callsP95Hint}
        tone={() => "muted"}
      />
    </View>
  );
}

function StatCard(props: {
  testID: string;
  label: string;
  value: () => string;
  sub: () => string;
  tone: () => "muted" | "danger";
}): JSX.Element {
  return (
    <View testID={props.testID} style={{ ...cardSurface(), gap: 4, flex: 1, minWidth: 0 }}>
      <Text style={{ fontSize: 10, fontWeight: "500", color: paletteToken("fg_muted") }}>
        {props.label}
      </Text>
      <Text
        style={{
          fontSize: 21,
          fontWeight: "600",
          fontFamily: "monospace",
          fontVariant: ["tabular-nums"],
          color: props.tone() === "danger" ? paletteToken("danger_fg") : paletteToken("fg"),
          numberOfLines: 1,
        }}
      >
        {props.value()}
      </Text>
      <Text
        style={{
          fontSize: 10,
          color: props.tone() === "danger" ? paletteToken("danger_fg") : paletteToken("fg_faint"),
          numberOfLines: 1,
          textOverflow: "ellipsis",
        }}
      >
        {props.sub()}
      </Text>
    </View>
  );
}

/** One column per bucket: the calls bar with its failed slice at the bottom and hover tooltip. */
export function CallsSeriesCard(props: { state: McpState }): JSX.Element {
  const bars = computed(() => {
    const act = props.state.callsActivity();
    if (!act || act.series.length === 0) return [];
    const max = Math.max(1, ...act.series);
    return act.series.map((calls: number, index: number) => {
      const failed = act.failedSeries[index] ?? 0;
      const startMs = act.startsMs[index] ?? 0;
      const stamp = bucketLabel(startMs, act.bucket);
      const tip =
        failed > 0
          ? `${stamp} · ${calls} ${ms().callsCallsSuffix} (${failed} ${ms().callsFailedSuffix})`
          : `${stamp} · ${calls} ${ms().callsCallsSuffix}`;
      return {
        key: String(index),
        height: calls > 0 ? Math.max(4, Math.round((calls / max) * SERIES_H)) : 0,
        failedHeight: failed > 0 ? Math.max(2, Math.round((failed / max) * SERIES_H)) : 0,
        tip,
      };
    });
  });
  const axis = () => {
    const act = props.state.callsActivity();
    if (!act || act.series.length === 0) return "";
    const first = bucketLabel(act.startsMs[0] ?? 0, act.bucket);
    const last = bucketLabel(act.startsMs[act.startsMs.length - 1] ?? 0, act.bucket);
    return `${first} → ${last}`;
  };

  return (
    <View testID="mcp-calls-series" style={cardSurface()}>
      <View style={{ ...ROW_CENTER, gap: 10 }}>
        <Icon name="activity" size={14} color={paletteToken("accent")} />
        <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("fg") }}>
          {ms().callsSeriesTitle}
        </Text>

        <View style={{ ...ROW_CENTER, gap: 8 }}>
          <LegendDot color={() => paletteToken("accent")} label={ms().callsLegendOk} />
          <LegendDot color={() => paletteToken("danger")} label={ms().callsLegendFailed} />
        </View>

        <View style={{ flex: 1, minWidth: 0 }} />
        <Text
          style={{
            fontSize: 10,
            fontFamily: "monospace",
            fontVariant: ["tabular-nums"],
            color: paletteToken("fg_faint"),
            numberOfLines: 1,
          }}
        >
          {axis()}
        </Text>
      </View>

      <If
        when={bars().length > 0}
        else={
          <Text style={{ fontSize: 10, color: paletteToken("fg_muted") }}>
            {ms().callsSeriesEmpty}
          </Text>
        }
      >
        <View style={{ ...ROW_CENTER, alignItems: "flex-end", gap: 3, height: SERIES_H }}>
          <Each of={bars()} key="index">
            {(bar: () => { key: string; height: number; failedHeight: number; tip: string }) => (
              <View
                tooltip={<Tip text={bar().tip} />}
                style={{
                  flex: 1,
                  minWidth: 0,
                  height: SERIES_H,
                  display: "flex",
                  flexDirection: "column",
                  justifyContent: "flex-end",
                }}
              >
                <View
                  style={{
                    height: bar().height,
                    borderRadius: 3,
                    display: "flex",
                    flexDirection: "column",
                    backgroundColor: paletteToken("accent"),
                    overflow: "hidden",
                  }}
                >
                  <View style={{ flex: 1, minHeight: 0 }} />
                  <View
                    style={{
                      height: bar().failedHeight,
                      backgroundColor: paletteToken("danger"),
                    }}
                  />
                </View>
              </View>
            )}
          </Each>
        </View>
        <View style={{ height: 1, backgroundColor: paletteToken("border_soft") }} />
      </If>
    </View>
  );
}

function LegendDot(props: { color: () => string; label: string }): JSX.Element {
  return (
    <View style={{ ...ROW_CENTER, gap: 4 }}>
      <View
        style={{
          width: 6,
          height: 6,
          borderRadius: 3,
          backgroundColor: props.color(),
        }}
      />
      <Text style={{ fontSize: 10, color: paletteToken("fg_muted") }}>{props.label}</Text>
    </View>
  );
}

/** Servers of the window with relative volume bars, each expanding into per-tool rows. */
export function CallsServersCard(props: { state: McpState }): JSX.Element {
  const expanded = signal<ReadonlySet<string>>(new Set());
  const toggle = (name: string) => {
    const next = new Set(expanded());
    if (next.has(name)) {
      next.delete(name);
    } else {
      next.add(name);
    }
    expanded.set(next);
  };
  const servers = () => props.state.callsActivity()?.servers ?? [];
  const maxCalls = computed(() => Math.max(1, ...servers().map((s) => s.calls)));

  return (
    <View testID="mcp-calls-servers" style={cardSurface()}>
      <View style={{ ...ROW_CENTER, gap: 8 }}>
        <Icon name="server" size={14} color={paletteToken("accent")} />
        <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("fg") }}>
          {ms().callsServersTitle}
        </Text>
        <Text
          style={{
            fontSize: 10,
            fontFamily: "monospace",
            fontVariant: ["tabular-nums"],
            color: paletteToken("fg_muted"),
          }}
        >
          {String(servers().length)}
        </Text>
        <View style={{ flex: 1, minWidth: 0 }} />
      </View>

      <If
        when={servers().length > 0}
        else={
          <Text style={{ fontSize: 10, color: paletteToken("fg_muted") }}>
            {ms().callsServersEmpty}
          </Text>
        }
      >
        <View style={{ ...COL, gap: 4 }}>
          <Each of={servers()} key={(srv: McpServerActivity) => srv.name}>
            {(srv: () => McpServerActivity) => (
              <ServerBlock
                server={srv}
                maxCalls={maxCalls}
                open={() => expanded().has(srv().name)}
                onToggle={() => toggle(srv().name)}
              />
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}

function ServerBlock(props: {
  server: () => McpServerActivity;
  maxCalls: () => number;
  open: () => boolean;
  onToggle: () => void;
}): JSX.Element {
  const fillPct = () =>
    Math.max(4, Math.min(100, Math.round((props.server().calls / props.maxCalls()) * 100)));

  return (
    <View>
      <View
        testID={`mcp-calls-server-${props.server().name}`}
        role="button"
        accessibilityState={{ expanded: props.open() }}
        style={{
          ...COL,
          gap: 5,
          paddingHorizontal: 8,
          paddingVertical: 7,
          borderRadius: 8,
          cursor: "pointer",
        }}
        hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
        onPress={props.onToggle}
      >
        <View style={{ ...ROW_CENTER, gap: 8 }}>
          <RotatingChevron
            open={props.open()}
            base="right"
            size={12}
            color={paletteToken("fg_muted")}
          />
          <Text
            style={{
              fontSize: 11,
              fontWeight: "600",
              fontFamily: "monospace",
              color: paletteToken("fg"),
              flexShrink: 1,
              minWidth: 0,
              numberOfLines: 1,
              textOverflow: "ellipsis",
            }}
          >
            {props.server().name}
          </Text>
          <Text
            style={{
              fontSize: 10,
              fontVariant: ["tabular-nums"],
              color: paletteToken("fg_muted"),
              flexShrink: 0,
            }}
          >
            {`${props.server().calls} ${ms().callsCallsSuffix}`}
          </Text>
          <If when={props.server().failed > 0}>
            <Text
              style={{
                fontSize: 10,
                fontVariant: ["tabular-nums"],
                color: paletteToken("danger_fg"),
                flexShrink: 0,
              }}
            >
              {`${props.server().failed} ${ms().callsFailedSuffix}`}
            </Text>
          </If>
          <View style={{ flex: 1, minWidth: 0 }} />
          <Text
            style={{
              fontSize: 10,
              fontFamily: "monospace",
              fontVariant: ["tabular-nums"],
              color: paletteToken("fg_muted"),
              flexShrink: 0,
            }}
          >
            {`P95 ${props.server().p95Ms}ms`}
          </Text>
          <Text
            style={{
              fontSize: 10,
              color: paletteToken("fg_faint"),
              flexShrink: 0,
              numberOfLines: 1,
            }}
          >
            {relativeLabel(props.server().lastMs)}
          </Text>
        </View>

        <View
          style={{
            height: 2,
            marginLeft: 20,
            borderRadius: 1,
            backgroundColor: paletteToken("border_soft"),
            overflow: "hidden",
          }}
        >
          <View
            style={{
              width: `${fillPct()}%`,
              height: "100%",
              borderRadius: 1,
              backgroundColor:
                props.server().failed > 0 ? paletteToken("warn") : paletteToken("accent"),
            }}
          />
        </View>
      </View>

      <If when={props.open()}>
        <View style={{ ...COL, gap: 2, paddingLeft: 24, paddingBottom: 6 }}>
          <If
            when={props.server().tools.length > 0}
            else={
              <Text style={{ fontSize: 10, color: paletteToken("fg_faint"), paddingVertical: 3 }}>
                {ms().callsToolsEmpty}
              </Text>
            }
          >
            <Each of={props.server().tools} key={(tool: McpToolActivity) => tool.name}>
              {(tool: () => McpToolActivity) => (
                <ToolRow serverName={props.server().name} tool={tool} />
              )}
            </Each>
          </If>
        </View>
      </If>
    </View>
  );
}

function ToolRow(props: { serverName: string; tool: () => McpToolActivity }): JSX.Element {
  return (
    <View
      testID={`mcp-calls-tool-${props.serverName}-${props.tool().name}`}
      style={{
        ...ROW_CENTER,
        gap: 8,
        height: 26,
        paddingHorizontal: 6,
        borderRadius: 6,
      }}
    >
      <Text
        style={{
          fontSize: 10,
          fontWeight: "600",
          fontFamily: "monospace",
          color: paletteToken("fg"),
          flexShrink: 1,
          minWidth: 0,
          numberOfLines: 1,
          textOverflow: "ellipsis",
        }}
      >
        {props.tool().name}
      </Text>
      <Text
        style={{
          fontSize: 10,
          fontVariant: ["tabular-nums"],
          color: paletteToken("fg_muted"),
          flexShrink: 0,
        }}
      >
        {`${props.tool().calls} ${ms().callsCallsSuffix}`}
      </Text>
      <If when={props.tool().failed > 0}>
        <Text
          style={{
            fontSize: 10,
            fontVariant: ["tabular-nums"],
            color: paletteToken("danger_fg"),
            flexShrink: 0,
          }}
        >
          {`${props.tool().failed} ${ms().callsFailedSuffix}`}
        </Text>
      </If>
      <View style={{ flex: 1, minWidth: 0 }} />
      <If when={Boolean(props.tool().lastError)}>
        <Text
          style={{
            fontSize: 10,
            color: paletteToken("danger_fg"),
            flexShrink: 1,
            minWidth: 0,
            numberOfLines: 1,
            textOverflow: "ellipsis",
          }}
        >
          {props.tool().lastError ?? ""}
        </Text>
      </If>
      <Text
        style={{
          fontSize: 10,
          fontFamily: "monospace",
          fontVariant: ["tabular-nums"],
          color: paletteToken("fg_faint"),
          flexShrink: 0,
        }}
      >
        {`P95 ${props.tool().p95Ms}ms`}
      </Text>
    </View>
  );
}

/** Failures grouped by (server, tool, message); only rendered when failures exist. */
export function CallsFailuresCard(props: { state: McpState }): JSX.Element {
  const expanded = signal<string | null>(null);
  const failures = () => props.state.callsActivity()?.failures ?? [];
  const groupKey = (failure: McpFailure, index: number): string =>
    `${index}:${failure.server}:${failure.tool}`;

  return (
    <View testID="mcp-calls-failures" style={cardSurface()}>
      <View style={{ ...ROW_CENTER, gap: 8 }}>
        <Icon name="alertTriangle" size={14} color={paletteToken("warn")} />
        <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("fg") }}>
          {ms().callsFailuresTitle}
        </Text>
        <Text
          style={{
            fontSize: 10,
            fontFamily: "monospace",
            fontVariant: ["tabular-nums"],
            color: paletteToken("fg_muted"),
          }}
        >
          {String(failures().length)}
        </Text>
        <View style={{ flex: 1, minWidth: 0 }} />
      </View>

      <View style={{ ...COL, gap: 2 }}>
        <Each
          of={failures()}
          key={(failure: McpFailure, index: number) => groupKey(failure, index)}
        >
          {(failure: () => McpFailure, index: () => number) => (
            <FailureBlock
              failure={failure}
              index={index}
              open={() => expanded() === groupKey(failure(), index())}
              onToggle={() => {
                const key = groupKey(failure(), index());
                expanded.set(expanded() === key ? null : key);
              }}
            />
          )}
        </Each>
      </View>
    </View>
  );
}

function FailureBlock(props: {
  failure: () => McpFailure;
  index: () => number;
  open: () => boolean;
  onToggle: () => void;
}): JSX.Element {
  return (
    <View>
      <View
        testID={`mcp-calls-failure-${props.index()}`}
        role="button"
        accessibilityState={{ expanded: props.open() }}
        style={{
          ...ROW_CENTER,
          gap: 8,
          height: 32,
          paddingHorizontal: 8,
          borderRadius: 7,
          cursor: "pointer",
        }}
        hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
        onPress={props.onToggle}
      >
        <RotatingChevron
          open={props.open()}
          base="right"
          size={11}
          color={paletteToken("fg_faint")}
        />
        <Text
          style={{
            fontSize: 10,
            fontWeight: "600",
            fontFamily: "monospace",
            color: paletteToken("fg"),
            flexShrink: 0,
            numberOfLines: 1,
          }}
        >
          {`${props.failure().server} · ${props.failure().tool}`}
        </Text>
        <Text
          style={{
            fontSize: 10,
            fontVariant: ["tabular-nums"],
            color: paletteToken("danger_fg"),
            flexShrink: 0,
          }}
        >
          {`${props.failure().count} ${ms().callsFailedSuffix}`}
        </Text>
        <View style={{ flex: 1, minWidth: 0 }} />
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
          {props.failure().error}
        </Text>
        <Text
          style={{
            fontSize: 10,
            color: paletteToken("fg_faint"),
            flexShrink: 0,
            numberOfLines: 1,
          }}
        >
          {relativeLabel(props.failure().lastMs)}
        </Text>
      </View>

      <If when={props.open()}>
        <View style={{ ...COL, gap: 2, paddingLeft: 24, paddingBottom: 6 }}>
          <Text style={{ fontSize: 10, color: paletteToken("fg_faint"), paddingVertical: 2 }}>
            {ms().callsRecentCalls}
          </Text>
          <Each of={props.failure().calls} key={(point: McpCallPoint) => String(point.atMs)}>
            {(point: () => McpCallPoint) => (
              <View style={{ ...ROW_CENTER, gap: 8, height: 22, paddingHorizontal: 6 }}>
                <Text
                  style={{
                    fontSize: 10,
                    fontFamily: "monospace",
                    fontVariant: ["tabular-nums"],
                    color: paletteToken("fg_muted"),
                    flexShrink: 0,
                  }}
                >
                  {relativeLabel(point().atMs)}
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
                  {point().agent.length > 0 ? point().agent : "—"}
                </Text>
                <View style={{ flex: 1, minWidth: 0 }} />
                <Text
                  style={{
                    fontSize: 10,
                    fontFamily: "monospace",
                    fontVariant: ["tabular-nums"],
                    color: paletteToken("fg_faint"),
                    flexShrink: 0,
                  }}
                >
                  {`${point().durationMs}ms`}
                </Text>
              </View>
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}
