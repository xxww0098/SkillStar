// 「能不能切号」的测试——按 agent 注册表派生的 supportsSwitch 落到界面的四处入口：
// 卡片的切换键、原生右键菜单、托盘下拉窗的备选行与主卡胶囊。哪一家切不了由 ss-accounts
// 的注册表决定（现在没有；WorkBuddy 自 D-130 起能切），这里只管页面：夹具里那两行
// supportsSwitch=false 是手写的。渲染走 switchSupport.test.host.tsx（一家能切的对照一家切不了的）。

import { expect, open, test } from "nsh/test";
import { t, tf } from "../../services/translation";
import { buildAccountContextMenu } from "./accountContextMenu";
import { accountViewEqual, applyAccountPatches, canSwitch } from "./logic";
import type { AccountView } from "./types";

const HOST = "./switchSupport.test.host.tsx";
/** 夹具里那个「切不了」的 agent 在侧栏里的名字：不可切号的提示里点名。 */
const BUDDY = "Workbuddy CN";
const SWITCH = t("accountsPage.switch");
const UNSWITCHABLE_TIP = tf("accountsPage.switchUnsupported", { agent: BUDDY });

type App = Awaited<ReturnType<typeof open>>;

function view(over: Partial<AccountView>): AccountView {
  return {
    id: "a-1",
    agent: "codex",
    displayName: "x",
    createdAt: 0,
    requiresReauth: false,
    isActive: false,
    ...over,
  };
}

// ---- 纯逻辑 ---------------------------------------------------------------------

test("canSwitch reads the registry flag and treats a row without it as switchable", () => {
  expect(canSwitch(view({ agent: "codex" }))).toBe(true);
  expect(canSwitch(view({ agent: "codex", supportsSwitch: true }))).toBe(true);
  expect(canSwitch(view({ agent: "workbuddy", supportsSwitch: false }))).toBe(false);
});

test("a flipped supportsSwitch flag is a changed row", () => {
  // 逐列比较：能力位翻了要算一次变化，否则唯一写口会把新读数当成「没变」丢掉。
  const before = view({ supportsSwitch: true });
  const after = view({ supportsSwitch: false });
  expect(accountViewEqual(before, after)).toBe(false);
  expect(accountViewEqual(before, view({ supportsSwitch: true }))).toBe(true);
  expect(applyAccountPatches([before], new Map([["a-1", after]]))).toEqual([after]);
});

test("the context menu drops Switch for an agent that cannot be switched and keeps Active for a serving account", () => {
  const noSwitch = view({ agent: "workbuddy", supportsSwitch: false });
  const labels = buildAccountContextMenu({
    account: noSwitch,
    onActivate: () => {},
    onRefresh: () => {},
  }).flatMap((item) => ("label" in item ? [item.label] : []));
  expect(labels).not.toContain(SWITCH);
  expect(labels[0]).toBe(t("common.refresh"));

  // 正在在役的照旧是「当前」：这一项说的是客户端在服务谁，与能不能切无关。
  const serving = buildAccountContextMenu({
    account: noSwitch,
    serving: true,
    onActivate: () => {},
  });
  expect(serving[0]).toMatchObject({
    label: t("accountsPage.current"),
    checked: true,
    disabled: true,
  });

  // 能切的照旧给「切换」。
  const plain = buildAccountContextMenu({
    account: view({ agent: "codex" }),
    onActivate: () => {},
  });
  expect(plain[0]).toMatchObject({ label: SWITCH, disabled: false });
});

// ---- 工作台 ---------------------------------------------------------------------

/** 打开工作台（真墙钟：页面自己那次延时的首载会跑）。 */
async function openWorkbench(options: { platform?: "macos" } = {}): Promise<App> {
  const app = await open(HOST, { width: 1280, height: 900, ...options });
  await app.waitFor("id:rail-workbuddy");
  return app;
}

/** 切到切不了的那一家，等它的卡出来。 */
async function openBuddy(options: { platform?: "macos" } = {}): Promise<App> {
  const app = await openWorkbench(options);
  await app.press("rail-workbuddy");
  await app.waitFor("id:acct-switch-wb-main");
  return app;
}

test("an agent that cannot be switched shows a disabled switch in all three views and never asks the domain", async () => {
  const app = await openBuddy();
  for (const mode of ["grid", "list", "compact"]) {
    if (mode !== "grid") await app.press(`acct-view-${mode}`);
    await app.waitFor("id:acct-switch-wb-main");
    await expect(app.press("acct-switch-wb-main")).rejects.toThrow(/disabled/i);
  }
  await expect(app.press("acct-switch-wb-alt")).rejects.toThrow(/disabled/i);
  // 域侧一次都没被叫：没有白跑的那一轮刷新，也没有红色横幅。
  expect(app.texts().some((text) => text.includes("activate:0"))).toBe(true);
  expect(app.shows("id:acct-banner")).toBe(false);
});

test("the disabled switch says where to change accounts instead", async () => {
  const app = await openBuddy({ platform: "macos" });
  await app.hover("id:acct-card-wb-main >> id:acct-switch-wb-main");
  await app.waitUntil(() => app.texts().includes(UNSWITCHABLE_TIP));
  // 不再拿「切换」当这枚键的名字：它点了不会切。
  expect(app.texts().includes(SWITCH)).toBe(false);
});

test("an agent that can be switched keeps its switch", async () => {
  const app = await openWorkbench();
  await app.press("rail-codex");
  await app.waitFor("id:acct-switch-codex-alt");
  await app.press("acct-switch-codex-alt");
  await app.waitUntil(() => app.texts().some((text) => text.includes("activate:1")));
  await app.waitFor("id:acct-current-codex-alt");
});

// ---- 托盘下拉窗 -----------------------------------------------------------------

test("the quota popover offers no switch for an agent that cannot be switched", async () => {
  const app = await open(HOST, { width: 420, height: 640, platform: "macos" });
  await app.host.send("harness", { action: "popover" });
  await app.waitFor("id:quota-group-workbuddy");
  await app.waitFor("id:quota-group-codex");
  // 主卡不是「待切换」：切不了的那家不出切换胶囊，能切的那家照旧有。
  expect(app.shows(`id:quota-group-workbuddy >> text:${SWITCH}`)).toBe(false);
  expect(app.shows(`id:quota-group-codex >> text:${SWITCH}`)).toBe(true);

  // 能切的那家：备选行的播放键照旧写回。
  await app.press("id:quota-group-head-codex");
  await app.waitFor("id:quota-alternates-codex");
  await app.press("id:quota-switch-codex-alt");
  await app.waitUntil(() => app.texts().some((text) => text.includes("activate:1")));

  // 切不了的那家：播放键在，但点不动；提示里说去 WorkBuddy 里登录。
  await app.press("id:quota-group-head-workbuddy");
  await app.waitFor("id:quota-alternates-workbuddy");
  await app.hover("id:quota-alternates-workbuddy >> id:quota-switch-wb-alt");
  await app.waitUntil(() => app.texts().includes(UNSWITCHABLE_TIP));
  await expect(app.press("id:quota-switch-wb-alt")).rejects.toThrow(/disabled/i);
  expect(app.texts().some((text) => text.includes("activate:1"))).toBe(true);
});
