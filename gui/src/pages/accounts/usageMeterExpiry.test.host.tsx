// 到期类窗口读数（WindowMeter）的无头测试装置：手动时钟下竖排三条读数——一条还
// 没到期的奖励额度、一条已经到期的试用期、一条周期相同的重置窗口（对照）。
// 条、线、牌各自怎么画在 chrome/meter.test.tsx；重置类窗口的读数在
// usageMeter.test.host.tsx。不触文件系统、不打真网、不写 $HOME。

import { View, mount, type JSX } from "nsh";
import { WindowMeter } from "./usageMeter";
import type { UsageWindow } from "./types";

/** 起始墙钟（Unix 秒）：测试文件 `open` 的手动时钟从同一时刻走。 */
const T0 = 1_763_200_000;
const HOUR = 3600;
/** 奖励额度距到期还有多久。 */
const EXPIRES_IN = 3 * HOUR;
/** 奖励额度与对照窗口的周期长度。 */
const SPAN = 30 * 24 * HOUR;

const WINDOWS: UsageWindow[] = [
  // 奖励额度（Kiro 的 Trial credits 就是这个形状）：窗口刚开不久，牌读上游给的到期日。
  {
    key: "bonus",
    label: "Trial credits",
    remainingPercent: 100,
    used: 0,
    total: 500,
    unit: "count",
    startsAt: T0 + EXPIRES_IN - SPAN,
    resetsAt: T0 + EXPIRES_IN,
    expiring: true,
  },
  // 已经过了到期时刻、刷新还没带走的试用期：剩余率是到期前的旧值。
  {
    key: "trial",
    label: "Free trial",
    remainingPercent: 60,
    unit: "count",
    startsAt: T0 - 3 * HOUR,
    resetsAt: T0 - 600,
    expiring: true,
  },
  // 对照：同周期的重置窗口，牌是倒计时。
  {
    key: "month",
    label: "Credits",
    remainingPercent: 100,
    unit: "count",
    startsAt: T0 + EXPIRES_IN - SPAN,
    resetsAt: T0 + EXPIRES_IN,
  },
];

function App(): JSX.Element {
  return (
    <View style={{ display: "flex", flexDirection: "column", gap: 18, padding: 20, width: 480 }}>
      <View style={{ display: "flex", flexDirection: "column", gap: 18, width: 300 }}>
        <Each of={WINDOWS} key={(entry: UsageWindow) => entry.key}>
          {(entry) => <WindowMeter window={entry} />}
        </Each>
      </View>
    </View>
  );
}

mount(App);
