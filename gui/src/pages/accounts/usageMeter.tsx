// 统一额度窗口读数（WindowMeter）：工作台网格卡片、工作台列表视图与状态栏/托盘额度弹窗共用同一枚组件。
// 结构：
// - 顶行左侧：6×6 分档状态圆点 + 窗口名称 + 可选高对比度「已用/总量」胶囊（一行挤不下时胶囊先让位、
//   尾部省略，窗口名称不带胶囊时才省略）；
// - 顶行右侧：高对比度「重置倒计时 / 到期日」深色胶囊 + 粗体等宽剩余百分比（与所属窗口名同排一一绑定，无歧义）；
// - 底轨：100% 等宽的 6pt 圆角细进度条 + 上下各探出 2pt 的匀速时间锚点竖线（倒计时置于顶行，不遮挡进度轨或时间线）。
// 组件体内不预读响应式 props/signal。

import { Text, View, computed, effect, type JSX } from "nsh";
import { Icon } from "../../chrome/icons";
import { paletteToken } from "../../services/themeMode";
import { quotaWellDividerColor, usageCardToken } from "./brandBackdrop";
import {
  clampPercent,
  nowSecs,
  percentText,
  remainingTone,
  windowChip,
  windowLabel,
  withAlpha,
} from "./logic";
import { acquireMinuteClock, minuteNow } from "./minuteClock";
import { isExpiring, plateText, timeLinePercent } from "./windowPace";
import type { UsageWindow } from "./types";

const TRACK_H = 6;
const PACE_LINE_W = 2;
const PACE_LINE_OVERSHOOT = 2;
/** 「已用/总量」胶囊被挤时最窄到多少：还放得下几个数字加省略号，不缩成一枚空胶囊。 */
const CHIP_MIN_W = 44;

/** 剩余率分档 → 色（填充、状态点、百分比与紧凑胶囊同色）。 */
export function toneColor(tone: ReturnType<typeof remainingTone>, onDark?: boolean): string {
  const pick = (key: "ok" | "warn" | "amber" | "danger") =>
    onDark ? usageCardToken(key) : paletteToken(key);
  switch (tone) {
    case "ok":
      return pick("ok");
    case "warn":
      return pick("warn");
    case "amber":
      return pick("amber");
    case "danger":
      return pick("danger");
  }
}

/** 单个额度窗口的统一读数；`window` 是访问器，换窗口时原位更新。 */
export function WindowMeter(props: {
  window: () => UsageWindow;
  /** 第 2+ 行顶部绘制细分隔线。 */
  divided?: () => boolean;
  /** 托盘弹窗与列表行启用紧凑字号与间距。 */
  compact?: boolean;
  /** 位于恒定深色额度卡内时启用深色高对比度配色。 */
  onDark?: boolean;
}): JSX.Element {
  const key = () => props.window().key;
  const pct = computed(() => clampPercent(props.window().remainingPercent));
  const color = () => toneColor(remainingTone(pct()), props.onDark);
  const fill = () => withAlpha(color(), props.onDark ? 0.90 : 0.82);
  const chip = () => windowChip(props.window());
  const divided = () => props.divided?.() === true;
  const countdown = computed(() => {
    void minuteNow();
    return plateText(props.window(), nowSecs());
  });
  const time = computed(() => {
    void minuteNow();
    return timeLinePercent(props.window(), nowSecs());
  });
  effect(() => acquireMinuteClock());

  return (
    <View
      style={{
        display: "flex",
        flexDirection: "column",
        gap: 3,
        width: "100%",
        minWidth: 0,
        paddingTop: divided() ? (props.compact ? 4 : 5) : 0,
        borderTopWidth: divided() ? 1 : 0,
        borderTopColor: props.onDark ? quotaWellDividerColor() : paletteToken("border_soft"),
      }}
    >
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: props.compact ? 4 : 5,
          width: "100%",
          minWidth: 0,
        }}
      >
        <View
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: props.compact ? 4 : 5,
            flex: 1,
            minWidth: 0,
            overflow: "hidden",
          }}
        >
          <View
            style={{
              width: 5,
              height: 5,
              borderRadius: 999,
              backgroundColor: color(),
              flexShrink: 0,
            }}
          />
          <Text
            testID={`acct-win-label-${key()}`}
            style={{
              // 带着胶囊时名字不让位：一行挤不下先截胶囊（它只是补充读数），名字是认窗口的。
              flexShrink: chip() !== null ? 0 : 1,
              minWidth: 0,
              fontSize: props.compact ? 10 : 11,
              fontWeight: "600",
              color: props.onDark ? usageCardToken("fg") : paletteToken("fg"),
              numberOfLines: 1,
              textOverflow: "ellipsis",
            }}
          >
            {windowLabel(props.window())}
          </Text>
          <If when={chip() !== null}>
            <View
              testID={`acct-chip-${key()}`}
              style={{
                display: "flex",
                flexDirection: "row",
                alignItems: "center",
                height: props.compact ? 15 : 16,
                paddingHorizontal: 5,
                borderRadius: 999,
                borderWidth: 1,
                backgroundColor: props.onDark ? "rgba(9, 11, 18, 0.80)" : paletteToken("well"),
                borderColor: props.onDark
                  ? "rgba(255, 255, 255, 0.16)"
                  : paletteToken("border_soft"),
                // 胶囊先让位，截到还认得出是个数为止；再挤才由外层裁掉。
                flexShrink: 1,
                minWidth: CHIP_MIN_W,
              }}
            >
              <Text
                style={{
                  flexShrink: 1,
                  minWidth: 0,
                  fontSize: 10,
                  fontWeight: "600",
                  fontVariant: "tabular-nums",
                  color: props.onDark ? "#e9eef7" : paletteToken("fg_muted"),
                  numberOfLines: 1,
                  textOverflow: "ellipsis",
                }}
              >
                {chip() ?? ""}
              </Text>
            </View>
          </If>
        </View>

        <View
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: props.compact ? 4 : 5,
            flexShrink: 0,
          }}
        >
          <If when={countdown() !== null}>
            <View
              testID={`acct-plate-${key()}`}
              style={{
                display: "flex",
                flexDirection: "row",
                alignItems: "center",
                gap: 3,
                height: props.compact ? 15 : 16,
                paddingHorizontal: props.compact ? 5 : 5.5,
                borderRadius: 999,
                borderWidth: 1,
                backgroundColor: props.onDark ? "rgba(9, 11, 18, 0.88)" : paletteToken("well"),
                borderColor: props.onDark
                  ? "rgba(255, 255, 255, 0.20)"
                  : paletteToken("border"),
              }}
            >
              <Icon
                name={isExpiring(props.window()) ? "clock" : "rotateCcw"}
                size={10}
                color={props.onDark ? "rgba(255, 255, 255, 0.84)" : paletteToken("fg_muted")}
                testID={`acct-plate-${isExpiring(props.window()) ? "clock" : "reset"}-${key()}`}
              />
              <Text
                testID={`acct-countdown-${key()}`}
                style={{
                  fontSize: 10,
                  fontWeight: "600",
                  fontVariant: "tabular-nums",
                  color: props.onDark ? "#f8fafc" : paletteToken("fg"),
                }}
              >
                {countdown()}
              </Text>
            </View>
          </If>

          <Text
            testID={`acct-pct-${key()}`}
            style={{
              flexShrink: 0,
              textAlign: "right",
              fontSize: props.compact ? 11 : 12,
              fontWeight: "700",
              fontVariant: "tabular-nums",
              color: color(),
            }}
          >
            {percentText(props.window().remainingPercent)}
          </Text>
        </View>
      </View>

      <View
        testID={`acct-meter-${key()}`}
        style={{
          position: "relative",
          width: "100%",
          height: TRACK_H,
        }}
      >
        <View
          style={{
            position: "absolute",
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
            borderRadius: 999,
            overflow: "hidden",
            backgroundColor: props.onDark
              ? "rgba(4, 6, 14, 0.68)"
              : paletteToken("border_soft"),
            backgroundImage: props.onDark
              ? `linear-gradient(90deg, ${withAlpha(color(), 0.22)}, ${withAlpha(color(), 0.10)})`
              : undefined,
            boxShadow: props.onDark
              ? [{ x: 0, y: 0, blur: 0, spread: 1, color: withAlpha(color(), 0.22), inset: true }]
              : undefined,
          }}
        >
          <View
            testID={`acct-meter-${key()}-fill`}
            style={{
              position: "absolute",
              left: 0,
              top: 0,
              bottom: 0,
              width: `${pct()}%`,
              borderRadius: 999,
              backgroundColor: fill(),
            }}
          />
        </View>
        <If when={time() !== null}>
          <View
            testID={`acct-pace-${key()}`}
            style={{
              position: "absolute",
              left: `${time() ?? 0}%`,
              width: PACE_LINE_W,
              top: -PACE_LINE_OVERSHOOT,
              bottom: -PACE_LINE_OVERSHOOT,
              borderRadius: 999,
              backgroundColor: props.onDark ? "#ffffff" : paletteToken("fg"),
              transform: `translateX(${-PACE_LINE_W / 2}px)`,
            }}
          />
        </If>
      </View>
    </View>
  );
}
