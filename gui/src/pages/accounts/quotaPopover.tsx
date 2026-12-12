// 托盘弹出窗与分享长图共用额度面板，内部控件跟随应用主题。

import {
  Scroll,
  Text,
  View,
  computed,
  signal,
  untracked,
  type JSX,
  type Signal,
} from "nsh";
import { IconPulse, IconSpin } from "../../chrome/feedback";
import { Icon, type IconName } from "../../chrome/icons";
import { motionEnabled } from "../../chrome/motion";
import {
  glassDividerColor,
  glassSurface,
  popupGlassBackdropStyle,
  glassHover,
  popupGlassShell,
  popupWindowsBackdrop,
} from "../../chrome/liquidGlass";
import { Tip } from "../../chrome/tooltip";
import { dismissReplaceKey } from "../../shell/notify";
import { paletteToken } from "../../services/themeMode";
import { t } from "../../services/translation";
import { applyAccountOrder, hasActiveAccountOrder } from "./accountOrder";
import { RESTART_OFFER_KEY, type RestartOfferState } from "./clientRestartFlow";
import {
  QUOTA_POPOVER_BODY_MAX_H,
  QUOTA_POPOVER_FOOTER_H,
  QUOTA_POPOVER_HEADER_H,
  QUOTA_POPOVER_MAX_H,
  QUOTA_POPOVER_W,
  buildPopoverAgentGroups,
  countPopoverAlerts,
  firstPopoverAlert,
  type PopoverAgentGroup,
} from "./quotaPopoverLogic";
import { DraggableQuotaGroups } from "./quotaPopoverDrag";
import { AgentQuotaCard, PopoverNoticeStrip, PopoverRestartStrip } from "./quotaPopoverParts";
import { qt, qtf } from "./quotaPopoverStrings";
import { AutoRefreshMenuButton } from "./toolbar";
import type { AccountsState, BannerState } from "./state";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
const EMPTY_REFRESHING_SET: ReadonlySet<string> = new Set();

export interface QuotaPopoverPanelProps {
  state: AccountsState;
  /** 挂载在独立无边框透明原生弹出窗内时交由系统窗口按轮廓绘制外阴影，避免内阴影在窗口边界被裁切。 */
  inPopupWindow?: boolean;
  /** 控制面板是否处于激活/可见态；隐藏态下断开对共享账号状态的响应式订阅并停止所有旋转动画。 */
  active?: boolean;
  /**
   * 截长模式：只摊开额度卡（不裁切、不滚动、不画顶栏底栏和外框），并一律按隐私模式画。
   * 它只给分享出去的长图用（后台截图窗），不看用户的隐私开关。供原生整窗截图。
   */
  capturing?: boolean;
  /** 展开的分组；传入时与另一块面板共用（弹出窗与后台截图窗），不传时面板自己记。 */
  expandedAgent?: Signal<string | null>;
  /** 用户展开或折叠了一张卡（画面高度随之变化）：调用方据此挡住随后那次失焦，别把弹出窗收起。 */
  onExpandedChange?: () => void;
  /** 分享流程进行中（出图到分享面板关掉）：顶栏分享按钮不可再按。 */
  shareBusy?: boolean;
  /** 出图并写剪贴板进行中：顶栏分享按钮呼吸（不转圈）。 */
  shareWorking?: boolean;
  /** 长截图已写进剪贴板：顶栏分享按钮换成勾，停一下再换回。 */
  shareCopied?: boolean;
  /** 面板内的短提示（已复制到剪贴板 / 失败原因）；null 为无。 */
  notice?: { text: string; tone: "info" | "error" } | null;
  /**
   * 点击「打开工作台」（可选聚焦到指定 agent）；再给了 `accountId` 就把那张卡滚进视口
   * （顶栏异常胶囊与「需关注」那一项之间就是这么接的）。
   */
  onOpenWorkbench: (agentId?: string, accountId?: string) => void;
  /** 点击顶栏「分享长截图」。 */
  onShareLongShot?: () => void;
  /** 点击「+ 添加」直接拉起主窗并打开添加账号对话框。 */
  onOpenAdd: (agentId?: string) => void;
  /** 点击「重新授权」直接拉起主窗并为该账号发起重授权。 */
  onReauthAccount: (accountId: string) => void;
  /**
   * 点击主卡里的「N 张」花一张重置卡。确认卡只画在主窗：调用方先把主窗拉到前面，再在那里问。
   * 截长图那扇窗不给，长图里那一枚只是读数。
   */
  onUseResetCard?: (accountId: string) => void;
}

export function QuotaPopoverPanel(props: QuotaPopoverPanelProps): JSX.Element {
  /** 面板自己记的展开分组；调用方传了 `expandedAgent` 就以那一份为准。 */
  const ownExpanded = signal<string | null>(null);
  const isActive = (): boolean => props.active ?? true;
  /**
   * 截长模式：不设高度上限、不挂滚动盒，只把额度卡摊开给原生截图；
   * 顶栏、底栏、错误条和外框都不画。账号身份一律打码（见下面的 `masked`）。
   */
  const capturing = (): boolean => props.capturing === true;
  const glass = (): boolean => props.inPopupWindow === true && !capturing();
  const isExpanded = (agentId: string): boolean =>
    (props.expandedAgent !== undefined ? props.expandedAgent() : ownExpanded()) === agentId;

  let cachedGroups: PopoverAgentGroup[] = [];
  const groups = computed(() => {
    if (!isActive()) return cachedGroups;
    cachedGroups = buildPopoverAgentGroups(
      props.state.agents(),
      props.state.accounts(),
      props.state.live(),
      props.state.accountOrder(),
    );
    return cachedGroups;
  });
  const hasGroups = computed(() => groups().length > 0);
  const alertCount = computed(() => countPopoverAlerts(groups()));
  const firstAlert = computed(() => firstPopoverAlert(groups()));
  /** 胶囊的提示点名落到哪一家；多项时带上总数。 */
  const alertTip = (): string => {
    const target = firstAlert();
    if (target === null) return "";
    return alertCount() > 1
      ? qtf("quotaPopover.alertsJumpMany", { name: target.agentName, count: alertCount() })
      : qtf("quotaPopover.alertsJump", { name: target.agentName });
  };

  let cachedAccountIds: string[] = [];
  const allAccountIds = computed(() => {
    if (!isActive()) return cachedAccountIds;
    cachedAccountIds = props.state.accounts().map((row) => row.id);
    return cachedAccountIds;
  });
  const hasAccounts = computed(() => allAccountIds().length > 0);

  const refreshingSet = computed<ReadonlySet<string>>(() =>
    isActive() ? new Set(props.state.refreshingIds()) : EMPTY_REFRESHING_SET,
  );
  const anyRefreshing = computed(() =>
    isActive()
      ? props.state.batchRefreshing() || props.state.refreshingIds().length > 0
      : false,
  );
  let cachedMasked = false;
  /** 截长模式一律按隐私模式画：分享出去的图不带上账号身份，不看用户的隐私开关。 */
  const masked = computed(() => {
    if (capturing()) return true;
    if (!isActive()) return cachedMasked;
    cachedMasked = props.state.privacyMode();
    return cachedMasked;
  });
  const busyId = computed(() => (isActive() ? props.state.busyId() : null));
  const batchBusy = computed(() => (isActive() ? props.state.batchBusy() !== null : false));
  const batchRefreshing = computed(() => (isActive() ? props.state.batchRefreshing() : false));
  const refreshAllDisabled = computed(
    () => !hasAccounts() || busyId() !== null || batchBusy() || batchRefreshing(),
  );

  const activeBanner = computed<BannerState | null>(() =>
    isActive() ? props.state.banner() : null,
  );
  const activeError = computed<string | null>(() =>
    isActive() ? props.state.error() : null,
  );
  let cachedRestart: RestartOfferState | null = null;
  /** 切号后留下的「重启客户端」入口；收起时不再跟着共享状态走。 */
  const restart = computed<RestartOfferState | null>(() => {
    if (!isActive()) return cachedRestart;
    cachedRestart = props.state.restartOffer();
    return cachedRestart;
  });

  const feedbackError = computed<{ text: string; retryId?: string } | null>(() => {
    const b = activeBanner();
    if (b !== null) return { text: b.text, retryId: b.retryId };
    const err = activeError();
    return err ? { text: err } : null;
  });

  const toggleExpand = (agentId: string): void => {
    const next = isExpanded(agentId) ? null : agentId;
    if (props.expandedAgent !== undefined) props.expandedAgent.set(next);
    else ownExpanded.set(next);
    props.onExpandedChange?.();
  };

  const renderGroupList = (): JSX.Element => (
    <DraggableQuotaGroups
      groups={() => groups()}
      enabled={() => !capturing()}
      renderGroup={(group, reorder) => (
        <AgentQuotaCard
          group={group()}
          reorder={reorder}
          expanded={isExpanded(group().agentId)}
          masked={masked()}
          glass={glass()}
          busyId={busyId()}
          batchBusy={batchBusy()}
          refreshingIds={refreshingSet()}
          onToggleExpand={() => toggleExpand(group().agentId)}
          onActivate={(id) => props.state.activate(id)}
          onRefresh={(id) => props.state.refresh(id)}
          onReauth={(id) => props.onReauthAccount(id)}
          onUseResetCard={capturing() ? undefined : props.onUseResetCard}
          onOpenAgent={() => props.onOpenWorkbench(group().agentId)}
          onReorderAlternates={(from, to) => {
            const g = group();
            const agentRows = props.state
              .accounts()
              .filter((row) => row.agent === g.agentId);
            const savedOrder = props.state.accountOrder()[g.agentId];
            const quotaFallbackRows = [
              ...(g.primary !== null ? [g.primary] : []),
              ...g.alternates,
              ...agentRows.filter(
                (row) =>
                  row.id !== g.primary?.id &&
                  !g.alternates.some((alt) => alt.id === row.id),
              ),
            ];
            const baseFull = hasActiveAccountOrder(agentRows, savedOrder)
              ? applyAccountOrder(quotaFallbackRows, savedOrder)
              : quotaFallbackRows;
            props.state.reorderAccounts(
              g.agentId,
              baseFull,
              g.alternates.map((alt) => alt.id),
              from,
              to,
            );
          }}
        />
      )}
    />
  );

  return (
    <View
      testID="quota-popover-panel"
      desktop={{ windowDrag: false }}
      windows={glass() ? { backdrop: popupWindowsBackdrop() } : undefined}
      style={
        capturing()
          ? {
              display: "flex",
              flexDirection: "column",
              width: QUOTA_POPOVER_W,
              backgroundColor: paletteToken("panel"),
            }
          : {
              display: "flex",
              flexDirection: "column",
              width: QUOTA_POPOVER_W,
              maxHeight: QUOTA_POPOVER_MAX_H,
              borderRadius: 16,
              borderCurve: "continuous",
              overflow: "hidden",
              ...(glass()
                ? { backgroundColor: "transparent", ...popupGlassBackdropStyle() }
                : {
                    borderWidth: 1,
                    ...glassSurface("elevated", { shadow: !props.inPopupWindow }),
                  }),
            }
      }
    >
      <View
        style={
          capturing()
            ? {
                display: "flex",
                flexDirection: "column",
                width: "100%",
              }
            : {
                display: "flex",
                flexDirection: "column",
                width: "100%",
                flexShrink: 1,
                minHeight: 0,
                maxHeight: QUOTA_POPOVER_MAX_H,
                ...(glass()
                  ? {
                      borderRadius: 16,
                      borderWidth: 1,
                      overflow: "hidden",
                      ...popupGlassShell(),
                    }
                  : {}),
              }
        }
      >
        {/* 顶栏：标题 + 异常计数胶囊 + 隐私开关 / 全库刷新 / 分享长截图。截长图不带这圈外框。 */}
        <If when={!capturing()}>
          <View
            style={{
              display: "flex",
              flexDirection: "row",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 8,
              height: QUOTA_POPOVER_HEADER_H,
              paddingHorizontal: 12,
              borderTopLeftRadius: 15,
              borderTopRightRadius: 15,
              borderBottomWidth: 1,
              borderBottomColor: glassDividerColor(),
              flexShrink: 0,
            }}
          >
            <View
              style={{
                display: "flex",
                flexDirection: "row",
                alignItems: "center",
                gap: 6,
                flex: 1,
                minWidth: 0,
                overflow: "hidden",
              }}
            >
              <Icon name="gauge" size={14} color={paletteToken("accent_fg")} />
              <Text
                style={{
                  fontSize: 12,
                  fontWeight: "700",
                  color: paletteToken("fg"),
                  flexShrink: 0,
                }}
              >
                {qt("quotaPopover.title")}
              </Text>
              {/* 异常计数胶囊可点：收起下拉窗、拉起工作台，落到第一个需关注的那一项。 */}
              <If when={alertCount() > 0}>
                <View
                  testID="quota-popover-alerts"
                  role="button"
                  accessibilityLabel={alertTip()}
                  tooltip={<Tip text={alertTip()} />}
                  style={{
                    display: "flex",
                    flexDirection: "row",
                    alignItems: "center",
                    paddingHorizontal: 6,
                    height: 18,
                    borderRadius: 999,
                    borderWidth: 1,
                    borderColor: paletteToken("danger_border"),
                    backgroundColor: paletteToken("danger_bg"),
                    flexShrink: 0,
                    cursor: "pointer",
                  }}
                  hoverStyle={{ backgroundColor: paletteToken("danger_hover") }}
                  onPress={() => {
                    const target = firstAlert();
                    if (target === null) return;
                    props.onOpenWorkbench(target.agentId, target.primary?.id);
                  }}
                >
                  <Text
                    style={{
                      fontSize: 10,
                      fontWeight: "600",
                      fontVariant: "tabular-nums",
                      color: paletteToken("danger_fg"),
                    }}
                  >
                    {qtf("quotaPopover.alertsCount", { count: alertCount() })}
                  </Text>
                </View>
              </If>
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
              <HeaderIconBtn
                testID="quota-popover-privacy"
                icon={masked() ? "eyeOff" : "eye"}
                tip={masked() ? t("accountsPage.privacyShow") : t("accountsPage.privacyHide")}
                active={masked()}
                onPress={() => props.state.togglePrivacy()}
              />
              <HeaderIconBtn
                testID="quota-popover-refresh-all"
                icon="refresh"
                tip={
                  anyRefreshing()
                    ? t("accountsPage.refreshingAll")
                    : t("accountsPage.refreshAll")
                }
                spin={anyRefreshing()}
                disabled={refreshAllDisabled()}
                onPress={() => props.state.refreshAll(allAccountIds())}
              />
              <HeaderIconBtn
                testID="quota-popover-share-shot"
                icon="share"
                tip={qt("quotaPopover.shareLongShot")}
                pulse={props.shareWorking === true}
                done={props.shareCopied === true}
                disabled={props.shareBusy === true || !hasGroups()}
                onPress={() => props.onShareLongShot?.()}
              />
            </View>
          </View>
        </If>

        {/* 悬浮窗内操作失败（切号 / 刷新 / 列表拉取）的紧凑可关闭错误条。截长图不带。 */}
        <If when={!capturing() && feedbackError() !== null}>
          <PopoverErrorStrip
            text={feedbackError()?.text ?? ""}
            retryId={feedbackError()?.retryId}
            onRetry={(id) => props.state.refresh(id)}
            onClose={() => props.state.dismissError()}
          />
        </If>

        {/* 切号后的「重启客户端」入口（D-131）：主窗里是 toast 上的按钮，toast 不进这扇窗。
            关掉它，主窗那条也一起收。截长图不带。 */}
        <If when={!capturing() && restart() !== null}>
          <PopoverRestartStrip
            client={restart()?.client ?? ""}
            busy={restart()?.busy === true}
            onRestart={() => {
              const current = restart();
              if (current) props.state.restartClient(current.accountId);
            }}
            onClose={() => {
              props.state.dismissRestartOffer();
              dismissReplaceKey(RESTART_OFFER_KEY);
            }}
          />
        </If>

        {/* 分享长截图的结果提示（已复制到剪贴板 / 失败原因），自动消失。截长图不带。 */}
        <If when={!capturing() && props.notice != null}>
          <PopoverNoticeStrip
            text={props.notice?.text ?? ""}
            tone={props.notice?.tone ?? "info"}
          />
        </If>

        {/* 中段内容区：无账号展示空态；有账号一律挂 <Scroll>（视口框明确限高
            QUOTA_POPOVER_BODY_MAX_H，短内容收缩到内容高度；带错误条时 flexShrink 收缩
            保证顶栏、错误条与底栏不被 QUOTA_POPOVER_MAX_H 裁切）。截长模式下换成不裁切的
            普通列，且不留弹出窗的内边距：原生把整窗拍下来，图里只有额度卡。 */}
        <If
          when={!hasGroups()}
          else={
            <If
              when={capturing()}
              else={
                <Scroll
                  testID="quota-popover-scroll"
                  smoothWheel
                  wheelLineHeight={WHEEL_LINE_HEIGHT}
                  style={{
                    width: "100%",
                    maxHeight: QUOTA_POPOVER_BODY_MAX_H,
                    flexShrink: 1,
                    minHeight: 0,
                  }}
                  contentStyle={{
                    display: "flex",
                    flexDirection: "column",
                    padding: 8,
                    width: "100%",
                  }}
                >
                  {renderGroupList()}
                </Scroll>
              }
            >
              <View
                testID="quota-popover-long"
                style={{
                  display: "flex",
                  flexDirection: "column",
                  width: "100%",
                  // 卡与卡之间的缝用页面底色填上；左右顶到底，不再留一圈外框。
                  backgroundColor: paletteToken("bg"),
                }}
              >
                {renderGroupList()}
              </View>
            </If>
          }
        >
          <EmptyPopoverBody glass={glass()} onOpenWorkbench={() => props.onOpenWorkbench()} />
        </If>

        {/* 底栏：自动刷新菜单、添加账号和工作台入口。截长图不带。 */}
        <If when={!capturing()}>
          <PopoverFooter
            state={props.state}
            active={isActive()}
            onAdd={() => props.onOpenAdd(untracked(() => groups()[0]?.agentId))}
            onOpenWorkbench={() => props.onOpenWorkbench()}
          />
        </If>
      </View>
    </View>
  );
}

function HeaderIconBtn(props: {
  testID: string;
  icon: IconName;
  tip: string;
  active?: boolean;
  /** 刷新类动作在途：字形转圈。 */
  spin?: boolean;
  /** 非刷新类动作在途：字形不换，明暗呼吸。紧挨着刷新键，转圈读作刷新。 */
  pulse?: boolean;
  /** 动作成功的短确认：字形换成成功色的勾，压过呼吸；停多久由调用方定。 */
  done?: boolean;
  disabled?: boolean;
  onPress: () => void;
}): JSX.Element {
  const done = (): boolean => props.done === true;
  const busy = (): boolean => !done() && (props.spin === true || props.pulse === true);
  const ink = (): string =>
    props.active ? paletteToken("accent_fg") : paletteToken("fg_muted");
  /**
   * 字形自己在表态（在动，或是那枚勾）时按钮不按禁用置灰，置灰会把它们一起压暗。
   * 降低动态效果下呼吸是静止的，照禁用的样子置灰。
   */
  const speaking = (): boolean =>
    done() || (busy() && (props.spin === true || motionEnabled()));
  return (
    <View tooltip={<Tip text={props.tip} />}>
      <View
        testID={props.testID}
        role="button"
        accessibilityLabel={props.tip}
        accessibilityState={{ disabled: props.disabled === true, busy: busy() }}
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          width: 26,
          height: 26,
          borderRadius: 7,
          borderWidth: 1,
          borderColor: props.active ? paletteToken("accent_soft_edge") : "transparent",
          backgroundColor: props.active ? paletteToken("accent_soft") : "transparent",
          opacity: props.disabled && !speaking() ? 0.45 : 1,
          cursor: props.disabled ? "default" : "pointer",
        }}
        hoverStyle={
          props.disabled
            ? undefined
            : props.active
              ? { backgroundColor: paletteToken("accent_soft") }
              : glassHover("ghost")
        }
        onPress={props.disabled ? undefined : props.onPress}
      >
        <If
          when={done()}
          else={
            <If
              when={props.spin === undefined}
              else={
                <IconSpin
                  name={props.icon}
                  size={14}
                  color={ink()}
                  spin={props.spin === true}
                  testID={`${props.testID}-spin`}
                />
              }
            >
              <If
                when={props.pulse === undefined}
                else={
                  <IconPulse
                    name={props.icon}
                    size={14}
                    color={ink()}
                    pulse={props.pulse === true}
                    testID={`${props.testID}-pulse`}
                  />
                }
              >
                <Icon name={props.icon} size={14} color={ink()} />
              </If>
            </If>
          }
        >
          <Icon
            testID={`${props.testID}-done`}
            name="check"
            size={14}
            color={paletteToken("ok")}
          />
        </If>
      </View>
    </View>
  );
}

function EmptyPopoverBody(props: { glass?: boolean; onOpenWorkbench: () => void }): JSX.Element {
  return (
    <View
      testID="quota-popover-empty"
      style={{
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 8,
        paddingHorizontal: 20,
        paddingVertical: 26,
      }}
    >
      <View
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          width: 36,
          height: 36,
          borderRadius: 10,
          borderWidth: 1,
          ...(props.glass
            ? glassSurface("pill")
            : {
                borderColor: paletteToken("border"),
                backgroundColor: paletteToken("card"),
              }),
        }}
      >
        <Icon name="users" size={16} color={paletteToken("fg_muted")} />
      </View>
      <Text
        style={{
          fontSize: 12,
          fontWeight: "600",
          color: paletteToken("fg"),
          textAlign: "center",
        }}
      >
        {qt("quotaPopover.emptyTitle")}
      </Text>
      <Text
        style={{
          fontSize: 11,
          color: paletteToken("fg_muted"),
          textAlign: "center",
          lineHeight: 17,
        }}
      >
        {qt("quotaPopover.emptyHint")}
      </Text>
      <View
        testID="quota-popover-empty-cta"
        role="button"
        style={{
          marginTop: 4,
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 6,
          height: 30,
          paddingHorizontal: 12,
          borderRadius: 8,
          backgroundColor: paletteToken("accent"),
          cursor: "pointer",
        }}
        hoverStyle={{ backgroundColor: paletteToken("accent_hover") }}
        onPress={props.onOpenWorkbench}
      >
        <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("on_accent") }}>
          {qt("quotaPopover.emptyAction")}
        </Text>
      </View>
    </View>
  );
}

function PopoverFooter(props: {
  state: AccountsState;
  active: boolean;
  onAdd: () => void;
  onOpenWorkbench: () => void;
}): JSX.Element {
  return (
    <View
      testID="quota-popover-footer"
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 8,
        height: QUOTA_POPOVER_FOOTER_H,
        paddingHorizontal: 10,
        borderTopWidth: 1,
        borderTopColor: glassDividerColor(),
        borderBottomLeftRadius: 15,
        borderBottomRightRadius: 15,
        flexShrink: 0,
      }}
    >
      <View
        style={{
          flex: 1,
          minWidth: 0,
          display: "flex",
          flexDirection: "row",
        }}
      >
        <If when={props.active}>
          <AutoRefreshMenuButton state={props.state} inTray />
        </If>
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
        <View
          testID="quota-popover-add"
          role="button"
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 3,
            height: 24,
            paddingHorizontal: 7,
            borderRadius: 6,
            cursor: "pointer",
          }}
          hoverStyle={glassHover("ghost")}
          onPress={props.onAdd}
        >
          <Icon name="plus" size={11} color={paletteToken("fg_muted")} />
          <Text style={{ fontSize: 10, fontWeight: "600", color: paletteToken("fg_muted") }}>
            {qt("quotaPopover.addShort")}
          </Text>
        </View>

        <View
          testID="quota-popover-footer-workbench"
          role="button"
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 3,
            height: 24,
            paddingHorizontal: 7,
            borderRadius: 6,
            cursor: "pointer",
          }}
          hoverStyle={{ backgroundColor: paletteToken("accent_soft") }}
          onPress={props.onOpenWorkbench}
        >
          <Text style={{ fontSize: 10, fontWeight: "600", color: paletteToken("accent_fg") }}>
            {qt("quotaPopover.workbenchShort")}
          </Text>
          <Icon name="chevronRight" size={11} color={paletteToken("accent_fg")} />
        </View>
      </View>
    </View>
  );
}

function PopoverErrorStrip(props: {
  text: string;
  retryId?: string;
  onRetry: (id: string) => void;
  onClose: () => void;
}): JSX.Element {
  return (
    <View
      testID="quota-popover-error"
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
        borderColor: paletteToken("danger_border"),
        backgroundColor: paletteToken("danger_bg"),
        flexShrink: 0,
      }}
    >
      <View style={{ flexShrink: 0, display: "flex", alignItems: "center" }}>
        <Icon name="alertTriangle" size={12} color={paletteToken("danger_fg")} />
      </View>
      <Text
        testID="quota-popover-error-text"
        style={{
          flex: 1,
          minWidth: 0,
          fontSize: 10,
          lineHeight: 15,
          numberOfLines: 2,
          textOverflow: "ellipsis",
          color: paletteToken("danger_fg"),
        }}
      >
        {props.text}
      </Text>
      <If when={Boolean(props.retryId)}>
        <View
          testID="quota-popover-error-retry"
          role="button"
          tooltip={<Tip text={qt("quotaPopover.retry")} />}
          accessibilityLabel={qt("quotaPopover.retry")}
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
          onPress={() => {
            if (props.retryId) props.onRetry(props.retryId);
          }}
        >
          <Icon name="refresh" size={11} color={paletteToken("danger_fg")} />
        </View>
      </If>
      <View
        testID="quota-popover-error-close"
        role="button"
        tooltip={<Tip text={qt("quotaPopover.dismissError")} />}
        accessibilityLabel={qt("quotaPopover.dismissError")}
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
        <Icon name="x" size={12} color={paletteToken("danger_fg")} />
      </View>
    </View>
  );
}
