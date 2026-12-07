import { expect, open, test, type App } from "nsh/test";
import { BAR_H, BAR_SEARCH_W, BAR_SLOT_PAD } from "../../chrome/toolbar";
import { TOOLBAR_H, WINDOW_H, WINDOW_MIN_W, WINDOW_W } from "../../layout";
import { paletteToken } from "../../services/themeMode";

test("pending updates leave the sort menu visible and clickable after resizing", async () => {
  const app = await open("../../../App.tsx", {
    platform: "macos",
    width: WINDOW_W,
    height: WINDOW_H,
    modules: {
      "skillstar-gui/native": {
        "Settings.loadPrefs": { language: "zh-CN", background_style: "paper" },
        "MySkills.snapshot": {
          skills: ["one", "two", "three"].map((name) => ({
            name,
            source: "example/skills",
            updateAvailable: true,
          })),
          agents: ["antigravity", "claude-code", "codex", "zed", "opencode"].map((id) => ({
            id,
            displayName: id,
            enabled: true,
          })),
          favorites: [],
          descriptionChoices: {},
        },
        "MySkills.checkUpdates": { pending: 3 },
      },
    },
  });
  await app.waitFor("id:my-skills-update-all");
  const toolbar = "id:my-skills-toolbar-drag-drag";
  expect(app.layout(toolbar)!.height).toBe(TOOLBAR_H);
  await app.setViewport(WINDOW_W - 40, WINDOW_H);
  expect(app.layout(toolbar)!.height).toBe(TOOLBAR_H);
  expect(app.layout("id:my-skills-search")!.width).toBeLessThanOrEqual(BAR_SEARCH_W);

  for (const width of [WINDOW_W, WINDOW_MIN_W]) {
    await app.setViewport(width, WINDOW_H);
    const search = app.layout("id:my-skills-search")!;
    const sort = app.layout("id:my-skills-sort-trigger")!;
    const update = app.layout("id:my-skills-update-all")!;
    const pane = app.layout("id:skills-content")!;
    expect([search.y, pane.y - (update.y + update.height)]).toEqual([10, 10]);
    if (width === WINDOW_W) {
      const scopeLocal = app.layout("id:my-skills-scope-local")!;
      const view = app.layout("id:my-skills-view")!;
      expect(scopeLocal.x - (BAR_SLOT_PAD + 1)).toBe(pane.x);
      expect(view.x + view.width).toBe(pane.x + pane.width);
    }
    expect(sort.clipped).toBe(false);
    expect(update.clipped).toBe(false);
    expect([update.width, update.height]).toEqual([BAR_H, BAR_H]);
    expect(sort.x + sort.width <= update.x || sort.y + sort.height <= update.y).toBe(true);
    await app.press("id:my-skills-sort-trigger", {
      position: { x: sort.width - 4, y: sort.height / 2 },
    });
    await app.waitFor("id:sort-row-updated");
    await app.press("id:sort-row-updated");
    await app.waitFor("id:my-skills-sort-panel", { state: "gone" });
  }

  const narrow = app.layout(toolbar)!;
  expect(narrow.height).toBeGreaterThan(TOOLBAR_H);
  await app.press("id:my-skills-refresh");
  await app.waitFor("id:notice-close");
  expect(app.layout("id:notice-close")!.y).toBeGreaterThanOrEqual(narrow.y + narrow.height);

  await app.setViewport(WINDOW_W + 300, WINDOW_H);
  expect(app.layout(toolbar)!.height).toBe(TOOLBAR_H);
  expect(app.layout("id:my-skills-search")!.width).toBe(BAR_SEARCH_W);
});

test("the update-all action updates all pending skills regardless of search and no attention filter is shown", async () => {
  const requests: string[][] = [];
  let updated = false;
  const app = await open("../../../App.tsx", {
    platform: "macos",
    width: WINDOW_W,
    height: WINDOW_H,
    modules: {
      "skillstar-gui/native": {
        "Settings.loadPrefs": { language: "zh-CN", background_style: "paper" },
        "MySkills.snapshot": () => ({
          skills: [
            { name: "pending", source: "example/skills", updateAvailable: !updated },
            { name: "removed", source: "example/skills", upstreamChange: { kind: "removed" } },
          ],
          agents: [], favorites: [], descriptionChoices: {},
        }),
        "MySkills.checkUpdates": { pending: 1 },
        "MySkills.updateSkills": (names: string[]) => {
          requests.push(names);
          updated = true;
          return {
            updated: names.map((name) => ({ name, agentLinkFailures: [], projectsUpdated: [] })),
            failed: [], skipped: [], identityChanged: [], channelManaged: [],
            notUpdatable: [], projectsUpdated: [], projectFailures: [],
          };
        },
      },
    },
  });
  const update = "id:my-skills-update-all";
  await app.waitFor(update);
  expect(app.shows("id:filter-updates-only")).toBe(false);
  expect(app.accessibility(update)?.label).toContain("更新 1 个技能");
  await app.type("id:my-skills-search-input", "removed");
  await app.waitFor("id:skill-card-pending", { state: "gone" });
  expect(app.accessibility(update)?.label).toContain("更新 1 个技能");
  expect(requests).toEqual([]);
  await app.press(update);
  await app.waitFor(update, { state: "gone" });
  expect(requests).toEqual([["pending"]]);
});

test("update-all toolbar button uses warn palette in both current and paper themes", async () => {
  for (const mode of ["current", "paper"] as const) {
    const app = await open("../../../App.tsx", {
      platform: "macos",
      width: WINDOW_W,
      height: WINDOW_H,
      modules: {
        "skillstar-gui/native": {
          "Settings.loadPrefs": { language: "zh-CN", background_style: mode },
          "MySkills.snapshot": {
            skills: [{ name: "one", source: "example/skills", updateAvailable: true }],
            agents: [],
            favorites: [],
            descriptionChoices: {},
          },
          "MySkills.checkUpdates": { pending: 1 },
        },
      },
    });
    await app.waitFor("id:my-skills-update-all-face");
    await app.waitFor("id:skill-card-update-one");
    const faceLayout = app.layout("id:my-skills-update-all-face")!;
    expect([faceLayout.width, faceLayout.height]).toEqual([BAR_H, BAR_H]);
    const faceStyle = app.viewStyle("id:my-skills-update-all-face");
    const cardUpdateStyle = app.viewStyle("id:skill-card-update-one");
    expect(faceStyle?.backgroundColor?.toLowerCase()).toBe(
      `${paletteToken("warn_bg", mode)}ff`.toLowerCase(),
    );
    expect(faceStyle?.backgroundColor).toBe(cardUpdateStyle?.backgroundColor);
  }
});

async function assertAnchoredBelow(app: App, triggerId: string, panelId: string): Promise<void> {
  await app.waitFor(triggerId);
  await app.press(triggerId);
  await app.waitFor(panelId);
  const trigger = app.layout(triggerId)!;
  const panel = app.layout(panelId)!;
  expect(panel.x).toBeGreaterThanOrEqual(8);
  const expectedX = Math.max(8, Math.min(trigger.x, WINDOW_W - 8 - panel.width));
  const expectedY = trigger.y + trigger.height + 6;
  expect(Math.abs(panel.x - expectedX)).toBeLessThanOrEqual(4);
  expect(Math.abs(panel.y - expectedY)).toBeLessThanOrEqual(4);
  await app.press(triggerId);
  await app.waitFor(panelId, { state: "gone" });
}

test("origin and sort menus stay anchored below their triggers before and after switching scope", async () => {
  const app = await open("../../../App.tsx", {
    platform: "macos",
    width: WINDOW_W,
    height: WINDOW_H,
    modules: {
      "skillstar-gui/native": {
        "Settings.loadPrefs": { language: "zh-CN", background_style: "current" },
        "MySkills.snapshot": {
          skills: [
            { name: "alpha", source: "owner/repo-a", updateAvailable: false },
            { name: "beta", source: "owner/repo-b", updateAvailable: false },
          ],
          agents: ["antigravity", "claude-code", "codex"].map((id) => ({
            id,
            displayName: id,
            enabled: true,
          })),
          favorites: [],
          descriptionChoices: {},
        },
        "MySkills.checkUpdates": { pending: 0 },
      },
    },
  });

  await assertAnchoredBelow(app, "id:my-skills-origin-trigger", "id:my-skills-origin-panel");
  await assertAnchoredBelow(app, "id:my-skills-sort-trigger", "id:my-skills-sort-panel");

  await app.press("id:my-skills-scope-channels");
  await app.waitFor("id:my-skills-origin-trigger", { state: "gone" });
  await app.press("id:my-skills-scope-local");
  await app.waitFor("id:my-skills-origin-trigger");

  await assertAnchoredBelow(app, "id:my-skills-origin-trigger", "id:my-skills-origin-panel");
  await assertAnchoredBelow(app, "id:my-skills-sort-trigger", "id:my-skills-sort-panel");
});

test("PageBar and AccountsToolbar align flush horizontally with WorkspacePane on macOS", async () => {
  const app = await open("../../../App.tsx", {
    platform: "macos",
    width: WINDOW_W,
    height: WINDOW_H,
  });
  await app.waitFor("id:my-skills-scope-local");
  const skillsPane = app.layout("id:skills-content")!;
  const scopeLocal = app.layout("id:my-skills-scope-local")!;
  const skillsView = app.layout("id:my-skills-view")!;
  expect(scopeLocal.x - (BAR_SLOT_PAD + 1)).toBe(skillsPane.x);
  expect(skillsView.x + skillsView.width).toBe(skillsPane.x + skillsPane.width);

  await app.press("mode-accounts");
  await app.waitFor("id:acct-search");
  await app.waitFor("id:acct-toolbar-privacy");
  const accountsPane = app.layout("id:accounts-content")!;
  const acctSearch = app.layout("id:acct-search")!;
  const acctPrivacy = app.layout("id:acct-toolbar-privacy")!;
  expect(acctSearch.x).toBe(accountsPane.x);
  expect(acctPrivacy.x + acctPrivacy.width).toBe(accountsPane.x + accountsPane.width);
});
