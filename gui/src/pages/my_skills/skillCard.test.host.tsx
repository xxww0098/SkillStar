import { Text, View, host, mount, signal, type JSX } from "nsh";
import { Button } from "nsh/base";
import { beginSave } from "../../chrome/saveStatus";
import { SkillCard, cardHandle } from "./skillCard";
import {
  busy,
  selectedSkill,
  setSkillUpdateCallForTest,
  setSnapshotLoaderForTest,
  skills,
  updateAllPending,
  updatingBatch,
} from "./state";
import type { SkillRecord } from "./filters";

// 技能卡副标题（来源 chip）的无头装置：卡身点击与来源点击的落点必须分开
// ——在线来源经系统浏览器外开，本地/无远端来源打开技能文件夹，卡身点击才开详情抽屉。
//
// 装置纪律（同 detailDrawer.test.host.tsx）：state.busy 先置 hold，装载尾
// 的后台更新检查被挡住，本机不发真实网络检查。

const LINKED: SkillRecord = {
  name: "chief-of-staff",
  description: "Pursue a long-running goal in a single session.",
  skillType: "hub",
  stars: 0,
  installed: true,
  updateAvailable: false,
  upstreamChange: null,
  lastUpdated: "",
  gitUrl: "https://github.com/mattpocock/skills",
  author: "mattpocock",
  agentLinks: [],
  source: "mattpocock/skills",
};

const LOCAL_UNTRACKED: SkillRecord = {
  name: "orca-cli",
  description: "Operate Orca-managed worktrees and terminals.",
  skillType: "hub",
  stars: 0,
  installed: true,
  updateAvailable: false,
  upstreamChange: null,
  lastUpdated: "",
  gitUrl: "",
  agentLinks: [],
  source: "orca-cli",
  localPath: "/Users/test/.skillstar/data/skills/installed/orca-cli",
};

const NEEDS_UPDATE: SkillRecord = {
  name: "needs-update",
  description: "A hub skill with an upstream update.",
  skillType: "hub",
  stars: 0,
  installed: true,
  updateAvailable: true,
  upstreamChange: null,
  lastUpdated: "",
  gitUrl: "https://github.com/acme/needs-update",
  author: "acme",
  agentLinks: [],
  source: "acme/needs-update",
};

const LOCAL_EXPLICIT: SkillRecord = {
  name: "local-notes",
  description: "User-authored local skill.",
  skillType: "local",
  stars: 0,
  installed: true,
  updateAvailable: false,
  upstreamChange: null,
  lastUpdated: "",
  gitUrl: "",
  agentLinks: [],
  source: "local-notes",
  localPath: "/Users/test/.skillstar/data/skills/installed/local-notes",
};

const FAST_SKILL: SkillRecord = {
  ...NEEDS_UPDATE,
  name: "fast-skill",
  source: "acme/fast",
  gitUrl: "https://github.com/acme/fast",
};

const FAIL_SKILL: SkillRecord = {
  ...NEEDS_UPDATE,
  name: "fail-skill",
  source: "acme/fail",
  gitUrl: "https://github.com/acme/fail",
};

const REMOVED_SKILL: SkillRecord = {
  ...NEEDS_UPDATE,
  name: "removed-skill",
  source: "acme/removed",
  gitUrl: "https://github.com/acme/removed",
};

const SLOW_SKILL: SkillRecord = {
  ...NEEDS_UPDATE,
  name: "slow-skill",
  source: "acme/slow",
  gitUrl: "https://github.com/acme/slow",
};

const FAST_SKILL_UPDATED: SkillRecord = { ...FAST_SKILL, updateAvailable: false };
const REMOVED_SKILL_AFTER: SkillRecord = {
  ...REMOVED_SKILL,
  updateAvailable: false,
  upstreamChange: { kind: "removed" },
};
const SLOW_SKILL_UPDATED: SkillRecord = { ...SLOW_SKILL, updateAvailable: false };

const openedFolders = signal<string[]>([]);
cardHandle.onOpenFolder = (name) => {
  openedFolders.set([...openedFolders(), name]);
};

let batchTriggered = false;
busy.set("card-fixture-hold");
skills.set([FAST_SKILL, FAIL_SKILL, REMOVED_SKILL, SLOW_SKILL]);

// 这一轮刷新走假快照，finally 不再打真网。批量更新留在这个进程里：
// nsh 的 modules 替身把函数参数收成 JSON null，测不到「谁先完成谁停」。
setSnapshotLoaderForTest(async () => ({
  skills: batchTriggered
    ? [FAST_SKILL_UPDATED, FAIL_SKILL, REMOVED_SKILL_AFTER, SLOW_SKILL_UPDATED]
    : [],
  agents: [],
  favorites: [],
  favoritesLocked: false,
  descriptionChoices: {},
}));

const updateCalls = signal("none");
let releaseFast: (() => void) | null = null;
let releaseFail: (() => void) | null = null;
let releaseRemoved: (() => void) | null = null;
let releaseSlow: (() => void) | null = null;
setSkillUpdateCallForTest(async (names, onSettled) => {
  batchTriggered = true;
  updateCalls.set(names.join("+"));
  await new Promise<void>((resolve) => {
    releaseFast = resolve;
  });
  onSettled({ name: FAST_SKILL.name, outcome: "updated" });
  await new Promise<void>((resolve) => {
    releaseFail = resolve;
  });
  onSettled({ name: FAIL_SKILL.name, outcome: "unchanged" });
  await new Promise<void>((resolve) => {
    releaseRemoved = resolve;
  });
  onSettled({ name: REMOVED_SKILL.name, outcome: "removed" });
  await new Promise<void>((resolve) => {
    releaseSlow = resolve;
  });
  onSettled({ name: SLOW_SKILL.name, outcome: "updated" });
  return {
    updated: [FAST_SKILL.name, SLOW_SKILL.name].map((name) => ({
      name,
      agentLinkFailures: [],
      projectsUpdated: [],
    })),
    failed: [{ name: FAIL_SKILL.name, error: "network error" }],
    skipped: [REMOVED_SKILL.name],
    identityChanged: [],
    channelManaged: [],
    notUpdatable: [],
    projectsUpdated: [],
    projectFailures: [],
  };
});
host.on("harness", (data) => {
  const action = (data as { action?: string } | null)?.action;
  if (action === "settle-fast") releaseFast?.();
  if (action === "settle-fail") releaseFail?.();
  if (action === "settle-removed") releaseRemoved?.();
  if (action === "settle-slow") releaseSlow?.();
});

// 卡面不放保存状态行（界面约定）：卡会用到的那两个保存 id 都置成进行中，
// 卡身不该因此多出「正在保存」，翻转成功后也不该多出「已保存」。
beginSave(`update:${LINKED.name}`);
beginSave(`link:${LINKED.name}:claude`);

function batchSkill(fallback: SkillRecord): SkillRecord {
  return skills().find((item) => item.name === fallback.name) ?? fallback;
}

function App(): JSX.Element {
  return (
    <View style={{ display: "flex", flexDirection: "column", gap: 12, padding: 16 }}>
      <View style={{ display: "flex", flexDirection: "row", gap: 12 }}>
        <SkillCard skill={() => LINKED} listMode={false} />
        <SkillCard skill={() => LOCAL_UNTRACKED} listMode={false} />
        <SkillCard skill={() => LOCAL_EXPLICIT} listMode={false} />
        <SkillCard skill={() => NEEDS_UPDATE} listMode={false} />
      </View>
      <Button
        testID="host-update-pair"
        onPress={() => {
          // 装载尾的空快照会把名单刷掉，按下时再放回这四张。
          batchTriggered = false;
          skills.set([FAST_SKILL, FAIL_SKILL, REMOVED_SKILL, SLOW_SKILL]);
          busy.set(null);
          updateAllPending();
        }}
      >
        <Text>update-pair</Text>
      </Button>
      <Button
        testID="host-busy-update"
        onPress={() => {
          if (busy() === NEEDS_UPDATE.name) {
            busy.set("card-fixture-hold");
            updatingBatch.set(new Set());
          } else {
            busy.set(NEEDS_UPDATE.name);
            updatingBatch.set(new Set([NEEDS_UPDATE.name]));
          }
        }}
      >
        <Text>busy-update</Text>
      </Button>
      <Text testID="card-selected">{`selected:${selectedSkill() ?? "none"}`}</Text>
      <Text testID="opened-folders">{`folders:${openedFolders().join(",") || "none"}`}</Text>
      <View style={{ display: "flex", flexDirection: "row", gap: 12 }}>
        <SkillCard skill={() => batchSkill(FAST_SKILL)} listMode={false} />
        <SkillCard skill={() => batchSkill(FAIL_SKILL)} listMode={false} />
      </View>
      <View style={{ display: "flex", flexDirection: "row", gap: 12 }}>
        <SkillCard skill={() => batchSkill(REMOVED_SKILL)} listMode={false} />
        <SkillCard skill={() => batchSkill(SLOW_SKILL)} listMode={false} />
      </View>
      <Text testID="update-calls">{`calls:${updateCalls()}`}</Text>
    </View>
  );
}

mount(App);
