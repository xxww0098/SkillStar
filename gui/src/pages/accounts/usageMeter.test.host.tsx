// 额度窗口读数（WindowMeter）的无头测试装置：手动时钟下竖排一组读数，覆盖匀速线
// 与倒计时牌的每种状态；harness 事件切换读数在不在场（验证卸载放手），并把分钟钟
// 的持有数读到屏上——测试引擎与装置引擎各一份模块，持有数只能走屏读。
// 条、线、牌各自怎么画在 chrome/meter.test.tsx，这里只看接上用量语义后的落点。
// 不触文件系统、不打真网、不写 $HOME。

import { Text, View, host, mount, signal, type JSX } from "nsh";
import { minuteClockHolders } from "./minuteClock";
import { WindowMeter } from "./usageMeter";
import type { UsageWindow } from "./types";

/** 起始墙钟（Unix 秒）：测试文件 `open` 的手动时钟从同一时刻走。 */
const T0 = 1_763_200_000;
const H = 3600;

function win(
  key: string,
  label: string,
  remainingPercent: number,
  resetsIn: number | null,
  /** 订阅周期的实际长度（秒）：上游给了起点才有。 */
  cycle: number | null = null,
): UsageWindow {
  const resetsAt = resetsIn === null ? null : T0 + resetsIn;
  return {
    key,
    label,
    remainingPercent,
    unit: "percent",
    resetsAt,
    startsAt: resetsAt === null || cycle === null ? null : resetsAt - cycle,
  };
}

/** 轨道 300px 宽时的十种读数：牌底下是填充还是斜纹、线在牌外还是牌底下、匀速线的有无各占其一。 */
const WINDOWS: UsageWindow[] = [
  // 匀速线在 50%：叠在填充上，不切断它；牌浮在填充上。
  win("five_hour", "5h", 70, 2.5 * H),
  // 窗口刚开：线的真实位置（98%）在牌底下——线不让位，由牌盖住。
  win("fresh", "Monthly", 100, 29.5 * 24 * H),
  // 消耗过半：宽斜纹从填充末端一直铺到条右端，牌浮在上面；匀速线落在斜纹区上，压在斜纹上。
  win("week", "Weekly", 40, 95 * H),
  // 周期只在标签里：线照样按周算。
  win("gemini-weekly", "Gemini Models · Weekly Limit", 55, 100 * H),
  // 周期认不出：有牌无线。
  win("opus", "Opus", 30, 3 * H),
  // 没有重置时刻：无牌无线。
  win("month", "Monthly", 90, null),
  // 过了重置时刻：线回到右端重新走（真实位置 96.7%），牌读「已重置」。
  win("claude-5h", "Claude · Five Hour Limit", 80, -600),
  // 几乎没消耗：牌浮在填充上，没有可认的周期，不画线。
  win("sonnet", "Sonnet", 95, 3 * H),
  // key 与标签里都没有周期词，但上游给了订阅周期的起点（30 天）：线按实际周期算。
  win("auto", "Auto + Composer", 99, 10.25 * 24 * H, 30 * 24 * H),
  // 同一家的旧快照：只有重置时刻、没有起点，也没有周期词可认 → 不画线。
  win("api", "API", 40, 10.25 * 24 * H),
];

const shown = signal(true);
const holders = signal("?");
let reads = 0;

function App(): JSX.Element {
  return (
    <View style={{ display: "flex", flexDirection: "column", gap: 18, padding: 20, width: 480 }}>
      <Text testID="host-clock-holders" style={{ fontSize: 11 }}>
        {holders()}
      </Text>
      <If when={shown()}>
        <View style={{ display: "flex", flexDirection: "column", gap: 18, width: 300 }}>
          <Each of={WINDOWS} key={(entry: UsageWindow) => entry.key}>
            {(entry) => <WindowMeter window={entry} />}
          </Each>
        </View>
      </If>
    </View>
  );
}

host.on("harness", (data) => {
  const msg = data as { shown?: boolean; action?: "holders" } | null;
  if (msg?.shown !== undefined) shown.set(msg.shown);
  // 每次读数带一个序号：持有数没变时测试也分得清这是新读数。
  if (msg?.action === "holders") holders.set(`${++reads}:${minuteClockHolders()}`);
});

mount(App);
