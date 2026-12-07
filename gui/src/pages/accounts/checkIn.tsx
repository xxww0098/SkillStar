// 签到行：有签到的账号卡上多出的一行——状态点、一句读数，右边是「签到」与「自动签到」两枚胶囊。
// 读什么只看账号上的 checkIn 与自动开关（判读在 checkInFlow.ts）。答案的有效期落在整分上，
// 没人推动的话读数会停在上一帧，所以绑定共享分钟钟。颜色全走 paletteToken()，组件体内
// 不预读 props/signal。

import { Text, View, computed, effect, type Accessor, type JSX } from "nsh";
import { Icon } from "../../chrome/icons";
import { pressScaleStyle } from "../../chrome/motion";
import { glassSurface } from "../../chrome/liquidGlass";
import { Tip } from "../../chrome/tooltip";
import { paletteToken } from "../../services/themeMode";
import { t } from "../../services/translation";
import { checkInFace, checkInLine, type CheckInFace } from "./checkInFlow";
import { nowSecs } from "./logic";
import { acquireMinuteClock, minuteNow } from "./minuteClock";
import type { AccountView } from "./types";

function textColor(kind: CheckInFace["kind"]): string {
  switch (kind) {
    case "failed":
      return paletteToken("danger_fg");
    case "none":
      return paletteToken("fg_faint");
    case "pending":
      return paletteToken("fg_muted");
    default:
      return paletteToken("fg");
  }
}

/** 网格卡片、紧凑卡与列表行共用的一行；紧凑形态字号与胶囊各矮一档。 */
export function CheckInRow(props: {
  account: Accessor<AccountView>;
  /** 这张卡正被别的单动作占着，或额度正在刷新：两枚胶囊都不响应。 */
  busy: boolean;
  compact?: boolean;
  onCheckIn: () => void;
  onToggleAuto: (enabled: boolean) => void;
}): JSX.Element {
  effect(() => acquireMinuteClock());
  const face = computed(() => {
    void minuteNow();
    return checkInFace(props.account().checkIn, nowSecs());
  });
  // 失败的原因可能很长：行里只写「签到失败」，原话收进提示。
  const failureMessage = computed(() => {
    const current = face();
    return current.kind === "failed" ? current.message : null;
  });
  const auto = () => props.account().autoCheckIn === true;

  return (
    <View
      testID={`acct-checkin-${props.account().id}`}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 6,
        minWidth: 0,
      }}
    >
      <If
        when={face().kind === "failed"}
        else={
          <View
            style={{
              width: 6,
              height: 6,
              borderRadius: 3,
              flexShrink: 0,
              backgroundColor:
                face().kind === "done"
                  ? paletteToken("ok")
                  : face().kind === "pending"
                    ? paletteToken("warn")
                    : paletteToken("fg_faint"),
            }}
          />
        }
      >
        <Icon name="x" size={11} color={paletteToken("danger")} />
      </If>
      <View
        tooltip={
          failureMessage() ? <Tip text={failureMessage()!} /> : undefined
        }
        style={{ flexShrink: 1, minWidth: 0 }}
      >
        <Text
          testID={`acct-checkin-text-${props.account().id}`}
          style={{
            numberOfLines: 1,
            textOverflow: "ellipsis",
            fontSize: props.compact ? 10 : 11,
            fontWeight: "500",
            color: textColor(face().kind),
          }}
        >
          {checkInLine(face())}
        </Text>
      </View>

      <View
        style={{
          marginLeft: "auto",
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 4,
          flexShrink: 0,
        }}
      >
        {/* 没签成的那张也留一枚：刚按过的这一下失败了，要能原地再试。 */}
        <If when={face().kind === "pending" || face().kind === "failed"}>
          <CheckInPill
            testID={`acct-checkin-press-${props.account().id}`}
            label={t("accountsPage.checkInAction")}
            height={props.compact ? 18 : 20}
            disabled={props.busy}
            onPress={props.onCheckIn}
          />
        </If>
        <CheckInPill
          testID={`acct-checkin-auto-${props.account().id}`}
          label={t("accountsPage.checkInAuto")}
          height={props.compact ? 18 : 20}
          on={auto()}
          disabled={props.busy}
          onPress={() => props.onToggleAuto(!auto())}
        />
      </View>
    </View>
  );
}

/** 一枚小胶囊：不给 `on` 是动作（主色实底），给了就是开关（开 = 绿）。 */
function CheckInPill(props: {
  testID: string;
  label: string;
  height: number;
  on?: boolean;
  disabled: boolean;
  onPress: () => void;
}): JSX.Element {
  const surface = () => {
    if (props.on === true) {
      return {
        backgroundColor: paletteToken("ok_bg"),
        borderColor: paletteToken("ok_border"),
        color: paletteToken("ok"),
      };
    }
    if (props.on === undefined) {
      return {
        backgroundColor: paletteToken("accent"),
        borderColor: paletteToken("accent"),
        color: paletteToken("on_accent"),
      };
    }
    return {
      ...glassSurface("well"),
      borderColor: paletteToken("border"),
      color: paletteToken("fg_muted"),
    };
  };
  const hover = () => {
    if (props.on === true) return { borderColor: paletteToken("ok") };
    if (props.on === undefined) return { backgroundColor: paletteToken("accent_hover") };
    return {
      backgroundColor: paletteToken("panel_hover"),
      borderColor: paletteToken("edge"),
    };
  };

  return (
    <View
      testID={props.testID}
      role="button"
      disabled={props.disabled}
      accessibilityLabel={props.label}
      accessibilityState={
        props.on === undefined
          ? { disabled: props.disabled }
          : { disabled: props.disabled, checked: props.on }
      }
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 3,
        height: props.height,
        paddingHorizontal: 8,
        borderRadius: 999,
        borderWidth: 1,
        ...surface(),
        opacity: props.disabled ? 0.48 : 1,
        cursor: props.disabled ? "default" : "pointer",
      }}
      hoverStyle={props.disabled ? undefined : hover()}
      activeStyle={props.disabled ? undefined : { ...hover(), ...pressScaleStyle(0.94) }}
      focusVisibleStyle={{
        outlineWidth: 2,
        outlineColor: paletteToken("accent"),
        outlineOffset: 1,
      }}
      onPress={props.disabled ? undefined : props.onPress}
    >
      <If when={props.on === true}>
        <Icon name="check" size={10} color={paletteToken("ok")} />
      </If>
      <Text style={{ fontSize: 10, fontWeight: "600", color: surface().color }}>
        {props.label}
      </Text>
    </View>
  );
}
