import { expect, open, test } from "nsh/test";

test("Sidebar keeps three separate footer buttons at minimum window size", async () => {
  const app = await open("./App.tsx", { width: 960, height: 600 });
  await app.waitFor("id:sidebar-collapse");
  const buttons = () =>
    ["sidebar-collapse", "sidebar-theme", "sidebar-settings"].map((id) => app.layout("id:" + id)!);

  await app.press("id:sidebar-collapse");
  for (const mode of ["skills", "accounts"]) {
    if (mode === "accounts") await app.press("id:mode-accounts");
    const [expand, theme, settings] = buttons();
    for (const button of [expand, theme, settings]) {
      expect(button.height).toBe(32);
      expect(button.clipped).toBe(false);
    }
    expect(theme.y - expand.y).toBe(36);
    expect(settings.y - theme.y).toBe(36);
    expect(settings.y + settings.height).toBeLessThanOrEqual(app.layout("id:shell-sidebar")!.height - 8);
  }

  await app.press("id:sidebar-collapse");
  const [collapse, theme, settings] = buttons();
  expect(theme.y).toBe(collapse.y);
  expect(settings.y).toBe(collapse.y);
  expect(theme.x).toBeGreaterThan(collapse.x + collapse.width);
  expect(settings.x).toBeGreaterThan(theme.x + theme.width);
});

test("Account selection updates the marker without a sidebar resize", async () => {
  const app = await open("./App.tsx", { width: 960, height: 600 });
  await app.waitFor("id:mode-accounts");
  await app.press("id:mode-accounts");
  await app.waitFor("id:rail-claude-code");
  await app.press("id:rail-claude-code");
  expect(app.accessibility("id:rail-claude-code")?.selected).toBe(true);
  expect(app.accessibility("id:rail-codex")?.selected).toBe(false);
  await app.press("id:sidebar-collapse");
  await app.press("id:rail-codex");
  expect(app.accessibility("id:rail-codex")?.selected).toBe(true);
  expect(app.accessibility("id:rail-claude-code")?.selected).toBe(false);
});

test("Deck editor stays centered in the workspace at both sidebar widths", async () => {
  const app = await open("./App.tsx", { width: 960, height: 600 });
  await app.waitFor("id:nav-decks");
  await app.press("id:nav-decks");
  for (const collapsed of [false, true]) {
    if (collapsed) await app.press("id:sidebar-collapse");
    await app.press("id:deck-new-btn");
    await app.waitFor("id:pack-dialog");
    const panel = app.layout("id:shell-workspace")!;
    const dialog = app.layout("id:pack-dialog")!;
    const veil = app.layout("id:deck-modal-veil")!;
    expect(veil.width).toBe(960);
    expect(veil.height).toBe(600);
    expect(Math.abs(dialog.x + dialog.width / 2 - panel.x - panel.width / 2)).toBeLessThanOrEqual(1);
    expect(app.layout("id:pack-cancel")!.clipped).toBe(false);
    await app.press("id:pack-cancel");
    expect(app.layout("id:deck-modal-veil")).toBeNull();
  }
});

test("Project dialog covers the sidebar and releases it on dismiss", async () => {
  const app = await open("./App.tsx", { width: 960, height: 600 });
  await app.press("id:nav-projects");
  await app.waitFor("id:projects-empty-register");
  await app.press("id:projects-empty-register");
  await app.waitFor("id:projects-dialog");
  expect(app.layout("id:sidebar-modal-veil")!.width).toBe(app.layout("id:shell-workspace")!.x);
  await app.press("id:projects-dialog-cancel");
  expect(app.layout("id:sidebar-modal-veil")).toBeNull();
  await app.press("id:sidebar-settings");
  expect(app.layout("id:settings-dialog")!.hidden).toBe(false);
});

test("TSX shell mounts with SkillStar brand and navigates across pages", async () => {
  const app = await open("./App.tsx", { width: 1200, height: 780 });
  await app.waitFor("SkillStar");
  expect(app.texts()).toContain("SkillStar");

  // Switch between Skills and Accounts mode capsules.
  await app.press("id:mode-accounts");
  await app.press("id:mode-skills");

  // Navigate across core Skills pages (including pure-TSX Projects page).
  await app.press("id:nav-projects");
  await app.waitFor("id:projects-page");
  await app.press("id:nav-market");
  await app.press("id:nav-decks");
  await app.press("id:nav-mcp");
  await app.press("id:nav-skills");
});

test("Settings dialog closes by button and Escape and leaves theme switching available", async () => {
  const app = await open("./App.tsx", { width: 1200, height: 780 });
  await app.waitFor("SkillStar");

  await app.press("id:sidebar-settings");
  await app.waitFor("id:settings-dialog");
  expect(app.layout("id:runtime-summary-badge")).toBeNull();
  await app.press("id:settings-close");
  expect(app.layout("id:settings-dialog")?.hidden ?? true).toBe(true);

  await app.press("id:sidebar-settings");
  await app.keyboard.press("escape");
  expect(app.layout("id:settings-dialog")?.hidden ?? true).toBe(true);

  await app.press("id:sidebar-theme");
  await app.press("id:sidebar-theme");
});

test("Settings blur covers the whole window only while open", async () => {
  for (const [width, height] of [[960, 600], [1286, 800], [1287, 801]]) {
    const app = await open("./App.tsx", { width, height });
    await app.waitFor("id:sidebar-settings");
    expect(app.layout("id:settings-backdrop")).toBeNull();
    await app.press("id:sidebar-settings");
    const blur = app.layout("id:settings-backdrop")!;
    expect(blur.x).toBe(0);
    expect(blur.y).toBe(0);
    expect(blur.width).toBe(width);
    expect(blur.height).toBe(height);
    expect(blur.hidden).toBe(false);
    await app.press("id:settings-close");
    expect(app.layout("id:settings-backdrop")).toBeNull();
  }
});
