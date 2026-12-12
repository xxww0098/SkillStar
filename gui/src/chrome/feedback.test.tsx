// chrome/feedback 的结构面：翻译按钮的激光扫描（icon_sweep 对位）、转圈与
// 呼吸字形必须跟着 props 起停。回归的是「组件体只执行一次」这条纪律——首帧写
// 死静态字形，之后再翻开关就永远不扫（GPUI 的 icon_sweep/icon_spin 是按
// 每次绘制读 flag 的，nsh 侧只能落在 <If> 表达式里）。
import { expect, open, test } from "nsh/test";

const HOST = "./feedback.test.host.tsx";

test("the sweep mounts with its flag after the first paint, and leaves with it", async () => {
  const app = await open(HOST);
  await app.waitUntil(() => app.shows("id:host-toggle-sweep"));
  // 静止态：只有字形，没有激光。
  expect(app.shows("id:sweep-beam")).toBe(false);
  await app.press("id:host-toggle-sweep");
  await app.waitFor("id:sweep-beam");
  await app.press("id:host-toggle-sweep");
  await app.waitUntil(() => !app.shows("id:sweep-beam"));
});

test("the spinner starts turning after the first paint, and coasts one turn", async () => {
  const app = await open(HOST);
  await app.waitUntil(() => app.shows("id:host-toggle-spin"));
  expect(app.shows("id:spin-frame")).toBe(false);
  await app.press("id:host-toggle-spin");
  await app.waitFor("id:spin-frame");
  await app.press("id:host-toggle-spin");
  // The frame stays up until the 800ms revolution it already started finishes.
  expect(app.shows("id:spin-frame")).toBe(true);
  await app.waitUntil(() => !app.shows("id:spin-frame"), { timeout: 2000 });
});

test("reduced motion drops the spinner as soon as spin is off", async () => {
  const app = await open(HOST, { reducedMotion: true });
  await app.waitUntil(() => app.shows("id:host-toggle-spin"));
  await app.press("id:host-toggle-spin");
  await app.waitFor("id:spin-frame");
  await app.press("id:host-toggle-spin");
  await app.waitUntil(() => !app.shows("id:spin-frame"));
});

test("the breathing glyph follows its flag after the first paint, and keeps its box", async () => {
  const app = await open(HOST);
  await app.waitUntil(() => app.shows("id:host-toggle-pulse"));
  expect(app.shows("id:pulse-frame")).toBe(false);
  const idle = app.layout("id:host-pulse");
  // 外框收紧到字形那格（14pt），下面比的才是字形的尺寸。
  expect(idle).toMatchObject({ width: 14, height: 14 });
  await app.press("id:host-toggle-pulse");
  await app.waitFor("id:pulse-frame");
  // 呼吸帧占的就是原来那格字形：字形不换，也不挤动旁边的控件。
  expect(app.layout("id:host-pulse")).toEqual(idle);
  expect(app.layout("id:pulse-frame")).toEqual(idle);
  await app.press("id:host-toggle-pulse");
  await app.waitUntil(() => !app.shows("id:pulse-frame"));
});

test("IconSpin resetKey clears mid-coast spinner immediately when recycled to another entity", async () => {
  const app = await open(HOST, { width: 640, height: 320 });
  await app.waitUntil(() => app.shows("id:host-recycled-spin-on"));
  expect(app.shows("id:recycled-spin-frame")).toBe(false);

  // Start spinning on alpha, then stop so the gate enters its 500–800ms coast.
  await app.press("id:host-recycled-spin-on");
  await app.waitFor("id:recycled-spin-frame");
  await app.press("id:host-recycled-spin-off");
  expect(app.shows("id:recycled-spin-frame")).toBe(true);

  // Switching entity identity immediately drops the coasting spinner without waiting.
  await app.press("id:host-recycled-switch-only");
  expect(app.shows("id:recycled-spin-frame")).toBe(false);
});

test("IconSpin resetKey drops spinner immediately on simultaneous busy-to-idle recycle", async () => {
  const app = await open(HOST, { width: 640, height: 320 });
  await app.waitUntil(() => app.shows("id:host-recycled-spin-on"));

  await app.press("id:host-recycled-spin-on");
  await app.waitFor("id:recycled-spin-frame");

  await app.press("id:host-recycled-switch-idle");
  expect(app.shows("id:recycled-spin-frame")).toBe(false);
});

test("IconSpin resetKey keeps immediate spinner mounted across busy-to-busy entity recycle", async () => {
  const app = await open(HOST, { width: 640, height: 320 });
  await app.waitUntil(() => app.shows("id:host-recycled-spin-on"));

  await app.press("id:host-recycled-spin-on");
  await app.waitFor("id:recycled-spin-frame");

  // Swapping entity while the new entity is also immediately busy keeps the frame
  // visible continuously without dropping out, then coasts cleanly once turned off.
  await app.press("id:host-recycled-switch-only");
  expect(app.shows("id:recycled-spin-frame")).toBe(true);

  await app.press("id:host-recycled-spin-off");
  expect(app.shows("id:recycled-spin-frame")).toBe(true);
  await app.waitUntil(() => !app.shows("id:recycled-spin-frame"), { timeout: 2000 });
});

test("bindSlow resetKey clears slow-phase state and restarts timer on entity swap", async () => {
  const app = await open(HOST, { width: 640, height: 320, clock: {} });
  await app.waitUntil(() => app.shows("id:host-recycled-spin-on"));
  expect(app.texts()).toContain("slow:false|key:alpha");

  await app.press("id:host-recycled-spin-on");
  await app.clock!.runFor(130);
  expect(app.texts()).toContain("slow:true|key:alpha");

  // Swapping to another busy entity clears slow immediately and requires a full fresh window.
  await app.press("id:host-recycled-switch-only");
  expect(app.texts()).toContain("slow:false|key:beta");
  await app.clock!.runFor(60);
  expect(app.texts()).toContain("slow:false|key:beta");
  await app.clock!.runFor(70);
  expect(app.texts()).toContain("slow:true|key:beta");

  // Swapping to an idle entity clears slow and does not fire later.
  await app.press("id:host-recycled-switch-idle");
  expect(app.texts()).toContain("slow:false|key:alpha");
  await app.clock!.runFor(200);
  expect(app.texts()).toContain("slow:false|key:alpha");
});
