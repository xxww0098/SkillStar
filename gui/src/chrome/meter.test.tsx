// 统一进度条（Meter / MeterLine / MeterBadge）测试——三件各自独立成层、叠在同一轨道
// 上，层级自下而上是 条 → 线 → 尾牌，叠在上面的层都不改动条：有的部分与空的部分各是
// 一整条，线落在哪都不断开；线比条高出一点，上下各探出轨道；线落到牌底下时牌盖住它，
// 只有探出的那一截露在牌外。
// 用量语义（周期、倒计时）怎么接在 accounts 的 usageMeter.test.tsx。

import { expect, open, test } from "nsh/test";
import { paletteToken } from "../services/themeMode";

const HOST = "./meter.test.host.tsx";
/** 装置里每条轨道的宽。 */
const W = 300;

type App = Awaited<ReturnType<typeof open>>;

/** nsh 的 expect 没有 toBeCloseTo：布局读数取整到整点，半点内算相等。 */
function near(value: number, expected: number, tolerance = 0.6): void {
  expect(Math.abs(value - expected) <= tolerance).toBe(true);
}

async function openHost(): Promise<App> {
  return open(HOST, { width: 480, height: 420 });
}

/** 某个读数框相对轨道左上角的位置与尺寸。 */
function part(app: App, key: string, suffix = ""): { x: number; y: number; w: number; h: number } {
  const track = app.layout(`id:${key}`);
  const box = app.layout(`id:${key}${suffix}`);
  expect(track).not.toBeNull();
  expect(box).not.toBeNull();
  return { x: box!.x - track!.x, y: box!.y - track!.y, w: box!.width, h: box!.height };
}

test("without a line the fill and the empty part are each one unbroken run, whatever lies on top", async () => {
  const app = await openHost();
  await app.waitFor("id:full-badge");

  // 轨道 300×20；占比 40：有的部分从左端一整条铺到 120，空的部分从 120 首尾相接铺到右端。
  expect(app.layout("id:full")!.width).toBe(W);
  expect(app.layout("id:full")!.height).toBe(20);
  let fill = part(app, "full", "-fill");
  let hatch = part(app, "full", "-hatch");
  near(fill.x, 0);
  near(fill.w, 120);
  near(fill.h, 20);
  near(hatch.x, 120);
  near(hatch.w, 180);
  near(hatch.h, 20);
  expect(app.shows("id:full-line")).toBe(false);
  // 条从不切成两段：没有第二段填充这样的层。
  expect(app.shows("id:full-fill-tail")).toBe(false);

  // 尾牌卸下再挂回：条照旧是一整条——牌不截短它。
  await app.host.send("harness", { badge: false });
  await app.waitFor("id:full-badge", { state: "gone" });
  near(part(app, "full", "-fill").w, 120);
  near(part(app, "full", "-hatch").w, 180);
  await app.host.send("harness", { badge: true });
  await app.waitFor("id:full-badge");

  // 占比换到 100：有的部分铺满，空的部分缩没；换到 0：反过来。两者始终首尾相接。
  await app.host.send("harness", { value: 100 });
  await app.waitUntil(() => app.layout("id:full-fill")!.width >= W - 0.6);
  near(part(app, "full", "-fill").w, W);
  await app.host.send("harness", { value: 0 });
  await app.waitUntil(() => app.layout("id:full-hatch")!.width >= W - 0.6);
  hatch = part(app, "full", "-hatch");
  near(hatch.x, 0);
  near(hatch.w, W);

  // 占比越界时钳在轨道里。
  await app.host.send("harness", { value: 140 });
  await app.waitUntil(() => app.layout("id:full-fill")!.width >= W - 0.6);
  near(part(app, "full", "-fill").w, W);
  await app.host.send("harness", { value: -20 });
  await app.waitUntil(() => app.layout("id:full-hatch")!.width >= W - 0.6);
  near(part(app, "full", "-hatch").x, 0);

  // 光杆一条也成立：只画有的部分与空的部分。
  fill = part(app, "bare", "-fill");
  near(fill.w, W * 0.55);
  near(part(app, "bare", "-hatch").x, W * 0.55);
  expect(app.shows("id:bare-line")).toBe(false);
  expect(app.shows("id:bare-badge")).toBe(false);
});

test("the line rides on top of the bar, stands a little taller than it, and never breaks it", async () => {
  const app = await openHost();
  await app.waitFor("id:full-badge");

  // 线在 30%（90px），落在填充（到 120）里：填充照旧一整条铺到 120，不从线位断开。
  await app.host.send("harness", { at: 30 });
  await app.waitFor("id:full-line");
  near(part(app, "full", "-fill").w, 120);
  expect(app.shows("id:full-fill-tail")).toBe(false);

  // 线自己：2px 宽的前景色竖线，线心正落在 30%；上下各探出轨道 2px——比条高出 4px。
  const line = part(app, "full", "-line");
  near(line.x, 90);
  expect(line.w).toBe(2);
  expect(line.h).toBe(24);
  expect(line.y).toBe(-2);
  expect(app.viewStyle("id:full-line")?.backgroundColor?.toLowerCase()).toBe(
    (paletteToken("fg") + "ff").toLowerCase(),
  );

  // 线挪到 20%：跟着挪，填充不动也不断。
  await app.host.send("harness", { at: 20 });
  await app.waitUntil(() => Math.abs(app.layout("id:full-line")!.x - app.layout("id:full")!.x - 60) < 0.6);
  near(part(app, "full", "-fill").w, 120);
  expect(app.shows("id:full-fill-tail")).toBe(false);

  // 线贴着轨道左右两端：线心就在端点上，各有一半探出轨道，条照旧是一整条。
  await app.host.send("harness", { at: 0 });
  await app.waitUntil(() => Math.abs(app.layout("id:full-line")!.x - app.layout("id:full")!.x) < 0.6);
  await app.host.send("harness", { at: 100 });
  await app.waitUntil(
    () => Math.abs(app.layout("id:full-line")!.x - app.layout("id:full")!.x - W) < 0.6,
  );
  near(part(app, "full", "-fill").w, 120);

  // 线收起来：条没变过。
  await app.host.send("harness", { at: null });
  await app.waitFor("id:full-line", { state: "gone" });
  near(part(app, "full", "-fill").w, 120);
});

test("over the empty part the line leaves both runs whole", async () => {
  const app = await openHost();
  await app.waitFor("id:full-badge");

  // 线挪到斜纹区上（60%）：填充与斜纹各是一整条、首尾相接，线压在斜纹上。
  await app.host.send("harness", { at: 60 });
  await app.waitFor("id:full-line");
  expect(app.shows("id:full-fill-tail")).toBe(false);
  near(part(app, "full", "-fill").w, 120);
  const hatch = part(app, "full", "-hatch");
  near(hatch.x, 120);
  near(hatch.w, 180);
  near(part(app, "full", "-line").x, 180);

  // 只叠线的条：线照样画在 at% 上，条也不断开。
  await app.host.send("harness", { at: 30 });
  await app.waitUntil(
    () => Math.abs(app.layout("id:line-only-line")!.x - app.layout("id:line-only")!.x - 90) < 0.6,
  );
  near(app.layout("id:line-only-fill")!.width, W * 0.7);
});

test("the line keeps its true position under the badge, which covers it where they overlap", async () => {
  const app = await openHost();
  await app.waitFor("id:full-badge");
  const trackX = app.layout("id:full")!.x;

  // 窗口刚开：线的真实位置（95%）在牌底下——线不贴牌左缘、不让位，画在真实位置。
  await app.host.send("harness", { at: 95 });
  await app.waitFor("id:full-line");
  expect(app.layout("id:full-badge")!.x - trackX).toBeLessThan(W * 0.95);
  near(app.layout("id:full-line")!.x - trackX, W * 0.95);
  // 牌缩进在条里（上下各 2px），线探出条上下的那 2px 从牌的上方与下方露出来。
  const track = app.layout("id:full")!;
  const line = app.layout("id:full-line")!;
  const badge = app.layout("id:full-badge")!;
  near(badge.y - track.y, 2);
  near(badge.height, 16);
  near(line.y - track.y, -2);
  near(line.height, 24);
  expect(line.y).toBeLessThan(badge.y);
  expect(line.y + line.height).toBeGreaterThan(badge.y + badge.height);
  // 条不断开：填充照旧一整条；占比换到 100 只是铺满，线不动。
  expect(app.shows("id:full-fill-tail")).toBe(false);
  near(part(app, "full", "-fill").w, 120);
  await app.host.send("harness", { value: 100 });
  await app.waitUntil(() => app.layout("id:full-fill")!.width >= W - 0.6);
  near(app.layout("id:full-line")!.x - trackX, W * 0.95);
  await app.host.send("harness", { value: 40 });

  // 真实位置在牌左边：线就在真实位置（线心 = at%）。
  await app.host.send("harness", { at: 20 });
  await app.waitUntil(() => Math.abs(app.layout("id:full-line")!.x - trackX - 60) < 0.6);

  // 没有尾牌的条：同样的 at 落在真实位置；有尾牌的条也一样——线不认牌。
  await app.host.send("harness", { at: 90 });
  await app.waitUntil(
    () => Math.abs(app.layout("id:line-only-line")!.x - app.layout("id:line-only")!.x - W * 0.9) < 0.6,
  );
  near(app.layout("id:full-line")!.x - trackX, W * 0.9);

  // 尾牌卸下再挂回、牌里的文案变长：线不动。
  await app.host.send("harness", { badge: false });
  await app.waitFor("id:full-badge", { state: "gone" });
  near(app.layout("id:full-line")!.x - trackX, W * 0.9);
  await app.host.send("harness", { badge: true });
  await app.waitFor("id:full-badge");
  const badgeWidth = app.layout("id:full-badge")!.width;
  await app.host.send("harness", { text: "10d 6h" });
  await app.waitUntil(() => app.layout("id:full-badge")!.width > badgeWidth + 0.6);
  near(app.layout("id:full-line")!.x - trackX, W * 0.9);

  // at 为 null：不画线，条照旧。
  await app.host.send("harness", { at: null });
  await app.waitFor("id:full-line", { state: "gone" });
  await app.waitFor("id:line-only-line", { state: "gone" });
  near(part(app, "full", "-fill").w, 120);
});

test("the badge floats at the bar's right end and never shortens the bar", async () => {
  const app = await openHost();
  await app.waitFor("id:full-badge");

  // 缩进条里 2px、上下各留边 2px 的同一枚小圆角牌，不透明底。
  const badge = part(app, "full", "-badge");
  near(W - (badge.x + badge.w), 2);
  near(badge.h, 16);
  expect(badge.y).toBe(2);
  expect(app.viewStyle("id:full-badge")?.backgroundColor?.toLowerCase()).toBe(
    (paletteToken("card") + "ff").toLowerCase(),
  );

  // 牌浮在条上：有的部分与空的部分照常从牌底下铺到右端，不因牌截成小盒。
  near(part(app, "full", "-fill").w, 120);
  const hatch = part(app, "full", "-hatch");
  near(hatch.x, 120);
  near(hatch.w, 180);

  // 牌里的文案变长：牌变宽、左缘左移，条照旧。
  await app.host.send("harness", { text: "10d 6h" });
  await app.waitUntil(() => app.layout("id:full-badge")!.width > badge.w + 0.6);
  const wider = part(app, "full", "-badge");
  near(W - (wider.x + wider.w), 2);
  near(part(app, "full", "-fill").w, 120);
  near(part(app, "full", "-hatch").w, 180);
});
