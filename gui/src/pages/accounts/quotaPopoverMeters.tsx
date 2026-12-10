// 全局账号额度下拉窗子部件：well 内单列窗口读数（与卡片同一枚 WindowMeter）与点数行。
// 重置卡那一行的读数与卡片共用一枚（resetCard.tsx）：这家能花卡时它是花卡的入口，点了由
// 外层把主窗拉到前面、在主窗的共享确认卡里问（确认卡只画在主窗）。

import { Text, View, computed, type Accessor, type JSX } from "nsh";
import { Icon } from "../../chrome/icons";
import { glassSurface } from "../../chrome/liquidGlass";
import { TipLines } from "../../chrome/tooltip";
import { paletteToken } from "../../services/themeMode";
import { t } from "../../services/translation";
import { formatCreditValue, hasQuota, resetCardCount, windowOrder } from "./logic";
import { ResetCardCount } from "./resetCard";
import { useResetCardTip } from "./resetCardTip";
import { WindowMeter } from "./usageMeter";
import type { AccountView, Credits } from "./types";

export function CompactQuotaWell(props: {
  account: AccountView;
  /** 花掉一张重置卡；给了，「N 张」才是入口（这家不能花卡的、或截长图里不给）。 */
  onUseResetCard?: () => void;
  /** 这张卡正被别的单动作占着，或额度正在刷新：入口留着，但按不动。 */
  busy?: boolean;
}): JSX.Element {
  const usage = computed(() => props.account.usage);
  const available = computed(() => hasQuota(usage()));
  const noQuotaError = computed(() => (usage()?.error ?? "").trim());
  const windows = computed(() => (available() ? windowOrder(usage()?.windows ?? []) : []));
  let lastCredits: Credits | null = null;
  const credits = computed(() => {
    const next = available() ? (usage()?.credits ?? null) : null;
    if (next !== null) lastCredits = next;
    return next;
  });
  const creditsOrLast = computed(() => credits() ?? lastCredits);
  const hasWindows = computed(() => windows().length > 0);
  let lastResetCards: number | null = null;
  const resetCards = computed(() => {
    const next = available() ? resetCardCount(usage()) : null;
    if (next !== null) lastResetCards = next;
    return next;
  });
  const resetCardsOrLast = computed(() => resetCards() ?? lastResetCards);
  // 提示跟数量同一口径：额度暂时读不到时，那一行留着上一次的数，提示也留着。
  const resetTip = useResetCardTip(() => (available() ? usage() : null));
  let lastResetTip: string[] | null = null;
  const resetTipOrLast = computed(() => {
    const next = resetTip();
    if (next !== null) lastResetTip = next;
    return next ?? lastResetTip;
  });
  const hasAboveResetCards = computed(() => windows().length > 0 || credits() !== null);

  return (
    <View
      testID={`quota-well-${props.account.id}`}
      style={{
        display: "flex",
        flexDirection: "column",
        gap: 6,
        width: "100%",
        paddingVertical: 8,
        paddingHorizontal: 9,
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
            style={{
              fontSize: 10,
              color:
                noQuotaError().length > 0 ? paletteToken("danger_fg") : paletteToken("fg_faint"),
              textAlign: "center",
              paddingVertical: 2,
              numberOfLines: 2,
              textOverflow: "ellipsis",
            }}
          >
            {noQuotaError().length > 0 ? noQuotaError() : t("accountsPage.noQuota")}
          </Text>
        }
      >
        <Each of={windows()} key="index">
          {(win) => <WindowMeter window={win} />}
        </Each>
        <If when={credits() !== null}>
          <CompactCreditsLine
            credits={creditsOrLast()!}
            hasWindows={hasWindows()}
          />
        </If>
        <If when={resetCards() !== null}>
          <CompactResetCardsLine
            count={resetCardsOrLast()!}
            tip={resetTipOrLast}
            hasAbove={hasAboveResetCards()}
            onUse={props.onUseResetCard}
            busy={props.busy}
          />
        </If>
      </If>
    </View>
  );
}

function CompactCreditsLine(props: {
  credits: Credits;
  hasWindows: boolean;
}): JSX.Element {
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 6,
        width: "100%",
        paddingTop: props.hasWindows ? 5 : 0,
        borderTopWidth: props.hasWindows ? 1 : 0,
        borderTopColor: paletteToken("border_soft"),
      }}
    >
      <Text
        style={{
          flexShrink: 1,
          minWidth: 0,
          numberOfLines: 1,
          textOverflow: "ellipsis",
          fontSize: 10,
          fontWeight: "600",
          color: paletteToken("fg_muted"),
        }}
      >
        {props.credits.label.trim().toLowerCase() === "credits"
          ? t("accountsPage.availableCredits")
          : props.credits.label}
      </Text>
      <Text
        style={{
          flexShrink: 0,
          fontSize: 10,
          fontWeight: "700",
          fontVariant: "tabular-nums",
          color: paletteToken("fg"),
        }}
      >
        {formatCreditValue(props.credits, t("accountsPage.unlimited"))}
      </Text>
    </View>
  );
}

/** 重置卡那一行：行首名字、行尾读数；过期时刻的提示挂在整行上（读数自己不挂，免得两处冒）。 */
function CompactResetCardsLine(props: {
  count: number;
  tip: Accessor<string[] | null>;
  hasAbove: boolean;
  onUse?: () => void;
  busy?: boolean;
}): JSX.Element {
  return (
    <View
      testID="quota-reset-cards"
      tooltip={props.tip() === null ? undefined : <TipLines lines={props.tip()!} />}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 6,
        width: "100%",
        paddingTop: props.hasAbove ? 5 : 0,
        borderTopWidth: props.hasAbove ? 1 : 0,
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
        <Icon name="rotateCcw" size={10} color={paletteToken("fg_muted")} />
        <Text
          style={{
            flexShrink: 1,
            minWidth: 0,
            numberOfLines: 1,
            textOverflow: "ellipsis",
            fontSize: 10,
            fontWeight: "600",
            color: paletteToken("fg_muted"),
          }}
        >
          {t("accountsPage.resetCards")}
        </Text>
      </View>
      <ResetCardCount
        look="text"
        testID="quota-reset-cards-count"
        count={() => props.count}
        onUse={props.onUse}
        busy={() => props.busy === true}
      />
    </View>
  );
}
