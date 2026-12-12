// 额度窗口读数（WindowMeter）挤在一行时的无头测试装置：240px 轨道上竖排四条读数——
// 放不下的那一条（名字 + 长胶囊 + 到期日的牌 + 百分比）、同一个名字不带胶囊的一条、
// 同一枚胶囊不受挤的一条、没有胶囊的长名字一条。自然宽度都从屏上读（不受挤的那两条）。
// 不触文件系统、不打真网、不写 $HOME。

import { View, mount, type JSX } from "nsh";
import { WindowMeter } from "./usageMeter";
import type { UsageWindow } from "./types";

/** 起始墙钟（Unix 秒）：测试文件 `open` 的手动时钟从同一时刻走。 */
const T0 = 1_763_200_000;
const DAY = 86400;

/** 一次性发放的读数形状（ZCode 的 Start Plan 就是）：已用/总量是两个不缩短的原样整数。 */
const GRANT_COUNT = { unit: "count", used: 5_744_668, total: 100_000_000 } as const;

const WINDOWS: UsageWindow[] = [
  // 放不下的那一条：到期日的牌比倒计时宽，名字、胶囊、牌与百分比按自然宽度超出轨道。
  {
    key: "grant",
    label: "GLM-5.4",
    remainingPercent: 94.25,
    ...GRANT_COUNT,
    startsAt: T0 - DAY,
    resetsAt: T0 + 2 * DAY,
    expiring: true,
  },
  // 同一个名字、不带胶囊、没有牌：名字的自然宽度。
  { key: "bare", label: "GLM-5.4", remainingPercent: 94.25, unit: "percent", resetsAt: null },
  // 同一枚胶囊、名字最短、没有牌：胶囊的自然宽度。
  { key: "roomy", label: "5h", remainingPercent: 94.25, ...GRANT_COUNT, resetsAt: null },
  // 没有胶囊的长名字：让位的只能是名字。
  {
    key: "long",
    label: "Antigravity · Agent Home Segment Weekly Limit",
    remainingPercent: 50,
    unit: "percent",
    resetsAt: null,
  },
];

function App(): JSX.Element {
  return (
    <View style={{ display: "flex", flexDirection: "column", gap: 18, padding: 20, width: 480 }}>
      <View style={{ display: "flex", flexDirection: "column", gap: 18, width: 240 }}>
        <Each of={WINDOWS} key={(entry: UsageWindow) => entry.key}>
          {(entry) => <WindowMeter window={entry} />}
        </Each>
      </View>
    </View>
  );
}

mount(App);
