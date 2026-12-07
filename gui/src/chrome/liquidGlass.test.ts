import { expect, test } from "nsh/test";
import { paletteToken, setThemeMode } from "../services/themeMode";
import {
  glassDividerColor, glassHover, glassPressStyle, glassSurface,
  popupGlassBackdropStyle, popupGlassShell, popupWindowsBackdrop,
} from "./liquidGlass";
import { motionEnabled } from "./motion";

test("the workspace, its controls and the detached quota panel use the active palette", () => {
  try {
    for (const mode of ["paper", "current"] as const) {
      setThemeMode(mode);
      const light = mode === "paper";
      expect(glassSurface("toolbar").backgroundColor).toBe("transparent");
      expect(glassSurface("workspace").backgroundColor).toBe(light ? "#ffffff" : "#070708");
      expect(glassSurface("activePill").backgroundColor).toBe(light ? "#ebebeb" : "#201e25");
      expect(glassSurface("activePill").backgroundImage).toBeUndefined();
      expect(glassSurface("card").backgroundColor).toBe(light ? "#ffffff" : "#16141b");
      expect(glassSurface("capsule").backgroundColor).toBe(light ? "#ffffff" : "#24252b");
      expect(glassSurface("well").backgroundColor).toBe(light ? "#f2f2f2" : "#111014");
      expect(glassSurface("control").backgroundColor).toBe(paletteToken("input"));
      expect(glassSurface("primary").backgroundColor).toBe(paletteToken("accent"));
      expect(glassSurface("card").boxShadow).toBeUndefined();
      expect(glassSurface("cardSelected").boxShadow).toBeUndefined();
      expect(glassSurface("elevated", { shadow: false }).boxShadow).toBeUndefined();
      expect(glassDividerColor()).toBe(paletteToken("border_soft"));
      expect(glassHover("ghost")).toEqual({ backgroundColor: paletteToken("panel_hover") });
      expect(glassHover("ghost").backgroundColor === glassSurface("activePill").backgroundColor).toBe(false);
      expect(popupGlassShell().borderColor).toBe(paletteToken("border"));
      expect(popupWindowsBackdrop()).toEqual({ material: "blur" });
    }
    const darkPopup = popupGlassShell();
    const darkBackdrop = popupGlassBackdropStyle();
    setThemeMode("paper");
    expect(popupGlassShell().backgroundColor === darkPopup.backgroundColor).toBe(false);
    if (darkBackdrop.glassEffect) {
      expect(popupGlassBackdropStyle().glassTintColor === darkBackdrop.glassTintColor).toBe(false);
    }
  } finally {
    setThemeMode("current");
  }
});

test("glassPressStyle respects the reduced motion setting", () => {
  expect(glassPressStyle(1.04)).toEqual(motionEnabled() ? { transform: "scale(1.04)" } : {});
});
