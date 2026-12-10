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

test("updating cards spin together and each settles immediately without bouncing back to 更新", async () => {
  const app = await open(HOST, { width: 900, height: 760, reducedMotion: true });
  await app.waitUntil(() => app.shows("id:skill-card-update-fast-skill"));
  await app.waitUntil(() => app.shows("id:skill-card-update-fail-skill"));
  await app.waitUntil(() => app.shows("id:skill-card-update-removed-skill"));
  await app.waitUntil(() => app.shows("id:skill-card-update-slow-skill"));
  expect(app.shows("id:skill-card-update-spin")).toBe(false);

  // 一次调用带上四个名字，四张卡同时转。
  await app.press("id:host-update-pair");
  await app.waitUntil(
    () =>
      app.shows("id:skill-card-update-fast-skill >> id:skill-card-update-spin") &&
      app.shows("id:skill-card-update-fail-skill >> id:skill-card-update-spin") &&
      app.shows("id:skill-card-update-removed-skill >> id:skill-card-update-spin") &&
      app.shows("id:skill-card-update-slow-skill >> id:skill-card-update-spin"),
  );
  expect(app.texts()).toContain("calls:fast-skill+fail-skill+removed-skill+slow-skill");

  // 1. fast-skill 更新成功：立即收起更新钮，不弹回「更新」，slow-skill 继续转。
  await app.host.send("harness", { action: "settle-fast" });
  await app.waitFor("id:skill-card-update-fast-skill", { state: "gone" });
  expect(app.shows("id:skill-card-fast-skill")).toBe(true);
  expect(app.shows("id:skill-card-update-slow-skill >> id:skill-card-update-spin")).toBe(true);
  expect(app.texts()).toContain("更新中");

  // 2. fail-skill 更新失败：停转并回到「更新」，但整批结束前保持禁用。
  await app.host.send("harness", { action: "settle-fail" });
  await app.waitFor("id:skill-card-update-fail-skill >> id:skill-card-update-spin", {
    state: "gone",
  });
  expect(app.shows("id:skill-card-update-fail-skill")).toBe(true);
  expect(app.enabled("id:skill-card-update-fail-skill")).toBe(false);
  expect(app.shows("id:skill-card-update-slow-skill >> id:skill-card-update-spin")).toBe(true);

  // 3. removed-skill 上游已移除：立即切到上游移除提示牌。
  await app.host.send("harness", { action: "settle-removed" });
  await app.waitFor("id:skill-card-update-removed-skill", { state: "gone" });
  await app.waitFor("id:skill-card-upstream-removed-skill");
  expect(app.shows("id:skill-card-update-slow-skill >> id:skill-card-update-spin")).toBe(true);

  // 4. slow-skill 更新成功且整批刷新落定：更新钮收起，fail-skill 恢复可点。
  await app.host.send("harness", { action: "settle-slow" });
  await app.waitFor("id:skill-card-update-slow-skill", { state: "gone" });
  await app.waitUntil(() => app.enabled("id:skill-card-update-fail-skill"));
  expect(app.shows("id:skill-card-update-fast-skill")).toBe(false);
  expect(app.shows("id:skill-card-upstream-removed-skill")).toBe(true);
  expect(app.shows("id:skill-card-update-spin")).toBe(false);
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
