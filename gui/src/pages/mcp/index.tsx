import { Overlay, Text, View, computed, effect, signal, type JSX, type ViewRef } from "nsh";
import { DETAIL_COLUMN_W } from "../../layout";
import { currentPage, shellPanelInnerWidth } from "../../shell/nav";
import { paletteToken } from "../../services/themeMode";
import { t } from "../../services/translation";
import {
  BAR_FONT,
  BAR_GAP,
  BAR_ICON,
  BAR_SLOT_RADIUS,
  BarIconButton,
  BarPrimary,
  BarSearchInput,
  BarSegmentSlot,
  BarSegmented,
  PageBar,
  WorkspacePane,
} from "../../chrome/toolbar";
import { BAR_MENU_GLYPH, BAR_MENU_ROW_H, BAR_MENU_W, BarMenuPanel } from "../../chrome/barMenu";
import { openConfirm } from "../../chrome/dialog";
import { Icon, type IconName } from "../../chrome/icons";
import { crossfadeTransition } from "../../chrome/motion";
import { Sheet } from "../../chrome/sheet";
import { McpCallsView } from "./callsView";
import { realMcpBridge } from "./bridge";
import { McpDetailDrawer } from "./detailDrawer";
import { McpModalHost } from "./editorModal";
import { McpLibraryPane } from "./libraryPane";
import { ms } from "./mcpStrings";
import { ProjectSnippetsView } from "./projectSnippets";
import { createMcpState, type McpState } from "./state";
import { McpStoreView } from "./storeView";

const pageState = createMcpState(realMcpBridge);

export function McpPage(): JSX.Element {
  return <McpWorkbench state={pageState} active={() => currentPage() === "mcp"} />;
}

function McpScopePane(props: {
  shown: () => boolean;
  width: () => number | undefined;
  children: JSX.Element;
}): JSX.Element {
  return (
    <View
      style={{
        position: "absolute",
        top: 0,
        left: 0,
        bottom: 0,
        width: props.width() ?? "100%",
        display: "flex",
        flexDirection: "column",
        opacity: props.shown() ? 1 : 0,
        pointerEvents: props.shown() ? "auto" : "none",
        // Layers stack in DOM order; a per-toggle zIndex is a layout key that
        // re-orders the native stacking and costs ~25 ms of apply per switch
        // (docs/errors.md, 2026-12-04).
        ...crossfadeTransition(),
      }}
    >
      {props.children}
    </View>
  );
}

export function McpWorkbench(props: {
  state: McpState;
  active?: () => boolean;
}): JSX.Element {
  const visitedStore = signal(props.state.tab() === "store");
  const visitedProject = signal(props.state.tab() === "project");
  const visitedCalls = signal(props.state.tab() === "calls");
  const showSearch = computed(
    () => props.state.tab() === "managed" || props.state.tab() === "store",
  );

  effect(() => {
    const isActive = props.active ? props.active() : true;
    props.state.pageActive.set(isActive);
    if (isActive) {
      void props.state.ensureStarted();
    }
  });

  effect(() => {
    const cur = props.state.tab();
    if (cur === "store" && !visitedStore()) visitedStore.set(true);
    if (cur === "project" && !visitedProject()) visitedProject.set(true);
    if (cur === "calls" && !visitedCalls()) visitedCalls.set(true);
  });

  const isPageActive = (): boolean => (props.active ? props.active() : true);
  const managedPaneW = computed<number | undefined>((prev) => {
    const w = shellPanelInnerWidth();
    if (w <= 0) return undefined;
    const visible = isPageActive() && props.state.tab() === "managed";
    if (!visible && prev !== undefined) return prev;
    return Math.max(0, w - (props.state.selectedServer() !== null ? DETAIL_COLUMN_W : 0));
  });
  const storePaneW = computed<number | undefined>((prev) => {
    const w = shellPanelInnerWidth();
    if (w <= 0) return undefined;
    const visible = isPageActive() && props.state.tab() === "store";
    if (!visible && prev !== undefined) return prev;
    return w;
  });
  const projectPaneW = computed<number | undefined>((prev) => {
    const w = shellPanelInnerWidth();
    if (w <= 0) return undefined;
    const visible = isPageActive() && props.state.tab() === "project";
    if (!visible && prev !== undefined) return prev;
    return w;
  });
  const callsPaneW = computed<number | undefined>((prev) => {
    const w = shellPanelInnerWidth();
    if (w <= 0) return undefined;
    const visible = isPageActive() && props.state.tab() === "calls";
    if (!visible && prev !== undefined) return prev;
    return w;
  });

  return (
    <View
      testID="mcp-workbench"
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "column",
        flex: 1,
        minHeight: 0,
        width: "100%",
        height: "100%",
      }}
    >
      <PageBar
        dragId="mcp-toolbar-drag"
        titleExtras={[<McpTabBar state={props.state} />]}
        search={showSearch() ? <McpSearchBox state={props.state} /> : undefined}
        filters={[]}
        actions={[<McpBarActions state={props.state} />]}
      />

      <WorkspacePane testID="mcp-content">
        <View
          style={{
            position: "relative",
            flex: 1,
            minWidth: 0,
            minHeight: 0,
          }}
        >
          <McpScopePane shown={() => props.state.tab() === "managed"} width={managedPaneW}>
            <McpLibraryPane state={props.state} />
          </McpScopePane>
          <If when={visitedStore()}>
            <McpScopePane shown={() => props.state.tab() === "store"} width={storePaneW}>
              <McpStoreView
                state={props.state}
                active={() => isPageActive() && props.state.tab() === "store"}
              />
            </McpScopePane>
          </If>
          <If when={visitedProject()}>
            <McpScopePane shown={() => props.state.tab() === "project"} width={projectPaneW}>
              <ProjectSnippetsView state={props.state} />
            </McpScopePane>
          </If>
          <If when={visitedCalls()}>
            <McpScopePane shown={() => props.state.tab() === "calls"} width={callsPaneW}>
              <McpCallsView state={props.state} />
            </McpScopePane>
          </If>
        </View>

        <If when={props.state.tab() === "managed" && props.state.selectedServer() !== null}>
          <Sheet>
            <McpDetailDrawer state={props.state} />
          </Sheet>
        </If>
      </WorkspacePane>

      <McpModalHost state={props.state} />
    </View>
  );
}

function McpTabBar(props: { state: McpState }): JSX.Element {
  return (
    <BarSegmented
      testID="mcp-tabs"
      slots={[
        <BarSegmentSlot
          testID="mcp-tab-managed"
          tone="mode"
          label={ms().tabManaged}
          selected={props.state.tab() === "managed"}
          onPress={() => props.state.tab.set("managed")}
        />,
        <BarSegmentSlot
          testID="mcp-tab-store"
          tone="mode"
          label={ms().tabStore}
          selected={props.state.tab() === "store"}
          onPress={() => {
            props.state.tab.set("store");
            if (props.state.storeItems().length === 0) {
              void props.state.searchStore();
            }
          }}
        />,
        <BarSegmentSlot
          testID="mcp-tab-project"
          tone="mode"
          label={ms().tabProject}
          selected={props.state.tab() === "project"}
          onPress={() => {
            props.state.tab.set("project");
            void props.state.loadProjectSnippets();
          }}
        />,
        <BarSegmentSlot
          testID="mcp-calls-tab"
          tone="mode"
          label={ms().tabCalls}
          selected={props.state.tab() === "calls"}
          onPress={() => {
            props.state.tab.set("calls");
            void props.state.ensureCallsLoaded();
          }}
        />,
      ]}
    />
  );
}

function McpSearchBox(props: { state: McpState }): JSX.Element {
  return (
    <If
      when={props.state.tab() === "store"}
      else={
        <BarSearchInput
          inputTestID="mcp-search-input"
          clearTestID="mcp-search-clear"
          value={props.state.search()}
          placeholder={ms().searchManaged}
          onChange={(v) => props.state.search.set(v)}
        />
      }
    >
      <BarSearchInput
        inputTestID="mcp-store-search-input"
        clearTestID="mcp-store-search-clear"
        value={props.state.storeQuery()}
        placeholder={ms().searchStore}
        onChange={(v) => props.state.onStoreSearchInput(v)}
      />
    </If>
  );
}

/**
 * Context-aware right toolbar actions:
 * - Servers / Store: Overflow menu (`...`) + primary `Add` button
 * - Activity: `Refresh` + `Clear log`
 * - Project: clean (copy action lives in the snippet card)
 */
function McpBarActions(props: { state: McpState }): JSX.Element {
  return (
    <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 8 }}>
      <If when={props.state.tab() === "managed" || props.state.tab() === "store"}>
        <>
          <McpMoreMenu state={props.state} />
          <BarPrimary
            testID="mcp-btn-new"
            glyph="plus"
            label={ms().btnNew}
            disabled={props.state.busy()}
            onPress={() => props.state.openNewModal("paste")}
          />
        </>
      </If>

      <If when={props.state.tab() === "calls"}>
        <>
          <BarIconButton
            testID="mcp-calls-refresh"
            glyph="refresh"
            loading={props.state.activityLoading()}
            tip={ms().callsRefresh}
            onPress={() => void props.state.refreshCalls()}
          />
          <BarIconButton
            testID="mcp-calls-clear"
            glyph="trash"
            tip={ms().callsClear}
            onPress={() =>
              openConfirm({
                title: ms().callsClearConfirmTitle,
                body: ms().callsClearConfirmBody,
                okText: ms().callsClearConfirmOk,
                danger: true,
                onOk: () => {
                  void props.state.clearCalls();
                },
              })
            }
          />
        </>
      </If>
    </View>
  );
}

function McpMoreMenu(props: { state: McpState }): JSX.Element {
  const menuOpen = signal(false);
  const triggerRef = signal<ViewRef | null>(null);

  return (
    <View style={{ position: "relative", flexShrink: 0, display: "flex" }}>
      <View
        ref={(node) => {
          triggerRef.set(node);
        }}
      >
        <BarIconButton
          testID="mcp-btn-more"
          glyph="ellipsis"
          disabled={props.state.busy()}
          active={() => menuOpen()}
          tip={ms().btnMore}
          onPress={() => menuOpen.set(!menuOpen())}
        />
      </View>

      <If when={menuOpen()}>
        <Overlay
          anchor={triggerRef()}
          placement="bottom"
          align="end"
          offset={6}
          onPressOutside={() => menuOpen.set(false)}
          onCancel={() => menuOpen.set(false)}
        >
          <BarMenuPanel testID="mcp-more-menu">
            <MoreMenuItem
              testID="mcp-btn-sync"
              glyph="refresh"
              label={ms().btnSync}
              onPress={() => {
                menuOpen.set(false);
                void props.state.syncAll();
              }}
            />
            <If when={props.state.tab() === "managed"}>
              <>
                <MoreMenuItem
                  testID="mcp-btn-probe-all"
                  glyph="activity"
                  label={ms().libraryProbeAll}
                  onPress={() => {
                    menuOpen.set(false);
                    void props.state.probeAllServers();
                  }}
                />
                <MoreMenuItem
                  testID="mcp-sort-toggle"
                  glyph="arrowUpDown"
                  label={props.state.sortOrder() === "asc" ? ms().sortAsc : ms().sortDesc}
                  onPress={() => {
                    menuOpen.set(false);
                    props.state.sortOrder.set(props.state.sortOrder() === "asc" ? "desc" : "asc");
                  }}
                />
                <MoreMenuItem
                  testID="mcp-select-toggle"
                  glyph={props.state.selectionMode() ? "check" : "squareCheck"}
                  label={props.state.selectionMode() ? ms().cancelSelectBtn : ms().selectBtn}
                  active={props.state.selectionMode()}
                  onPress={() => {
                    menuOpen.set(false);
                    props.state.toggleSelectMode();
                  }}
                />
              </>
            </If>
            <View
              style={{
                height: 1,
                marginVertical: 2,
                backgroundColor: paletteToken("border_soft"),
              }}
            />
            <MoreMenuItem
              testID="mcp-btn-backups"
              glyph="rotateCcw"
              label={ms().btnBackups}
              onPress={() => {
                menuOpen.set(false);
                props.state.openBackupsModal();
              }}
            />
          </BarMenuPanel>
        </Overlay>
      </If>
    </View>
  );
}

function MoreMenuItem(props: {
  testID: string;
  glyph: IconName;
  label: string;
  active?: boolean;
  onPress: () => void;
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      role="button"
      accessibilityLabel={props.label}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        width: BAR_MENU_W - 12,
        height: BAR_MENU_ROW_H,
        paddingHorizontal: 8,
        gap: BAR_GAP,
        borderRadius: BAR_SLOT_RADIUS,
        cursor: "pointer",
        backgroundColor: props.active ? paletteToken("accent_soft") : "transparent",
      }}
      hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
      onPress={props.onPress}
    >
      <Icon
        name={props.glyph}
        size={BAR_MENU_GLYPH}
        color={props.active ? paletteToken("accent_fg") : paletteToken("fg_muted")}
      />
      <Text
        style={{
          flex: 1,
          minWidth: 0,
          fontSize: BAR_FONT,
          fontWeight: props.active ? "600" : "500",
          color: props.active ? paletteToken("accent_fg") : paletteToken("fg"),
          numberOfLines: 1,
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}
