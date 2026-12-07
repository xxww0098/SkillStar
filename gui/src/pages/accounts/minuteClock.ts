// 额度读数的墙钟节拍。匀速线与重置倒计时是时间的函数，不是快照的函数：自动刷新
// 几分钟才来一次，没人推动的话它们会停在上一帧。这里给一个全页共享的分钟沿信号，
// 读数绑定读它来重算。
//
// 用法：绑定里先读一下 minuteNow() 只为订阅，数值照旧用 nowSecs() 现算——这样整分
// 翻转时全页一起重算，而新挂载的读数不会读到最多一分钟前的旧值。
//
// 按在场读数计数起停：第一个持有者起钟，最后一个放手时停钟，页面上没有读数时没有
// 定时器。定时器走 chrome/delayedFlag 的 realTimer，与其余计时同一出口。

import { signal } from "nsh";
import { realTimer } from "../../chrome/delayedFlag";

/** 最近一次分钟沿的墙钟（Unix 秒）；只用来订阅，数值不外借。 */
export const minuteNow = signal<number>(0);

const timer = realTimer();
let holders = 0;
let cancel: (() => void) | null = null;

/** 排到下一个整分之后一点：分钟一翻转就换字，而不是晚最多 59 秒。 */
function arm(): void {
  const wait = 60_000 - (timer.now() % 60_000) + 80;
  cancel = timer.at(wait, () => {
    cancel = null;
    minuteNow.set(Math.floor(timer.now() / 1000));
    if (holders > 0) arm();
  });
}

/** 持有一份分钟钟，返回放手函数（挂在 effect 的返回值上，卸载即放手）。 */
export function acquireMinuteClock(): () => void {
  holders += 1;
  if (cancel === null) {
    minuteNow.set(Math.floor(timer.now() / 1000));
    arm();
  }
  let released = false;
  return () => {
    if (released) return;
    released = true;
    holders = Math.max(0, holders - 1);
    if (holders === 0 && cancel !== null) {
      cancel();
      cancel = null;
    }
  };
}

/** 此刻持有分钟钟的读数个数（测试断言起停用）。 */
export function minuteClockHolders(): number {
  return holders;
}
