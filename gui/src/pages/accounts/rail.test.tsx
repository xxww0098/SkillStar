import { expect, open, test } from "nsh/test";
import { nextRailIndicator, RAIL_ROW_STRIDE } from "./rail";

const HOST = "./rail.test.host.tsx";

test("nextRailIndicator holds last slot on fade-out and avoids fly-in on first mount / re-selection", () => {
  // Initial mount with nothing selected (-1): hidden at slot 0, no slide.
  let step = nextRailIndicator(-1, 0, -1);
  expect(step.state).toEqual({ visible: false, slot: 0, slide: false });

  // First data load selects row 2 (-1 -> 2): snaps to row 2 and fades in (no fly-in).
  step = nextRailIndicator(step.prevIndex, step.lastSlot, 2);
  expect(step.state).toEqual({ visible: true, slot: 2, slide: false });

  // Switching to row 3 (2 -> 3): slides smoothly.
  step = nextRailIndicator(step.prevIndex, step.lastSlot, 3);
  expect(step.state).toEqual({ visible: true, slot: 3, slide: true });

  // Clearing selection (3 -> -1): retains slot 3 while fading out (no teleport to row 0).
  step = nextRailIndicator(step.prevIndex, step.lastSlot, -1);
  expect(step.state).toEqual({ visible: false, slot: 3, slide: false });

  // Re-selecting row 1 (-1 -> 1): snaps to row 1 and fades in without flying from row 3.
  step = nextRailIndicator(step.prevIndex, step.lastSlot, 1);
  expect(step.state).toEqual({ visible: true, slot: 1, slide: false });

  // First mount when already selected at row 2: no mount-time slide.
  const preselected = nextRailIndicator(-1, 0, 2);
  expect(preselected.state).toEqual({ visible: true, slot: 2, slide: false });
  expect(RAIL_ROW_STRIDE).toBe(36);
});

test("AccountsProviderMenu updates indicator opacity and RailAgentRow selected accessibilityState across mount, switch, and fade-out", async () => {
  const app = await open(HOST, { width: 320, height: 320 });
  await app.waitFor("id:rail-host-seed");

  // Unseeded mount: indicator box is hidden (opacity 0).
  expect(app.viewStyle("id:accounts-rail-box")?.opacity).toBe(0);

  // Seed agents with row 2 ("cursor") selected (-1 -> 2, no fly-in).
  await app.press("id:rail-host-seed");
  await app.waitFor("id:rail-cursor");
  expect(app.viewStyle("id:accounts-rail-box")?.opacity).toBe(1);
  expect(app.accessibility("id:rail-cursor")?.selected).toBe(true);
  expect(app.accessibility("id:rail-codex")?.selected).toBe(false);
  expect(app.accessibility("id:rail-kiro")?.selected).toBe(false);

  // Press row 3 ("kiro"): glides 2 -> 3 and updates accessibility selected state.
  await app.press("id:rail-kiro");
  expect(app.viewStyle("id:accounts-rail-box")?.opacity).toBe(1);
  expect(app.accessibility("id:rail-kiro")?.selected).toBe(true);
  expect(app.accessibility("id:rail-cursor")?.selected).toBe(false);

  // Clear selection (3 -> -1): fades out in place (opacity 0) and clears selected state.
  await app.press("id:rail-host-clear");
  expect(app.viewStyle("id:accounts-rail-box")?.opacity).toBe(0);
  expect(app.accessibility("id:rail-kiro")?.selected).toBe(false);
  expect(app.accessibility("id:rail-codex")?.selected).toBe(false);

  // Re-select row 1 ("claude-code"): fades in at row 1 without fly-in.
  await app.press("id:rail-host-select-claude");
  expect(app.viewStyle("id:accounts-rail-box")?.opacity).toBe(1);
  expect(app.accessibility("id:rail-claude-code")?.selected).toBe(true);

  // Collapsed mode keeps accessible labels and selected state intact.
  await app.press("id:rail-host-toggle-collapse");
  expect(app.accessibility("id:rail-claude-code")?.selected).toBe(true);
  expect(app.accessibility("id:rail-claude-code")?.label).toBe("Claude Code");
});

test("dragging a rail row reorders agents and a later click still selects", async () => {
  const app = await open(HOST, { width: 320, height: 420, platform: "macos" });
  await app.press("id:rail-host-seed");
  await app.waitFor("id:rail-codex");
  expect(app.texts()).toContain("codex,claude-code,cursor,kiro");
  expect(app.viewStyle("id:rail-grip-codex")?.opacity).toBe(0);
  await app.hover("id:rail-codex");
  expect(app.viewStyle("id:rail-grip-codex")?.opacity).toBe(1);

  await app.drag("id:rail-codex", { y: 80 });
  await app.waitUntil(() => app.texts().includes("claude-code,cursor,codex,kiro"));
  expect(app.accessibility("id:rail-cursor")?.selected).toBe(true);

  // 拖完再点被拖的那一行也要选中：拖动已让平台取消那次按下，不能吞掉下一次点击。
  await app.press("id:rail-codex");
  expect(app.accessibility("id:rail-codex")?.selected).toBe(true);

  await app.press("id:rail-kiro");
  expect(app.accessibility("id:rail-kiro")?.selected).toBe(true);
});
