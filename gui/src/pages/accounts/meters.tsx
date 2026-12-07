// 额度区 —— 卡片中段的 well 软底内框：窗口读数单列竖排（WindowMeter，见 usageMeter.tsx），
// 底部依次是 Credits 行与重置卡行。数据行不挂 Tooltip（气泡会盖住上面的读数），
// 只有「N 张」那颗胶囊挂过期时刻提示（每张卡一行，见 resetCardTip.ts）。

import { Text, View, computed, type Accessor, type JSX } from "nsh";
import { Icon } from "../../chrome/icons";
import { glassSurface } from "../../chrome/liquidGlass";
import { TipLines } from "../../chrome/tooltip";
import { paletteToken } from "../../services/themeMode";
import { t, tf } from "../../services/translation";
import { formatCreditValue, hasQuota, resetCardCount, windowOrder } from "./logic";
import { useResetCardTip } from "./resetCardTip";
import { WindowMeter } from "./usageMeter";
import type { Credits, UsageSnapshot } from "./types";

/** 额度区主体（soft well 内框）：窗口读数 + credits 行；无数据时居中提示。 */
export function QuotaArea(props: {
  usage: UsageSnapshot | null | undefined;
  testID?: string;
}): JSX.Element {
  const available = computed(() => hasQuota(props.usage));
  const windows = computed(() => (available() ? windowOrder(props.usage?.windows ?? []) : []));
  const credits = () => props.usage?.credits ?? null;
  const resetCards = () => resetCardCount(props.usage);
  const resetTip = useResetCardTip(() => props.usage);
  const errorText = () => (props.usage?.error ?? "").trim().replace(/\s+/g, " ");

  return (
    <View
      testID={props.testID}
      style={{
        display: "flex",
        flexDirection: "column",
        flexGrow: 1,
        justifyContent: available() ? "flex-start" : "center",
        gap: 8,
        width: "100%",
        padding: 10,
        borderRadius: 10,
        borderWidth: 1,
        ...glassSurface("well"),
        overflow: "hidden",
      }}
    >
      <If
        when={available()}
        else={
          <Text
            testID="acct-quota-empty"
            style={{
              fontSize: errorText().length > 0 ? 10 : 11,
              color: errorText().length > 0 ? paletteToken("danger_fg") : paletteToken("fg_muted"),
              textAlign: "center",
              lineHeight: errorText().length > 0 ? 16 : undefined,
              paddingHorizontal: errorText().length > 0 ? 6 : 0,
              paddingVertical: errorText().length > 0 ? 8 : 14,
            }}
          >
            {errorText().length > 0 ? errorText() : t("accountsPage.noQuota")}
          </Text>
        }
      >
        <>
          <Each of={windows()} key="index">
            {(win) => <WindowMeter window={win} />}
          </Each>
          <If when={credits() !== null}>
            <CreditsRow
              credits={() => credits()!}
              hasWindows={() => windows().length > 0}
            />
          </If>
          <If when={resetCards() !== null}>
            <ResetCardsRow
              count={() => resetCards()!}
              tip={resetTip}
              hasAbove={() => windows().length > 0 || credits() !== null}
            />
          </If>
        </>
      </If>
    </View>
  );
}

/** credits：不是窗口，置于内框底部。 */
function CreditsRow(props: { credits: () => Credits; hasWindows: () => boolean }): JSX.Element {
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 8,
        width: "100%",
        paddingTop: props.hasWindows() ? 6 : 0,
        borderTopWidth: props.hasWindows() ? 1 : 0,
        borderTopColor: paletteToken("border_soft"),
      }}
    >
      <Text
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
        {props.credits().label.trim().toLowerCase() === "credits"
          ? `${t("accountsPage.availableCredits")}:`
          : `${props.credits().label}:`}
      </Text>
      <Text
        testID="acct-credits"
        style={{
          flexShrink: 0,
          fontSize: 10,
          fontWeight: "700",
          fontVariant: "tabular-nums",
          color: paletteToken("fg"),
        }}
      >
        {formatCreditValue(props.credits(), t("accountsPage.unlimited"))}
      </Text>
    </View>
  );
}

/** 重置卡数量：置于内框底部（credits 之下），非进度条窗口；过期时刻按类分行挂在「N 张」胶囊上。 */
function ResetCardsRow(props: {
  count: () => number;
  tip: Accessor<string[] | null>;
  hasAbove: () => boolean;
}): JSX.Element {
  const positive = () => props.count() > 0;
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 8,
        width: "100%",
        paddingTop: props.hasAbove() ? 6 : 0,
        borderTopWidth: props.hasAbove() ? 1 : 0,
        borderTopColor: paletteToken("border_soft"),
      }}
    >
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 4,
          flexShrink: 1,
          minWidth: 0,
        }}
      >
        <Icon name="rotateCcw" size={11} color={paletteToken("fg_muted")} />
        <Text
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
          {`${t("accountsPage.resetCards")}:`}
        </Text>
      </View>
      <View
        testID="acct-reset-cards"
        tooltip={props.tip() === null ? undefined : <TipLines lines={props.tip()!} />}
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          paddingHorizontal: 7,
          height: 18,
          borderRadius: 999,
          borderWidth: 1,
          borderColor: positive() ? paletteToken("ok_border") : paletteToken("border"),
          backgroundColor: positive() ? paletteToken("ok_bg") : paletteToken("card"),
          flexShrink: 0,
        }}
      >
        <Text
          style={{
            fontSize: 10,
            fontWeight: "700",
            fontVariant: "tabular-nums",
            color: positive() ? paletteToken("ok") : paletteToken("fg_muted"),
          }}
        >
          {tf("accountsPage.resetCardsCount", { count: props.count() })}
        </Text>
      </View>
    </View>
  );
}
