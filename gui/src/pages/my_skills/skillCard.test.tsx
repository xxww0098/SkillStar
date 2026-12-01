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

// 卡面不写保存状态行：夹具已把 `update:` / `link:` 两个保存 id 置成进行中，
// 卡身仍然只有身份、描述和底栏，不多出一行「正在保存」或「已保存」。
test("the card face carries no inline save status line", async () => {
  const app = await open(HOST, { width: 1120, height: 320 });
  await app.waitUntil(() => app.shows("id:skill-card-chief-of-staff"));

  expect(app.texts()).not.toContain("正在保存");
  expect(app.texts()).not.toContain("已保存");
});
