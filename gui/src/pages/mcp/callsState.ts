import { signal } from "nsh";
import { toast } from "../../shell/events";
import type { McpBridge } from "./bridge";
import { ms } from "./mcpStrings";
import type { McpActivity, McpPeriod, McpRouterStatus } from "./types";

/**
 * The calls tab's own state: one activity window, the router preference, and
 * the actions that read or write them. Split out of `state.ts` so the page's
 * library/editor state stays readable; the page state spreads this slice.
 */
/** How long the supervisor may take to bind after the switch is turned on. */
const ROUTER_SETTLE_MS = 4_000;

export function createMcpCallsSlice(bridge: McpBridge) {
  const callsPeriod = signal<McpPeriod>("24h");
  const callsActivity = signal<McpActivity | null>(null);
  const activityLoading = signal(false);
  const routerStatus = signal<McpRouterStatus | null>(null);
  const routerLoading = signal(false);
  const routerBusy = signal(false);
  let activityEpoch = 0;
  let routerSettleTimer: ReturnType<typeof setTimeout> | null = null;

  async function refreshRouterStatus(): Promise<void> {
    routerLoading.set(true);
    try {
      routerStatus.set(await bridge.routerStatus());
    } catch (err) {
      toast(String(err), "error");
    } finally {
      routerLoading.set(false);
    }
  }

  /** Read the activity of `period`; a late answer for an older window is dropped. */
  async function refreshCalls(period: McpPeriod = callsPeriod()): Promise<void> {
    activityEpoch += 1;
    const epoch = activityEpoch;
    activityLoading.set(true);
    try {
      const next = await bridge.callsActivity(period);
      if (epoch !== activityEpoch) return;
      callsActivity.set(next);
    } catch (err) {
      if (epoch !== activityEpoch) return;
      toast(String(err), "error");
    } finally {
      if (epoch === activityEpoch) activityLoading.set(false);
    }
  }

  /** First visit of the calls tab: pull whichever payload is still missing. */
  async function ensureCallsLoaded(): Promise<void> {
    const jobs: Promise<void>[] = [];
    if (routerStatus() === null && !routerLoading()) jobs.push(refreshRouterStatus());
    if (callsActivity() === null && !activityLoading()) jobs.push(refreshCalls());
    await Promise.all(jobs);
  }

  function setCallsPeriod(period: McpPeriod): void {
    if (callsPeriod() === period) return;
    callsPeriod.set(period);
    void refreshCalls(period);
  }

  /**
   * The router's supervisor re-reads the preference every few seconds, so one
   * delayed probe shows it as up instead of leaving the pill on "not serving"
   * until the next periodic refresh.
   */
  function scheduleRouterSettle(): void {
    if (routerSettleTimer !== null) clearTimeout(routerSettleTimer);
    routerSettleTimer = setTimeout(() => {
      routerSettleTimer = null;
      void refreshRouterStatus();
    }, ROUTER_SETTLE_MS);
  }

  /** Save the router switch/port: the port is part of every routed agent entry. */
  async function saveRouterConfig(enabled: boolean, port: number | null): Promise<void> {
    routerBusy.set(true);
    try {
      const res = await bridge.setRouterConfig(enabled, port);
      routerStatus.set(res.status);
      toast(
        res.warning ? `${ms().callsRouterSyncWarning} · ${res.warning}` : ms().callsRouterSavedToast,
        res.warning ? "warning" : "success",
      );
      if (enabled) scheduleRouterSettle();
      await refreshCalls();
    } catch (err) {
      toast(String(err), "error");
      await refreshRouterStatus();
    } finally {
      routerBusy.set(false);
    }
  }

  async function clearCalls(): Promise<void> {
    try {
      await bridge.callsClear();
      toast(ms().callsClearedToast, "success");
      await refreshCalls();
    } catch (err) {
      toast(String(err), "error");
    }
  }

  return {
    callsPeriod,
    callsActivity,
    activityLoading,
    routerStatus,
    routerLoading,
    routerBusy,
    refreshRouterStatus,
    refreshCalls,
    ensureCallsLoaded,
    setCallsPeriod,
    saveRouterConfig,
    clearCalls,
  };
}

export type McpCallsSlice = ReturnType<typeof createMcpCallsSlice>;