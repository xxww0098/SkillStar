import { expect, open, test } from "nsh/test";

test("Projects page loads registry, filters, selects, toggles skill, and saves", async () => {
  const app = await open("./projects_harness.tsx", { width: 1080, height: 720 });
  await app.waitFor("alpha");
  expect(app.texts()).toContain("alpha");
  expect(app.texts()).toContain("beta");
  expect(app.texts()).toContain("2");

  // Pending MCP plan renders for alpha and can be approved.
  await app.waitFor("skill-c (create)");
  await app.press("id:project-approve-plan");
  await app.waitFor("已批准");
  expect(app.texts().some((line) => line.includes("approved=1"))).toBe(true);

  // Search narrows results; clear restores them.
  await app.type("id:projects-search", "missing");
  await app.waitFor("id:projects-no-match");
  expect(app.layout("id:projects-empty")).toBeNull();
  expect(app.texts()).toContain("/repos/alpha");
  await app.press("id:projects-search-clear");
  await app.type("id:projects-search", "beta");
  await app.waitFor("1");
  await app.press("id:projects-search-clear");
  await app.waitFor("2");

  // Switch selection to beta and confirm copy/rule cards update.
  await app.press("id:project-row-beta");
  await app.waitFor("/repos/beta");

  // Expand Codex agent, toggle skill-c, save & sync.
  await app.press("id:project-agent-expand-codex");
  await app.waitFor("skill-c");
  await app.press("id:project-skill-codex-skill-c");
  await app.waitFor("有未保存更改");
  await app.press("id:project-save-sync");
  await app.waitFor("Synced 2 skill(s)");
  expect(app.texts().some((line) => line.includes("saved=1"))).toBe(true);
});

test("Removing the last project leaves one centered registration action", async () => {
  const app = await open("./projects_harness.tsx", { width: 960, height: 600 });
  for (const name of ["alpha", "beta"]) {
    await app.waitFor("/repos/" + name);
    if (name === "beta") await app.type("id:projects-search", name);
    await app.press("id:project-remove");
    await app.press("id:projects-dialog-confirm");
  }

  await app.waitFor("id:projects-empty-register");
  for (const id of ["projects-rail", "projects-detail", "projects-search", "projects-register", "projects-count"]) {
    expect(app.layout("id:" + id)).toBeNull();
  }
  const pane = app.layout("id:projects-workspace")!;
  const action = app.layout("id:projects-empty-register")!;
  expect(Math.abs(action.x + action.width / 2 - (pane.x + pane.width / 2))).toBeLessThanOrEqual(0.5);
  await app.press("id:projects-empty-register");
  await app.type("id:projects-dialog-path-input", "/repos/gamma");
  await app.press("id:projects-dialog-submit");
  await app.waitFor("id:project-row-gamma");
  expect(app.layout("id:projects-empty")).toBeNull();
  expect(app.layout("id:projects-search")).not.toBeNull();
});

test("Projects dialogs open, dismiss on Escape, and register a new project", async () => {
  const app = await open("./projects_harness.tsx", { width: 1080, height: 720 });
  await app.waitFor("alpha");

  // Open Change Path and Remove dialogs, dismissing each with Escape.
  await app.press("id:project-change-path");
  await app.waitFor("更改项目路径");
  await app.keyboard.press("escape");

  await app.press("id:project-remove");
  await app.waitFor("移除项目？");
  await app.keyboard.press("escape");

  // Register a new project.
  await app.press("id:projects-register");
  await app.waitFor("注册项目");
  await app.type("id:projects-dialog-path-input", "/repos/gamma");
  await app.press("id:projects-dialog-submit");
  await app.waitFor("gamma");
  expect(app.texts().some((line) => line.includes("registered=1"))).toBe(true);
});
