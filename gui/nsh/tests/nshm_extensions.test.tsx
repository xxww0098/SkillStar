import { expect, open, test } from "nsh/test";

test("nshm visual components and DragOrder geometry work cleanly", async () => {
  const app = await open("./nshm_extensions_harness.tsx", { width: 960, height: 720 });
  await app.waitFor("ext-ready");
  expect(app.texts()).toContain("tsx+nshm");

  // DragOrder computes expected drop indices for list and 2x2 grid.
  expect(app.texts()).toContain("list=2 grid=3");

  // Both resetting and expiring UsageMeter instances render via the unified component.
  expect(app.texts().some((t) => t.includes("5h window") || t.includes("62"))).toBe(true);
  expect(app.texts().some((t) => t.includes("Bonus credits") || t.includes("40"))).toBe(true);

  // MarkdownView renders heading text through nsh-base.
  expect(app.texts().some((t) => t.includes("SkillStar Extensions"))).toBe(true);
});
