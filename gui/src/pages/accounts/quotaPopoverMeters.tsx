// 全局账号额度下拉窗子部件：well 内单列窗口读数（与工作台卡片共用同一枚 WindowMeter）、点数行、
// 金额读数行与重置卡行。
// 重置卡那一行的读数与工作台卡片共用同一枚胶囊（resetCard.tsx look="pill"）：这家能花卡时它是
// 花卡的入口，点了由外层把主窗拉到前面、在主窗的共享确认卡里问（确认卡只画在主窗）。

import { Text, View, computed, type Accessor, type JSX } from "nsh";
import { Icon } from "../../chrome/icons";
import { TipLines } from "../../chrome/tooltip";
import { t } from "../../services/translation";
import {
  QuotaFrostedBackdrop,
  quotaWellDividerColor,
  quotaWellSurface,
  usageCardToken,
} from "./brandBackdrop";
import { formatCreditValue, hasQuota, resetCardCount, windowOrder } from "./logic";
import { readingLabel, readingRows, readingValue } from "./money";
import { ResetCardCount } from "./resetCard";
import { useResetCardTip } from "./resetCardTip";
import { WindowMeter } from "./usageMeter";
import type { AccountView, Credits, MoneyReading } from "./types";

const NO_READINGS: readonly MoneyReading[] = [];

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
  // 金额读数（钱包与花费的账号，如 DeepSeek）：没有窗口，一行一行读钱。
  const readings = computed(() => (available() ? readingRows(usage()) : NO_READINGS));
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
  const hasAboveResetCards = computed(
    () => windows().length > 0 || credits() !== null || readings().length > 0,
  );

  return (
    <View
      testID={`quota-well-${props.account.id}`}
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "column",
        gap: 6,
        width: "100%",
        paddingVertical: 8,
        paddingHorizontal: 10,
        borderRadius: 10,
        borderWidth: 1,
        ...quotaWellSurface(),
        overflow: "hidden",
      }}
    >
      <QuotaFrostedBackdrop
        agentId={props.account.agent}
        density="popover"
        offsetTop={34}
        insetRight={11}
      />
      <If
        when={available()}
        else={
          <Text
            style={{
              fontSize: 10,
              color:
                noQuotaError().length > 0 ? usageCardToken("danger_fg") : usageCardToken("fg_faint"),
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
          {(win) => (
            <WindowMeter
              window={win}
              compact
              onDark
            />
          )}
        </Each>
        <If when={credits() !== null}>
          <CompactCreditsLine
            credits={creditsOrLast()!}
            hasWindows={hasWindows()}
          />
        </If>
        <Each of={readings()} key="index">
          {(reading, row) => (
            <CompactReadingLine
              reading={reading}
              row={row}
              hasAbove={() => windows().length > 0 || credits() !== null || row() > 0}
            />
          )}
        </Each>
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
        borderTopColor: quotaWellDividerColor(),
      }}
    >
      <Text
        style={{
          flexShrink: 1,
          minWidth: 0,
          numberOfLines: 1,
          textOverflow: "ellipsis",
          fontSize: 10,
          fontWeight: "500",
          color: usageCardToken("fg_muted"),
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
          color: usageCardToken("fg"),
        }}
      >
        {formatCreditValue(props.credits, t("accountsPage.unlimited"))}
      </Text>
    </View>
  );
}

/** 金额读数那一行（钱包余额、累计消费、近 30 天花费与请求数）：行首叫法、行尾读数，上面垫着别的行时是分隔行。 */
function CompactReadingLine(props: {
  reading: () => MoneyReading;
  row: () => number;
  hasAbove: () => boolean;
}): JSX.Element {
  return (
    <View
      testID={`quota-reading-${props.row()}`}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 6,
        width: "100%",
        paddingTop: props.hasAbove() ? 5 : 0,
        borderTopWidth: props.hasAbove() ? 1 : 0,
        borderTopColor: quotaWellDividerColor(),
      }}
    >
      <Text
        style={{
          flexShrink: 1,
          minWidth: 0,
          numberOfLines: 1,
          textOverflow: "ellipsis",
          fontSize: 10,
          fontWeight: "500",
          color: usageCardToken("fg_muted"),
        }}
      >
        {`${readingLabel(props.reading())}:`}
      </Text>
      <Text
        style={{
          flexShrink: 0,
          fontSize: 10,
          fontWeight: "700",
          fontVariant: "tabular-nums",
          color: usageCardToken("fg"),
        }}
      >
        {readingValue(props.reading())}
      </Text>
    </View>
  );
}

/** 重置卡那一行：行首名字、行尾高对比度胶囊读数（与工作台卡片统一）；过期时刻提示挂在整行上。 */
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
        borderTopColor: quotaWellDividerColor(),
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
        <Icon name="rotateCcw" size={10} color={usageCardToken("fg_muted")} />
        <Text
          style={{
            flexShrink: 1,
            minWidth: 0,
            numberOfLines: 1,
            textOverflow: "ellipsis",
            fontSize: 10,
            fontWeight: "500",
            color: usageCardToken("fg_muted"),
          }}
        >
          {t("accountsPage.resetCards")}
        </Text>
      </View>
      <ResetCardCount
        look="pill"
        testID="quota-reset-cards-count"
        count={() => props.count}
        onUse={props.onUse}
        busy={() => props.busy === true}
        onDark
      />
    </View>
  );
}
