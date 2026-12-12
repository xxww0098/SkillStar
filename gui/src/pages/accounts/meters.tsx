// 工作台网格名片卡的额度内框（QuotaArea）：
// - 整个配额区包裹在同一枚高通透深色毛玻璃圆角矩形（quotaWellSurface）内，同行卡片上下左右对齐；
// - 内部窗口进度行直接复用与托盘弹窗、列表视图统一的 WindowMeter（usageMeter.tsx），保证所有
//   表面的进度条、高对比度倒计时胶囊、状态色点与百分比完全一致且 100% 等宽；
// - 可用积分与重置卡收于内部矩形底部分隔行（同时存在时同排左右并置，保持横向名片紧凑比例）；
// - 上游记的是钱包与花费的账号（DeepSeek）没有窗口：头一行的钱包余额用纯积分卡的大字，其余
//   读数（累计消费、近 30 天花费与请求数）是它下面的分隔小字行，没有百分比；
// - 无数据、纯积分或读取异常时在内部矩形内垂直居中。

import { Text, View, computed, openUrl, type Accessor, type JSX } from "nsh";
import { Icon } from "../../chrome/icons";
import { pressScaleStyle } from "../../chrome/motion";
import { t } from "../../services/translation";
import {
  QuotaFrostedBackdrop,
  quotaWellDividerColor,
  quotaWellSurface,
  usageCardToken,
} from "./brandBackdrop";
import {
  formatCreditValue,
  hasQuota,
  resetCardCount,
  windowOrder,
} from "./logic";
import { readingLabel, readingRows, readingValue } from "./money";
import { ResetCardCount } from "./resetCard";
import { useResetCardTip } from "./resetCardTip";
import { WindowMeter } from "./usageMeter";
import type { Credits, MoneyReading, UsageAction, UsageSnapshot } from "./types";

const NO_READINGS: readonly MoneyReading[] = [];

export function QuotaArea(props: {
  agentId?: string;
  frostedOffsetTop?: number;
  usage: UsageSnapshot | null | undefined;
  testID?: string;
  /** 花掉一张重置卡；给了，「N 张」那枚才是入口（这家不能花卡的卡片不给）。 */
  onUseResetCard?: () => void;
  /** 这张卡正被别的单动作占着，或额度正在刷新：入口留着，但按不动。 */
  busy?: () => boolean;
}): JSX.Element {
  const available = computed(() => hasQuota(props.usage));
  const windows = computed(() => (available() ? windowOrder(props.usage?.windows ?? []) : []));
  const credits = () => props.usage?.credits ?? null;
  const readings = computed(() => (available() ? readingRows(props.usage) : NO_READINGS));
  const resetCards = () => resetCardCount(props.usage);
  const resetTip = useResetCardTip(() => props.usage);
  const errorText = () => (props.usage?.error ?? "").trim().replace(/\s+/g, " ");
  const action = () => props.usage?.action ?? null;
  const hasFooterRows = () =>
    credits() !== null || readings().length > 0 || resetCards() !== null;

  return (
    <View
      testID={props.testID}
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "column",
        flexGrow: 1,
        minHeight: 74,
        justifyContent: available() && windows().length > 0 ? "flex-start" : "center",
        gap: 5,
        width: "100%",
        minWidth: 0,
        paddingVertical: 7,
        paddingHorizontal: 9,
        borderRadius: 9,
        borderWidth: 1,
        ...quotaWellSurface(),
        overflow: "hidden",
      }}
    >
      <If when={props.agentId !== undefined}>
        <QuotaFrostedBackdrop
          agentId={props.agentId}
          density="card"
          offsetTop={props.frostedOffsetTop ?? 34}
          insetRight={12}
        />
      </If>
      <If
        when={available()}
        else={
          <>
            <Text
              testID="acct-quota-empty"
              style={{
                fontSize: errorText().length > 0 ? 10 : 11,
                color:
                  errorText().length > 0
                    ? usageCardToken("danger_fg")
                    : usageCardToken("fg_muted"),
                textAlign: "center",
                lineHeight: errorText().length > 0 ? 15 : undefined,
                paddingHorizontal: errorText().length > 0 ? 4 : 0,
                paddingVertical: errorText().length > 0 ? 4 : 8,
              }}
            >
              {errorText().length > 0 ? errorText() : t("accountsPage.noQuota")}
            </Text>
            <If when={action() !== null}>
              <QuotaAction
                testID={props.testID === undefined ? "acct-quota-action" : `${props.testID}-action`}
                action={() => action()!}
              />
            </If>
          </>
        }
      >
        <>
          <If when={windows().length > 0}>
            <View
              style={{
                display: "flex",
                flexDirection: "column",
                gap: 5,
                width: "100%",
                minWidth: 0,
              }}
            >
              <Each of={windows()} key="index">
                {(win) => <WindowMeter window={win} onDark />}
              </Each>
            </View>
          </If>

          <If when={hasFooterRows()}>
            <If
              when={
                windows().length > 0 &&
                credits() !== null &&
                resetCards() !== null &&
                readings().length === 0
              }
              else={
                <View
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: 5,
                    width: "100%",
                    minWidth: 0,
                    marginTop: windows().length > 0 ? "auto" : undefined,
                  }}
                >
                  <If when={credits() !== null}>
                    <CreditsInlineRow
                      credits={() => credits()!}
                      divided={windows().length > 0}
                      prominent={windows().length === 0}
                    />
                  </If>
                  <Each of={readings()} key="index">
                    {(reading, row) => (
                      <ReadingInlineRow
                        reading={reading}
                        row={row}
                        divided={() =>
                          windows().length > 0 || credits() !== null || row() > 0
                        }
                        prominent={() =>
                          row() === 0 && windows().length === 0 && credits() === null
                        }
                      />
                    )}
                  </Each>
                  <If when={resetCards() !== null}>
                    <ResetCardsInlineRow
                      count={() => resetCards()!}
                      tip={resetTip}
                      divided={windows().length > 0 || credits() !== null || readings().length > 0}
                      onUse={props.onUseResetCard}
                      busy={props.busy}
                    />
                  </If>
                </View>
              }
            >
              <CombinedFooterInlineRow
                credits={() => credits()!}
                count={() => resetCards()!}
                tip={resetTip}
                onUse={props.onUseResetCard}
                busy={props.busy}
              />
            </If>
          </If>
        </>
      </If>
    </View>
  );
}

function creditsLabelText(credits: Credits): string {
  return credits.label.trim().toLowerCase() === "credits"
    ? `${t("accountsPage.availableCredits")}:`
    : `${credits.label}:`;
}

/** 同时具备窗口、积分与重置卡时合并为单行名片底栏，左积分右重置卡，节省一整行高度。 */
function CombinedFooterInlineRow(props: {
  credits: () => Credits;
  count: () => number;
  tip: Accessor<string[] | null>;
  onUse?: () => void;
  busy?: () => boolean;
}): JSX.Element {
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 8,
        width: "100%",
        marginTop: "auto",
        paddingTop: 5,
        borderTopWidth: 1,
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
          {creditsLabelText(props.credits())}
        </Text>
        <Text
          testID="acct-credits"
          style={{
            flexShrink: 0,
            fontSize: 10,
            fontWeight: "700",
            fontVariant: "tabular-nums",
            color: usageCardToken("fg"),
          }}
        >
          {formatCreditValue(props.credits(), t("accountsPage.unlimited"))}
        </Text>
      </View>

      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 4,
          flexShrink: 0,
        }}
      >
        <Icon name="rotateCcw" size={10} color={usageCardToken("fg_muted")} />
        <Text
          style={{
            fontSize: 10,
            fontWeight: "500",
            color: usageCardToken("fg_muted"),
          }}
        >
          {`${t("accountsPage.resetCards")}:`}
        </Text>
        <ResetCardCount
          look="pill"
          testID="acct-reset-cards"
          count={props.count}
          tip={props.tip}
          onUse={props.onUse}
          busy={props.busy}
          onDark
        />
      </View>
    </View>
  );
}

/** 内部矩形内的可用积分行（无窗口纯积分卡时以更大号字重展示，同时保留明确积分标签）。 */
function CreditsInlineRow(props: {
  credits: () => Credits;
  divided: boolean;
  prominent: boolean;
}): JSX.Element {
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 8,
        width: "100%",
        paddingTop: props.divided ? 5 : 0,
        paddingVertical: props.prominent ? 2 : undefined,
        borderTopWidth: props.divided ? 1 : 0,
        borderTopColor: quotaWellDividerColor(),
      }}
    >
      <Text
        style={{
          flexShrink: 1,
          minWidth: 0,
          numberOfLines: 1,
          textOverflow: "ellipsis",
          fontSize: props.prominent ? 11 : 10,
          fontWeight: props.prominent ? "600" : "500",
          color: usageCardToken("fg_muted"),
        }}
      >
        {creditsLabelText(props.credits())}
      </Text>
      <Text
        testID="acct-credits"
        style={{
          flexShrink: 0,
          fontSize: props.prominent ? 14 : 10,
          fontWeight: "700",
          fontVariant: "tabular-nums",
          color: usageCardToken("fg"),
        }}
      >
        {formatCreditValue(props.credits(), t("accountsPage.unlimited"))}
      </Text>
    </View>
  );
}

/**
 * 内部矩形里的一行金额读数（钱包余额、累计消费、近 30 天花费与请求数）：上面垫着窗口、
 * 积分或另一行读数时是分隔行；整个内框只有读数时，头一行用纯积分卡的大字。
 */
function ReadingInlineRow(props: {
  reading: () => MoneyReading;
  row: () => number;
  divided: () => boolean;
  prominent: () => boolean;
}): JSX.Element {
  const testID = () => `acct-reading-${props.row()}`;
  return (
    <View
      testID={testID()}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 8,
        width: "100%",
        paddingTop: props.divided() ? 5 : 0,
        paddingVertical: props.prominent() ? 2 : undefined,
        borderTopWidth: props.divided() ? 1 : 0,
        borderTopColor: quotaWellDividerColor(),
      }}
    >
      <Text
        style={{
          flexShrink: 1,
          minWidth: 0,
          numberOfLines: 1,
          textOverflow: "ellipsis",
          fontSize: props.prominent() ? 11 : 10,
          fontWeight: props.prominent() ? "600" : "500",
          color: usageCardToken("fg_muted"),
        }}
      >
        {`${readingLabel(props.reading())}:`}
      </Text>
      <Text
        testID={`${testID()}-value`}
        style={{
          flexShrink: 0,
          fontSize: props.prominent() ? 14 : 10,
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

/** 内部矩形底部的重置卡行（保留完整悬停提示与点击确认契约）。 */
function ResetCardsInlineRow(props: {
  count: () => number;
  tip: Accessor<string[] | null>;
  divided: boolean;
  onUse?: () => void;
  busy?: () => boolean;
}): JSX.Element {
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 8,
        width: "100%",
        paddingTop: props.divided ? 5 : 0,
        borderTopWidth: props.divided ? 1 : 0,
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
          {`${t("accountsPage.resetCards")}:`}
        </Text>
      </View>
      <ResetCardCount
        look="pill"
        testID="acct-reset-cards"
        count={props.count}
        tip={props.tip}
        onUse={props.onUse}
        busy={props.busy}
        onDark
      />
    </View>
  );
}

/**
 * 这次失败的处理入口（如 Antigravity 的「Verify your account」）：字与链接都是上游给的，
 * 点了在浏览器打开。
 */
function QuotaAction(props: { testID: string; action: () => UsageAction }): JSX.Element {
  return (
    <View
      testID={props.testID}
      role="button"
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        gap: 4,
        alignSelf: "center",
        height: 22,
        paddingHorizontal: 9,
        borderRadius: 6,
        borderWidth: 1,
        borderColor: usageCardToken("accent_soft_edge"),
        backgroundColor: usageCardToken("accent_soft"),
        cursor: "pointer",
        flexShrink: 0,
      }}
      hoverStyle={{ backgroundColor: usageCardToken("accent") }}
      activeStyle={{ backgroundColor: usageCardToken("accent"), ...pressScaleStyle(0.97) }}
      focusVisibleStyle={{
        outlineWidth: 2,
        outlineColor: usageCardToken("accent"),
        outlineOffset: 1,
      }}
      onPress={() => void openUrl(props.action().url)}
    >
      <Icon name="externalLink" size={11} color={usageCardToken("accent_fg")} />
      <Text
        style={{
          fontSize: 10,
          fontWeight: "600",
          color: usageCardToken("accent_fg"),
          numberOfLines: 1,
        }}
      >
        {props.action().label}
      </Text>
    </View>
  );
}
