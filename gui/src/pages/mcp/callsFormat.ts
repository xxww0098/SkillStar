import { glassSurface } from "../../chrome/liquidGlass";
import { ms } from "./mcpStrings";
import type { McpPeriod } from "./types";

/** How often the visible tab pulls the activity and the router state. */
export const CALLS_REFRESH_MS = 20_000;
/** Port window the router accepts (ss-core `MIN_PORT` … `u16::MAX`). */
export const MIN_PORT = 1024;
export const MAX_PORT = 65_535;
/** Height of the mini bar-series track. */
export const SERIES_H = 60;

/** Activity windows, shortest first, as the segmented control lists them. */
export const PERIODS: McpPeriod[] = ["24h", "7d", "30d"];

export const COL = { display: "flex", flexDirection: "column" } as const;
export const ROW_CENTER = { display: "flex", flexDirection: "row", alignItems: "center" } as const;

/** The card surface every block of this tab sits on (14px radius). */
export function cardSurface() {
  return {
    ...COL,
    gap: 10,
    padding: 14,
    borderRadius: 14,
    borderWidth: 1,
    ...glassSurface("card"),
  } as const;
}

export function periodLabel(period: McpPeriod): string {
  if (period === "24h") return ms().callsPeriod24h;
  if (period === "7d") return ms().callsPeriod7d;
  return ms().callsPeriod30d;
}

/** `12.4%` — one decimal under 10%, whole numbers above. */
export function rateText(failed: number, calls: number): string {
  if (calls <= 0) return "0%";
  const pct = (failed / calls) * 100;
  return `${pct >= 10 ? Math.round(pct) : Math.round(pct * 10) / 10}%`;
}

/** The change against the previous equally long window, as the cards print it. */
export function deltaText(cur: number, prev: number): string {
  if (cur === prev) return ms().callsDeltaFlat;
  if (prev === 0) return `+${cur}`;
  const pct = Math.round(((cur - prev) / prev) * 100);
  if (pct === 0) return ms().callsDeltaFlat;
  return `${pct > 0 ? "+" : ""}${pct}%`;
}

/** Bucket start on the series axis: hours for `24h`, calendar days otherwise. */
export function bucketLabel(atMs: number, bucket: string): string {
  if (atMs <= 0) return "";
  const date = new Date(atMs);
  if (bucket === "day") {
    return `${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
  }
  return `${String(date.getHours()).padStart(2, "0")}:00`;
}

/** `刚刚` / `3 分钟前` / `2 小时前` / `5 天前`; `从未调用` for the log's 0 stamp. */
export function relativeLabel(atMs: number): string {
  if (atMs <= 0) return ms().callsNever;
  const diff = Date.now() - atMs;
  if (diff < 60_000) return ms().callsJustNow;
  if (diff < 3_600_000) return ms().callsMinutesAgo.replace("{n}", String(Math.floor(diff / 60_000)));
  if (diff < 86_400_000) {
    return ms().callsHoursAgo.replace("{n}", String(Math.floor(diff / 3_600_000)));
  }
  return ms().callsDaysAgo.replace("{n}", String(Math.floor(diff / 86_400_000)));
}
