// 到期类窗口（expiring）的读数测试——奖励额度、试用期这类到期作废、不会重来的额度：
// 牌上读的是上游给的到期日（时钟图标）而不是倒计时，过了到期时刻读「已过期」，匀速线
// 不回到右端重新走。重置类窗口的倒计时与线位在 usageMeter.test.tsx /
// accounts.test.tsx；到期时刻怎么从接口读进来在 ss-accounts 的 kiro_parse.rs。
// 纯逻辑直接单测 windowPace.ts；渲染走 usageMeterExpiry.test.host.tsx（手动时钟）。

import { expect, open, test } from "nsh/test";
import { t } from "../../services/translation";
import { formatStamp } from "./logic";
import { isExpiring, plateText, timeLinePercent } from "./windowPace";
import type { UsageWindow } from "./types";

/** 装置的起始墙钟（Unix 秒），与 host 的 T0 同值。 */
const T0 = 1_763_200_000;
const DAY = 86400;
const HOST = "./usageMeterExpiry.test.host.tsx";
/** 装置里每条轨道的宽。 */
const TRACK = 300;
/** 装置里奖励额度距到期还有多久（秒）。 */
const EXPIRES_IN = 3 * 3600;
const MIN = 60_000;

type App = Awaited<ReturnType<typeof open>>;

function win(over: Partial<UsageWindow>): UsageWindow {
  return { key: "bonus", label: "Trial credits", remainingPercent: 100, unit: "count", ...over };
}

/** nsh 的 expect 没有 toBeCloseTo：布局读数取整到整点，半点内算相等。 */
function near(value: number, expected: number, tolerance = 0.6): void {
  expect(Math.abs(value - expected) <= tolerance).toBe(true);
}

async function openHost(): Promise<App> {
  return open(HOST, { width: 480, height: 640, clock: { time: T0 * 1000 } });
}

test("an expiring window shows the expiry the provider reported, never a countdown", () => {
  const now = T0;
  const window = win({ startsAt: now - 20 * DAY, resetsAt: now + 10 * DAY });
  expect(isExpiring(window)).toBe(false);
  // 重置类窗口照旧是倒计时；旧快照没有 expiring 字段，也按重置类读。
  expect(plateText(window, now)).toBe("10d");
  expect(plateText({ ...window, expiring: false }, now)).toBe("10d");
  expect(isExpiring({ ...window, expiring: false })).toBe(false);
  // 同一年到期：写到分，与重置卡提示同一枚时间戳。
  expect(plateText({ ...window, expiring: true }, now)).toBe(formatStamp(now + 10 * DAY));
  // 跨年到期：只写到日，年份要有。
  const nextYear = now + 400 * DAY;
  const stamped = plateText({ ...window, expiring: true, resetsAt: nextYear }, now)!;
  const date = new Date(nextYear * 1000);
  expect(stamped).toBe(
    `${date.getFullYear()}/${String(date.getMonth() + 1).padStart(2, "0")}/${String(date.getDate()).padStart(2, "0")}`,
  );
  expect(stamped.startsWith("2026/")).toBe(true);
  expect(stamped.includes(":")).toBe(false);
  // 上游没给到期时刻：没有牌，也不凭 expiring 编一个日期。
  expect(plateText(win({ expiring: true, resetsAt: null }), now)).toBeNull();
  expect(plateText(win({ expiring: true }), now)).toBeNull();
  expect(plateText(win({ expiring: true, resetsAt: 0 }), now)).toBeNull();
});

test("once an expiring window lapses the plate reads expired and the line does not start over", () => {
  const now = T0;
  const lapsed = win({
    remainingPercent: 60,
    startsAt: now - 30 * DAY,
    resetsAt: now - 600,
    expiring: true,
  });
  expect(plateText(lapsed, now)).toBe(t("accountsPage.windowExpired"));
  expect(timeLinePercent(lapsed, now)).toBeNull();
  // 到期前一秒：牌还是到期日，线贴着左端。
  expect(plateText(lapsed, now - 601)).toBe(formatStamp(now - 600));
  expect(timeLinePercent(lapsed, now - 601)!).toBeLessThan(0.01);
  // 对照：同一条窗口若会重置，过了终点回到右端重新走，牌读「已重置」。
  const resetting = { ...lapsed, expiring: false };
  expect(plateText(resetting, now)).toBe(t("accountsPage.resetDone"));
  expect(timeLinePercent(resetting, now)!).toBeGreaterThan(99);
});

test("an expiring window wears a clock and reads its expiry date on the plate", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-plate-bonus");
  // 牌上是到期日（与此刻同年，写到分），不是倒计时；图标是时钟。
  expect(app.texts()).toContain(formatStamp(T0 + EXPIRES_IN));
  expect(app.shows("id:acct-plate-clock-bonus")).toBe(true);
  expect(app.shows("id:acct-plate-reset-bonus")).toBe(false);
  // 匀速线照常按时间走：30 天的窗口还剩 3 小时 → 贴着左端。
  const track = app.layout("id:acct-meter-bonus")!;
  near(track.width, TRACK);
  near(app.layout("id:acct-pace-bonus")!.x - track.x, TRACK * (EXPIRES_IN / (30 * DAY)));
  // 对照：同周期的重置窗口，牌是倒计时、图标是回环。
  expect(app.texts()).toContain("3h");
  expect(app.shows("id:acct-plate-reset-month")).toBe(true);
  expect(app.shows("id:acct-plate-clock-month")).toBe(false);

  // 已经过了到期时刻的那一条：牌读「已过期」，不画线，剩余率是到期前的旧值。
  expect(app.texts()).toContain(t("accountsPage.windowExpired"));
  expect(app.shows("id:acct-pace-trial")).toBe(false);
  expect(app.shows("id:acct-plate-clock-trial")).toBe(true);
  near(app.layout("id:acct-meter-trial-fill")!.width, TRACK * 0.6);
});

test("the plate flips to expired at the expiry minute and the line goes with it", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-plate-bonus");
  // 到期前一分钟：牌还是到期日，线还在。一次跳到该时刻；逐帧走这三小时会在
  // macOS 上超 30s 测试预算，而牌和线只看跳完后的墙钟。
  await app.clock!.fastForward((EXPIRES_IN - 60) * 1000);
  expect(app.shows("id:acct-pace-bonus")).toBe(true);
  expect(app.texts()).toContain(formatStamp(T0 + EXPIRES_IN));
  // 过了到期时刻：没有下一窗，线不画了，牌读「已过期」。
  await app.clock!.fastForward(2 * MIN);
  expect(app.shows("id:acct-pace-bonus")).toBe(false);
  expect(app.texts()).not.toContain(formatStamp(T0 + EXPIRES_IN));
  expect(app.texts()).toContain(t("accountsPage.windowExpired"));
  // 对照：同周期的重置窗口过了重置时刻回到右端重新走，牌读「已重置」。
  const track = app.layout("id:acct-meter-month")!;
  expect(app.layout("id:acct-pace-month")!.x - track.x).toBeGreaterThan(TRACK - 2);
  expect(app.texts()).toContain(t("accountsPage.resetDone"));
});
