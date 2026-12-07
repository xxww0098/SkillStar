import { createPageGate, sameElements } from "../../shell/pageSignals";
import { signal } from "nsh";
import { toast } from "../../shell/events";
import type { McpBridge, MutationResult } from "./bridge";
import { createMcpCallsSlice } from "./callsState";
import { sameServerConfig } from "./editorValidation";
import { ms } from "./mcpStrings";
import { createMcpStoreSlice, type StoreFilter } from "./storeState";
import type {
  BackupEntry,
  CheckResult,
  ConflictStrategy,
  FoundServer,
  LibrarySnapshot,
  McpAgentTarget,
  McpServerRecord,
  StoreItem,
  SyncWarning,
} from "./types";

const EMPTY_SET: ReadonlySet<string> = new Set();
const PROBE_ALL_CONCURRENCY = 4;

export type McpTab = "managed" | "store" | "project" | "calls";
export type StatusFilter = "all" | "active" | "paused";
export type { StoreFilter };

export type McpModalState =
  | {
      kind: "editor";
      originalName: string | null;
      addMode: "paste" | "manual";
      pasteRaw: string;
      pasteError: string | null;
      pasteHint: string | null;
      draft: McpServerRecord;
    }
  | {
      kind: "storeInstall";
      item: StoreItem;
      customName: string;
      values: Record<string, string>;
      agents: string[];
      error?: string | null;
    }
  | {
      kind: "importConflict";
      agentId: string;
      name: string;
      existing: McpServerRecord;
      discovered: McpServerRecord;
    }
  | { kind: "backups" };

function blankDraft(agents: string[]): McpServerRecord {
  return {
    name: "",
    transport: "stdio",
    command: "",
    args: [],
    env: {},
    url: "",
    headers: {},
    paused: false,
    route: false,
    agents,
    disabledTools: [],
  };
}

export function createMcpState(bridge: McpBridge) {
  const servers = signal<McpServerRecord[]>([]);
  const agents = signal<McpAgentTarget[]>([]);
  const found = signal<FoundServer[]>([]);
  const warnings = signal<SyncWarning[]>([]);
  const started = signal(false);
  const loading = signal(false);
  const busy = signal(false);
  const backups = signal<BackupEntry[]>([]);
  const backupsLoading = signal(false);

  const tab = signal<McpTab>("managed");
  const search = signal("");
  const statusFilter = signal<StatusFilter>("all");
  const sortOrder = signal<"asc" | "desc">("asc");
  const selectionMode = signal(false);
  const selectedNames = signal<string[]>([]);
  const installedOnlyAgents = signal(true);
  const selectedName = signal<string | null>(null);
  const foundOpen = signal(true);
  const agentQuery = signal("");
  let foundOpenChosen = false;
  let detailDismissed = false;

  const calls = createMcpCallsSlice(bridge);
  const probeResults = signal<Record<string, CheckResult>>({});
  const probingName = signal<string | null>(null);
  const probingSet = signal<ReadonlySet<string>>(EMPTY_SET);
  const modal = signal<McpModalState | null>(null);
  const pageActive = signal(true);

  const gated = createPageGate(pageActive);

  const agentById = gated<ReadonlyMap<string, McpAgentTarget>>(
    () => new Map(agents().map((a) => [a.id, a])),
    new Map(),
  );

  const storeSlice = createMcpStoreSlice(bridge, { gated, agentById });

  function reconcileSelection(nextServers: readonly McpServerRecord[]): void {
    const sel = selectedName();
    if (sel !== null && !nextServers.some((s) => s.name === sel)) {
      selectedName.set(nextServers[0]?.name ?? null);
    } else if (sel === null && !detailDismissed) {
      selectedName.set(nextServers[0]?.name ?? null);
    }
  }

  function applySnapshot(snap: LibrarySnapshot): void {
    servers.set(snap.servers);
    agents.set(snap.agents);
    found.set(snap.found);
    warnings.set(snap.warnings);
    reconcileSelection(snap.servers);
    if (!foundOpenChosen) foundOpen.set(snap.found.length <= 3);
    if (tab() === "project") void storeSlice.loadProjectSnippets();
  }

  function applyMutation(res: MutationResult): void {
    if ("agents" in res && "found" in res) {
      applySnapshot(res);
      return;
    }
    servers.set(res.servers);
    warnings.set(res.warnings);
    reconcileSelection(res.servers);
    if (tab() === "project") void storeSlice.loadProjectSnippets();
  }

  function setFoundOpen(open: boolean): void {
    foundOpenChosen = true;
    foundOpen.set(open);
  }

  function selectServer(name: string | null): void {
    detailDismissed = name === null;
    selectedName.set(name);
  }

  async function refresh(): Promise<void> {
    loading.set(true);
    try {
      const snap = await bridge.snapshot();
      applySnapshot(snap);
    } catch (err) {
      toast(String(err), "error");
    } finally {
      loading.set(false);
    }
  }

  async function ensureStarted(): Promise<void> {
    if (started()) return;
    started.set(true);
    if (calls.routerStatus() === null && !calls.routerLoading()) {
      void calls.refreshRouterStatus();
    }
    await refresh();
  }

  const pausedCount = gated<number>(
    () => servers().reduce((acc, s) => acc + (s.paused ? 1 : 0), 0),
    0,
  );

  const filteredServers = gated<McpServerRecord[]>(
    () => {
      const q = search().trim().toLowerCase();
      const order = sortOrder();
      const sf = pausedCount() > 0 ? statusFilter() : "all";
      const list = servers().filter((srv) => {
        if (sf === "active" && srv.paused) return false;
        if (sf === "paused" && !srv.paused) return false;
        if (q.length === 0) return true;
        return (
          srv.name.toLowerCase().includes(q) ||
          srv.command.toLowerCase().includes(q) ||
          srv.url.toLowerCase().includes(q) ||
          srv.args.some((a) => a.toLowerCase().includes(q))
        );
      });
      return [...list].sort((a, b) => {
        const cmp = a.name.localeCompare(b.name);
        return order === "asc" ? cmp : -cmp;
      });
    },
    [],
    sameElements,
  );

  const filteredFound = gated<FoundServer[]>(
    () => {
      const q = search().trim().toLowerCase();
      if (q.length === 0) return found();
      return found().filter(
        (f) =>
          f.server.name.toLowerCase().includes(q) ||
          f.agentName.toLowerCase().includes(q) ||
          f.server.command.toLowerCase().includes(q) ||
          f.server.url.toLowerCase().includes(q),
      );
    },
    [],
    sameElements,
  );

  const selectedSet = gated<ReadonlySet<string>>(
    () => (selectedNames().length === 0 ? EMPTY_SET : new Set(selectedNames())),
    EMPTY_SET,
  );

  const selectedServer = gated<McpServerRecord | null>(() => {
    const name = selectedName();
    if (!name) return null;
    return servers().find((s) => s.name === name) ?? null;
  }, null);

  const visibleAgents = gated<McpAgentTarget[]>(
    () => {
      const all = agents();
      if (!installedOnlyAgents()) return all;
      const activeInServers = new Set(servers().flatMap((s) => s.agents));
      const filtered = all.filter((a) => a.installed || activeInServers.has(a.id));
      return filtered.length > 0 ? filtered : all;
    },
    [],
    sameElements,
  );

  const quickAgents = gated<McpAgentTarget[]>(
    () => {
      const all = agents();
      const installed = all.filter((a) => a.installed);
      if (installed.length > 0) return installed;
      const activeInServers = new Set(servers().flatMap((s) => s.agents));
      return all.filter((a) => activeInServers.has(a.id));
    },
    [],
    sameElements,
  );

  const filteredAgents = gated<McpAgentTarget[]>(
    () => {
      const q = agentQuery().trim().toLowerCase();
      const base = visibleAgents();
      if (q.length === 0) return base;
      return base.filter((a) => a.name.toLowerCase().includes(q) || a.id.includes(q));
    },
    [],
    sameElements,
  );

  const compatibleRouteServers = gated<McpServerRecord[]>(
    () => servers().filter((s) => !s.paused && s.transport !== "sse"),
    [],
    sameElements,
  );

  const routedServersCount = gated<number>(
    () => compatibleRouteServers().filter((s) => s.route).length,
    0,
  );

  const probingCount = gated<number>(() => {
    const set = probingSet();
    const single = probingName();
    if (single === null || set.has(single)) return set.size;
    return set.size + 1;
  }, 0);

  function isProbing(name: string): boolean {
    return probingName() === name || probingSet().has(name);
  }

  function defaultInstallAgents(): string[] {
    return agents()
      .filter((a) => a.installed)
      .map((a) => a.id);
  }

  async function toggleAgent(name: string, agentId: string, enabled: boolean): Promise<void> {
    busy.set(true);
    try {
      const res = await bridge.toggleServerAgent(name, agentId, enabled);
      applyMutation(res);
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function togglePaused(name: string, paused: boolean): Promise<void> {
    busy.set(true);
    try {
      const res = await bridge.setServerPaused(name, paused);
      applyMutation(res);
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function removeServer(name: string): Promise<void> {
    busy.set(true);
    try {
      const res = await bridge.removeServer(name);
      applyMutation(res);
      toast(ms().removedToast, "success");
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function importFound(
    agentId: string,
    name: string,
    conflict?: ConflictStrategy,
  ): Promise<void> {
    if (conflict === undefined) {
      const existing = servers().find((s) => s.name === name);
      const discovered = found().find(
        (f) => f.agentId === agentId && f.server.name === name,
      );
      if (existing && discovered && !sameServerConfig(existing, discovered.server)) {
        modal.set({
          kind: "importConflict",
          agentId,
          name,
          existing,
          discovered: discovered.server,
        });
        return;
      }
    }

    busy.set(true);
    try {
      const snap = await bridge.importFoundServer(agentId, name, conflict ?? "rename");
      applySnapshot(snap);
      if (modal()?.kind === "importConflict") {
        modal.set(null);
      }
      toast(ms().adoptedToast, "success");
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function importAllFound(): Promise<void> {
    const targets = [...filteredFound()];
    if (targets.length === 0) return;

    busy.set(true);
    let importedCount = 0;
    try {
      for (const item of targets) {
        const existing = servers().find((s) => s.name === item.server.name);
        if (existing && !sameServerConfig(existing, item.server)) {
          modal.set({
            kind: "importConflict",
            agentId: item.agentId,
            name: item.server.name,
            existing,
            discovered: item.server,
          });
          break;
        }
        const strategy: ConflictStrategy = existing ? "keep" : "rename";
        const snap = await bridge.importFoundServer(item.agentId, item.server.name, strategy);
        applySnapshot(snap);
        importedCount += 1;
      }
      if (importedCount > 0) {
        toast(ms().adoptedAllToast.replace("{n}", String(importedCount)), "success");
      }
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function removeFound(agentId: string, name: string): Promise<void> {
    busy.set(true);
    try {
      const snap = await bridge.removeFoundServer(agentId, name);
      applySnapshot(snap);
      const survived = snap.found.some((f) => f.agentId === agentId && f.server.name === name);
      toast(
        survived ? ms().removeFoundFailedToast : ms().removeFoundToast,
        survived ? "error" : "success",
      );
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function syncAll(): Promise<void> {
    busy.set(true);
    try {
      const snap = await bridge.syncAll();
      applySnapshot(snap);
      toast(ms().syncDoneToast, "success");
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function runCheck(name: string): Promise<void> {
    probingName.set(name);
    try {
      const res = await bridge.checkServer(name);
      probeResults.set({ ...probeResults(), [name]: res });
    } catch (err) {
      probeResults.set({
        ...probeResults(),
        [name]: {
          ok: false,
          serverName: "",
          serverVersion: "",
          tools: [],
          error: String(err),
          durationMs: 0,
        },
      });
    } finally {
      probingName.set(null);
    }
  }

  async function toggleDisabledTool(server: McpServerRecord, toolName: string): Promise<void> {
    const exists = server.disabledTools.includes(toolName);
    const nextDisabled = exists
      ? server.disabledTools.filter((t) => t !== toolName)
      : [...server.disabledTools, toolName];
    const updated: McpServerRecord = { ...server, disabledTools: nextDisabled };
    busy.set(true);
    try {
      const res = await bridge.saveServer(updated, server.name, "replace");
      applyMutation(res);
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function setServerRoute(name: string, route: boolean): Promise<void> {
    const srv = servers().find((s) => s.name === name);
    if (!srv || srv.route === route) return;
    if (route && calls.routerStatus() === null && !calls.routerLoading()) {
      void calls.refreshRouterStatus();
    }
    busy.set(true);
    try {
      const res = await bridge.saveServer({ ...srv, route }, srv.name, "replace");
      applyMutation(res);
      toast(ms().callsRouteSavedToast, "success");
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function enableRoutingForAllCompatible(): Promise<void> {
    const targets = compatibleRouteServers().filter((s) => !s.route);
    if (targets.length === 0) return;
    const batch = targets.map((s) => ({ ...s, route: true }));
    busy.set(true);
    try {
      let res: MutationResult | null = null;
      if (bridge.saveServers) {
        res = await bridge.saveServers(batch, "replace");
      } else {
        for (const srv of batch) {
          res = await bridge.saveServer(srv, srv.name, "replace");
        }
      }
      if (res) applyMutation(res);
      toast(ms().callsRouteAllSavedToast.replace("{n}", String(targets.length)), "success");
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function saveEditedServer(
    draft: McpServerRecord,
    originalName: string | null,
  ): Promise<boolean> {
    busy.set(true);
    const prevNames = new Set(servers().map((s) => s.name));
    try {
      const res = await bridge.saveServer(
        draft,
        originalName,
        originalName !== null ? "replace" : "rename",
      );
      applyMutation(res);
      const savedEntry =
        originalName === null
          ? res.servers.find((s) => !prevNames.has(s.name)) ??
            res.servers.find((s) => s.name === draft.name)
          : res.servers.find((s) => s.name === draft.name) ??
            res.servers.find((s) => s.name === originalName);
      selectedName.set(savedEntry?.name ?? draft.name);
      modal.set(null);
      toast(ms().savedToast, "success");
      return true;
    } catch (err) {
      toast(String(err), "error");
      return false;
    } finally {
      busy.set(false);
    }
  }

  async function installStoreItem(
    item: StoreItem,
    customName: string,
    values: Record<string, string>,
    targetAgents: string[],
  ): Promise<void> {
    for (const inp of item.inputs) {
      if (inp.required && (values[inp.key] ?? "").trim().length === 0) {
        const msg = `${ms().storeRequiredFieldError}${inp.label || inp.key}`;
        const cur = modal();
        if (cur?.kind === "storeInstall") {
          modal.set({ ...cur, error: msg });
        }
        toast(msg, "error");
        return;
      }
    }
    if (targetAgents.length === 0) {
      const msg = ms().storeNoAgentsBlocked;
      const cur = modal();
      if (cur?.kind === "storeInstall") {
        modal.set({ ...cur, error: msg });
      } else {
        modal.set({
          kind: "storeInstall",
          item,
          customName,
          values,
          agents: targetAgents,
          error: msg,
        });
      }
      toast(msg, "error");
      return;
    }

    busy.set(true);
    try {
      const prevNames = new Set(servers().map((s) => s.name));
      const res = await bridge.installStoreServer({
        item,
        name: customName.trim() || item.name,
        values,
        agents: targetAgents,
      });
      applyMutation(res);
      const added =
        res.servers.find((s) => s.marketId === item.id && !prevNames.has(s.name)) ??
        res.servers.find((s) => !prevNames.has(s.name));
      const installedName = added?.name ?? (customName.trim() || item.name);
      storeSlice.storeItems.set(
        storeSlice.storeItems().map((entry) =>
          entry.id === item.id ? { ...entry, have: installedName } : entry,
        ),
      );
      modal.set(null);
      toast(ms().storeInstalledToast, "success");
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  function openNewModal(mode: "paste" | "manual" = "paste"): void {
    if (calls.routerStatus() === null && !calls.routerLoading()) void calls.refreshRouterStatus();
    modal.set({
      kind: "editor",
      originalName: null,
      addMode: mode,
      pasteRaw: "",
      pasteError: null,
      pasteHint: null,
      draft: blankDraft(defaultInstallAgents()),
    });
  }

  function openEditModal(srv: McpServerRecord): void {
    if (calls.routerStatus() === null && !calls.routerLoading()) void calls.refreshRouterStatus();
    modal.set({
      kind: "editor",
      originalName: srv.name,
      addMode: "manual",
      pasteRaw: "",
      pasteError: null,
      pasteHint: null,
      draft: {
        ...srv,
        args: [...srv.args],
        env: { ...srv.env },
        headers: { ...srv.headers },
        agents: [...srv.agents],
        disabledTools: [...srv.disabledTools],
      },
    });
  }

  function openPasteModal(): void {
    openNewModal("paste");
  }

  async function applyPaste(raw: string): Promise<void> {
    try {
      const parsed = await bridge.parsePaste(raw);
      if (parsed.servers.length === 1) {
        const srv = parsed.servers[0];
        const hint = `${ms().modalPasteDetected} ${parsed.detectedKind}`;
        modal.set({
          kind: "editor",
          originalName: null,
          addMode: "manual",
          pasteRaw: raw,
          pasteError: null,
          pasteHint: hint,
          draft: { ...srv, agents: defaultInstallAgents() },
        });
        toast(hint, "info");
        return;
      }
      busy.set(true);
      const defaults = defaultInstallAgents();
      const batch = parsed.servers.map((srv) => ({ ...srv, agents: defaults }));
      let res: MutationResult | null = null;
      if (bridge.saveServers) {
        res = await bridge.saveServers(batch, "rename");
      } else {
        for (const srv of batch) {
          res = await bridge.saveServer(srv, null, "rename");
        }
      }
      if (res) applyMutation(res);
      modal.set(null);
      if (tab() !== "project") tab.set("managed");
      toast(ms().savedToast, "success");
    } catch (err) {
      const cur = modal();
      modal.set({
        kind: "editor",
        originalName: cur?.kind === "editor" ? cur.originalName : null,
        addMode: "paste",
        pasteRaw: raw,
        pasteError: String(err),
        pasteHint: null,
        draft: cur?.kind === "editor" ? cur.draft : blankDraft(defaultInstallAgents()),
      });
    } finally {
      busy.set(false);
    }
  }

  function triggerInstallStoreItem(item: StoreItem, forceCopy = false): void {
    const existing = item.have
      ? servers().find((s) => s.name === item.have || s.marketId === item.id)
      : undefined;
    if (!forceCopy && item.have && item.inputs.length === 0) {
      if (existing) {
        openEditModal(existing);
      } else {
        selectServer(item.have);
        if (tab() !== "managed") tab.set("managed");
      }
      toast(ms().storeAlreadyInstalledHint, "info");
      return;
    }

    const defaults = defaultInstallAgents();
    if (item.inputs.length > 0 || defaults.length === 0 || forceCopy) {
      modal.set({
        kind: "storeInstall",
        item,
        customName: forceCopy && item.have ? `${item.name}-copy` : item.name,
        values: {},
        agents: defaults,
        error: defaults.length === 0 ? ms().storeNoAgentsNotice : null,
      });
    } else {
      void installStoreItem(item, item.name, {}, defaults);
    }
  }

  async function loadBackups(): Promise<void> {
    if (!bridge.listBackups) {
      backups.set([]);
      return;
    }
    backupsLoading.set(true);
    try {
      backups.set(await bridge.listBackups(40));
    } catch (err) {
      toast(String(err), "error");
    } finally {
      backupsLoading.set(false);
    }
  }

  function openBackupsModal(): void {
    modal.set({ kind: "backups" });
    void loadBackups();
  }

  async function restoreBackup(backupId: string): Promise<void> {
    if (!bridge.restoreBackup) return;
    busy.set(true);
    try {
      const res = await bridge.restoreBackup(backupId, null);
      await refresh();
      await loadBackups();
      toast(res.removedNewFile ? ms().backupsRemovedToast : ms().backupsRestoredToast, "success");
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  function toggleSelectMode(): void {
    const next = !selectionMode();
    selectionMode.set(next);
    if (!next) selectedNames.set([]);
  }

  function toggleSelectServer(name: string): void {
    const cur = selectedNames();
    selectedNames.set(cur.includes(name) ? cur.filter((n) => n !== name) : [...cur, name]);
  }

  function selectAllFiltered(): void {
    selectedNames.set(filteredServers().map((s) => s.name));
  }

  function clearSelection(): void {
    selectedNames.set([]);
  }

  async function setAllAgents(targets: McpAgentTarget[], enabled: boolean): Promise<void> {
    const srv = selectedServer();
    if (!srv || targets.length === 0) return;
    const ids = targets.map((a) => a.id);
    const next = enabled
      ? Array.from(new Set([...srv.agents, ...ids]))
      : srv.agents.filter((id) => !ids.includes(id));
    busy.set(true);
    try {
      const res = await bridge.setServerAgents(srv.name, next);
      applyMutation(res);
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function batchSetPaused(paused: boolean): Promise<void> {
    const names = selectedNames();
    if (names.length === 0) return;
    busy.set(true);
    try {
      let res: MutationResult | null = null;
      if (bridge.batchSetPaused) {
        res = await bridge.batchSetPaused(names, paused);
      } else {
        for (const name of names) {
          res = await bridge.setServerPaused(name, paused);
        }
      }
      if (res) applyMutation(res);
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function batchRemoveSelected(): Promise<void> {
    const names = [...selectedNames()];
    if (names.length === 0) return;
    busy.set(true);
    try {
      let res: MutationResult | null = null;
      if (bridge.batchRemoveServers) {
        res = await bridge.batchRemoveServers(names);
      } else {
        for (const name of names) {
          res = await bridge.removeServer(name);
        }
      }
      if (res) applyMutation(res);
      selectedNames.set([]);
      selectionMode.set(false);
      toast(ms().removedToast, "success");
    } catch (err) {
      toast(String(err), "error");
    } finally {
      busy.set(false);
    }
  }

  async function probeAllServers(): Promise<void> {
    const active = servers().filter((s) => !s.paused);
    if (active.length === 0) return;
    const names = active.map((s) => s.name);
    probingSet.set(new Set(names));
    let cursor = 0;
    const pendingPatch: Record<string, CheckResult> = {};
    let flushScheduled = false;
    const flushPatch = () => {
      flushScheduled = false;
      const keys = Object.keys(pendingPatch);
      if (keys.length === 0) return;
      const merged = { ...probeResults(), ...pendingPatch };
      for (const k of keys) delete pendingPatch[k];
      probeResults.set(merged);
    };

    const worker = async (): Promise<void> => {
      while (cursor < names.length) {
        const name = names[cursor];
        cursor += 1;
        let res: CheckResult;
        try {
          res = await bridge.checkServer(name);
        } catch (err) {
          res = {
            ok: false,
            serverName: "",
            serverVersion: "",
            tools: [],
            error: String(err),
            durationMs: 0,
          };
        }
        pendingPatch[name] = res;
        const nextSet = new Set(probingSet());
        nextSet.delete(name);
        probingSet.set(nextSet.size === 0 ? EMPTY_SET : nextSet);
        if (!flushScheduled) {
          flushScheduled = true;
          queueMicrotask(flushPatch);
        }
      }
    };

    const count = Math.min(PROBE_ALL_CONCURRENCY, names.length);
    await Promise.all(Array.from({ length: count }, worker));
    flushPatch();
    probingSet.set(EMPTY_SET);
  }

  return {
    bridge,
    servers,
    agents,
    found,
    warnings,
    started,
    loading,
    busy,
    tab,
    search,
    statusFilter,
    sortOrder,
    selectionMode,
    selectedNames,
    selectedSet,
    pausedCount,
    agentById,
    installedOnlyAgents,
    selectedName,
    foundOpen,
    agentQuery,
    setFoundOpen,
    selectServer,
    ...storeSlice,
    probeResults,
    probingName,
    probingCount,
    isProbing,
    modal,
    pageActive,
    ensureStarted,
    refresh,
    filteredServers,
    filteredFound,
    filteredAgents,
    selectedServer,
    visibleAgents,
    quickAgents,
    compatibleRouteServers,
    routedServersCount,
    defaultInstallAgents,
    toggleAgent,
    togglePaused,
    removeServer,
    importFound,
    importAllFound,
    removeFound,
    syncAll,
    runCheck,
    toggleDisabledTool,
    saveEditedServer,
    installStoreItem,
    openNewModal,
    openEditModal,
    openPasteModal,
    applyPaste,
    triggerInstallStoreItem,
    toggleSelectMode,
    toggleSelectServer,
    selectAllFiltered,
    clearSelection,
    setAllAgents,
    batchSetPaused,
    batchRemoveSelected,
    probeAllServers,
    backups,
    backupsLoading,
    loadBackups,
    openBackupsModal,
    restoreBackup,
    ...calls,
    setServerRoute,
    enableRoutingForAllCompatible,
  };
}

export type McpState = ReturnType<typeof createMcpState>;
