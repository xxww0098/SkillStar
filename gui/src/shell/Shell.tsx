import {
  ErrorBoundary,
  Text,
  View,
  computed,
  effect,
  signal,
  untracked,
  type JSX,
} from "nsh";
import { realSettingsBridge } from "../pages/settings/bridge";
import { setLocale, normalizeLocale, locale } from "../services/locale";
import { paletteToken, setThemeMode } from "../services/themeMode";
import { t } from "../services/translation";
import { MySkillsPage } from "../pages/my_skills";
import { MarketplacePage } from "../pages/marketplace";
// Publisher drill-down: the marketplace wave's registered placeholder page
// (src/pages/marketplace/publisher/) — the publisher slice replaces that
// directory, never this file.
import { MarketPublisherPage } from "../pages/marketplace/publisher";
import { SkillCardsPage } from "../pages/skill_cards";
import { ProjectsPage } from "../pages/projects";
import { McpPage } from "../pages/mcp";
import { AccountsPage } from "../pages/accounts";
import { SettingsDialog } from "../pages/settings";
import { PANEL_BORDER_X, RAIL_COLLAPSED_W, RAIL_W, SHELL_GAP, TOOLBAR_H } from "../layout";
import {
  collapsed as railCollapsed,
  currentPage,
  railPage,
  setCurrentPage,
  settingsOpen,
  shellPanelInnerWidth,
  shellWidth,
  type PageId,
} from "./nav";
import {
  requestCreateGroup,
  requestThemeMode,
  selectPage,
  selectPublisher,
  type PublisherRef,
} from "./events";
import { CreateGroupDialogHost, openCreateGroup } from "../pages/skill_cards/createGroup";
import { Sidebar } from "./Sidebar";
import { NoticeBand } from "./notify";
import { JobBand } from "./jobBand";
import { PageBarLayout } from "./caption";
import { DialogHost } from "../chrome/dialog";
import { glassSurface } from "../chrome/liquidGlass";
import { crossfadeTransition } from "../chrome/motion";
import { CanvasBackdrop } from "./CanvasBackdrop";
import { GitHubSignInHost } from "../pages/my_skills/githubSignInSlot";

// The application shell — shell.rs parity.
//
// The sidebar and page bars share the canvas. Each page clips its content in a separate pane.
//
// Pages are KEEP-ALIVE: every page mounts once and switches by display, so
// page state survives navigation (GPUI's 7 live entities, shell.rs:382-424;
// the nsh DOM keeps each subtree alive natively). Pages never import each
// other — cross-page hops run over the event bus (events.ts), translated
// here exactly as Shell subscribes them in shell.rs:59-127.

/// Publisher payload for the pushed detail page. The marketplace wave
/// replaces this with the bridge-typed record.
export const currentPublisher = signal<PublisherRef | null>(null);

// Marketplace → publisher detail: neither side knows the other exists.
effect(() =>
  selectPublisher.subscribe((publisher) => {
    currentPublisher.set(publisher);
    setCurrentPage("publisher_detail");
  })
);

// Page-internal nav hops (empty-state CTAs, cross-page links).
effect(() => selectPage.subscribe((page) => setCurrentPage(page)));

// Page containers: mounted once, switched by display (keep-alive).
const PAGES: PageId[] = [
  "my_skills",
  "marketplace",
  "skill_cards",
  "projects",
  "mcp",
  "accounts",
  "publisher_detail",
];

function pageBody(page: PageId): JSX.Element {
  switch (page) {
    case "my_skills":
      return <MySkillsPage />;
    case "marketplace":
      return <MarketplacePage />;
    case "skill_cards":
      return <SkillCardsPage />;
    case "projects":
      return <ProjectsPage />;
    case "mcp":
      return <McpPage />;
    case "accounts":
      return <AccountsPage />;
    case "publisher_detail":
      return <MarketPublisherPage publisher={currentPublisher()} />;
  }
}

function seedBootPrefs(): void {
  try {
    const raw = realSettingsBridge.loadPrefs();
    setLocale(normalizeLocale(raw.language));
    setThemeMode(raw.background_style === "paper" ? "paper" : "current");
  } catch {
    // Keep default theme and locale when prefs are unavailable.
  }
}

export function Shell(): JSX.Element {
  return <ShellBody />;
}

function ShellBody(): JSX.Element {
  seedBootPrefs();
  const toolbarHeights = Object.fromEntries(PAGES.map((page) => [page, signal(TOOLBAR_H)] as const));
  const overlayTop = () => toolbarHeights[currentPage()]() + 12;
  const mountedPages = signal<Partial<Record<PageId, true>>>({ [untracked(currentPage)]: true });
  effect(() => {
    const page = currentPage();
    if (!untracked(() => mountedPages()[page])) {
      mountedPages.set({ ...untracked(mountedPages), [page]: true });
    }
  });
  effect(() =>
    requestCreateGroup.subscribe((request) => {
      openCreateGroup({ initialMembers: [...request.initialMembers] });
    }),
  );
  // The open settings form saves its own fields. While closed, preserve the other preferences on disk.
  effect(() =>
    requestThemeMode.subscribe((style) => {
      if (untracked(settingsOpen)) return;
      try {
        const prefs = realSettingsBridge.loadPrefs();
        realSettingsBridge.savePrefs({ ...prefs, background_style: style });
      } catch {
        // The theme still applies to this session when preferences are unavailable.
      }
    }),
  );
  const railW = () => (railCollapsed() ? RAIL_COLLAPSED_W : RAIL_W);
  return (
    <View
      style={{
        position: "relative",
        width: "100%",
        height: "100%",
      }}
      onLayout={(event) => {
        const w = event.bounds.size.width;
        if (w > 0 && w !== untracked(shellWidth)) shellWidth.set(w);
      }}
    >
      <CanvasBackdrop />

      {/* Top canvas drag band: covers the top SHELL_GAP strip above the main
          panel and the left/inter-pane/right canvas gutters across the header. */}
      <View
        testID="shell-top-drag"
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          right: 0,
          height: SHELL_GAP + TOOLBAR_H + 24,
        }}
        desktop={{ windowDrag: true }}
      />

      {/* The rail lane: bare on the canvas — the menu carries no slab of its
          own, only its rows' own controls. */}
      <View
        style={{
          position: "absolute",
          top: SHELL_GAP,
          left: SHELL_GAP,
          bottom: SHELL_GAP,
          width: railW(),
          overflow: "hidden",
        }}
      >
        <Sidebar />
      </View>

      <View
        style={{
          position: "absolute",
          top: SHELL_GAP,
          right: SHELL_GAP,
          bottom: SHELL_GAP,
          left: SHELL_GAP + railW() + SHELL_GAP,
          display: "flex",
          flexDirection: "column",
          overflow: "hidden",
        }}
      >
        <View style={{ position: "relative", flex: 1, minHeight: 0, width: "100%", height: "100%" }}>
          {PAGES.map((page) => {
            const active = () => currentPage() === page;
            // Freeze hidden keep-alive page containers at their last active pixel
            // width so sidebar collapse / window resize skips Taffy layout & text
            // re-measurement for all inactive pages; catches up synchronously on
            // activation in lockstep with createPaneWidth().
            const pageW = computed<number | undefined>((prev) => {
              const w = shellPanelInnerWidth();
              if (w <= 0) return undefined;
              if (!active() && prev !== undefined) return prev;
              return w + PANEL_BORDER_X;
            });
            return (
              <View
                testID={`page-${page}`}
                style={{
                  position: "absolute",
                  top: 0,
                  left: 0,
                  bottom: 0,
                  width: pageW() ?? "100%",
                  display: "flex",
                  flexDirection: "column",
                  opacity: active() ? 1 : 0,
                  pointerEvents: active() ? "auto" : "none",
                  // No zIndex here: it is a layout key that also re-orders the
                  // native stacking, so toggling it per switch cost ~23 ms of
                  // main-thread apply and dropped frames (docs/errors.md,
                  // 2026-12-04). The layers stack in DOM order and the
                  // crossfade's two alphas sum to 1, so the blend is the same.
                  ...crossfadeTransition(),
                }}
              >
                <If when={mountedPages()[page] === true}>
                  {() => (
                    <ErrorBoundary
                      fallback={(error, reset) => (
                        <ShellErrorFallback page={page} error={error} onReset={reset} />
                      )}
                    >
                      <PageBarLayout.Provider
                        value={(event) => toolbarHeights[page].set(event.bounds.size.height)}
                      >
                        {pageBody(page)}
                      </PageBarLayout.Provider>
                    </ErrorBoundary>
                  )}
                </If>
              </View>
            );
          })}
        </View>
        {/* The alert band floats over the page at the top center; last
            child, so it paints above the page. */}
        <NoticeBand top={overlayTop()} />
        <JobBand top={overlayTop()} />
        {/* Deck editor sits over the page pane, not inside a keep-alive page,
            so the skills selection bar can open it without importing that page. */}
        <CreateGroupDialogHost />
      </View>

      {/* Prompt dialogs & GitHub App device sign-in ride above everything. */}
      <GitHubSignInHost />
      <If when={settingsOpen()} else={<DialogHost />}>
        <SettingsDialog fallback={(error, reset) => (
          <ShellErrorFallback page="settings" error={error} onReset={reset} />
        )} />
      </If>
    </View>
  );
}

function formatBoundaryError(error: unknown): string {
  if (error instanceof Error) {
    return error.message || error.name || "Unknown error";
  }
  if (typeof error === "string" && error.trim().length > 0) {
    return error;
  }
  return String(error ?? "Unknown error");
}

/**
 * 壳层与页面级 `<ErrorBoundary>` 主题感知兜底视图，提供可恢复的「重试」重置按钮。
 */
export function ShellErrorFallback(props: {
  error: unknown;
  onReset: () => void;
  page?: PageId | "settings";
  compact?: boolean;
}): JSX.Element {
  const baseId = () =>
    props.page
      ? `page-error-${props.page}`
      : props.compact
        ? "tray-error-fallback"
        : "shell-error-fallback";
  const title = () => {
    if (locale() === "en") {
      return props.page ? "This view ran into an error" : "Something went wrong";
    }
    return props.page ? "页面渲染出现异常" : "界面渲染出现异常";
  };
  const detail = () => formatBoundaryError(props.error);
  const compact = () => props.compact === true;

  return (
    <View
      testID={baseId()}
      style={{
        flex: 1,
        width: "100%",
        height: "100%",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        padding: compact() ? 16 : 28,
        backgroundColor: paletteToken(compact() ? "card" : "panel"),
      }}
    >
      <View
        style={{
          width: compact() ? "100%" : 420,
          maxWidth: "100%",
          display: "flex",
          flexDirection: "column",
          gap: 10,
          padding: compact() ? 14 : 20,
          borderRadius: 16,
          borderWidth: 1,
          ...glassSurface("elevated"),
          borderColor: paletteToken("danger_border"),
        }}
      >
        <Text
          style={{
            fontSize: compact() ? 13 : 14,
            fontWeight: "600",
            color: paletteToken("danger_fg"),
          }}
        >
          {title()}
        </Text>
        <Text
          testID={`${baseId()}-message`}
          style={{
            fontSize: 11,
            lineHeight: 18,
            color: paletteToken("fg_muted"),
          }}
        >
          {detail()}
        </Text>
        <View
          style={{
            display: "flex",
            flexDirection: "row",
            justifyContent: "flex-end",
            marginTop: 4,
          }}
        >
          <View
            testID={`${baseId()}-retry`}
            role="button"
            focusable
            onPress={() => props.onReset()}
            style={{
              paddingLeft: 12,
              paddingRight: 12,
              paddingTop: 6,
              paddingBottom: 6,
              borderRadius: 8,
              borderWidth: 1,
              borderColor: paletteToken("border"),
              backgroundColor: paletteToken("card"),
              cursor: "pointer",
            }}
            hoverStyle={{
              backgroundColor: paletteToken("card_hover"),
            }}
            activeStyle={{
              backgroundColor: paletteToken("panel_hover"),
            }}
          >
            <Text
              style={{
                fontSize: 11,
                fontWeight: "500",
                color: paletteToken("fg"),
              }}
            >
              {t("common.retry")}
            </Text>
          </View>
        </View>
      </View>
    </View>
  );
}

// Re-exported for tests: which rail row the active page maps onto.
export { railPage };
