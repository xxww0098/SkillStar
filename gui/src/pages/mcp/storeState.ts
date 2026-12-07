import { signal } from "nsh";
import { toast } from "../../shell/events";
import { sameElements } from "../../shell/pageSignals";
import type { McpBridge } from "./bridge";
import type { McpAgentTarget, ProjectSnippet, StoreItem } from "./types";

const STORE_DEBOUNCE_MS = 200;

export type StoreFilter = "all" | "featured" | "stdio" | "remote";

type GateFn = <T>(
  compute: () => T,
  fallback: T,
  equals?: (a: T, b: T) => boolean,
) => () => T;

/**
 * Store catalog search + Project config snippets slice, matching `callsState.ts`
 * so `state.ts` stays focused on the managed server library.
 */
export function createMcpStoreSlice(
  bridge: McpBridge,
  deps: {
    gated: GateFn;
    agentById: () => ReadonlyMap<string, McpAgentTarget>;
  },
) {
  const storeQuery = signal("");
  const storeOnline = signal(false);
  const storeFilter = signal<StoreFilter>("all");
  const storeItems = signal<StoreItem[]>([]);
  const storeLoading = signal(false);
  const storeOnlineError = signal<string | null>(null);

  const projectSnippets = signal<ProjectSnippet[]>([]);
  const selectedProjectAgent = signal("claude");

  let storeEpoch = 0;
  let cancelStoreDebounce: ReturnType<typeof setTimeout> | null = null;
  let projectAgentChosen = false;

  const filteredStoreItems = deps.gated<StoreItem[]>(
    () => {
      const filter = storeFilter();
      const items = storeItems();
      if (filter === "all") return items;
      if (filter === "featured") return items.filter((item) => item.featured);
      if (filter === "stdio") return items.filter((item) => item.transport === "stdio");
      return items.filter((item) => item.transport === "http" || item.transport === "sse");
    },
    [],
    sameElements,
  );

  /** Project snippets with installed agents ordered first, preserving relative order otherwise. */
  const sortedProjectSnippets = deps.gated<ProjectSnippet[]>(
    () => {
      const list = projectSnippets();
      const byId = deps.agentById();
      const installed: ProjectSnippet[] = [];
      const rest: ProjectSnippet[] = [];
      for (const snip of list) {
        if (byId.get(snip.agentId)?.installed) {
          installed.push(snip);
        } else {
          rest.push(snip);
        }
      }
      return [...installed, ...rest];
    },
    [],
    sameElements,
  );

  function selectProjectAgent(agentId: string): void {
    projectAgentChosen = true;
    selectedProjectAgent.set(agentId);
  }

  async function searchStore(q = storeQuery(), online = storeOnline()): Promise<void> {
    if (cancelStoreDebounce !== null) {
      clearTimeout(cancelStoreDebounce);
      cancelStoreDebounce = null;
    }
    storeEpoch += 1;
    const epoch = storeEpoch;
    storeLoading.set(true);
    try {
      const res = await bridge.queryStore(q, online, 60);
      if (epoch !== storeEpoch) return;
      storeItems.set(res.items);
      storeOnlineError.set(res.onlineError ?? null);
    } catch (err) {
      if (epoch !== storeEpoch) return;
      storeOnlineError.set(String(err));
    } finally {
      if (epoch === storeEpoch) {
        storeLoading.set(false);
      }
    }
  }

  function onStoreSearchInput(q: string): void {
    storeQuery.set(q);
    if (cancelStoreDebounce !== null) {
      clearTimeout(cancelStoreDebounce);
    }
    storeEpoch += 1;
    const epoch = storeEpoch;
    const online = storeOnline();
    cancelStoreDebounce = setTimeout(() => {
      cancelStoreDebounce = null;
      if (epoch !== storeEpoch) return;
      void searchStore(q, online);
    }, STORE_DEBOUNCE_MS);
  }

  async function loadProjectSnippets(): Promise<void> {
    try {
      const list = await bridge.projectSnippets([]);
      projectSnippets.set(list);
      if (
        list.length > 0 &&
        (!projectAgentChosen || !list.some((s) => s.agentId === selectedProjectAgent()))
      ) {
        const preferred = sortedProjectSnippets()[0]?.agentId ?? list[0].agentId;
        selectedProjectAgent.set(preferred);
      }
    } catch (err) {
      toast(String(err), "error");
    }
  }

  return {
    storeQuery,
    storeOnline,
    storeFilter,
    storeItems,
    filteredStoreItems,
    storeLoading,
    storeOnlineError,
    projectSnippets,
    sortedProjectSnippets,
    selectedProjectAgent,
    selectProjectAgent,
    searchStore,
    onStoreSearchInput,
    loadProjectSnippets,
  };
}
