// 账号页悬浮圆角工具栏（搜索 / 三态视图 / 筛选 / 排序 / + / 全部刷新 / 隐私）。
// 每个控件都来自 chrome/toolbar.tsx 的统一工具栏尺度（BAR_H 32 / BAR_RADIUS
// 10 / BAR_FONT 12 / BAR_ICON 14）：账号页不再自绘按钮，尺寸与「我的技能」
// 等其余五页逐像素一致。批量选择条见 selectionBar.tsx；下拉弹层复用
// Overlay 锚定模式与共享的 BarMenuPanel / BarMenuRow。

import { Overlay, Scroll, Text, View, computed, signal, type JSX, type ViewRef } from "nsh";
import { BarMenuPanel, BarMenuRow, BarMenuTrigger } from "../../chrome/barMenu";
import { Icon } from "../../chrome/icons";
import { glassHover, glassSurface } from "../../chrome/liquidGlass";
import { motionTransition, pressScaleStyle } from "../../chrome/motion";
import { Tip } from "../../chrome/tooltip";
import {
  BAR_H,
  BAR_ICON,
  BAR_RADIUS,
  BAR_SLOT_GAP,
  BAR_SLOT_H,
  BAR_SLOT_PAD,
  BAR_SLOT_RADIUS,
  BAR_SLOT_W,
  BarIconButton,
  BarSearchInput,
} from "../../chrome/toolbar";
import { isLight, paletteToken } from "../../services/themeMode";
import { t, tf } from "../../services/translation";
import { hasActiveAccountOrder } from "./accountOrder";
import {
  planKind,
  planOf,
  type AccountFilter,
  type AccountSortBy,
  type AccountViewMode,
} from "./logic";
import { AUTO_REFRESH_OPTIONS } from "./autoRefresh";
import type { AccountsState } from "./state";
import type { AccountView } from "./types";

const PLAN_FILTERS: AccountFilter[] = [
  "ultra",
  "pro",
  "plus",
  "lite",
  "team",
  "enterprise",
  "free",
];
const SORT_OPTIONS: AccountSortBy[] = ["default", "quota", "last_used", "created_at"];

function filterLabel(filter: AccountFilter, totalCount: number): string {
  switch (filter) {
    case "all":
      return tf("accountsPage.filterAll", { count: totalCount });
    case "reauth":
      return t("accountsPage.filterReauth");
    case "error":
      return t("accountsPage.filterQuotaError");
    default:
      return filter.toUpperCase();
  }
}

function sortLabel(sortBy: AccountSortBy): string {
  switch (sortBy) {
    case "default":
      return t("accountsPage.sortDefault");
    case "quota":
      return t("accountsPage.sortQuota");
    case "last_used":
      return t("accountsPage.sortLastUsed");
    case "created_at":
      return t("accountsPage.sortCreatedAt");
  }
}

/** 悬浮圆角工具栏：与 PageBar 共用卡片几何，控件全部走 BAR_* 尺度。 */
export function AccountsToolbar(props: {
  state: AccountsState;
  agentId: string;
  totalCount: number;
  allAgentRows: AccountView[];
}): JSX.Element {
  const state = props.state;
  return (
    <View
      testID="acct-toolbar"
      desktop={{ windowDrag: true }}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        flexWrap: "wrap",
        gap: 10,
        flex: 1,
        minWidth: 0,
        ...glassSurface("toolbar"),
      }}
    >
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          flexWrap: "wrap",
          gap: 8,
          flexShrink: 1,
          minWidth: 0,
        }}
      >
        <SearchBox state={state} />
        <ViewModeSwitch state={state} />
        <FilterMenuButton
          state={state}
          totalCount={props.totalCount}
          allAgentRows={props.allAgentRows}
        />
        <SortMenuButton
          state={state}
          agentId={props.agentId}
          allAgentRows={props.allAgentRows}
        />
        <SortDirButton state={state} />
      </View>

      <View
        testID="accounts-toolbar-drag"
        style={{ flex: 1, minWidth: 16, height: BAR_H }}
      />

      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
          flexShrink: 0,
        }}
      >
        <BarIconButton
          testID="acct-toolbar-add"
          glyph="plus"
          tone="primary"
          tip={t("accountsPage.addAccount")}
          onPress={() => state.openAdd(props.agentId)}
        />

        <AutoRefreshMenuButton state={state} />

        <BarIconButton
          testID="acct-toolbar-refresh-all"
          glyph="refresh"
          label={t("accountsPage.refreshAll")}
          tip={() =>
            state.batchRefreshing()
              ? t("accountsPage.refreshingAll")
              : t("accountsPage.refreshAll")
          }
          loading={state.batchRefreshing()}
          disabled={
            props.totalCount === 0 ||
            state.busyId() !== null ||
            state.batchBusy() !== null ||
            state.batchRefreshing()
          }
          onPress={() => state.refreshAll()}
        />

        <BarIconButton
          testID="acct-toolbar-privacy"
          glyph={state.privacyMode() ? "eyeOff" : "eye"}
          label={state.privacyMode() ? t("accountsPage.privacyShow") : t("accountsPage.privacyHide")}
          tip={() =>
            state.privacyMode()
              ? t("accountsPage.privacyShow")
              : t("accountsPage.privacyHide")
          }
          active={state.privacyMode()}
          onPress={() => state.togglePrivacy()}
        />
      </View>
    </View>
  );
}

function SearchBox(props: { state: AccountsState }): JSX.Element {
  const state = props.state;
  return (
    <BarSearchInput
      boxTestID="acct-search"
      inputTestID="acct-search-input"
      clearTestID="acct-search-clear"
      value={state.searchQuery()}
      placeholder={t("accountsPage.searchPlaceholder")}
      onChange={(next) => state.searchQuery.set(next)}
    />
  );
}

function ViewModeSwitch(props: { state: AccountsState }): JSX.Element {
  const modes: {
    mode: AccountViewMode;
    icon: "rows3" | "list" | "layoutGrid";
    labelKey: "accountsPage.viewCompact" | "accountsPage.viewList" | "accountsPage.viewGrid";
  }[] = [
    { mode: "compact", icon: "rows3", labelKey: "accountsPage.viewCompact" },
    { mode: "list", icon: "list", labelKey: "accountsPage.viewList" },
    { mode: "grid", icon: "layoutGrid", labelKey: "accountsPage.viewGrid" },
  ];
  const thumbStride = BAR_SLOT_W + BAR_SLOT_GAP;
  const activeIndex = () => {
    const cur = props.state.viewMode();
    return cur === "compact" ? 0 : cur === "list" ? 1 : 2;
  };
  return (
    <View
      role="tablist"
      desktop={{ windowDrag: false }}
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        height: BAR_H,
        borderRadius: BAR_RADIUS,
        borderWidth: 1,
        ...glassSurface("well"),
        padding: BAR_SLOT_PAD,
        gap: BAR_SLOT_GAP,
        flexShrink: 0,
      }}
    >
      <View
        style={{
          position: "absolute",
          top: BAR_SLOT_PAD,
          left: BAR_SLOT_PAD,
          width: BAR_SLOT_W,
          height: BAR_SLOT_H,
          borderRadius: BAR_SLOT_RADIUS,
          borderWidth: 1,
          ...glassSurface("capsule"),
          pointerEvents: "none",
          transform: `translateX(${activeIndex() * thumbStride}px)`,
          ...motionTransition(),
        }}
      />
      {modes.map((entry) => (
        <ViewModeSlot
          testID={`acct-view-${entry.mode}`}
          icon={entry.icon}
          labelKey={entry.labelKey}
          selected={props.state.viewMode() === entry.mode}
          onPress={() => props.state.viewMode.set(entry.mode)}
        />
      ))}
    </View>
  );
}

function ViewModeSlot(props: {
  testID: string;
  icon: "rows3" | "list" | "layoutGrid";
  labelKey: "accountsPage.viewCompact" | "accountsPage.viewList" | "accountsPage.viewGrid";
  selected: boolean;
  onPress: () => void;
}): JSX.Element {
  const hovered = signal(false);
  return (
    <View
      testID={props.testID}
      role="tab"
      accessibilityLabel={t(props.labelKey)}
      accessibilityState={{ selected: props.selected }}
      tooltip={hovered() ? <Tip text={t(props.labelKey)} /> : undefined}
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => hovered.set(false)}
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        width: BAR_SLOT_W,
        height: BAR_SLOT_H,
        borderRadius: BAR_SLOT_RADIUS,
        cursor: "pointer",
        flexShrink: 0,
        backgroundColor: "transparent",
      }}
      hoverStyle={props.selected ? undefined : glassHover("ghost")}
      activeStyle={
        props.selected
          ? undefined
          : { ...glassHover("ghost"), ...pressScaleStyle(0.94) }
      }
      focusVisibleStyle={{
        outlineWidth: 2,
        outlineColor: paletteToken("accent"),
        outlineOffset: 1,
      }}
      onPress={props.onPress}
    >
      <Icon
        name={props.icon}
        size={BAR_ICON}
        color={
          props.selected
            ? isLight()
              ? paletteToken("accent")
              : paletteToken("fg")
            : paletteToken("fg_muted")
        }
      />
    </View>
  );
}

function FilterMenuButton(props: {
  state: AccountsState;
  totalCount: number;
  allAgentRows: AccountView[];
}): JSX.Element {
  const menuOpen = signal(false);
  const triggerRef = signal<ViewRef | null>(null);
  const filterOptions = computed(() => {
    if (!menuOpen()) return [];
    const rows = props.allAgentRows;
    const tierCounts = new Map<AccountFilter, number>();
    let reauthCount = 0;
    let errorCount = 0;
    for (const row of rows) {
      if (row.requiresReauth) reauthCount += 1;
      if ((row.usage?.error ?? "").trim().length > 0) errorCount += 1;
      const kind = planKind(planOf(row));
      const bucket: AccountFilter | null =
        kind === "ultra" || kind === "ultra_lite"
          ? "ultra"
          : kind === "pro_lite" || kind === "none"
            ? null
            : kind;
      if (bucket !== null) {
        tierCounts.set(bucket, (tierCounts.get(bucket) ?? 0) + 1);
      }
    }
    const options: { key: AccountFilter; label: string; count?: number }[] = [
      {
        key: "all",
        label: tf("accountsPage.allCount", { count: props.totalCount }),
      },
    ];
    for (const tier of PLAN_FILTERS) {
      const count = tierCounts.get(tier) ?? 0;
      if (count > 0) {
        options.push({ key: tier, label: tier.toUpperCase(), count });
      }
    }
    options.push({
      key: "reauth",
      label: t("accountsPage.filterReauth"),
      count: reauthCount,
    });
    options.push({
      key: "error",
      label: t("accountsPage.filterQuotaError"),
      count: errorCount,
    });
    return options;
  });

  return (
    <View style={{ position: "relative", flexShrink: 0, display: "flex" }}>
      <View
        ref={(node) => {
          triggerRef.set(node);
        }}
      >
        <BarMenuTrigger
          testID="acct-filter-trigger"
          glyph="listFilter"
          label={() => filterLabel(props.state.filter(), props.totalCount)}
          active={() => props.state.filter() !== "all"}
          onPress={() => menuOpen.update((open) => !open)}
        />
      </View>

      <If when={menuOpen()}>
        <Overlay
          anchor={triggerRef()}
          placement="bottom"
          align="start"
          offset={6}
          onPressOutside={() => menuOpen.set(false)}
          onCancel={() => menuOpen.set(false)}
        >
          <BarMenuPanel testID="acct-filter-panel">
            <Each of={filterOptions()} key={(opt) => opt.key}>
              {(opt) => (
                <BarMenuRow
                  testID={`acct-filter-opt-${opt().key}`}
                  label={opt().label}
                  count={opt().count}
                  active={props.state.filter() === opt().key}
                  onPress={() => {
                    props.state.filter.set(opt().key);
                    menuOpen.set(false);
                  }}
                />
              )}
            </Each>
          </BarMenuPanel>
        </Overlay>
      </If>
    </View>
  );
}

function SortMenuButton(props: {
  state: AccountsState;
  agentId: string;
  allAgentRows: AccountView[];
}): JSX.Element {
  const menuOpen = signal(false);
  const triggerRef = signal<ViewRef | null>(null);
  const triggerLabel = (): string => {
    const current = props.state.sortBy();
    if (
      current === "default" &&
      hasActiveAccountOrder(props.allAgentRows, props.state.accountOrder()[props.agentId])
    ) {
      return t("accountsPage.sortCustom");
    }
    return sortLabel(current);
  };
  return (
    <View style={{ position: "relative", flexShrink: 0, display: "flex" }}>
      <View
        ref={(node) => {
          triggerRef.set(node);
        }}
      >
        <BarMenuTrigger
          testID="acct-sort-trigger"
          glyph="arrowUpDown"
          label={triggerLabel}
          active={() => props.state.sortBy() !== "default"}
          onPress={() => menuOpen.update((open) => !open)}
        />
      </View>

      <If when={menuOpen()}>
        <Overlay
          anchor={triggerRef()}
          placement="bottom"
          align="start"
          offset={6}
          onPressOutside={() => menuOpen.set(false)}
          onCancel={() => menuOpen.set(false)}
        >
          <BarMenuPanel testID="acct-sort-panel">
            {SORT_OPTIONS.map((option) => (
              <BarMenuRow
                testID={`acct-sort-opt-${option}`}
                label={sortLabel(option)}
                active={props.state.sortBy() === option}
                onPress={() => {
                  props.state.sortBy.set(option);
                  menuOpen.set(false);
                }}
              />
            ))}
          </BarMenuPanel>
        </Overlay>
      </If>
    </View>
  );
}

function SortDirButton(props: { state: AccountsState }): JSX.Element {
  return (
    <BarIconButton
      testID="acct-sort-dir"
      glyph={props.state.sortDir() === "desc" ? "arrowDown" : "arrowUp"}
      label={props.state.sortDir() === "desc" ? t("accountsPage.sortDesc") : t("accountsPage.sortAsc")}
      tip={() =>
        props.state.sortDir() === "desc" ? t("accountsPage.sortDesc") : t("accountsPage.sortAsc")
      }
      onPress={() => props.state.toggleSortDir()}
    />
  );
}

function formatAutoRefreshOption(ms: number | null): string {
  if (ms === null) return t("accountsPage.autoRefreshMenuOff");
  if (ms < 60_000) return tf("accountsPage.autoRefreshSec", { n: Math.round(ms / 1000) });
  return tf("accountsPage.autoRefreshMin", { n: Math.round(ms / 60_000) });
}

function autoRefreshTriggerLabel(ms: number | null): string {
  if (ms === null) return t("accountsPage.autoRefreshOff");
  return tf("accountsPage.autoRefreshLabel", { label: formatAutoRefreshOption(ms) });
}

function TrayAutoRefreshTrigger(props: {
  testID: string;
  label: () => string;
  tip: () => string;
  active: () => boolean;
  open: () => boolean;
  onPress: () => void;
}): JSX.Element {
  const hovered = signal(false);
  return (
    <View
      tooltip={hovered() && !props.open() ? <Tip text={props.tip()} /> : undefined}
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => hovered.set(false)}
    >
      <View
        testID={props.testID}
        role="button"
        accessibilityLabel={props.label()}
        accessibilityState={{ expanded: props.open() }}
        desktop={{ windowDrag: false }}
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 4,
          height: 24,
          paddingHorizontal: 7,
          borderRadius: 6,
          backgroundColor: props.open() ? paletteToken("panel_active") : "transparent",
          cursor: "pointer",
          flexShrink: 0,
        }}
        hoverStyle={props.open() ? { backgroundColor: paletteToken("panel_active") } : glassHover("ghost")}
        activeStyle={{ backgroundColor: paletteToken("panel_active") }}
        focusVisibleStyle={{
          outlineWidth: 2,
          outlineColor: paletteToken("accent"),
          outlineOffset: 1,
        }}
        onPress={props.onPress}
      >
        <Icon
          name="clock"
          size={11}
          color={props.active() ? paletteToken("fg_muted") : paletteToken("fg_faint")}
        />
        <Text
          style={{
            fontSize: 10,
            fontWeight: "600",
            fontVariant: "tabular-nums",
            color: props.active() ? paletteToken("fg_muted") : paletteToken("fg_faint"),
          }}
        >
          {props.label()}
        </Text>
        <Icon name="chevronDown" size={10} color={paletteToken("fg_faint")} />
      </View>
    </View>
  );
}

export function AutoRefreshMenuButton(props: { state: AccountsState; inTray?: boolean }): JSX.Element {
  const menuOpen = signal(false);
  const triggerRef = signal<ViewRef | null>(null);
  const availableHeight = signal<number | undefined>(undefined);
  const id = () => (props.inTray ? "quota-popover-auto" : "acct-auto-refresh");
  return (
    <View style={{ position: "relative", flexShrink: 0, display: "flex" }}>
      <View
        ref={(node) => {
          triggerRef.set(node);
        }}
      >
        <If
          when={Boolean(props.inTray)}
          else={
            <BarMenuTrigger
              testID={`${id()}-trigger`}
              glyph="clock"
              label={() => autoRefreshTriggerLabel(props.state.autoRefreshInterval())}
              tip={() => t("accountsPage.autoRefreshMenuTip")}
              active={() => props.state.autoRefreshInterval() !== null}
              onPress={() => menuOpen.update((open) => !open)}
            />
          }
        >
          <TrayAutoRefreshTrigger
            testID={`${id()}-trigger`}
            label={() => autoRefreshTriggerLabel(props.state.autoRefreshInterval())}
            tip={() => t("accountsPage.autoRefreshMenuTip")}
            active={() => props.state.autoRefreshInterval() !== null}
            open={() => menuOpen()}
            onPress={() => menuOpen.update((open) => !open)}
          />
        </If>
      </View>

      <If when={menuOpen()}>
        <Overlay
          anchor={triggerRef()}
          placement={props.inTray ? "top" : "bottom"}
          align={props.inTray ? "start" : "end"}
          offset={6}
          onPosition={(position) => availableHeight.set(position.available.height)}
          onPressOutside={() => menuOpen.set(false)}
          onCancel={() => menuOpen.set(false)}
        >
          <BarMenuPanel testID={`${id()}-panel`} maxHeight={availableHeight()}>
            <Scroll
              testID={`${id()}-scroll`}
              style={{ minHeight: 0, flexShrink: 1 }}
              contentStyle={{ display: "flex", flexDirection: "column", gap: 2 }}
            >
              <Each of={AUTO_REFRESH_OPTIONS} key={(opt) => String(opt ?? "off")}>
                {(opt) => (
                  <BarMenuRow
                    testID={`${id()}-opt-${opt() ?? "off"}`}
                    label={formatAutoRefreshOption(opt())}
                    active={props.state.autoRefreshInterval() === opt()}
                    onPress={() => {
                      props.state.setAutoRefreshInterval(opt());
                      menuOpen.set(false);
                    }}
                  />
                )}
              </Each>
              <If when={props.state.autoRefreshInterval() !== null}>
                <View
                  testID={`${id()}-preview`}
                  style={{
                    paddingHorizontal: 10,
                    paddingTop: 6,
                    paddingBottom: 4,
                    borderTopWidth: 1,
                    borderTopColor: paletteToken("border_soft"),
                  }}
                >
                  <Text style={{ fontSize: 10, color: paletteToken("fg_muted") }}>
                    {(() => {
                      const step = props.state.autoRefreshStepSeconds();
                      const count = props.state.autoRefreshEligibleCount();
                      return step !== null
                        ? tf("accountsPage.autoRefreshPreview", { count, step })
                        : t("accountsPage.autoRefreshNoneEligible");
                    })()}
                  </Text>
                </View>
              </If>
            </Scroll>
          </BarMenuPanel>
        </Overlay>
      </If>
    </View>
  );
}

export { AccountSelectionBar } from "./selectionBar";
