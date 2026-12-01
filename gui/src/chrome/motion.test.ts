import { expect, open, test } from "nsh/test";
import {
  BEZIER_IN,
  BEZIER_IN_OUT,
  BEZIER_OUT,
  BEZIER_OUT_STRONG,
  DURATION_LG,
  DURATION_MD,
  DURATION_PRESS,
  DURATION_REDUCED,
  DURATION_SETTLE,
  DURATION_SM,
  DURATION_SM_OUT,
  DURATION_STRETCH,
  EASE_IN,
  EASE_IN_OUT,
  EASE_OUT,
  EASE_OUT_STRONG,
  EASE_OVERSHOOT,
  EASE_SPRING,
  MOTION_MS,
  crossfadeTransition,
  layoutGlideConfig,
  navBoxTransition,
  pressScaleStyle,
  progressBarTransition,
  settleTransition,
  springTransition,
} from "./motion";

test("motion tokens are the shared curves and durations", () => {
  expect(EASE_OUT).toBe("cubic-bezier(0, 0, .58, 1)");
  expect(EASE_OUT_STRONG).toBe("cubic-bezier(.22, 1, .36, 1)");
  expect(EASE_IN).toBe("cubic-bezier(.42, 0, 1, 1)");
  expect(EASE_IN_OUT).toBe("cubic-bezier(.42, 0, .58, 1)");
  expect(EASE_OVERSHOOT).toBe("cubic-bezier(.34, 1.56, .64, 1)");
  expect(EASE_SPRING).toBe("spring(1480, 46)");
  expect(DURATION_SM).toBe(200);
  expect(DURATION_MD).toBe(300);
  expect(DURATION_LG).toBe(400);
  expect(DURATION_SM_OUT).toBeGreaterThanOrEqual(120);
  expect(DURATION_SM_OUT).toBeLessThanOrEqual(200);
  expect(DURATION_SM_OUT).toBeLessThan(DURATION_SM);
  expect(DURATION_PRESS).toBeGreaterThanOrEqual(100);
  expect(DURATION_PRESS).toBeLessThanOrEqual(150);
  expect(DURATION_REDUCED).toBe(150);
  expect(DURATION_SETTLE).toBe(Math.round(DURATION_SM * 1.5));
  expect(DURATION_STRETCH).toBeGreaterThan(MOTION_MS);
  expect(MOTION_MS).toBe(DURATION_SM);
});

test("settleTransition and springTransition emit native spring styles", () => {
  expect(settleTransition()).toEqual({
    transitionProperty: "transform",
    transitionTimingFunction: EASE_SPRING,
  });
  expect(springTransition("opacity", "spring(620, 36)")).toEqual({
    transitionProperty: "opacity",
    transitionTimingFunction: "spring(620, 36)",
  });
});

test("bezier tuples mirror CSS cubic-bezier tokens and helper transitions stay GPU-only", () => {
  expect(BEZIER_OUT).toEqual([0, 0, 0.58, 1]);
  expect(BEZIER_OUT_STRONG).toEqual([0.22, 1, 0.36, 1]);
  expect(BEZIER_IN).toEqual([0.42, 0, 1, 1]);
  expect(BEZIER_IN_OUT).toEqual([0.42, 0, 0.58, 1]);

  expect(crossfadeTransition()).toEqual({
    transitionProperty: "opacity",
    transitionDuration: DURATION_SM_OUT,
    transitionTimingFunction: EASE_OUT,
  });
  expect(navBoxTransition()).toEqual({
    transitionProperty: "transform, opacity",
    transitionDuration: DURATION_SM,
    transitionTimingFunction: EASE_IN_OUT,
  });
  expect(progressBarTransition()).toEqual({
    transitionProperty: "transform",
    transitionDuration: DURATION_SM,
    transitionTimingFunction: EASE_OUT,
  });
  expect(pressScaleStyle()).toEqual({ transform: "scale(0.97)" });
  expect(pressScaleStyle(0.92)).toEqual({ transform: "scale(0.92)" });
  expect(layoutGlideConfig()).toEqual({
    type: "bezier",
    duration: DURATION_SM,
    bezier: BEZIER_IN_OUT,
  });
});

const MOTION_HOST = "./motion.test.host.tsx";

test("native UI-thread entrances bind minimal transform channels in normal motion and run BackToTopButton cleanly", async () => {
  const app = await open(MOTION_HOST, { width: 640, height: 400 });
  await app.waitUntil(() => app.shows("id:toggle-modal"));

  // Modal: opacity + translateY + scale (2 transform ops, not createMotion's 7).
  await app.press("id:toggle-modal");
  await app.waitFor("id:probe-modal-card");
  expect(app.texts()).toContain("transform:2");
  await app.press("id:toggle-modal");
  await app.waitUntil(() => !app.shows("id:probe-modal-card"));

  // Popover: opacity + translateY + scale (2 transform ops).
  await app.press("id:toggle-popover");
  await app.waitFor("id:probe-popover");
  expect(app.texts()).toContain("transform:2");
  await app.press("id:toggle-popover");
  await app.waitUntil(() => !app.shows("id:probe-popover"));

  // Sheet: opacity + translateX (1 transform op).
  await app.press("id:toggle-sheet");
  await app.waitFor("id:probe-sheet");
  expect(app.texts()).toContain("transform:1");
  await app.press("id:toggle-sheet");
  await app.waitUntil(() => !app.shows("id:probe-sheet"));

  // Float + BackToTopButton press (separated entrance wrapper vs activeStyle press scale).
  await app.press("id:toggle-float");
  await app.waitFor("id:back-to-top");
  expect(app.texts()).toContain("transform:2");
  await app.press("id:back-to-top");
  expect(app.texts()).toContain("clicks:1");
  await app.press("id:toggle-float");
  await app.waitUntil(() => !app.shows("id:back-to-top"));

  // BarViewToggle & RotatingChevron toggle cleanly.
  await app.press("id:probe-view-list");
  expect(app.texts()).toContain("list:true");
  await app.press("id:probe-view-grid");
  expect(app.texts()).toContain("list:false");
  await app.press("id:toggle-chevron");
});

test("reducedMotion degrades modal, popover, sheet, and float entrances to opacity-only (zero transform channels)", async () => {
  const app = await open(MOTION_HOST, { width: 640, height: 400, reducedMotion: true });
  await app.waitUntil(() => app.shows("id:toggle-modal"));

  await app.press("id:toggle-modal");
  await app.waitFor("id:probe-modal-card");
  expect(app.texts()).toContain("opacity-only");
  await app.press("id:toggle-modal");
  await app.waitUntil(() => !app.shows("id:probe-modal-card"));

  await app.press("id:toggle-popover");
  await app.waitFor("id:probe-popover");
  expect(app.texts()).toContain("opacity-only");
  await app.press("id:toggle-popover");
  await app.waitUntil(() => !app.shows("id:probe-popover"));

  await app.press("id:toggle-sheet");
  await app.waitFor("id:probe-sheet");
  expect(app.texts()).toContain("opacity-only");
  await app.press("id:toggle-sheet");
  await app.waitUntil(() => !app.shows("id:probe-sheet"));

  await app.press("id:toggle-float");
  await app.waitFor("id:back-to-top");
  expect(app.texts()).toContain("opacity-only");
  await app.press("id:back-to-top");
  expect(app.texts()).toContain("clicks:1");
  await app.press("id:toggle-float");
  await app.waitUntil(() => !app.shows("id:back-to-top"));
});

test("ViewRef.animateLayout fires on layout glide in normal motion and stays suppressed under reducedMotion", async () => {
  const normal = await open(MOTION_HOST, { width: 640, height: 400 });
  await normal.waitFor("id:probe-glide-lane");
  expect(normal.layout("id:probe-glide-lane")?.width).toBe(220);
  expect(normal.texts()).toContain("glide:0:none");

  await normal.press("id:toggle-glide");
  expect(normal.layout("id:probe-glide-lane")?.width).toBe(56);
  expect(normal.texts()).toContain(`glide:1:bezier:${DURATION_SM}`);

  await normal.press("id:toggle-glide");
  expect(normal.layout("id:probe-glide-lane")?.width).toBe(220);
  expect(normal.texts()).toContain(`glide:2:bezier:${DURATION_SM}`);

  const reduced = await open(MOTION_HOST, { width: 640, height: 400, reducedMotion: true });
  await reduced.waitFor("id:probe-glide-lane");
  expect(reduced.layout("id:probe-glide-lane")?.width).toBe(220);

  await reduced.press("id:toggle-glide");
  expect(reduced.layout("id:probe-glide-lane")?.width).toBe(56);
  expect(reduced.texts()).toContain("glide:0:none");
});

test("SliderSegmented exposes accessibilityState.selected on its tab pills", async () => {
  const app = await open(MOTION_HOST, { width: 640, height: 400 });
  await app.waitFor("id:probe-seg-a");
  expect(app.accessibility("id:probe-seg-a")?.role).toBe("tab");
  expect(app.accessibility("id:probe-seg-a")?.selected).toBe(true);
  expect(app.accessibility("id:probe-seg-b")?.selected).toBe(false);

  await app.press("id:probe-seg-b");
  expect(app.accessibility("id:probe-seg-a")?.selected).toBe(false);
  expect(app.accessibility("id:probe-seg-b")?.selected).toBe(true);
});
