import { keymap, mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { ProjectsPage } from "../src/pages/projects";
import type {
  CopyRecord,
  DeployMode,
  PendingProjectSkillPlan,
  ProjectEntry,
  ProjectsBridgeApi,
  RegistrySnapshot,
} from "../src/pages/projects/types";
import { tsxPageKeyHandler, tsxPageModalOpen } from "../src/services/events";
import { applyThemeMode, tokenColor } from "../src/services/theme";

const savedCalls = signal(0);
const approvedCalls = signal(0);
const removedCalls = signal(0);
const updatedCalls = signal(0);
const registeredCalls = signal(0);

function createMockBridge(): ProjectsBridgeApi {
  let projects: ProjectEntry[] = [
    { name: "alpha", path: "/repos/alpha", createdAt: "2026-01-01T00:00:00Z" },
    { name: "beta", path: "/repos/beta", createdAt: "2026-01-02T00:00:00Z" },
  ];
  const skillsByProject: Record<string, Record<string, string[]>> = {
    alpha: { "claude-code": ["skill-a"] },
    beta: { codex: ["skill-b"] },
  };
  const modesByProject: Record<string, Record<string, DeployMode>> = {
    alpha: { ".claude/skills": "symlink" },
    beta: { ".codex/skills": "copy" },
  };
  const copiesByProject: Record<string, CopyRecord[]> = {
    alpha: [
      {
        projectName: "alpha",
        relativePath: ".claude/skills",
        skillName: "skill-a",
        state: "stale",
        detail: "outdated",
      },
    ],
    beta: [],
  };
  let alphaPlan: PendingProjectSkillPlan | null = {
    planId: "plan-1",
    planHash: "hash-1",
    canonicalRoot: "/repos/alpha",
    isRegistered: true,
    owner: "mcp-client",
    affectedAgents: ["claude-code"],
    operations: [
      { name: "skill-c", action: "create", skillPath: ".claude/skills/skill-c" },
    ],
    expiresAt: "2027-01-01T00:00:00Z",
    approved: false,
    approvalSource: null,
  };

  return {
    async loadRegistry(): Promise<RegistrySnapshot> {
      return {
        projects: [...projects],
        profiles: [
          {
            id: "claude-code",
            displayName: "Claude Code",
            projectSkillsRel: ".claude/skills",
            hasProjectSkills: true,
            enabled: true,
          },
          {
            id: "codex",
            displayName: "Codex",
            projectSkillsRel: ".codex/skills",
            hasProjectSkills: true,
            enabled: true,
          },
        ],
        hubSkills: ["skill-a", "skill-b", "skill-c"],
      };
    },
    async loadSkillsList(project: string) {
      return {
        agents: { ...(skillsByProject[project] ?? {}) },
        deployModes: { ...(modesByProject[project] ?? {}) },
      };
    },
    async loadCopyStatus(project: string) {
      const entry = projects.find((p) => p.name === project) ?? projects[0];
      return {
        project: entry,
        agents: { ...(skillsByProject[project] ?? {}) },
        deployModes: { ...(modesByProject[project] ?? {}) },
        copies: [...(copiesByProject[project] ?? [])],
        rules: project === "alpha" ? ["symlink-default"] : [],
      };
    },
    async saveAndSync(path, agents, deployModes) {
      const entry = projects.find((p) => p.path === path);
      if (entry) {
        skillsByProject[entry.name] = { ...agents };
        modesByProject[entry.name] = { ...deployModes };
      }
      savedCalls.update((n) => n + 1);
      return Object.values(agents).reduce((acc, list) => acc + list.length, 0);
    },
    async retryCopies(project: string) {
      return (copiesByProject[project] ?? []).map((c) => ({ ...c, state: "current" }));
    },
    async forgetCopy(project: string, rel: string, skill: string) {
      copiesByProject[project] = (copiesByProject[project] ?? []).filter(
        (c) => !(c.relativePath === rel && c.skillName === skill),
      );
    },
    async registerProject(path: string) {
      const name = path.split("/").filter(Boolean).pop() ?? "new-project";
      const created: ProjectEntry = {
        name,
        path,
        createdAt: "2026-01-03T00:00:00Z",
      };
      projects = [...projects, created];
      skillsByProject[name] = {};
      modesByProject[name] = {};
      copiesByProject[name] = [];
      registeredCalls.update((n) => n + 1);
      return created;
    },
    async updateProjectPath(name: string, path: string) {
      projects = projects.map((p) => (p.name === name ? { ...p, path } : p));
      updatedCalls.update((n) => n + 1);
    },
    async removeProject(name: string) {
      projects = projects.filter((p) => p.name !== name);
      removedCalls.update((n) => n + 1);
    },
    async pendingPlan(projectRoot: string) {
      return projectRoot === "/repos/alpha" ? alphaPlan : null;
    },
    async approvePlan() {
      if (alphaPlan) {
        alphaPlan = { ...alphaPlan, approved: true, approvalSource: "skillstar" };
      }
      approvedCalls.update((n) => n + 1);
    },
    async pickFolder() {
      return "/repos/picked";
    },
  };
}

function Harness() {
  applyThemeMode("current");
  keymap.bind(
    "escape",
    () => {
      const handler = tsxPageKeyHandler();
      if (tsxPageModalOpen() && handler) {
        handler("escape", false);
      }
    },
    { when: "always" },
  );

  const mock = createMockBridge();
  return (
    <Window
      id="projects-test"
      title="Projects Test"
      defaultSize={{ width: 1080, height: 720 }}
    >
      <View
        style={{
          flex: 1,
          display: "flex",
          flexDirection: "column",
          backgroundColor: tokenColor("bg"),
        }}
      >
        <Text testID="mock-counters">
          {`saved=${savedCalls()} approved=${approvedCalls()} registered=${registeredCalls()} updated=${updatedCalls()} removed=${removedCalls()}`}
        </Text>
        <ProjectsPage bridge={mock} />
      </View>
    </Window>
  );
}

mount(Harness);
