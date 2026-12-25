import { signal } from "nsh";
import type { Locale } from "./i18n";
import type { ThemeMode } from "./theme";

export type PageId =
  | "my_skills"
  | "marketplace"
  | "skill_cards"
  | "projects"
  | "mcp"
  | "accounts"
  | "publisher_detail";

export type RailMode = "skills" | "accounts";

export interface GuiPrefs {
  language: Locale;
  backgroundStyle: ThemeMode;
  backgroundRun: boolean;
  trayQuotaEnabled: boolean;
  dockIcon: boolean;
}

export interface NavItem {
  id: PageId;
  labelKey: string;
  icon: string;
  accentToken: "amber" | "accentFg" | "violet" | "ok" | "cyanFg";
  testID: string;
  shortcut: string;
}

export const ALL_PAGES: readonly PageId[] = [
  "my_skills",
  "marketplace",
  "skill_cards",
  "projects",
  "mcp",
  "accounts",
  "publisher_detail",
];

export const SKILLS_NAV: readonly NavItem[] = [
  { id: "my_skills", labelKey: "sidebar.skills", icon: "sparkle", accentToken: "amber", testID: "nav-skills", shortcut: "mod+1" },
  { id: "marketplace", labelKey: "sidebar.market", icon: "store", accentToken: "accentFg", testID: "nav-market", shortcut: "mod+2" },
  { id: "skill_cards", labelKey: "sidebar.groups", icon: "deck", accentToken: "violet", testID: "nav-decks", shortcut: "mod+3" },
  { id: "projects", labelKey: "sidebar.projects", icon: "briefcase", accentToken: "ok", testID: "nav-projects", shortcut: "mod+4" },
  { id: "mcp", labelKey: "sidebar.mcp", icon: "server", accentToken: "cyanFg", testID: "nav-mcp", shortcut: "mod+5" },
];

export const currentPage = signal<PageId>("my_skills");
export const railMode = signal<RailMode>("skills");
export const railCollapsed = signal(false);
export const settingsOpen = signal(false);
export const quotaOpen = signal(false);
export const barHeight = signal(52);
export const modalKind = signal<"none" | "window" | "pane">("none");
export const quotaRows = signal(0);
export const hasCancellableJobs = signal(false);
export const hostOs = signal("macos");
export const productVersion = signal("");
export const guiPrefs = signal<GuiPrefs>({
  language: "zh-CN",
  backgroundStyle: "current",
  backgroundRun: false,
  trayQuotaEnabled: true,
  dockIcon: true,
});

/** Cross-page event counters so TSX pages refresh without importing each other. */
export const skillsVersion = signal(0);
export const agentsVersion = signal(0);

/** Active modal/key hooks registered by TSX pages (e.g. Projects). */
export const tsxPageModalOpen = signal(false);
export const tsxPageKeyHandler = signal<((key: string, shift: boolean) => boolean) | null>(null);
export const tsxPageFocusSearch = signal<((page: PageId) => void) | null>(null);

export interface ConfirmModalState {
  title: string;
  body: string;
  okText: string;
  kind: "quit" | "restart";
}

export const interruptConfirm = signal<ConfirmModalState | null>(null);
export const lastQuitCopy = signal({ title: "", body: "", okText: "" });
export const lastRestartCopy = signal({ title: "", body: "", okText: "" });

export interface QuotaPlacementState {
  width: number;
  maxHeight: number;
  originX: number;
  originY: number;
  hasBottom: boolean;
  bottomY: number;
}

export const quotaPlacement = signal<QuotaPlacementState | null>(null);

export function selectPage(page: PageId): void {
  currentPage.set(page);
  railMode.set(page === "accounts" ? "accounts" : "skills");
}

export function railPage(page: PageId): PageId {
  return page === "publisher_detail" ? "marketplace" : page;
}

export function currentRailWidth(): number {
  return railCollapsed() ? 56 : 180;
}

export function isBandHidden(): boolean {
  return settingsOpen() || modalKind() !== "none" || tsxPageModalOpen() || !!interruptConfirm();
}
