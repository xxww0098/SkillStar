// 全局账号额度下拉窗子部件：单 Agent 独立固定尺寸在役品牌卡片、well 紧凑窗口槽、点数行、
// 失效重授权条、独立于主卡下方的备选切号抽屉、面板内提示条（分享长截图的结果）与切号后的
// 「重启客户端」条。独立成模块以保持各文件低于 800 行。

import { Text, View, computed, signal, type JSX } from "nsh";
import { AgentIcon } from "../../chrome/agentRail";
import { DragGrip } from "../../chrome/dragGrip";
import { IconSpin, RotatingChevron } from "../../chrome/feedback";
import { Icon } from "../../chrome/icons";
import { glassHover } from "../../chrome/liquidGlass";
import { Tip } from "../../chrome/tooltip";
import { paletteToken } from "../../services/themeMode";
import { t, tf } from "../../services/translation";
import { openAccountContextMenu } from "./accountContextMenu";
import {
  AgentBrandBackdrop,
  quotaAlternatesDrawerSurface,
  quotaWellSurface,
  usageCardHover,
  usageCardSurface,
  usageCardToken,
} from "./brandBackdrop";
import type { QuotaReorderHandle } from "./quotaPopoverDrag";
import { CredentialKindBadge, PlanBadge, QuotaErrorBadge, ServingBadge } from "./card";
import { accountTitleTip, canSwitch, isApiKey, maskAccountText } from "./logic";
import { AlternateAccountRow, DraggableAlternateRows } from "./quotaPopoverAlternates";
import { compactIdentity, type PopoverAgentGroup } from "./quotaPopoverLogic";
import { CompactQuotaWell } from "./quotaPopoverMeters";
import { qt } from "./quotaPopoverStrings";
import type { AccountView } from "./types";

function isIdIn(ids: ReadonlySet<string> | readonly string[], id: string): boolean {
  return "has" in ids ? ids.has(id) : ids.includes(id);
}

export function AgentQuotaCard(props: {
  group: PopoverAgentGroup;
  /** 非空时标题行可拖动改序；截长模式传 null，长图里不带拖动手势。 */
  reorder?: QuotaReorderHandle | null;
  expanded: boolean;
  masked: boolean;
  glass?: boolean;
  busyId: string | null;
  batchBusy: boolean;
  refreshingIds: ReadonlySet<string> | readonly string[];
  onToggleExpand: () => void;
  onActivate: (id: string) => void;
  onRefresh: (id: string) => void;
  onReauth: (id: string) => void;
  /** 花掉一张重置卡（主卡额度区里「N 张」那枚能按时才有入口）；截长图那扇窗不给。 */
  onUseResetCard?: (id: string) => void;
  onOpenAgent: () => void;
  onReorderAlternates: (from: number, to: number) => void;
}): JSX.Element {
  const canExpand = computed(() => props.group.alternates.length > 0);
  const primary = computed(() => props.group.primary);
  let lastPrimary: AccountView | null = null;
  const primaryOrLast = computed(() => {
    const p = primary();
    if (p !== null) lastPrimary = p;
    return p ?? lastPrimary;
  });
  const primaryId = computed(() => primaryOrLast()?.id ?? "");
  const primaryRefreshing = computed(() => {
    const p = primary();
    return p !== null && isIdIn(props.refreshingIds, p.id);
  });
  const primaryBusy = computed(() => {
    const p = primary();
    return (
      p !== null &&
      (props.busyId === p.id || props.batchBusy || isIdIn(props.refreshingIds, p.id))
    );
  });
  const isExpanded = computed(() => props.expanded && canExpand());
  const aimed = signal(false);
  /** 标题行整行都可拖动，展开胶囊也在行内：整行统一给抓握手，不给按钮的指向手。 */
  const cardCursor = (): "grab" | "grabbing" | "pointer" | "default" => {
    if (props.reorder == null) return canExpand() ? "pointer" : "default";
    return props.reorder.held() ? "grabbing" : "grab";
  };
  const identityLine = (): string => {
    const p = primary();
    if (p !== null) {
      return compactIdentity(p, props.masked);
    }
    const raw = props.group.untrackedIdentity ?? "";
    return raw.length > 0
      ? maskAccountText(raw, props.masked)
      : qt("quotaPopover.untrackedLive");
  };
  const identityTip = (): string | null => {
    const p = primary();
    return p !== null ? accountTitleTip(p, props.masked) : null;
  };

  return (
    <View
      style={{
        display: "flex",
        flexDirection: "column",
        gap: 5,
        width: "100%",
      }}
    >
      {/* 独立固定尺寸的主品牌卡片：宽高严格由该供应商自身的进度条/配额行数决定，展开备选绝不拉伸主卡或暴露多余背景 */}
      <View
        testID={`quota-group-${props.group.agentId}`}
        onMouseEnter={() => aimed.set(true)}
        onMouseLeave={() => aimed.set(false)}
        onContextMenu={(e) => {
          const p = primary();
          if (p === null) return;
          openAccountContextMenu(e, {
            account: p,
            serving: props.group.primaryServing,
            busy: primaryBusy(),
            refreshing: primaryRefreshing(),
            onActivate: () => props.onActivate(p.id),
            onRefresh: () => props.onRefresh(p.id),
            onReauth: () => props.onReauth(p.id),
            onOpenAgent: props.onOpenAgent,
          });
        }}
        style={{
          display: "flex",
          flexDirection: "column",
          gap: 7,
          width: "100%",
          paddingVertical: 9,
          paddingHorizontal: 11,
          position: "relative",
          borderRadius: 12,
          borderWidth: 1,
          ...usageCardSurface(false, props.group.primaryServing, props.group.agentId),
          overflow: "hidden",
        }}
        hoverStyle={usageCardHover(false, props.group.primaryServing, props.group.agentId)}
      >
        <AgentBrandBackdrop
          agentId={props.group.agentId}
          density="popover"
          testID={`quota-backdrop-${props.group.agentId}`}
        />
        <If when={props.reorder != null}>
          <View
            style={{
              position: "absolute",
              left: 2,
              top: 10,
              zIndex: 1,
              pointerEvents: "none",
            }}
          >
            <DragGrip
              testID={`quota-grip-${props.group.agentId}`}
              shown={() => aimed() || (props.reorder?.held() ?? false)}
            />
          </View>
        </If>
        {/* 顶部身份行：品牌图标 + 当前账号邮箱优先标识（中间省略 + 用户名提示） + 套餐徽标 + 备选折叠开关 */}
        <View
          testID={`quota-group-head-${props.group.agentId}`}
          role={canExpand() ? "button" : undefined}
          accessibilityHint={
            props.reorder != null ? t("accountsPage.reorderHint") : undefined
          }
          pan={props.reorder != null ? { y: props.reorder.panY } : undefined}
          panActivation={
            props.reorder != null ? { activeOffsetY: 6, failOffsetX: 16 } : undefined
          }
          desktop={{ windowDrag: false }}
          onPanStart={props.reorder != null ? props.reorder.onPanStart : undefined}
          onPanEnd={props.reorder != null ? props.reorder.onPanEnd : undefined}
          onPress={canExpand() ? props.onToggleExpand : undefined}
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 6,
            width: "100%",
            minWidth: 0,
            cursor: cardCursor(),
          }}
        >
          <AgentIcon id={props.group.agentId} size={16} dark />
          <View
            tooltip={identityTip() !== null ? <Tip text={identityTip()!} /> : undefined}
            style={{ flexShrink: 1, minWidth: 0 }}
          >
            <Text
              testID={`quota-group-identity-${props.group.agentId}`}
              style={{
                numberOfLines: 1,
                textOverflow: "ellipsis-middle",
                fontSize: 11,
                fontWeight: "600",
                color: primary() !== null ? usageCardToken("fg") : usageCardToken("fg_muted"),
              }}
            >
              {identityLine()}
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
            <If when={primary() !== null}>
              <If when={Boolean(primaryOrLast()?.usage?.error)}>
                <QuotaErrorBadge
                  id={`pop-${primaryId()}`}
                  error={primaryOrLast()?.usage?.error ?? ""}
                  onDark
                />
              </If>
              <If
                when={props.group.primaryServing}
                else={
                  /* 切不了号的 agent 没有「待切换」可言：主卡只是排在前面的那张，不出切换胶囊。 */
                  <If when={canSwitch(primaryOrLast()!)}>
                    <StandbyChip
                      onActivate={() => props.onActivate(primaryId())}
                      busy={primaryBusy()}
                    />
                  </If>
                }
              >
                <ServingBadge id={`pop-${primaryId()}`} compact onDark />
              </If>
              <CredentialKindBadge
                id={`pop-${primaryId()}`}
                account={primaryOrLast()!}
                compact
                onDark
              />
              <PlanBadge id={`pop-${primaryId()}`} account={primaryOrLast()!} compact onDark />
            </If>

            <If
              when={canExpand()}
              else={
                <If when={primary() !== null}>
                  <View
                    testID={`quota-refresh-${primaryId()}`}
                    role="button"
                    tooltip={<Tip text={t("common.refresh")} />}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "center",
                      width: 20,
                      height: 20,
                      borderRadius: 6,
                      cursor: primaryBusy() ? "default" : "pointer",
                    }}
                    hoverStyle={primaryBusy() ? undefined : { backgroundColor: usageCardToken("panel_hover") }}
                    onPress={primaryBusy() ? undefined : () => props.onRefresh(primaryId())}
                  >
                    <IconSpin
                      name="refresh"
                      size={12}
                      color={
                        primaryRefreshing() ? usageCardToken("accent") : usageCardToken("fg_muted")
                      }
                      spin={primaryRefreshing()}
                    />
                  </View>
                </If>
              }
            >
              <View
                testID={`quota-group-expand-${props.group.agentId}`}
                style={{
                  display: "flex",
                  flexDirection: "row",
                  alignItems: "center",
                  gap: 2,
                  paddingHorizontal: 5,
                  height: 18,
                  borderRadius: 6,
                  borderWidth: 1,
                  borderColor: isExpanded()
                    ? usageCardToken("accent_soft_edge")
                    : "rgba(255, 255, 255, 0.12)",
                  backgroundColor: isExpanded()
                    ? usageCardToken("accent_soft")
                    : "rgba(9, 11, 18, 0.56)",
                  cursor: cardCursor(),
                }}
              >
                <Text
                  style={{
                    fontSize: 10,
                    fontWeight: "600",
                    fontVariant: "tabular-nums",
                    color: isExpanded()
                      ? usageCardToken("accent_fg")
                      : usageCardToken("fg_muted"),
                    cursor: cardCursor(),
                  }}
                >
                  {`1/${props.group.totalCount}`}
                </Text>
                <RotatingChevron
                  open={isExpanded()}
                  base="down"
                  size={10}
                  color={isExpanded() ? usageCardToken("accent_fg") : usageCardToken("fg_muted")}
                  cursor={cardCursor()}
                />
              </View>
            </If>
          </View>
        </View>

        {/* 主账号配额槽 / 重新授权行 / 未入库提示 */}
        <If
          when={primary() === null}
          else={
            <If
              when={Boolean(primaryOrLast()?.requiresReauth)}
              else={
                <CompactQuotaWell
                  account={primaryOrLast()!}
                  onUseResetCard={
                    primaryOrLast()?.supportsResetCard === true && props.onUseResetCard
                      ? () => props.onUseResetCard?.(primaryId())
                      : undefined
                  }
                  busy={primaryBusy()}
                />
              }
            >
              <CompactReauthBar
                id={primaryId()}
                apiKey={isApiKey(primaryOrLast()!)}
                busy={primaryBusy()}
                onReauth={() => props.onReauth(primaryId())}
              />
            </If>
          }
        >
          <View
            testID={`quota-untracked-${props.group.agentId}`}
            role="button"
            style={{
              display: "flex",
              flexDirection: "row",
              alignItems: "center",
              justifyContent: "space-between",
              paddingHorizontal: 8,
              paddingVertical: 6,
              borderRadius: 10,
              borderWidth: 1,
              ...quotaWellSurface(),
              cursor: "pointer",
            }}
            hoverStyle={{ backgroundColor: usageCardToken("panel_hover") }}
            onPress={props.onOpenAgent}
          >
            <Text
              style={{
                flexShrink: 1,
                minWidth: 0,
                numberOfLines: 1,
                textOverflow: "ellipsis",
                fontSize: 10,
                color: usageCardToken("fg_muted"),
              }}
            >
              {qt("quotaPopover.importToTrack")}
            </Text>
            <Icon name="chevronRight" size={12} color={usageCardToken("fg_faint")} />
          </View>
        </If>
      </View>

      {/* 独立于主品牌卡片下方的备选账号抽屉：采用纯中性深色容器，不承载品牌半调点阵背景，不改变上方主卡尺寸 */}
      <If when={isExpanded()}>
        <View
          testID={`quota-alternates-${props.group.agentId}`}
          style={{
            display: "flex",
            flexDirection: "column",
            gap: 5,
            paddingVertical: 7,
            paddingHorizontal: 9,
            borderRadius: 11,
            borderWidth: 1,
            ...quotaAlternatesDrawerSurface(),
            width: "100%",
          }}
        >
          <View
            style={{
              display: "flex",
              flexDirection: "row",
              alignItems: "center",
              justifyContent: "space-between",
            }}
          >
            <Text style={{ fontSize: 10, fontWeight: "600", color: usageCardToken("fg_faint") }}>
              {qt(
                props.group.customAccountOrder
                  ? "quotaPopover.alternatesHeaderCustom"
                  : "quotaPopover.alternatesHeader",
              )}
            </Text>
            <If when={primary() !== null}>
              <View
                testID={`quota-refresh-expanded-${primaryId()}`}
                role="button"
                style={{
                  display: "flex",
                  flexDirection: "row",
                  alignItems: "center",
                  gap: 3,
                  paddingHorizontal: 5,
                  paddingVertical: 2,
                  borderRadius: 5,
                  cursor: primaryBusy() ? "default" : "pointer",
                }}
                hoverStyle={primaryBusy() ? undefined : { backgroundColor: usageCardToken("panel_hover") }}
                onPress={primaryBusy() ? undefined : () => props.onRefresh(primaryId())}
              >
                <IconSpin
                  name="refresh"
                  size={10}
                  color={usageCardToken("fg_muted")}
                  spin={primaryRefreshing()}
                />
                <Text style={{ fontSize: 10, color: usageCardToken("fg_muted") }}>
                  {t("common.refresh")}
                </Text>
              </View>
            </If>
          </View>

          <DraggableAlternateRows
            alternates={() => props.group.alternates}
            enabled={() => props.reorder != null && props.group.alternates.length > 1}
            onReorder={props.onReorderAlternates}
            renderRow={(alt, altReorder) => (
              <AlternateAccountRow
                account={alt()}
                agentName={props.group.agentName}
                masked={props.masked}
                glass={props.glass}
                reorder={altReorder()}
                switching={props.busyId === alt().id}
                refreshing={isIdIn(props.refreshingIds, alt().id)}
                disabled={
                  props.busyId !== null ||
                  props.batchBusy ||
                  isIdIn(props.refreshingIds, alt().id)
                }
                onActivate={() => props.onActivate(alt().id)}
                onRefresh={() => props.onRefresh(alt().id)}
                onReauth={() => props.onReauth(alt().id)}
                onOpenAgent={props.onOpenAgent}
              />
            )}
          />
        </View>
      </If>
    </View>
  );
}

/** 面板内的短提示条：info（已复制）与 error（失败原因）两种色调，无按钮、自动消失。 */
export function PopoverNoticeStrip(props: { text: string; tone: "info" | "error" }): JSX.Element {
  const isError = props.tone === "error";
  return (
    <View
      testID="quota-popover-notice"
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 6,
        marginHorizontal: 8,
        marginTop: 6,
        marginBottom: 2,
        paddingVertical: 5,
        paddingHorizontal: 8,
        borderRadius: 8,
        borderWidth: 1,
        borderColor: isError ? paletteToken("danger_border") : paletteToken("accent_soft_edge"),
        backgroundColor: isError ? paletteToken("danger_bg") : paletteToken("accent_soft"),
        flexShrink: 0,
      }}
    >
      <View style={{ flexShrink: 0, display: "flex", alignItems: "center" }}>
        <Icon
          name={isError ? "alertTriangle" : "checkCircle"}
          size={12}
          color={isError ? paletteToken("danger_fg") : paletteToken("accent_fg")}
        />
      </View>
      <Text
        testID="quota-popover-notice-text"
        style={{
          flex: 1,
          minWidth: 0,
          fontSize: 10,
          lineHeight: 15,
          numberOfLines: 2,
          textOverflow: "ellipsis",
          color: isError ? paletteToken("danger_fg") : paletteToken("accent_fg"),
        }}
      >
        {props.text}
      </Text>
    </View>
  );
}

/**
 * 切号后的「重启客户端」入口（D-131）。主窗里它是切换成功那条 toast 上的按钮；toast 不进
 * 这扇窗，所以这里另给一条，到点一起走。重启在途时按钮转圈。
 */
export function PopoverRestartStrip(props: {
  client: string;
  busy: boolean;
  onRestart: () => void;
  onClose: () => void;
}): JSX.Element {
  return (
    <View
      testID="quota-popover-restart"
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 6,
        marginHorizontal: 8,
        marginTop: 6,
        marginBottom: 2,
        paddingLeft: 8,
        paddingRight: 4,
        paddingVertical: 4,
        borderRadius: 8,
        borderWidth: 1,
        borderColor: paletteToken("accent_soft_edge"),
        backgroundColor: paletteToken("accent_soft"),
        flexShrink: 0,
      }}
    >
      <View style={{ flexShrink: 0, display: "flex", alignItems: "center" }}>
        <Icon name="refresh" size={12} color={paletteToken("accent_fg")} />
      </View>
      <Text
        testID="quota-popover-restart-text"
        style={{
          flex: 1,
          minWidth: 0,
          fontSize: 10,
          lineHeight: 15,
          numberOfLines: 2,
          textOverflow: "ellipsis",
          color: paletteToken("accent_fg"),
        }}
      >
        {tf("accountsPage.restartHint", { client: props.client })}
      </Text>
      <View
        testID="quota-popover-restart-button"
        role="button"
        accessibilityLabel={t("accountsPage.restartClient")}
        accessibilityState={{ disabled: props.busy, busy: props.busy }}
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 4,
          height: 22,
          paddingHorizontal: 8,
          borderRadius: 6,
          cursor: props.busy ? "default" : "pointer",
          flexShrink: 0,
        }}
        hoverStyle={props.busy ? undefined : glassHover("ghost")}
        onPress={props.busy ? undefined : props.onRestart}
      >
        <If
          when={props.busy}
          else={<Text style={{ fontSize: 10, fontWeight: "600", color: paletteToken("accent_fg") }}>{t("accountsPage.restartClient")}</Text>}
        >
          <IconSpin name="refresh" size={12} color={paletteToken("accent_fg")} spin />
        </If>
      </View>
      <View
        testID="quota-popover-restart-close"
        role="button"
        accessibilityLabel={t("common.close")}
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          width: 20,
          height: 20,
          borderRadius: 5,
          cursor: "pointer",
          flexShrink: 0,
        }}
        hoverStyle={glassHover("ghost")}
        onPress={props.onClose}
      >
        <Icon name="x" size={12} color={paletteToken("accent_fg")} />
      </View>
    </View>
  );
}

function StandbyChip(props: { busy: boolean; onActivate: () => void }): JSX.Element {
  return (
    <View
      role="button"
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 3,
        paddingHorizontal: 6,
        height: 18,
        borderRadius: 999,
        borderWidth: 1,
        borderColor: usageCardToken("ok_border"),
        backgroundColor: usageCardToken("ok_bg"),
        opacity: props.busy ? 0.5 : 1,
        cursor: props.busy ? "default" : "pointer",
        flexShrink: 0,
      }}
      onPress={props.busy ? undefined : props.onActivate}
    >
      <Icon name="play" size={9} color={usageCardToken("ok")} />
      <Text style={{ fontSize: 10, fontWeight: "600", color: usageCardToken("ok") }}>
        {t("accountsPage.switch")}
      </Text>
    </View>
  );
}

function CompactReauthBar(props: {
  id: string;
  /** 这一行是 API key：两句都换成粘贴的说法。 */
  apiKey?: boolean;
  busy: boolean;
  onReauth: () => void;
}): JSX.Element {
  const copy = () =>
    props.apiKey === true
      ? { needed: t("accountsPage.reauthNeededApiKey"), action: t("accountsPage.rePasteApiKey") }
      : { needed: t("accountsPage.reauthNeeded"), action: t("accountsPage.reauthorize") };
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 6,
        paddingVertical: 5,
        paddingHorizontal: 8,
        borderRadius: 8,
        borderWidth: 1,
        borderColor: usageCardToken("danger_border"),
        backgroundColor: usageCardToken("danger_bg"),
      }}
    >
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 5,
          flex: 1,
          minWidth: 0,
          overflow: "hidden",
        }}
      >
        <Icon name="alertTriangle" size={11} color={usageCardToken("danger")} />
        <Text
          style={{
            flexShrink: 1,
            minWidth: 0,
            numberOfLines: 1,
            textOverflow: "ellipsis",
            fontSize: 10,
            fontWeight: "600",
            color: usageCardToken("danger_fg"),
          }}
        >
          {copy().needed}
        </Text>
      </View>
      <View
        testID={`quota-reauth-${props.id}`}
        role="button"
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          height: 20,
          paddingHorizontal: 7,
          borderRadius: 5,
          backgroundColor: usageCardToken("danger_bg"),
          opacity: props.busy ? 0.5 : 1,
          cursor: props.busy ? "default" : "pointer",
          flexShrink: 0,
        }}
        hoverStyle={props.busy ? undefined : { backgroundColor: usageCardToken("danger_hover") }}
        onPress={props.busy ? undefined : props.onReauth}
      >
        <Text style={{ fontSize: 10, fontWeight: "600", color: usageCardToken("danger_fg") }}>
          {copy().action}
        </Text>
      </View>
    </View>
  );
}
