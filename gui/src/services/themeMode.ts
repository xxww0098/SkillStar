import { setColorScheme, signal, untracked } from "nsh";
import { Scrollbar } from "nsh/base";
import theme from "../../theme.json";

// Product semantics: the app switches between two in-app looks — `current`
// (dark canvas) and `paper` (light) — driven by user preference only, never
// by the system appearance. App surfaces never read engine tokens: every
// color goes through paletteToken() below, which reads this signal.
//
// The engine still has an appearance of its own (`setColorScheme`), and the
// parts nsh draws by itself color themselves from it: TextView's Markdown
// code blocks (their syntax palette has a light and a dark set), input
// placeholders, native menus, selection. setThemeMode() therefore moves the
// engine appearance with the look, so both palettes name the same thing —
// theme.json's `light` block IS the paper palette and its `dark` block the
// current one (kept in sync by themeMode.test.ts).
// Persistence lands with the bridge prefs module (gui_prefs.json,
// `background_style` field: "paper" is light, "current" is dark —
// theme.rs:354-377 parity).
export type ThemeMode = "current" | "paper";

export const themeMode = signal<ThemeMode>("current");

export function setThemeMode(mode: ThemeMode) {
  if (untracked(themeMode) === mode) return;
  themeMode.set(mode);
  // Engine-native surfaces follow the look (`nsh.json` "appearance" seeds the
  // same value at launch): a paper app must not paint dark syntax on a light
  // code block. App surfaces are unaffected — they carry paletteToken colors.
  setColorScheme(mode === "paper" ? "light" : "dark");
}

export function isLight(): boolean {
  return themeMode() === "paper";
}

/**
 * Installs nsh 0.6's built-in overlay scrollbar theme (`Scrollbar.setTheme`)
 * once at mount using theme.json's `muted-foreground` token so every `<Scroll>`
 * and virtualized `<List>` updates automatically on `setColorScheme` without
 * tearing down and recreating scrollbar views on every theme flip.
 */
export function installScrollbarTheme(): void {
  Scrollbar.setTheme({
    mode: "scrolling",
    minThumbLength: 40,
    motion: {
      idle: 1400,
      enter: 120,
      exit: 220,
      entrance: "fade",
    },
    vertical: {
      style: { width: 10, padding: 2 },
      thumbStyle: {
        borderRadius: 999,
      },
      thumbClass: "bg-muted-foreground/35 hover:opacity-95 active:opacity-100",
    },
    horizontal: {
      style: { height: 10, padding: 2 },
      thumbStyle: {
        borderRadius: 999,
      },
      thumbClass: "bg-muted-foreground/35 hover:opacity-95 active:opacity-100",
    },
  });
}

type ThemeKey = keyof typeof theme.cssVars.dark;
type TokenName<K extends string> = K extends `${infer Head}-${infer Tail}`
  ? `${Head}_${TokenName<Tail>}`
  : K;
export type PaletteToken = TokenName<ThemeKey>;

// TSX uses underscores. nsh names the solid action colour "primary" and its soft fill "accent".
const tokenKeys = Object.fromEntries(
  Object.keys(theme.cssVars.dark).map((key) => [key.replaceAll("-", "_"), key]),
) as Record<PaletteToken, ThemeKey>;
tokenKeys.accent = "primary";

export function paletteToken(token: PaletteToken, mode: ThemeMode = themeMode()): string {
  const vars = mode === "paper" ? theme.cssVars.light : theme.cssVars.dark;
  return vars[tokenKeys[token]];
}

/** `#rrggbb` + alpha → CSS `rgba()` (GPUI's `color.alpha(n)` parity). */
export function hexAlpha(hex: string, alpha: number): string {
  const [r, g, b] = hexToRgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

// HSL lerp between two hex colors — theme.rs mix_hsl (lines 578-589)
// parity, used by the quota bars and the nav emphasis ink so midpoints
// stay hue-clean instead of going muddy through sRGB.
export function mixHsl(from: string, to: string, tRaw: number): string {
  const t = Math.min(1, Math.max(0, tRaw));
  if (t === 0) return from;
  if (t === 1) return to;
  const [h1, s1, l1] = rgbToHsl(from);
  const [h2, s2, l2] = rgbToHsl(to);
  let d = h2 - h1;
  if (d > 0.5) d -= 1;
  if (d < -0.5) d += 1;
  const h = ((h1 + d * t) % 1 + 1) % 1;
  return hslToRgb(h, s1 + (s2 - s1) * t, l1 + (l2 - l1) * t);
}

function hexToRgb(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 0xff, (n >> 8) & 0xff, n & 0xff];
}

function rgbToHsl(hex: string): [number, number, number] {
  const [r0, g0, b0] = hexToRgb(hex);
  const r = r0 / 255;
  const g = g0 / 255;
  const b = b0 / 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const d = max - min;
  if (d < Number.EPSILON) return [0, 0, l];
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h: number;
  if (max === r) {
    h = (g - b) / d + (g < b ? 6 : 0);
  } else if (max === g) {
    h = (b - r) / d + 2;
  } else {
    h = (r - g) / d + 4;
  }
  return [h / 6, s, l];
}

function hueToRgb(p: number, q: number, tRaw: number): number {
  let t = tRaw;
  if (t < 0) t += 1;
  if (t > 1) t -= 1;
  if (t < 1 / 6) return p + (q - p) * 6 * t;
  if (t < 1 / 2) return q;
  if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
  return p;
}

function hslToRgb(h: number, s: number, l: number): string {
  let r: number;
  let g: number;
  let b: number;
  if (s <= Number.EPSILON) {
    r = g = b = l;
  } else {
    const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
    const p = 2 * l - q;
    r = hueToRgb(p, q, h + 1 / 3);
    g = hueToRgb(p, q, h);
    b = hueToRgb(p, q, h - 1 / 3);
  }
  const ch = (c: number) =>
    Math.round(Math.min(1, Math.max(0, c)) * 255)
      .toString(16)
      .padStart(2, "0");
  return `#${ch(r)}${ch(g)}${ch(b)}`;
}
