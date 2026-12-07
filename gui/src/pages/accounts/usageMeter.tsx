// 额度窗口读数：顶行（标签 + 可选用量 chip + 分档色百分比）与统一进度条的三要素。
// 条本身是 chrome 的 Meter，这里只接用量语义，三件各自独立成层，层级自下而上是
// 条 → 线 → 牌：填充 = 剩余率，匀速线 = 剩余时间 ÷ 窗口时长（叠在条上，不切条），
// 尾牌 = 重置倒计时。卡片、列表与额度下拉窗共用这一枚。组件体内不预读 props。

import { Text, View, computed, effect, type JSX } from "nsh";
import { Icon } from "../../chrome/icons";
import { Meter, MeterBadge, MeterLine } from "../../chrome/meter";
import { paletteToken } from "../../services/themeMode";
import { clampPercent, nowSecs, percentText, remainingTone, windowChip, windowLabel, withAlpha } from "./logic";
import { acquireMinuteClock, minuteNow } from "./minuteClock";
import { isExpiring, plateText, timeLinePercent } from "./windowPace";
import type { UsageWindow } from "./types";

/** 填充取分档色的透明度：粗条用实色太抢，压到与细条相近的观感。 */
const FILL_ALPHA = 0.58;

/** 剩余率分档 → 色（填充、百分比与紧凑胶囊同色）。 */
export function toneColor(tone: ReturnType<typeof remainingTone>): string {
  switch (tone) {
    case "ok":
      return paletteToken("ok");
    case "warn":
      return paletteToken("warn");
    case "amber":
      return paletteToken("amber");
    case "danger":
      return paletteToken("danger");
  }
}

/** 单个额度窗口的读数；`window` 是访问器，换窗口时原位更新。 */
export function WindowMeter(props: { window: () => UsageWindow }): JSX.Element {
  const key = () => props.window().key;
  const pct = computed(() => clampPercent(props.window().remainingPercent));
  const color = () => toneColor(remainingTone(pct()));
  const fill = () => withAlpha(color(), FILL_ALPHA);
  const chip = () => windowChip(props.window());
  // 倒计时是墙钟的函数：订阅分钟沿，数值用当前时间现算（见 minuteClock.ts）。
  // 重置类窗口读倒计时；到期类窗口（expiring，如 Kiro 奖励额度）读上游给的到期日，
  // 过了到期时刻读「已过期」。两种都在 windowPace.ts 的 plateText 里定。
  const countdown = computed(() => {
    void minuteNow();
    return plateText(props.window(), nowSecs());
  });
  // 匀速线的位置只由时间决定：剩余时间 ÷ 窗口时长。
  const time = computed(() => {
    void minuteNow();
    return timeLinePercent(props.window(), nowSecs());
  });
  effect(() => acquireMinuteClock());

  return (
    <View style={{ display: "flex", flexDirection: "column", gap: 5, width: "100%", minWidth: 0 }}>
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 4,
          width: "100%",
        }}
      >
        <View
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 4,
            flex: 1,
            minWidth: 0,
            overflow: "hidden",
          }}
        >
          <Text
            testID={`acct-win-label-${key()}`}
            style={{
              flexShrink: 1,
              minWidth: 0,
              fontSize: 10,
              fontWeight: "600",
              color: paletteToken("fg_muted"),
              numberOfLines: 1,
              textOverflow: "ellipsis",
            }}
          >
            {windowLabel(props.window())}
          </Text>
          <If when={chip() !== null}>
            <Text
              style={{
                fontSize: 10,
                fontWeight: "500",
                fontVariant: "tabular-nums",
                color: paletteToken("fg_faint"),
                flexShrink: 0,
              }}
            >
              {chip() ?? ""}
            </Text>
          </If>
        </View>
        <Text
          testID={`acct-pct-${key()}`}
          style={{
            flexShrink: 0,
            textAlign: "right",
            fontSize: 10,
            fontWeight: "700",
            fontVariant: "tabular-nums",
            color: color(),
          }}
        >
          {percentText(props.window().remainingPercent)}
        </Text>
      </View>

      {/* 层级自下而上：条（一整条，不被切）→ 匀速线（叠在条上）→ 倒计时牌（盖在线上）。 */}
      <Meter value={pct} color={fill} testID={`acct-meter-${key()}`}>
        <MeterLine at={time} testID={`acct-pace-${key()}`} />
        <If when={countdown() !== null}>
          <MeterBadge testID={`acct-plate-${key()}`}>
            {/* 图标跟窗口的性质走：重置是回环，到期是时钟；不随状态换样子。 */}
            <Icon
              name={isExpiring(props.window()) ? "clock" : "rotateCcw"}
              size={11}
              color={paletteToken("fg_muted")}
              testID={`acct-plate-${isExpiring(props.window()) ? "clock" : "reset"}-${key()}`}
            />
            {/* testID 沿用旧名 countdown：到期类窗口在这里读的是到期日。 */}
            <Text
              testID={`acct-countdown-${key()}`}
              style={{
                fontSize: 10,
                fontWeight: "500",
                fontVariant: "tabular-nums",
                color: paletteToken("fg_muted"),
              }}
            >
              {countdown()}
            </Text>
          </MeterBadge>
        </If>
      </Meter>
    </View>
  );
}
