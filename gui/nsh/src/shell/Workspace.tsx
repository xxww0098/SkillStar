import { computed, View, type JSX } from "nsh";
import {
  CornerCardsSurface,
  NoticeBandSurface,
  PageSurface,
} from "skillstar-native";
import {
  ALL_PAGES,
  barHeight,
  currentPage,
  isBandHidden,
  type PageId,
} from "../services/events";
import { SHELL_GAP, TOOLBAR_H } from "../services/layout";

/**
 * Main workspace panel hosting all 7 keep-alive pages (inactive pages stay
 * laid out but hidden so navigation preserves scroll positions and drafts),
 * plus the floating notice band and corner job cards.
 */
export function Workspace(props: {
  /** Optional TSX page override (used in Round 2 for the pure-TSX Projects page). */
  renderTsxPage?: (page: PageId) => JSX.Element | null;
}) {
  const seen = new Set<PageId>([currentPage()]);
  const mountedByPage = Object.fromEntries(
    ALL_PAGES.map((id) => [
      id,
      computed(() => {
        if (currentPage() === id) seen.add(id);
        return seen.has(id);
      }),
    ]),
  ) as Record<PageId, () => boolean>;
  return (
    <View
      testID="shell-workspace"
      style={{
        display: "flex",
        flexDirection: "column",
        flex: 1,
        minWidth: 0,
        minHeight: 0,
        margin: SHELL_GAP,
        position: "relative",
      }}
    >
      <View
        style={{
          display: "flex",
          flexDirection: "column",
          flex: 1,
          minWidth: 0,
          minHeight: 0,
        }}
      >
        {ALL_PAGES.map((pageId) => (
          <View
            testID={`page-container-${pageId}`}
            accessibilityElementsHidden={currentPage() !== pageId}
            style={{
              position: "absolute",
              top: 0,
              bottom: 0,
              left: 0,
              right: 0,
              visibility: currentPage() === pageId ? "visible" : "hidden",
              pointerEvents: currentPage() === pageId ? "auto" : "none",
              flexDirection: "column",
              flex: 1,
              minWidth: 0,
              minHeight: 0,
            }}
          >
            {() => {
              if (!mountedByPage[pageId]()) return null;
              return props.renderTsxPage?.(pageId) ?? <PageSurface pageId={pageId} />;
            }}
          </View>
        ))}
      </View>

      {/* Floating overlay: notice band tracks active toolbar height; corner cards top-right */}
      <View
        testID="workspace-feedback"
        style={{
          pointerEvents: "box-none",
          position: "absolute",
          top: barHeight() - TOOLBAR_H,
          left: 0,
          right: 0,
        }}
      >
        <View
          style={{
            pointerEvents: "box-none",
            display: isBandHidden() ? "none" : "flex",
          }}
        >
          <NoticeBandSurface />
        </View>
        <View
          style={{
            pointerEvents: "box-none",
            display: isBandHidden() ? "none" : "flex",
            position: "absolute",
            right: 12,
            top: TOOLBAR_H + 12,
          }}
        >
          <CornerCardsSurface />
        </View>
      </View>
    </View>
  );
}
