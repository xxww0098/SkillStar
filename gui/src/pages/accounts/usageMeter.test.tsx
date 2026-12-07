// 额度窗口读数（WindowMeter）测试——手动时钟下统一进度条接上用量语义后的落点：
// 填充 = 剩余率（一整条）、匀速线随时间左移并叠在条上、倒计时牌按余量在场，以及共享
// 分钟钟按在读数起停。条、线、牌各自怎么画在 chrome/meter.test.tsx；周期、线位、
// 文案的纯逻辑在 accounts.test.tsx。

import { expect, open, test } from "nsh/test";
import { t } from "../../services/translation";

const HOST = "./usageMeter.test.host.tsx";
/** 装置的起始墙钟（Unix 秒），与 host 的 T0 同值。 */
const T0 = 1_763_200_000;
/** 装置里每条轨道的宽。 */
const TRACK = 300;
const MIN = 60_000;

type App = Awaited<ReturnType<typeof open>>;

/** nsh 的 expect 没有 toBeCloseTo：布局读数取整到整点，半点内算相等。 */
function near(value: number, expected: number, tolerance = 0.6): void {
  expect(Math.abs(value - expected) <= tolerance).toBe(true);
}

async function openHost(): Promise<App> {
  return open(HOST, { width: 480, height: 960, clock: { time: T0 * 1000 } });
}

/** 轨道左缘的水平位置。 */
function trackX(app: App, key: string): number {
  const track = app.layout(`id:acct-meter-${key}`);
  expect(track).not.toBeNull();
  return track!.x;
}

test("the bar fills to the remaining share in one run, and the pace line rides on top of it", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-meter-five_hour");

  // 轨道 300×20：有的部分从左端一整条铺到剩余率处，匀速线落在填充里也不切断它——
  // five_hour 的线在 50%、填充到 70%：填充照旧铺到 210，没有第二段。
  // 空的部分从填充末端首尾相接铺到右端。
  const track = app.layout("id:acct-meter-five_hour")!;
  expect(track.width).toBe(TRACK);
  expect(track.height).toBe(20);
  near(app.layout("id:acct-meter-week-fill")!.width, TRACK * 0.4);
  near(app.layout("id:acct-meter-five_hour-fill")!.width, TRACK * 0.7);
  expect(app.shows("id:acct-meter-five_hour-fill-tail")).toBe(false);
  const hatch = app.layout("id:acct-meter-week-hatch")!;
  near(hatch.x - trackX(app, "week"), TRACK * 0.4);
  near(hatch.width, TRACK * 0.6);
  // 匀速线落在斜纹区上：填充与斜纹各是一整条，线压在斜纹上。
  expect(app.shows("id:acct-meter-week-fill-tail")).toBe(false);

  // 窗口刚开：线的真实位置（29.5d/30d ≈ 98.3%）在牌底下——线不贴牌左缘、不让位；
  // 填充铺满一整条，不从线位断开。
  const fresh = trackX(app, "fresh");
  const freshLine = TRACK * (29.5 / 30);
  expect(app.layout("id:acct-plate-fresh")!.x - fresh).toBeLessThan(freshLine);
  near(app.layout("id:acct-pace-fresh")!.x - fresh, freshLine);
  near(app.layout("id:acct-meter-fresh-fill")!.width, TRACK);
  expect(app.shows("id:acct-meter-fresh-fill-tail")).toBe(false);

  // 匀速线 = 剩余时间 ÷ 窗口时长：5h 窗口剩 2.5h → 一半处；周窗剩 95h → 95/168。
  const line = app.layout("id:acct-pace-five_hour")!;
  near(line.x - track.x, TRACK * 0.5);
  const weekX = trackX(app, "week");
  near(app.layout("id:acct-pace-week")!.x - weekX, TRACK * (95 / 168));
  // 周期只在标签里的窗口也画线（`claude-5h` 这样的 key 同理）；周期认不出、没有重置时刻的不画。
  expect(app.shows("id:acct-pace-gemini-weekly")).toBe(true);
  expect(app.shows("id:acct-pace-claude-5h")).toBe(true);
  // 过了重置时刻的窗口：线回到右端重新走（真实位置 29/30 ≈ 96.7%），不钉在左端；填充
  // 不到线位，是一整条。
  const claude = trackX(app, "claude-5h");
  near(app.layout("id:acct-pace-claude-5h")!.x - claude, TRACK * (29 / 30));
  expect(app.shows("id:acct-meter-claude-5h-fill-tail")).toBe(false);
  expect(app.texts()).toContain(t("accountsPage.resetDone"));
  expect(app.shows("id:acct-pace-opus")).toBe(false);
  expect(app.shows("id:acct-pace-month")).toBe(false);

  // key 与标签里都没有周期词，但上游给了订阅周期的起点：线按实际周期（30 天）算。
  near(app.layout("id:acct-pace-auto")!.x - trackX(app, "auto"), TRACK * (10.25 / 30));
  // 同一家只有重置时刻的旧快照：没有起点可算 → 不画线。
  expect(app.shows("id:acct-pace-api")).toBe(false);
});

test("the pace line and the countdown follow the wall clock", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-countdown-five_hour");
  const x = trackX(app, "five_hour");
  expect(app.texts()).toContain("2h 30m");
  near(app.layout("id:acct-pace-five_hour")!.x - x, TRACK * 0.5);

  // 半小时后：一次跳到终点。逐帧走会让分钟沿每分钟重排一次，三小时在 macOS
  // 上超 30s 测试预算。读数订阅分钟沿、数值用跳完后的墙钟现算。5h 窗口剩 2h →
  // 线到 40%，倒计时换字。沿最多比终点早一分钟：线落在 120px 到 121.1px 之间。
  await app.clock!.fastForward(30 * MIN);
  const moved = app.layout("id:acct-pace-five_hour")!.x - x;
  expect(moved).toBeGreaterThanOrEqual(TRACK * 0.4);
  expect(moved).toBeLessThan(TRACK * 0.4 + 1.2);
  expect(app.texts().some((text) => /^2h( 1m)?$/.test(text))).toBe(true);

  // 过了重置时刻：线回到右端重新走，不再钉在左端；牌读「已重置」，剩余率还是上一窗的
  // 70%，等刷新带回新窗口。此刻下一窗剩 4h 到 4h01m（分钟沿最多晚一分钟）。
  await app.clock!.fastForward(3 * 60 * MIN);
  const back = app.layout("id:acct-pace-five_hour")!.x - x;
  expect(back).toBeGreaterThanOrEqual(TRACK * 0.8 - 0.6);
  expect(back).toBeLessThanOrEqual(TRACK * ((4 * 3600 + 60) / (5 * 3600)) + 0.6);
  expect(app.texts()).toContain(t("accountsPage.resetDone"));
  near(app.layout("id:acct-meter-five_hour-fill")!.width, TRACK * 0.7);
});

test("every window rides the same bar, whatever its plate sits on", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-countdown-sonnet");
  const track = (key: string) => app.layout(`id:acct-meter-${key}`)!;
  const plate = (key: string) => app.layout(`id:acct-plate-${key}`)!;
  /** 牌右缘离轨道右缘多远。 */
  const inset = (key: string) => track(key).x + track(key).width - (plate(key).x + plate(key).width);

  // 牌浮在填充上（sonnet 95%）、压在斜纹上（week / api 40%）：都是缩进条里 2px、高 16 的
  // 同一枚牌，浮在条上——条自己照常铺到右端，不因牌截成小盒。
  for (const key of ["sonnet", "five_hour", "week", "api"]) {
    near(inset(key), 2);
    near(plate(key).height, 16);
    expect(plate(key).y - track(key).y).toBe(2);
  }
  near(app.layout("id:acct-meter-api-hatch")!.x - track("api").x, TRACK * 0.4);
  near(app.layout("id:acct-meter-api-hatch")!.width, TRACK * 0.6);

  // 线比条高一点：上下各探出轨道 2px，叠在条上（填充上、斜纹上都一样）。
  const pace = app.layout("id:acct-pace-five_hour")!;
  near(pace.y - track("five_hour").y, -2);
  near(pace.height, 24);
  expect(pace.width).toBe(2);

  // 线的真实位置落在牌底下时（fresh ≈ 98.3%）：线不贴牌左缘、不让位，由牌盖住——
  // 探出条上下的那 2px 露在牌外。
  const freshLine = app.layout("id:acct-pace-fresh")!;
  const freshPlate = plate("fresh");
  const freshTrack = track("fresh");
  expect(freshLine.x).toBeGreaterThan(freshPlate.x);
  expect(freshLine.x + freshLine.width).toBeLessThanOrEqual(freshPlate.x + freshPlate.width);
  expect(freshLine.y).toBeLessThan(freshPlate.y);
  expect(freshLine.y + freshLine.height).toBeGreaterThan(freshPlate.y + freshPlate.height);
  near(freshTrack.y - freshLine.y, 2);

  // 没有重置时刻就没有牌；周期认不出的窗口有牌无线。
  expect(app.shows("id:acct-plate-month")).toBe(false);
  expect(app.shows("id:acct-countdown-opus")).toBe(true);
});

test("the minute clock runs only while meters are on screen", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-meter-five_hour");
  let reads = 0;
  const holders = async (): Promise<number> => {
    reads += 1;
    await app.host.send("harness", { action: "holders" });
    await app.waitUntil(() => (app.texts()[0] ?? "").startsWith(`${reads}:`));
    return Number(app.texts()[0].split(":")[1]);
  };

  // 十个读数各持一份；读数全部卸载时放手，重新挂载再起。
  expect(await holders()).toBe(10);
  await app.host.send("harness", { shown: false });
  await app.waitFor("id:acct-meter-five_hour", { state: "gone" });
  expect(await holders()).toBe(0);
  await app.host.send("harness", { shown: true });
  await app.waitFor("id:acct-meter-five_hour");
  expect(await holders()).toBe(10);
});
