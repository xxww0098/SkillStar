import { setColorScheme, signal } from "nsh";
import { Runtime } from "skillstar-native";

export type ThemeMode = "current" | "paper";

/** Shared theme palette tokens aligned with `gui/theme.json`. */
const DARK_TOKENS = {
  bg: "#111014",
  panel: "#070708",
  panelHover: "#18171d",
  panelActive: "#201e25",
  card: "#16141b",
  cardHover: "#1c1a21",
  cardActive: "#262529",
  well: "#111014",
  input: "#16141b",
  segmentSelected: "#24252b",
  fg: "#ffffff",
  fgMuted: "#b6b5bd",
  fgFaint: "#8b8a94",
  border: "#38363d",
  borderSoft: "#242328",
  edge: "#4b4953",
  accent: "#2f71e3",
  accentHover: "#2864cd",
  accentFg: "#7fb1ff",
  accentSoft: "#16243d",
  accentSoftEdge: "#2e4b7e",
  onAccent: "#ffffff",
  ok: "#3dd6a5",
  okBg: "#0d2922",
  okBorder: "#1f614f",
  warn: "#f4c152",
  warnBg: "#2e240e",
  warnBorder: "#7a5e1a",
  danger: "#f87171",
  dangerFg: "#fca5a5",
  dangerBg: "#331416",
  dangerBorder: "#7f2d32",
  info: "#60a5fa",
  infoBg: "#11243d",
  infoBorder: "#274e80",
  violet: "#a78bfa",
  cyanFg: "#67e8f9",
  amber: "#fb923c",
  amberFg: "#fdba74",
  amberBg: "#301d12",
  amberBorder: "#7c4221",
} as const;

const LIGHT_TOKENS = {
  bg: "#fafafa",
  panel: "#ffffff",
  panelHover: "#f3f3f3",
  panelActive: "#ebebeb",
  card: "#ffffff",
  cardHover: "#f7f7f7",
  cardActive: "#e8e8e8",
  well: "#f2f2f2",
  input: "#ffffff",
  segmentSelected: "#ffffff",
  fg: "#0a0a0c",
  fgMuted: "#414147",
  fgFaint: "#67676e",
  border: "#dfdfdf",
  borderSoft: "#e8e8e8",
  edge: "#b8b8bd",
  accent: "#2f75c3",
  accentHover: "#245fa2",
  accentFg: "#205f9f",
  accentSoft: "#e9f1fb",
  accentSoftEdge: "#90b4de",
  onAccent: "#ffffff",
  ok: "#127a5e",
  okBg: "#dcf5ea",
  okBorder: "#7fd4b3",
  warn: "#9c6410",
  warnBg: "#fef5d8",
  warnBorder: "#eab308",
  danger: "#dc2626",
  dangerFg: "#bf3b3b",
  dangerBg: "#fde8ea",
  dangerBorder: "#f2a8b0",
  info: "#1d6f9c",
  infoBg: "#e6f4fd",
  infoBorder: "#99d2f5",
  violet: "#6d28d9",
  cyanFg: "#0e7490",
  amber: "#c2410c",
  amberFg: "#a04a1e",
  amberBg: "#ffedd5",
  amberBorder: "#fdba74",
} as const;

export type PaletteToken = keyof typeof DARK_TOKENS;

export const themeMode = signal<ThemeMode>("current");

export function isLightMode(mode: ThemeMode = themeMode()): boolean {
  return mode === "paper";
}

export function tokenColor(token: PaletteToken, mode: ThemeMode = themeMode()): string {
  return mode === "paper" ? LIGHT_TOKENS[token] : DARK_TOKENS[token];
}

// Match the native dialog::VEIL_BLUR_PX on the layer behind the card.
export const VEIL_FILTER = "blur(20px)";

export function veilColor(mode: ThemeMode = themeMode()): string {
  return mode === "paper" ? "rgba(0, 0, 0, 0.18)" : "rgba(0, 0, 0, 0.28)";
}

export function applyThemeMode(next: ThemeMode): void {
  themeMode.set(next);
  setColorScheme(next === "paper" ? "light" : "dark");
  Runtime.setThemeMode(next);
}

export function toggleThemeMode(): ThemeMode {
  const next: ThemeMode = themeMode() === "paper" ? "current" : "paper";
  applyThemeMode(next);
  return next;
}
