// 发布者详情页离线测试装置（installBusy.test.host.tsx 样板）：直接挂载
// PublisherBody 与真实 createPublisherSide 状态机，注入可控内存夹具，
// 完全隔离真实 `$HOME`、SQLite `marketplace.db` 与线上 `skills.sh`/GitHub 头像请求。
// 包含两类仓库：
// 1. `repo-a`：立即可用的仓库与技能列表，覆盖顶栏/Hero/两级返回；
// 2. `repo-b`：首读返回空表并触发后台 syncer（挂起），点击 `host-complete-seed`
//    模拟异步补种完成并验证 UI 从 `pd-empty` 自动刷新为真实技能卡片。

import { Text, View, mount, signal, type JSX } from "nsh";
import { Button } from "nsh/base";
import { PublisherBody } from "./index";
import { createPublisherSide } from "./readSide";

const PUBLISHER_NAME = "acme.test";
const REPO_A_SOURCE = "acme.test/repo-a";
const REPO_B_SOURCE = "acme.test/repo-b";

const REPOS_FIXTURE = [
  {
    repo: "repo-a",
    source: REPO_A_SOURCE,
    skillCount: 2,
    installsLabel: "1.2K",
    installs: 1200,
  },
  {
    repo: "repo-b",
    source: REPO_B_SOURCE,
    skillCount: 1,
    installsLabel: "50",
    installs: 50,
  },
];

const REPO_A_SKILLS = [
  {
    name: "alpha-skill",
    description: "Offline fixture alpha skill",
    stars: 100,
    rank: 1,
    source: "local",
    gitUrl: "https://example.invalid/acme.test/repo-a",
  },
  {
    name: "beta-skill",
    description: "Offline fixture beta skill",
    stars: 80,
    rank: 2,
    source: "local",
    gitUrl: "https://example.invalid/acme.test/repo-a",
  },
];

const REPO_B_SEEDED_SKILLS = [
  {
    name: "delayed-skill",
    description: "Skill populated after background seed completes",
    stars: 42,
    rank: 1,
    source: "local",
    gitUrl: "https://example.invalid/acme.test/repo-b",
  },
];

let delayedRepoSeeded = false;
const pendingSyncResolvers: (() => void)[] = [];
const pendingSyncCount = signal(0);
const pageActive = signal(true);
const leftMarketCount = signal(0);

function completeDelayedSeed(): void {
  delayedRepoSeeded = true;
  const resolvers = pendingSyncResolvers.splice(0, pendingSyncResolvers.length);
  pendingSyncCount.set(pendingSyncResolvers.length);
  for (const resolve of resolvers) {
    resolve();
  }
}

const machine = createPublisherSide({
  reposLoader: async (name) => ({
    data: name === PUBLISHER_NAME ? REPOS_FIXTURE : [],
    snapshotStatus: "fresh",
    snapshotUpdatedAt: null,
    error: null,
  }),
  skillsLoader: async (source) => {
    if (source === REPO_A_SOURCE) {
      return {
        data: REPO_A_SKILLS,
        snapshotStatus: "fresh",
        snapshotUpdatedAt: null,
        error: null,
      };
    }
    if (source === REPO_B_SOURCE) {
      return {
        data: delayedRepoSeeded ? REPO_B_SEEDED_SKILLS : [],
        snapshotStatus: delayedRepoSeeded ? "fresh" : "stale",
        snapshotUpdatedAt: null,
        error: null,
      };
    }
    return {
      data: [],
      snapshotStatus: "fresh",
      snapshotUpdatedAt: null,
      error: null,
    };
  },
  rereader: async () => ({
    data: [],
    snapshotStatus: "fresh",
    snapshotUpdatedAt: null,
    error: null,
  }),
  descriptionState: () => ({ progress: 0, running: false }),
  syncer: (scope) => {
    if (scope === `repo_skills:${REPO_B_SOURCE}` && !delayedRepoSeeded) {
      return new Promise<void>((resolve) => {
        pendingSyncResolvers.push(resolve);
        pendingSyncCount.set(pendingSyncResolvers.length);
      });
    }
    return Promise.resolve();
  },
  installer: async (_url, name) => name,
  uninstaller: async (name) => name,
  schedule: () => () => {},
  notify: () => {},
  confirmUninstall: (_name, commit) => commit(),
  leaveMarket: () => {
    leftMarketCount.set(leftMarketCount() + 1);
    pageActive.set(false);
    machine.open(null);
  },
  isActive: () => pageActive(),
});

function App(): JSX.Element {
  return (
    <View style={{ width: "100%", height: "100%", display: "flex", flexDirection: "column" }}>
      <View style={{ display: "flex", flexDirection: "row", height: 32, alignItems: "center", gap: 12 }}>
        <Button testID="host-complete-seed" onPress={() => completeDelayedSeed()}>
          <Text>complete-seed</Text>
        </Button>
        <Text testID="host-pending-syncs">{`pending:${pendingSyncCount()}`}</Text>
        <Text testID="host-left-market">{`left:${leftMarketCount()}`}</Text>
      </View>
      <View style={{ flex: 1, minHeight: 0, width: "100%", position: "relative" }}>
        <PublisherBody side={machine} active={() => pageActive()} />
        <View
          testID="host-market-view"
          style={{
            display: pageActive() ? "none" : "flex",
            flex: 1,
            width: "100%",
            height: "100%",
            alignItems: "center",
            justifyContent: "center",
          }}
        >
          <Text>market</Text>
        </View>
      </View>
    </View>
  );
}

mount(App);
machine.open({ name: PUBLISHER_NAME });
