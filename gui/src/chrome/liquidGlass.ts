import { platform, type ViewStyle, type WindowsBackdrop } from "nsh";
import { hexAlpha, paletteToken, type PaletteToken } from "../services/themeMode";
import { motionEnabled } from "./motion";

const surfaces = {
  workspace: "panel",
  card: "card",
  cardSelected: "card_active",
  elevated: "card",
  pill: "well",
  capsule: "segment_selected",
  activePill: "panel_active",
  well: "well",
  control: "input",
  primary: "accent",
} as const satisfies Record<string, PaletteToken>;

const surfaceBorders: Partial<Record<keyof typeof surfaces, PaletteToken>> = {
  workspace: "border_soft",
  activePill: "sidebar_border",
  primary: "accent",
};

export type GlassVariant = keyof typeof surfaces | "toolbar";

export function glassSurface(variant: GlassVariant, options?: { shadow?: boolean }): ViewStyle {
  if (variant === "toolbar") {
    return { backgroundColor: "transparent", borderColor: "transparent" };
  }
  return {
    borderCurve: "continuous",
    backgroundColor: paletteToken(surfaces[variant]),
    borderColor: paletteToken(surfaceBorders[variant] ?? "border"),
    ...(variant === "elevated" && options?.shadow !== false
      ? { boxShadow: `0px 12px 36px -8px ${hexAlpha(paletteToken("scrim"), 0.22)}` }
      : {}),
  };
}

const hoverFills = {
  card: "card_hover",
  cardSelected: "card_active_hover",
  well: "panel_active",
  ghost: "panel_hover",
  pill: "panel_active",
  control: "card_hover",
  primary: "accent_hover",
} as const satisfies Record<string, PaletteToken>;

export type GlassHoverVariant = keyof typeof hoverFills;

/** Colour-only pointer feedback uses the native fast path and preserves row geometry. */
export function glassHover(variant: GlassHoverVariant): ViewStyle {
  return { backgroundColor: paletteToken(hoverFills[variant]) };
}

export function glassPressStyle(scale = 1.03): ViewStyle {
  return motionEnabled() ? { transform: `scale(${scale})` } : {};
}

export function glassDividerColor(): string {
  return paletteToken("border_soft");
}

export function glassBorderColor(): string {
  return paletteToken("border");
}

/** The detached panel keeps the desktop blur at its perimeter. Its contents use opaque app colours. */
export function popupGlassBackdropStyle(): ViewStyle {
  return platform.os === "macos"
    ? { glassEffect: "regular", glassTintColor: hexAlpha(paletteToken("bg"), 0.12) }
    : {};
}

export function popupWindowsBackdrop(): WindowsBackdrop {
  return { material: "blur" };
}

export function popupGlassShell(): ViewStyle {
  return {
    borderCurve: "continuous",
    backgroundColor: hexAlpha(paletteToken("bg"), 0.94),
    borderColor: paletteToken("border"),
  };
}
