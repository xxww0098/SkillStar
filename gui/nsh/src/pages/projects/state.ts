import { signal, type Signal } from "nsh";
import { ProjectsDomain } from "skillstar-native";
import type {
  AgentProfileRecord,
  CopyRecord,
  CopyStatusSnapshot,
  DeployMode,
  PendingProjectSkillPlan,
  ProjectEntry,
  ProjectsBridgeApi,
  RegistrySnapshot,
  SkillsListSnapshot,
} from "./types";

function parseJson<T>(raw: string, fallback: T): T {
  try {
    return JSON.parse(raw) as T;
  } catch {
    return fallback;
  }
}

/** Real Rust `nshm` domain bridge (`ProjectsDomain`). */
export const realProjectsBridge: ProjectsBridgeApi = {
  async loadRegistry(): Promise<RegistrySnapshot> {
    const raw = await ProjectsDomain.loadRegistry();
    return JSON.parse(raw) as RegistrySnapshot;
  },
  async loadSkillsList(project: string): Promise<SkillsListSnapshot> {
    const raw = await ProjectsDomain.loadSkillsList(project);
    return parseJson<SkillsListSnapshot>(raw, { agents: {}, deployModes: {} });
  },
  async loadCopyStatus(project: string): Promise<CopyStatusSnapshot> {
    const raw = await ProjectsDomain.loadCopyStatus(project);
    return JSON.parse(raw);
  },
  async saveAndSync(
    path: string,
    agents: Record<string, string[]>,
    deployModes: Record<string, DeployMode>,
  ): Promise<number> {
    return ProjectsDomain.saveAndSync(path, JSON.stringify(agents), JSON.stringify(deployModes));
  },
  async retryCopies(project: string): Promise<CopyRecord[]> {
    const raw = await ProjectsDomain.retryCopies(project);
    return parseJson<CopyRecord[]>(raw, []);
  },
  async forgetCopy(project: string, rel: string, skill: string): Promise<void> {
    await ProjectsDomain.forgetCopy(project, rel, skill);
  },
  async registerProject(path: string): Promise<ProjectEntry> {
    const raw = await ProjectsDomain.registerProject(path);
    return JSON.parse(raw) as ProjectEntry;
  },
  async updateProjectPath(name: string, path: string): Promise<void> {
    await ProjectsDomain.updateProjectPath(name, path);
  },
  async removeProject(name: string): Promise<void> {
    await ProjectsDomain.removeProject(name);
  },
  async pendingPlan(projectRoot: string): Promise<PendingProjectSkillPlan | null> {
    const raw = await ProjectsDomain.pendingProjectSkillPlan(projectRoot);
    return parseJson<PendingProjectSkillPlan | null>(raw, null);
  },
  async approvePlan(planId: string, planHash: string): Promise<void> {
    await ProjectsDomain.approveProjectSkillPlan(planId, planHash);
  },
  async pickFolder(prompt: string): Promise<string> {
    return ProjectsDomain.pickFolder(prompt);
  },
};

export interface ProjectsDialogState {
  kind: "register" | "changePath" | "remove" | "forgetCopy";
  pathInput?: string;
  projectName?: string;
  rel?: string;
  skill?: string;
  error?: string;
  busy?: boolean;
}

export interface ProjectsStore {
  projects: Signal<ProjectEntry[]>;
  profiles: Signal<AgentProfileRecord[]>;
  hubSkills: Signal<string[]>;
  searchQuery: Signal<string>;
  selectedName: Signal<string | null>;
  loading: Signal<boolean>;
  saving: Signal<boolean>;
  dirty: Signal<boolean>;
  error: Signal<string | null>;
  statusMessage: Signal<string | null>;
  draftAgents: Signal<Record<string, string[]>>;
  draftDeployModes: Signal<Record<string, DeployMode>>;
  expandedAgent: Signal<string | null>;
  copies: Signal<CopyRecord[]>;
  rules: Signal<string[]>;
  pendingPlan: Signal<PendingProjectSkillPlan | null>;
  dialog: Signal<ProjectsDialogState | null>;
  dialogPath: Signal<string>;
  selectedProject(): ProjectEntry | null;
  filteredProjects(): ProjectEntry[];
  loadAll(): Promise<void>;
  selectProject(name: string): Promise<void>;
  toggleSkill(agentId: string, skillName: string): void;
  toggleAgent(agentId: string): void;
  setDeployMode(rel: string, mode: DeployMode): void;
  saveAndSync(): Promise<void>;
  retryCopies(): Promise<void>;
  approvePendingPlan(): Promise<void>;
  openRegisterDialog(): void;
  openChangePathDialog(): void;
  openRemoveDialog(): void;
  openForgetCopyDialog(rel: string, skill: string): void;
  closeDialog(): void;
  submitDialog(): Promise<void>;
  pickFolderForDialog(prompt: string): Promise<void>;
}

export function createProjectsStore(bridge: ProjectsBridgeApi = realProjectsBridge): ProjectsStore {
  const projects = signal<ProjectEntry[]>([]);
  const profiles = signal<AgentProfileRecord[]>([]);
  const hubSkills = signal<string[]>([]);
  const searchQuery = signal("");
  const selectedName = signal<string | null>(null);
  const loading = signal(false);
  const saving = signal(false);
  const dirty = signal(false);
  const error = signal<string | null>(null);
  const statusMessage = signal<string | null>(null);
  const draftAgents = signal<Record<string, string[]>>({});
  const draftDeployModes = signal<Record<string, DeployMode>>({});
  const expandedAgent = signal<string | null>(null);
  const copies = signal<CopyRecord[]>([]);
  const rules = signal<string[]>([]);
  const pendingPlan = signal<PendingProjectSkillPlan | null>(null);
  const dialog = signal<ProjectsDialogState | null>(null);
  const dialogPath = signal("");

  let selectSeq = 0;

  const selectedProject = (): ProjectEntry | null => {
    const name = selectedName();
    if (!name) return null;
    return projects().find((p) => p.name === name) ?? null;
  };

  const filteredProjects = (): ProjectEntry[] => {
    const q = searchQuery().trim().toLowerCase();
    if (!q) return projects();
    return projects().filter(
      (p) => p.name.toLowerCase().includes(q) || p.path.toLowerCase().includes(q),
    );
  };

  const selectProject = async (name: string): Promise<void> => {
    const seq = ++selectSeq;
    selectedName.set(name);
    dirty.set(false);
    error.set(null);
    statusMessage.set(null);
    expandedAgent.set(null);

    const entry = projects().find((p) => p.name === name);
    try {
      const skillsSnap = await bridge.loadSkillsList(name);
      if (seq !== selectSeq) return;
      draftAgents.set({ ...skillsSnap.agents });
      draftDeployModes.set({ ...skillsSnap.deployModes });
    } catch (err) {
      if (seq !== selectSeq) return;
      error.set(String(err));
    }

    try {
      const status = await bridge.loadCopyStatus(name);
      if (seq !== selectSeq) return;
      copies.set(status.copies);
      rules.set(status.rules);
    } catch {
      if (seq !== selectSeq) return;
      copies.set([]);
      rules.set([]);
    }

    if (entry) {
      try {
        const plan = await bridge.pendingPlan(entry.path);
        if (seq !== selectSeq) return;
        pendingPlan.set(plan);
      } catch {
        if (seq !== selectSeq) return;
        pendingPlan.set(null);
      }
    }
  };

  const loadAll = async (): Promise<void> => {
    loading.set(true);
    error.set(null);
    try {
      const snap = await bridge.loadRegistry();
      projects.set(snap.projects);
      profiles.set(snap.profiles);
      hubSkills.set(snap.hubSkills);
      const current = selectedName();
      if (current && snap.projects.some((p) => p.name === current)) {
        if (!dirty()) {
          await selectProject(current);
        }
      } else if (snap.projects.length > 0) {
        await selectProject(snap.projects[0].name);
      } else {
        ++selectSeq;
        searchQuery.set("");
        dirty.set(false);
        selectedName.set(null);
        draftAgents.set({});
        draftDeployModes.set({});
        copies.set([]);
        rules.set([]);
        pendingPlan.set(null);
      }
    } catch (err) {
      error.set(String(err));
    } finally {
      loading.set(false);
    }
  };

  const toggleSkill = (agentId: string, skillName: string): void => {
    const cur = { ...draftAgents() };
    const list = new Set(cur[agentId] ?? []);
    if (list.has(skillName)) {
      list.delete(skillName);
    } else {
      list.add(skillName);
    }
    cur[agentId] = Array.from(list).sort();
    draftAgents.set(cur);
    dirty.set(true);
  };

  const toggleAgent = (agentId: string): void => {
    const cur = { ...draftAgents() };
    if ((cur[agentId] ?? []).length > 0 || agentId in cur) {
      delete cur[agentId];
    } else {
      cur[agentId] = [];
    }
    draftAgents.set(cur);
    dirty.set(true);
  };

  const setDeployMode = (rel: string, mode: DeployMode): void => {
    draftDeployModes.set({ ...draftDeployModes(), [rel]: mode });
    dirty.set(true);
  };

  const saveAndSync = async (): Promise<void> => {
    const entry = selectedProject();
    if (!entry || saving()) return;
    saving.set(true);
    error.set(null);
    try {
      const count = await bridge.saveAndSync(entry.path, draftAgents(), draftDeployModes());
      dirty.set(false);
      statusMessage.set(`Synced ${count} skill(s)`);
      const status = await bridge.loadCopyStatus(entry.name);
      copies.set(status.copies);
      rules.set(status.rules);
    } catch (err) {
      error.set(String(err));
    } finally {
      saving.set(false);
    }
  };

  const retryCopies = async (): Promise<void> => {
    const entry = selectedProject();
    if (!entry || dirty() || saving()) return;
    saving.set(true);
    error.set(null);
    try {
      const next = await bridge.retryCopies(entry.name);
      copies.set(next);
      statusMessage.set(`Retried ${next.length} record(s)`);
    } catch (err) {
      error.set(String(err));
    } finally {
      saving.set(false);
    }
  };

  const approvePendingPlan = async (): Promise<void> => {
    const plan = pendingPlan();
    if (!plan || plan.approved) return;
    error.set(null);
    try {
      await bridge.approvePlan(plan.planId, plan.planHash);
      pendingPlan.set({ ...plan, approved: true, approvalSource: "skillstar" });
      statusMessage.set("Approved MCP plan");
    } catch (err) {
      error.set(String(err));
    }
  };

  const openRegisterDialog = (): void => {
    dialogPath.set("");
    dialog.set({ kind: "register", pathInput: "", error: undefined, busy: false });
  };

  const openChangePathDialog = (): void => {
    const entry = selectedProject();
    if (!entry || dirty()) return;
    dialogPath.set(entry.path);
    dialog.set({
      kind: "changePath",
      projectName: entry.name,
      pathInput: entry.path,
      error: undefined,
      busy: false,
    });
  };

  const openRemoveDialog = (): void => {
    const entry = selectedProject();
    if (!entry || dirty()) return;
    dialog.set({
      kind: "remove",
      projectName: entry.name,
      error: undefined,
      busy: false,
    });
  };

  const openForgetCopyDialog = (rel: string, skill: string): void => {
    const entry = selectedProject();
    if (!entry || dirty()) return;
    dialog.set({
      kind: "forgetCopy",
      projectName: entry.name,
      rel,
      skill,
      error: undefined,
      busy: false,
    });
  };

  const closeDialog = (): void => {
    if (dialog()?.busy) return;
    dialog.set(null);
  };

  const pickFolderForDialog = async (prompt: string): Promise<void> => {
    const cur = dialog();
    if (!cur) return;
    try {
      const chosen = await bridge.pickFolder(prompt);
      if (chosen) {
        dialogPath.set(chosen);
        dialog.set({ ...cur, pathInput: chosen, error: undefined });
      }
    } catch (err) {
      dialog.set({ ...cur, error: String(err) });
    }
  };

  const submitDialog = async (): Promise<void> => {
    const cur = dialog();
    if (!cur || cur.busy) return;
    dialog.set({ ...cur, busy: true, error: undefined });
    try {
      if (cur.kind === "register") {
        const path = dialogPath().trim();
        if (!path) {
          dialog.set({ ...cur, busy: false, error: "Path is required" });
          return;
        }
        const created = await bridge.registerProject(path);
        dialog.set(null);
        await loadAll();
        await selectProject(created.name);
      } else if (cur.kind === "changePath" && cur.projectName) {
        const path = dialogPath().trim();
        if (!path) {
          dialog.set({ ...cur, busy: false, error: "Path is required" });
          return;
        }
        await bridge.updateProjectPath(cur.projectName, path);
        dialog.set(null);
        await loadAll();
      } else if (cur.kind === "remove" && cur.projectName) {
        await bridge.removeProject(cur.projectName);
        dialog.set(null);
        selectedName.set(null);
        await loadAll();
      } else if (cur.kind === "forgetCopy" && cur.projectName && cur.rel && cur.skill) {
        await bridge.forgetCopy(cur.projectName, cur.rel, cur.skill);
        const target = cur.projectName;
        dialog.set(null);
        const status = await bridge.loadCopyStatus(target);
        copies.set(status.copies);
      }
    } catch (err) {
      dialog.set({ ...cur, busy: false, error: String(err) });
    }
  };

  return {
    projects,
    profiles,
    hubSkills,
    searchQuery,
    selectedName,
    loading,
    saving,
    dirty,
    error,
    statusMessage,
    draftAgents,
    draftDeployModes,
    expandedAgent,
    copies,
    rules,
    pendingPlan,
    dialog,
    dialogPath,
    selectedProject,
    filteredProjects,
    loadAll,
    selectProject,
    toggleSkill,
    toggleAgent,
    setDeployMode,
    saveAndSync,
    retryCopies,
    approvePendingPlan,
    openRegisterDialog,
    openChangePathDialog,
    openRemoveDialog,
    openForgetCopyDialog,
    closeDialog,
    submitDialog,
    pickFolderForDialog,
  };
}
