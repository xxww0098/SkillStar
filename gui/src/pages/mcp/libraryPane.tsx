import { List, Text, View, cleanup, signal, type JSX } from "nsh";
import { openConfirm } from "../../chrome/dialog";
import { bindDelayedFlag } from "../../chrome/delayedFlag";
import { IconSpin, Pulse, RotatingChevron } from "../../chrome/feedback";
import { Icon } from "../../chrome/icons";
import { glassDividerColor, glassHover, glassSurface } from "../../chrome/liquidGlass";
import { createFloatMotion } from "../../chrome/motion";
import { Tip } from "../../chrome/tooltip";
import { PAGE_PAD } from "../../layout";
import { hexAlpha, isLight, paletteToken } from "../../services/themeMode";
import { McpDiscoveryStrip } from "./discoveryStrip";
import { ms } from "./mcpStrings";
import { McpServerRow } from "./serverRow";
import type { McpState, StatusFilter } from "./state";
import type { McpServerRecord, SyncWarning } from "./types";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
const SKELETON_ROWS = [0, 1, 2, 3, 4] as const;

/**
 * The managed Servers pane: notices and discovery strip above a single
 * scrollable list of server rows, with a floating batch pill on demand.
 */
export function McpLibraryPane(props: { state: McpState }): JSX.Element {
  const showSkeleton = bindDelayedFlag(
    () => props.state.loading() && (!props.state.started() || props.state.servers().length === 0),
  );

  return (
    <View
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "column",
        flex: 1,
        minHeight: 0,
        width: "100%",
      }}
    >
      <If when={props.state.warnings().length > 0}>
        <WarningStrip state={props.state} />
      </If>

      <If when={props.state.found().length > 0}>
        <View style={{ paddingTop: 10 }}>
          <McpDiscoveryStrip state={props.state} />
        </View>
      </If>

      <If when={props.state.servers().length > 0}>
        <StatusSummaryBar state={props.state} />
      </If>

      <View style={{ flex: 1, minHeight: 0 }}>
        <If when={showSkeleton()}>
          <LibrarySkeleton />
        </If>

        <If when={!showSkeleton() && !props.state.loading() && props.state.servers().length === 0}>
          <EmptyManagedState state={props.state} />
        </If>

        <If
          when={
            !showSkeleton() &&
            props.state.servers().length > 0 &&
            props.state.filteredServers().length === 0
          }
        >
          <View
            style={{
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: "center",
              flex: 1,
              gap: 6,
            }}
          >
            <Icon name="search" size={20} color={paletteToken("fg_faint")} />
            <Text style={{ fontSize: 11, color: paletteToken("fg_muted") }}>
              {ms().noMatchTitle}
            </Text>
          </View>
        </If>

        <If when={!showSkeleton() && props.state.filteredServers().length > 0}>
          <List
            testID="mcp-library-list"
            each={props.state.filteredServers()}
            keyExtractor={(item: McpServerRecord) => item.name}
            estimatedItemSize={78}
            smoothWheel
            wheelLineHeight={WHEEL_LINE_HEIGHT}
            scrollEventThrottle={32}
            style={{ width: "100%", height: "100%" }}
            contentStyle={{
              paddingTop: 6,
              paddingBottom: props.state.selectionMode() ? 76 : 20,
            }}
          >
            {(item: () => McpServerRecord, index: () => number) => (
              <McpServerRow
                state={props.state}
                server={item}
                isFirst={() => index() === 0}
                isLast={() => index() === props.state.filteredServers().length - 1}
              />
            )}
          </List>
        </If>
      </View>

      <If when={props.state.selectionMode()}>
        <McpSelectionBar state={props.state} />
      </If>
    </View>
  );
}

/** Lightweight inline summary + optional status filter when any server is paused. */
function StatusSummaryBar(props: { state: McpState }): JSX.Element {
  const countText = () => {
    const shown = props.state.filteredServers().length;
    const total = props.state.servers().length;
    return shown === total
      ? `${total} ${ms().countSuffix}`
      : `${shown} / ${total} ${ms().countSuffix}`;
  };

  const filters: { key: StatusFilter; label: () => string }[] = [
    { key: "all", label: () => ms().statusFilterAll },
    { key: "active", label: () => ms().statusFilterActive },
    { key: "paused", label: () => ms().statusFilterPaused },
  ];

  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 10,
        height: 34,
        paddingHorizontal: PAGE_PAD,
        paddingTop: 6,
        flexShrink: 0,
      }}
    >
      <Text
        style={{
          fontSize: 11,
          fontWeight: "500",
          fontVariant: ["tabular-nums"],
          color: paletteToken("fg_muted"),
        }}
      >
        {countText()}
      </Text>

      <If when={props.state.probingCount() > 0}>
        <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 4 }}>
          <IconSpin name="loader" size={12} color={paletteToken("accent_fg")} spin />
          <Text style={{ fontSize: 10, color: paletteToken("accent_fg") }}>
            {ms().probingShort}
          </Text>
        </View>
      </If>

      <View style={{ flex: 1, minWidth: 0 }} />

      <If when={props.state.pausedCount() > 0}>
        <View
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 4,
          }}
        >
          {filters.map((f) => (
            <View
              testID={`mcp-status-filter-${f.key}`}
              role="tab"
              accessibilityState={{ selected: props.state.statusFilter() === f.key }}
              style={{
                height: 24,
                paddingHorizontal: 9,
                borderRadius: 999,
                borderWidth: 1,
                borderColor:
                  props.state.statusFilter() === f.key
                    ? paletteToken("accent_soft_edge")
                    : "transparent",
                backgroundColor:
                  props.state.statusFilter() === f.key
                    ? paletteToken("accent_soft")
                    : "transparent",
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                cursor: "pointer",
              }}
              hoverStyle={
                props.state.statusFilter() === f.key
                  ? undefined
                  : { backgroundColor: paletteToken("panel_hover") }
              }
              onPress={() => props.state.statusFilter.set(f.key)}
            >
              <Text
                style={{
                  fontSize: 10,
                  fontWeight: props.state.statusFilter() === f.key ? "600" : "500",
                  color:
                    props.state.statusFilter() === f.key
                      ? paletteToken("accent_fg")
                      : paletteToken("fg_muted"),
                }}
              >
                {f.label()}
              </Text>
            </View>
          ))}
        </View>
      </If>
    </View>
  );
}

function LibrarySkeleton(): JSX.Element {
  return (
    <View
      testID="mcp-library-skeleton"
      accessibilityState={{ busy: true }}
      style={{
        display: "flex",
        flexDirection: "column",
        gap: 10,
        paddingHorizontal: PAGE_PAD,
        paddingTop: 6,
        paddingBottom: 20,
        width: "100%",
      }}
    >
      {SKELETON_ROWS.map((index) => (
        <View
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 12,
            width: "100%",
            height: 68,
            paddingHorizontal: 14,
            borderRadius: 14,
            borderWidth: 1,
            borderColor: paletteToken("border"),
            backgroundColor: paletteToken("card"),
            flexShrink: 0,
          }}
        >
          <Pulse
            id={`mcp-skel-${index}-icon`}
            style={{ width: 36, height: 36, borderRadius: 10, flexShrink: 0 }}
          />
          <View style={{ display: "flex", flexDirection: "column", flex: 1, minWidth: 0, gap: 6 }}>
            <Pulse
              id={`mcp-skel-${index}-name`}
              style={{ width: "32%", height: 14, borderRadius: 6 }}
            />
            <Pulse
              id={`mcp-skel-${index}-cmd`}
              secondary
              style={{ width: "58%", height: 12, borderRadius: 5 }}
            />
          </View>
          <Pulse
            id={`mcp-skel-${index}-switch`}
            secondary
            style={{ width: 38, height: 22, borderRadius: 11, flexShrink: 0 }}
          />
        </View>
      ))}
    </View>
  );
}

function WarningStrip(props: { state: McpState }): JSX.Element {
  const expanded = signal(false);
  const surfaceBg = () =>
    isLight() ? paletteToken("warn_bg") : hexAlpha(paletteToken("warn"), 0.08);
  const surfaceBorder = () =>
    isLight() ? paletteToken("warn_border") : hexAlpha(paletteToken("warn"), 0.28);

  return (
    <View
      testID="mcp-warnings-banner"
      style={{
        marginHorizontal: PAGE_PAD,
        marginTop: 10,
      }}
    >
      <If
        when={props.state.warnings().length > 1}
        else={
          <View
            style={{
              display: "flex",
              flexDirection: "row",
              alignItems: "center",
              gap: 8,
              paddingHorizontal: 12,
              paddingVertical: 8,
              borderRadius: 12,
              borderWidth: 1,
              borderColor: surfaceBorder(),
              backgroundColor: surfaceBg(),
            }}
          >
            <Icon name="alertTriangle" size={14} color={paletteToken("warn")} />
            <Text
              style={{
                flex: 1,
                minWidth: 0,
                fontSize: 11,
                lineHeight: 18,
                color: paletteToken("warn"),
              }}
            >
              {props.state.warnings()[0]
                ? `${ms().warningsTitle} · [${props.state.warnings()[0].agentId}] ${props.state.warnings()[0].message}`
                : ms().warningsTitle}
            </Text>
            <RetrySyncButton state={props.state} />
          </View>
        }
      >
        <View
          style={{
            borderRadius: 12,
            borderWidth: 1,
            borderColor: surfaceBorder(),
            backgroundColor: surfaceBg(),
            overflow: "hidden",
          }}
        >
          <View
            testID="mcp-warnings-toggle"
            role="button"
            accessibilityState={{ expanded: expanded() }}
            style={{
              display: "flex",
              flexDirection: "row",
              alignItems: "center",
              gap: 8,
              height: 36,
              paddingHorizontal: 12,
              cursor: "pointer",
            }}
            hoverStyle={{ opacity: 0.9 }}
            onPress={() => expanded.set(!expanded())}
          >
            <Icon name="alertTriangle" size={14} color={paletteToken("warn")} />
            <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("warn") }}>
              {ms().warningsTitle}
            </Text>
            <Text
              style={{
                fontSize: 10,
                fontFamily: "monospace",
                fontVariant: ["tabular-nums"],
                color: paletteToken("warn"),
              }}
            >
              {`${props.state.warnings().length}`}
            </Text>
            <View style={{ flex: 1, minWidth: 0 }} />
            <RetrySyncButton state={props.state} />
            <RotatingChevron
              open={expanded()}
              base="down"
              size={12}
              color={paletteToken("warn")}
            />
          </View>
          <If when={expanded()}>
            <View
              style={{
                display: "flex",
                flexDirection: "column",
                gap: 4,
                paddingHorizontal: 12,
                paddingBottom: 8,
                paddingTop: 4,
                borderTopWidth: 1,
                borderTopColor: surfaceBorder(),
              }}
            >
              <Each of={props.state.warnings()} key="index">
                {(w: () => SyncWarning) => (
                  <Text
                    style={{
                      fontSize: 10,
                      lineHeight: 16,
                      color: paletteToken("fg_muted"),
                      numberOfLines: 2,
                      textOverflow: "ellipsis",
                    }}
                  >
                    {`[${w().agentId}] ${w().message}`}
                  </Text>
                )}
              </Each>
            </View>
          </If>
        </View>
      </If>
    </View>
  );
}

function RetrySyncButton(props: { state: McpState }): JSX.Element {
  return (
    <View
      testID="mcp-warnings-retry"
      role="button"
      style={{
        height: 24,
        paddingHorizontal: 8,
        borderRadius: 6,
        borderWidth: 1,
        borderColor: paletteToken("warn_border"),
        backgroundColor: paletteToken("card"),
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        flexShrink: 0,
        cursor: "pointer",
      }}
      hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
      onPress={() => void props.state.syncAll()}
    >
      <Text style={{ fontSize: 10, fontWeight: "500", color: paletteToken("warn") }}>
        {ms().warningsRetrySync}
      </Text>
    </View>
  );
}

/** Floating bottom batch action pill matching `my_skills/selectionBarSlot.tsx`. */
function McpSelectionBar(props: { state: McpState }): JSX.Element {
  const floatMotion = createFloatMotion("bottom");
  cleanup(() => floatMotion.stop());

  const count = () => props.state.selectedNames().length;
  const allSelected = () => {
    const filtered = props.state.filteredServers();
    const sel = props.state.selectedSet();
    return filtered.length > 0 && filtered.every((s) => sel.has(s.name));
  };

  return (
    <View
      testID="mcp-batch-bar"
      style={{
        position: "absolute",
        bottom: 14,
        left: 0,
        right: 0,
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        zIndex: 20,
      }}
    >
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 4,
          paddingLeft: 6,
          paddingRight: 8,
          paddingVertical: 6,
          borderRadius: 999,
          borderWidth: 1,
          ...glassSurface("pill"),
          ...floatMotion.style,
        }}
      >
        <View
          style={{
            paddingHorizontal: 10,
            paddingVertical: 3,
            borderRadius: 999,
            backgroundColor: paletteToken("accent"),
            flexShrink: 0,
          }}
        >
          <Text
            style={{
              fontSize: 11,
              fontWeight: "600",
              fontVariant: ["tabular-nums"],
              color: paletteToken("on_accent"),
            }}
          >
            {`${ms().batchSelectedCount} ${count()}`}
          </Text>
        </View>

        <PillButton
          testID="mcp-batch-select-all"
          glyph={allSelected() ? "squareCheck" : "square"}
          label={ms().batchSelectAll}
          onPress={() => props.state.selectAllFiltered()}
        />
        <PillButton
          testID="mcp-batch-clear"
          label={ms().batchClear}
          disabled={count() === 0}
          onPress={() => props.state.clearSelection()}
        />

        <View
          style={{
            width: 1,
            height: 16,
            marginHorizontal: 2,
            backgroundColor: glassDividerColor(),
          }}
        />

        <PillButton
          testID="mcp-batch-enable"
          label={ms().batchEnable}
          disabled={count() === 0}
          onPress={() => void props.state.batchSetPaused(false)}
        />
        <PillButton
          testID="mcp-batch-pause"
          label={ms().batchPause}
          disabled={count() === 0}
          onPress={() => void props.state.batchSetPaused(true)}
        />
        <PillButton
          testID="mcp-batch-delete"
          glyph="trash"
          label={ms().batchDelete}
          danger
          disabled={count() === 0}
          onPress={() =>
            openConfirm({
              title: ms().batchDeleteConfirmTitle,
              body: ms().batchDeleteConfirmBody,
              okText: ms().batchDeleteConfirmOk,
              danger: true,
              onOk: () => {
                void props.state.batchRemoveSelected();
              },
            })
          }
        />

        <View
          style={{
            width: 1,
            height: 16,
            marginHorizontal: 2,
            backgroundColor: glassDividerColor(),
          }}
        />

        <View
          testID="mcp-batch-done"
          role="button"
          tooltip={<Tip text={ms().batchDoneBtn} />}
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "center",
            height: 26,
            paddingHorizontal: 8,
            borderRadius: 999,
            cursor: "pointer",
          }}
          hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
          onPress={() => props.state.toggleSelectMode()}
        >
          <Icon name="x" size={13} color={paletteToken("fg_muted")} />
        </View>
      </View>
    </View>
  );
}

function PillButton(props: {
  testID: string;
  glyph?: "square" | "squareCheck" | "trash";
  label: string;
  danger?: boolean;
  disabled?: boolean;
  onPress: () => void;
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      role="button"
      accessibilityState={{ disabled: props.disabled === true }}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        gap: 5,
        height: 26,
        paddingHorizontal: 9,
        borderRadius: 999,
        opacity: props.disabled ? 0.45 : 1,
        cursor: props.disabled ? "default" : "pointer",
        flexShrink: 0,
      }}
      hoverStyle={
        props.disabled
          ? undefined
          : {
              backgroundColor: props.danger
                ? paletteToken("danger_bg")
                : paletteToken("panel_hover"),
            }
      }
      onPress={() => {
        if (!props.disabled) props.onPress();
      }}
    >
      <If when={props.glyph !== undefined}>
        <Icon
          name={props.glyph!}
          size={12}
          color={props.danger ? paletteToken("danger_fg") : paletteToken("fg_muted")}
        />
      </If>
      <Text
        style={{
          fontSize: 11,
          fontWeight: "500",
          color: props.danger ? paletteToken("danger_fg") : paletteToken("fg"),
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}

function EmptyManagedState(props: { state: McpState }): JSX.Element {
  return (
    <View
      testID="mcp-empty-state"
      style={{
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        flex: 1,
        gap: 10,
        paddingHorizontal: 24,
      }}
    >
      <View
        style={{
          width: 52,
          height: 52,
          borderRadius: 999,
          borderWidth: 1,
          ...glassSurface("pill", { shadow: false }),
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <Icon name="server" size={22} color={paletteToken("fg_muted")} />
      </View>
      <Text style={{ fontSize: 15, fontWeight: "600", color: paletteToken("fg") }}>
        {ms().emptyManagedTitle}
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
        {ms().emptyManagedBody}
      </Text>
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
          marginTop: 4,
        }}
      >
        <View
          testID="mcp-empty-store"
          role="button"
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 6,
            paddingHorizontal: 14,
            height: 32,
            borderRadius: 8,
            borderWidth: 1,
            ...glassSurface("primary"),
            cursor: "pointer",
          }}
          hoverStyle={glassHover("primary")}
          onPress={() => {
            props.state.tab.set("store");
            if (props.state.storeItems().length === 0) {
              void props.state.searchStore();
            }
          }}
        >
          <Icon name="store" size={14} color={paletteToken("on_accent")} />
          <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("on_accent") }}>
            {ms().emptyStoreBtn}
          </Text>
        </View>
        <View
          testID="mcp-empty-new"
          role="button"
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 6,
            paddingHorizontal: 14,
            height: 32,
            borderRadius: 8,
            borderWidth: 1,
            ...glassSurface("well"),
            cursor: "pointer",
          }}
          hoverStyle={glassHover("well")}
          onPress={() => props.state.openNewModal("paste")}
        >
          <Icon name="plus" size={14} color={paletteToken("fg_muted")} />
          <Text style={{ fontSize: 11, fontWeight: "500", color: paletteToken("fg") }}>
            {ms().emptyAddBtn}
          </Text>
        </View>
      </View>
    </View>
  );
}
