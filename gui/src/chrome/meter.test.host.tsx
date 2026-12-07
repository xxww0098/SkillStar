// 统一进度条（Meter / MeterLine / MeterBadge）的无头装置：三条 300px 的进度条各叠
// 不同的层，由信号驱动占比、线位与尾牌在场与否。
// 不触文件系统、不打真网、不写 $HOME。

import { Text, View, host, mount, signal, type JSX } from "nsh";
import { Meter, MeterBadge, MeterLine } from "./meter";

/** 装置里每条轨道的宽。 */
const W = 300;

const value = signal(40);
/** 线位：默认不画线。 */
const at = signal<number | null>(null);
const withBadge = signal(true);
const badgeText = signal("2h");

function App(): JSX.Element {
  return (
    <View style={{ display: "flex", flexDirection: "column", gap: 18, padding: 20, width: 480 }}>
      {/* 三层都在，自下而上：条 → 线 → 尾牌（牌盖在线上）。 */}
      <View style={{ width: W }}>
        <Meter value={value} color={() => "#c2410c"} testID="full">
          <MeterLine at={at} testID="full-line" />
          <If when={withBadge()}>
            <MeterBadge testID="full-badge">
              <Text style={{ fontSize: 10, fontVariant: "tabular-nums" }}>{badgeText()}</Text>
            </MeterBadge>
          </If>
        </Meter>
      </View>
      {/* 只叠线：线压在条上，条不断开。 */}
      <View style={{ width: W }}>
        <Meter value={() => 70} color={() => "#c2410c"} testID="line-only">
          <MeterLine at={at} testID="line-only-line" />
        </Meter>
      </View>
      {/* 光杆一条：什么都不叠。 */}
      <View style={{ width: W }}>
        <Meter value={() => 55} color={() => "#c2410c"} testID="bare" />
      </View>
    </View>
  );
}

host.on("harness", (data) => {
  const msg = data as { value?: number; at?: number | null; badge?: boolean; text?: string } | null;
  if (msg?.value !== undefined) value.set(msg.value);
  if (msg?.at !== undefined) at.set(msg.at);
  if (msg?.badge !== undefined) withBadge.set(msg.badge);
  if (msg?.text !== undefined) badgeText.set(msg.text);
});

mount(App);
