// 重置卡那一处读数「N 张」：网格卡片额度区右侧的胶囊、紧凑卡与列表行里的芯片、托盘额度窗里的那行字、
// 只有合计的那一行，共用这一枚（外形随 look 变，读数与过期时刻的提示是同一套）。
//
// 这家能花卡（账号的 supportsResetCard）而且手里有卡时，它同时是花卡的入口：点了先过共享确认卡
// （判读与实现在 resetCardFlow.ts），确认后才花。不能花时只是读数，悬停提示照旧。
// 颜色全走 paletteToken()，组件体内不预读 props/signal。

import { Text, View, type Accessor, type JSX, type Signal } from "nsh";
import { Icon } from "../../chrome/icons";
import { pressScaleStyle } from "../../chrome/motion";
import { TipLines } from "../../chrome/tooltip";
import { paletteToken } from "../../services/themeMode";
import { t, tf } from "../../services/translation";
import { usageCardToken, type UsageCardToken } from "./brandBackdrop";
import type { UsableResetCard } from "./resetCardFlow";

export function ResetCardCount(props: {
  testID: string;
  count: Accessor<number>;
  /** 每张卡一行到期时刻的提示；托盘额度窗把提示挂在整行上，这里就不给。 */
  tip?: Accessor<string[] | null>;
  /**
   * 外形：`pill` 只写张数的小胶囊（网格卡片）；`chip` 带图标与「重置卡」的芯片（紧凑卡、列表行）；
   * `text` 一行字（托盘额度窗，名字在行首）；`inline` 灰字「重置卡 N 张」，接在点数后面
   * （只有点数与重置卡的那一行）。
   */
  look: "pill" | "chip" | "text" | "inline";
  /** 花卡的入口；这家不能花卡时是 undefined，这一枚只是读数。 */
  onUse?: () => void;
  /** 这张卡正被别的单动作占着，或额度正在刷新：入口留着，但按不动。 */
  busy?: () => boolean;
  /** 位于恒定深色额度卡内时启用深色语义色。 */
  onDark?: boolean;
}): JSX.Element {
  const tok = (key: UsageCardToken) => (props.onDark ? usageCardToken(key) : paletteToken(key));
  const positive = () => props.count() > 0;
  // 能花、而且手里有卡，这一枚才是按钮。张数是 0 时点了也没得花，不留一颗点不动的按钮。
  const pressable = () => props.onUse !== undefined && positive();
  const busy = () => props.busy?.() === true;
  const enabled = () => pressable() && !busy();
  const tone = () => (positive() ? tok("ok") : tok("fg_muted"));
  const count = () => tf("accountsPage.resetCardsCount", { count: props.count() });
  // 读数自己就是按钮的全部文字，标签要把动作和张数一起说给辅助技术听。
  const label = () => `${t("accountsPage.resetCardUse")}: ${count()}`;
  // 只有按得动的那一枚会在忙时暗下去；只读的读数照常亮着，不然每次刷新都闪一下。
  const dimmed = () => pressable() && busy();
  const tip = () => {
    const lines = props.tip?.();
    return lines === null || lines === undefined ? undefined : <TipLines lines={lines} />;
  };

  if (props.look === "text" || props.look === "inline") {
    // 只有合计那一行（点数与重置卡并成的一行）里字是灰的、与前一段连着写：读数与改动前一个样。
    const muted = props.look === "inline";
    return (
      <View
        testID={props.testID}
        role={pressable() ? "button" : undefined}
        disabled={pressable() ? busy() : undefined}
        accessibilityLabel={pressable() ? label() : undefined}
        accessibilityState={pressable() ? { disabled: busy() } : undefined}
        tooltip={tip()}
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          flexShrink: 0,
          // 按得动的留出一圈好点的命中范围；负的外边距抵掉它，字还落在原来的位置。
          paddingHorizontal: pressable() ? 6 : 0,
          paddingVertical: pressable() ? 2 : 0,
          marginHorizontal: pressable() ? -6 : 0,
          borderRadius: 6,
          cursor: enabled() ? "pointer" : undefined,
          opacity: dimmed() ? 0.48 : 1,
        }}
        hoverStyle={enabled() ? { backgroundColor: tok("ok_bg") } : undefined}
        activeStyle={enabled() ? pressScaleStyle(0.94) : undefined}
        focusVisibleStyle={
          pressable()
            ? {
                outlineWidth: 2,
                outlineColor: tok("accent"),
                outlineOffset: 1,
              }
            : undefined
        }
        onPress={enabled() ? props.onUse : undefined}
      >
        <If when={props.look === "inline"}>
          <Text style={{ fontSize: 10, color: tok("fg_muted") }}>
            {`${t("accountsPage.resetCards")} `}
          </Text>
        </If>
        <Text
          style={{
            flexShrink: 0,
            fontSize: 10,
            fontWeight: muted ? undefined : "700",
            fontVariant: "tabular-nums",
            color: muted ? tok("fg_muted") : tone(),
          }}
        >
          {count()}
        </Text>
      </View>
    );
  }

  return (
    <View
      testID={props.testID}
      role={pressable() ? "button" : undefined}
      disabled={pressable() ? busy() : undefined}
      accessibilityLabel={pressable() ? label() : undefined}
      accessibilityState={pressable() ? { disabled: busy() } : undefined}
      tooltip={tip()}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: props.look === "chip" ? 4 : 0,
        paddingHorizontal: props.look === "chip" ? 7 : 6,
        height: props.look === "chip" ? undefined : 16,
        paddingVertical: props.look === "chip" ? 3 : undefined,
        borderRadius: props.look === "chip" ? 6 : 999,
        borderWidth: 1,
        borderColor: positive() ? tok("ok_border") : props.look === "chip" ? tok("border_soft") : tok("border"),
        backgroundColor: positive() ? tok("ok_bg") : props.look === "chip" ? tok("well") : tok("card"),
        flexShrink: 0,
        cursor: enabled() ? "pointer" : undefined,
        opacity: dimmed() ? 0.48 : 1,
      }}
      hoverStyle={enabled() ? { borderColor: tok("ok") } : undefined}
      activeStyle={enabled() ? { borderColor: tok("ok"), ...pressScaleStyle(0.94) } : undefined}
      focusVisibleStyle={
        pressable()
          ? {
              outlineWidth: 2,
              outlineColor: tok("accent"),
              outlineOffset: 1,
            }
          : undefined
      }
      onPress={enabled() ? props.onUse : undefined}
    >
      <If when={props.look === "chip"}>
        <Icon name="rotateCcw" size={10} color={tone()} />
        <Text style={{ fontSize: 10, color: tone() }}>{t("accountsPage.resetCards")}</Text>
      </If>
      <Text
        style={{
          fontSize: 10,
          fontWeight: "700",
          fontVariant: "tabular-nums",
          color: tone(),
        }}
      >
        {count()}
      </Text>
    </View>
  );
}

/** 确认卡里选一种卡的那一行：每种一枚，选中的实底；点哪枚就把 `chosen` 换成哪一种。 */
export function ResetCardKindPicker(props: {
  cards: readonly UsableResetCard[];
  chosen: Signal<string>;
}): JSX.Element {
  return (
    <View
      testID="reset-card-picker"
      style={{ display: "flex", flexDirection: "row", flexWrap: "wrap", gap: 8 }}
    >
      <Each of={props.cards} key={(card) => card.key}>
        {(card) => <ResetCardKindOption card={card} chosen={props.chosen} />}
      </Each>
    </View>
  );
}

function ResetCardKindOption(props: {
  card: Accessor<UsableResetCard>;
  chosen: Signal<string>;
}): JSX.Element {
  const selected = () => props.chosen() === props.card().key;
  return (
    <View
      testID={`reset-card-option-${props.card().key === "" ? "any" : props.card().key}`}
      role="button"
      accessibilityLabel={props.card().label}
      accessibilityState={{ selected: selected() }}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 6,
        height: 28,
        paddingHorizontal: 12,
        borderRadius: 8,
        borderWidth: 1,
        borderColor: selected() ? paletteToken("accent") : paletteToken("border"),
        backgroundColor: selected() ? paletteToken("accent") : paletteToken("well"),
        cursor: "pointer",
      }}
      hoverStyle={{ backgroundColor: selected() ? paletteToken("accent_hover") : paletteToken("panel_hover") }}
      activeStyle={pressScaleStyle(0.97)}
      focusVisibleStyle={{
        outlineWidth: 2,
        outlineColor: paletteToken("accent"),
        outlineOffset: 1,
      }}
      onPress={() => props.chosen.set(props.card().key)}
    >
      <Text
        style={{
          fontSize: 11,
          fontWeight: "600",
          color: selected() ? paletteToken("on_accent") : paletteToken("fg"),
        }}
      >
        {props.card().label}
      </Text>
      <Text
        style={{
          fontSize: 11,
          fontVariant: "tabular-nums",
          color: selected() ? paletteToken("on_accent") : paletteToken("fg_muted"),
        }}
      >
        {`x${props.card().count}`}
      </Text>
    </View>
  );
}

/** 共享确认卡的 `fields`：两种卡都能花时，让人在里面选用哪一种。 */
export function resetCardKindPickerField(
  cards: readonly UsableResetCard[],
  chosen: Signal<string>,
): () => JSX.Element {
  return () => <ResetCardKindPicker cards={cards} chosen={chosen} />;
}
