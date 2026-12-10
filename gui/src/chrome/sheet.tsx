import { View, cleanup, type JSX, type StyleProp, type ViewStyle } from "nsh";
import { DETAIL_COLUMN_W } from "../layout";
import { hexAlpha, paletteToken } from "../services/themeMode";
import { glassSurface } from "./liquidGlass";
import { createSheetMotion } from "./motion";

// The floating detail sheet — chrome::sheet parity (chrome/sheet.rs).
//
// The three detail drawers (skill / market / deck) share this surface: the
// page row reserves a fixed-width track (DETAIL_COLUMN_W), the track paints
// a SHEET_GAP ring as padding on every side, and the sheet inside that ring
// gets the card tier's 16px radius, a full hairline, and its own resting
// shadow sized to settle inside that ring (see `sheetShadow`). The outer
// track reserves DETAIL_COLUMN_W in Frame 1 (no width animation, so the main
// grid drops a column in the same frame), while the inner floating card
// reveals via `createSheetMotion()` (12px horizontal glide + opacity fade on
// the UI thread; opacity-only under Reduce Motion).
//
// Scrolling containment (the_sheet_wheel_scrolls_the_copy_only): the sheet
// body is the only `Scroll`; the column stops propagation on wheel so the
// page scroller never feels the sheet's wheel.

export const SHEET_GAP = 12;

/**
 * The sheet's own resting shadow, sized to fade out inside the SHEET_GAP ring.
 *
 * `glassSurface("elevated")` casts the kit's dialog shadow (`0 12 36 -8`),
 * which reaches ~22pt down and ~10pt sideways — fine for a dialog floating
 * over a veil, but the sheet's track only leaves SHEET_GAP, and both that
 * track (each page's index) and `WorkspacePane` clip with `overflow: hidden`.
 * The dialog shadow was therefore cut off at 12pt, leaving a hard dark edge on
 * the left, right and bottom of every drawer. Offset 6 / blur 18 / spread -6
 * reaches 9pt down and 3pt sideways, so it settles before the clip.
 */
function sheetShadow(): ViewStyle {
  return { boxShadow: `0px 6px 18px -6px ${hexAlpha(paletteToken("scrim"), 0.22)}` };
}

/**
 * The floating surface inside a padded detail track. Children mount as the
 * drawer's header/body/actions stack. `style` shapes the outer track.
 */
export function Sheet(props: { children?: JSX.Element; style?: StyleProp<ViewStyle> }): JSX.Element {
  const sheetMotion = createSheetMotion();
  cleanup(() => sheetMotion.stop());
  return (
    <View
      style={{
        position: "relative",
        width: DETAIL_COLUMN_W,
        height: "100%",
        flexShrink: 0,
        display: "flex",
        flexDirection: "column",
        padding: SHEET_GAP,
        ...(props.style as object),
      }}
    >
      <View
        style={{
          flex: 1,
          minWidth: 0,
          minHeight: 0,
          display: "flex",
          flexDirection: "column",
          overflow: "hidden",
          borderRadius: 16,
          borderWidth: 1,
          ...glassSurface("elevated", { shadow: false }),
          ...sheetShadow(),
          ...sheetMotion.style,
        }}
      >
        {props.children}
      </View>
    </View>
  );
}
