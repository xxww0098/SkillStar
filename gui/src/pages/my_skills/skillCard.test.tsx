import { expect, open, test } from "nsh/test";

const HOST = "./skillCard.test.host.tsx";

test("the source chip opens the repo page outside the app, never the detail drawer", async () => {
  const app = await open(HOST, { width: 1120, height: 320 });
  await app.waitUntil(() => app.shows("id:skill-card-source-chief-of-staff"));

  // 副标题是外链：点击只记一次外部打开，卡身不动。
  await app.press("id:skill-card-source-chief-of-staff");
  await app.waitUntil(() => app.openedUrls().length > 0);
  expect(app.openedUrls()).toEqual(["https://github.com/mattpocock/skills"]);
  expect(app.texts()).toContain("selected:none");
  expect(app.texts()).toContain("folders:none");

  // 卡身其他位置仍然打开详情抽屉，且不再外开。
  await app.press("id:skill-card-desc-chief-of-staff");
  await app.waitUntil(() => app.texts().includes("selected:chief-of-staff"));
  expect(app.openedUrls()).toEqual(["https://github.com/mattpocock/skills"]);
});

test("local and source-less skills show a clickable local path indicator that opens the folder, never the drawer", async () => {
  const app = await open(HOST, { width: 1120, height: 320 });
  await app.waitUntil(() => app.shows("id:skill-card-source-orca-cli"));
  expect(app.shows("id:skill-card-source-local-notes")).toBe(true);

  // 无远端来源的本机技能（如 orca-cli）：点击路径标识打开文件夹，不触发抽屉和外链。
  await app.press("id:skill-card-source-orca-cli");
  await app.waitUntil(() => app.texts().includes("folders:orca-cli"));
  expect(app.texts()).toContain("selected:none");
  expect(app.openedUrls()).toEqual([]);

  // 显式本地技能（skillType: "local"）：同样经副标题路径标识打开文件夹，不触发抽屉。
  await app.press("id:skill-card-source-local-notes");
  await app.waitUntil(() => app.texts().includes("folders:orca-cli,local-notes"));
  expect(app.texts()).toContain("selected:none");
  expect(app.openedUrls()).toEqual([]);

  // 点击卡身正文仍然打开详情抽屉。
  await app.press("id:skill-card-desc-orca-cli");
  await app.waitUntil(() => app.texts().includes("selected:orca-cli"));
});

test("updating cards spin together and each stops when that skill settles", async () => {
  const app = await open(HOST, { width: 900, height: 760, reducedMotion: true });
  await app.waitUntil(() => app.shows("id:skill-card-update-fast-skill"));
  await app.waitUntil(() => app.shows("id:skill-card-update-slow-skill"));
  expect(app.shows("id:skill-card-update-spin")).toBe(false);

  // 一次调用带上两个名字，两张卡同时转。
  await app.press("id:host-update-pair");
  await app.waitUntil(
    () =>
      app.shows("id:skill-card-update-fast-skill >> id:skill-card-update-spin") &&
      app.shows("id:skill-card-update-slow-skill >> id:skill-card-update-spin"),
  );
  expect(app.texts()).toContain("calls:fast-skill+slow-skill");

  // 快的先有结果：只停这一张，慢的继续转。
  await app.host.send("harness", { action: "settle-fast" });
  await app.waitUntil(
    () =>
      !app.shows("id:skill-card-update-fast-skill >> id:skill-card-update-spin") &&
      app.shows("id:skill-card-update-slow-skill >> id:skill-card-update-spin"),
  );
  expect(app.texts()).toContain("更新中");

  await app.host.send("harness", { action: "settle-slow" });
  await app.waitUntil(() => !app.shows("id:skill-card-update-spin"));
  expect(app.texts()).not.toContain("更新中");
});

test("the card update pill spins beside 更新中 instead of showing dots", async () => {
  const app = await open(HOST, { width: 1480, height: 360, reducedMotion: true });
  await app.waitUntil(() => app.shows("id:skill-card-update-needs-update"));
  expect(app.texts()).toContain("更新");
  expect(app.shows("id:skill-card-update-spin")).toBe(false);
  expect(app.shows("id:skill-update-dots")).toBe(false);

  await app.press("id:host-busy-update");
  await app.waitUntil(() => app.texts().includes("更新中"));
  await app.waitFor("id:skill-card-update-needs-update >> id:skill-card-update-spin");
  expect(app.shows("id:skill-update-dots")).toBe(false);

  await app.press("id:host-busy-update");
  await app.waitUntil(() => !app.texts().includes("更新中"));
  await app.waitFor("id:skill-card-update-spin", { state: "gone" });
});

// 卡面不写保存状态行：夹具已把 `update:` / `link:` 两个保存 id 置成进行中，
// 卡身仍然只有身份、描述和底栏，不多出一行「正在保存」或「已保存」。
test("the card face carries no inline save status line", async () => {
  const app = await open(HOST, { width: 1120, height: 320 });
  await app.waitUntil(() => app.shows("id:skill-card-chief-of-staff"));

  expect(app.texts()).not.toContain("正在保存");
  expect(app.texts()).not.toContain("已保存");
});
