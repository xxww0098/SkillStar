import { expect, test } from "nsh/test";
import { paletteToken, setThemeMode } from "../services/themeMode";
import { SKILLS_NAV } from "./nav";
import { skillsNavIconColor } from "./skillsNav";

test("skills nav glyphs take their own color only while selected", () => {
  const ink = "#414147";
  try {
    for (const mode of ["paper", "current"] as const) {
      setThemeMode(mode);
      const selected = SKILLS_NAV.map((item) => skillsNavIconColor(item, true, ink));
      expect(new Set(selected).size).toBe(SKILLS_NAV.length);
      for (const [index, item] of SKILLS_NAV.entries()) {
        expect(selected[index]).toBe(paletteToken(item.iconColor));
        expect(skillsNavIconColor(item, false, ink)).toBe(ink);
      }
    }
  } finally {
    setThemeMode("current");
  }
});
