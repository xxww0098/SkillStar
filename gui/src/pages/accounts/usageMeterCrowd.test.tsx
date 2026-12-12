// 额度窗口读数（WindowMeter）顶行放不下时的让位测试：窗口名 + 「已用/总量」胶囊 +
// 倒计时/到期日的牌 + 百分比挤不下一条时，先截胶囊（尾部省略，不缩成一枚空胶囊），
// 窗口名不让——名字是认窗口的；没有胶囊时才轮到名字省略。重置类与到期类窗口的读数在
// usageMeter.test.tsx / usageMeterExpiry.test.tsx；渲染走 usageMeterCrowd.test.host.tsx。

import { expect, open, test } from "nsh/test";

/** 装置的起始墙钟（Unix 秒），与 host 的 T0 同值。 */
const T0 = 1_763_200_000;
const HOST = "./usageMeterCrowd.test.host.tsx";
/** 装置里每条轨道的宽。 */
const TRACK = 240;

type App = Awaited<ReturnType<typeof open>>;

async function openHost(): Promise<App> {
  return open(HOST, { width: 480, height: 520, clock: { time: T0 * 1000 } });
}

test("a crowded row cuts the used/total chip first and keeps the window name whole", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-chip-grant");
  const box = (id: string) => app.layout(`id:${id}`)!;

  // 名字整段保留：与不带胶囊那条同宽。
  expect(box("acct-win-label-grant").width).toBe(box("acct-win-label-bare").width);

  // 让位的是胶囊：比不受挤的那条窄，但没有缩成一枚空胶囊，也没伸到牌底下被裁。
  const chip = box("acct-chip-grant");
  expect(chip.width).toBeLessThan(box("acct-chip-roomy").width);
  expect(chip.width).toBeGreaterThanOrEqual(40);
  expect(chip.x + chip.width).toBeLessThanOrEqual(box("acct-plate-grant").x);

  // 牌与百分比照旧靠右摆满轨道。
  const plate = box("acct-plate-grant");
  const pct = box("acct-pct-grant");
  expect(plate.x + plate.width).toBeLessThanOrEqual(pct.x);
  expect(pct.x + pct.width).toBeLessThanOrEqual(box("acct-meter-grant").x + TRACK + 0.6);
});

test("a window name only gives way when the row has no chip", async () => {
  const app = await openHost();
  await app.waitFor("id:acct-win-label-long");
  const label = app.layout("id:acct-win-label-long")!;
  const pct = app.layout("id:acct-pct-long")!;

  // 长名字省略到百分比之前，不按自然宽度伸出去。
  expect(label.x + label.width).toBeLessThanOrEqual(pct.x + 0.6);
  expect(label.width).toBeLessThan(TRACK);
});
