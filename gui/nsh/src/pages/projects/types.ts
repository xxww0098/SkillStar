export type DeployMode = "symlink" | "copy";

export interface ProjectEntry {
  name: string;
  path: string;
  createdAt: string;
}

export interface AgentProfileRecord {
  id: string;
  displayName: string;
  icon?: string | null;
  projectSkillsRel?: string | null;
  hasProjectSkills: boolean;
  enabled: boolean;
}

export interface RegistrySnapshot {
  projects: ProjectEntry[];
  profiles: AgentProfileRecord[];
  hubSkills: string[];
}

export interface SkillsListSnapshot {
  agents: Record<string, string[]>;
  deployModes: Record<string, DeployMode>;
}

export interface CopyRecord {
  projectName: string;
  relativePath: string;
  skillName: string;
  state: string;
  detail?: string | null;
}

export interface CopyStatusSnapshot {
  project: ProjectEntry;
  agents: Record<string, string[]>;
  deployModes: Record<string, DeployMode>;
  copies: CopyRecord[];
  rules: string[];
}

export interface PendingPlanOperation {
  name: string;
  action: "create" | "already";
  skillPath: string;
}

export interface PendingProjectSkillPlan {
  planId: string;
  planHash: string;
  canonicalRoot: string;
  isRegistered: boolean;
  owner: string;
  affectedAgents: string[];
  operations: PendingPlanOperation[];
  expiresAt: string;
  approved: boolean;
  approvalSource?: "skillstar" | "elicitation" | null;
}

export interface ProjectsBridgeApi {
  loadRegistry(): Promise<RegistrySnapshot>;
  loadSkillsList(project: string): Promise<SkillsListSnapshot>;
  loadCopyStatus(project: string): Promise<CopyStatusSnapshot>;
  saveAndSync(
    path: string,
    agents: Record<string, string[]>,
    deployModes: Record<string, DeployMode>,
  ): Promise<number>;
  retryCopies(project: string): Promise<CopyRecord[]>;
  forgetCopy(project: string, rel: string, skill: string): Promise<void>;
  registerProject(path: string): Promise<ProjectEntry>;
  updateProjectPath(name: string, path: string): Promise<void>;
  removeProject(name: string): Promise<void>;
  pendingPlan(projectRoot: string): Promise<PendingProjectSkillPlan | null>;
  approvePlan(planId: string, planHash: string): Promise<void>;
  pickFolder(prompt: string): Promise<string>;
}
