// 单账号卡片与共享视觉原语（复选框、套餐徽章、当前状态标签、底部快捷操作）。
// 卡片结构：顶部选择+账号+当前+套餐 / 副标题或重授权 / well 配额双栏 / 签到行（有签到的
// agent 才有）/ 底部订阅到期（上游没给就空着）+操作。
// 颜色全走 paletteToken()，组件体内不预读 props/signal 以保持 nsh getter 响应式。

import { Text, View, computed, effect, signal, type JSX } from "nsh";
import { AgentIcon } from "../../chrome/agentRail";
import { DragGrip } from "../../chrome/dragGrip";
import { IconSpin } from "../../chrome/feedback";
import { Icon, type IconName } from "../../chrome/icons";
import { pressScaleStyle } from "../../chrome/motion";
import { glassDividerColor, glassHover, glassSurface } from "../../chrome/liquidGlass";
import { Tip } from "../../chrome/tooltip";
import { isLight, paletteToken } from "../../services/themeMode";
import { t, tf } from "../../services/translation";
import type { AccountReorderHandle } from "./accountDrag";
import {
  accountName,
  accountSubtitle,
  canSwitch,
  maskAccountText,
  nowSecs,
  planKind,
  planLabel,
  planOf,
  withAlpha,
  type PlanKind,
} from "./logic";
import { openAccountContextMenu } from "./accountContextMenu";
import { CheckInRow } from "./checkIn";
import { acquireMinuteClock, minuteNow } from "./minuteClock";
import { QuotaArea } from "./meters";
import type { AccountView } from "./types";
import { subscriptionExpiresAt, subscriptionText } from "./windowPace";

/** 套餐徽章配色，全部来自语义 token 以兼容暗/亮主题对比度。 */
export function planColors(kind: PlanKind): { bg: string; fg: string; border?: string } {
  switch (kind) {
    case "ultra":
      return {
        bg: paletteToken("amber_bg"),
        fg: paletteToken("amber_fg"),
        border: paletteToken("amber_border"),
      };
    // Ultra Lite（5X）比满档 Ultra（20X）低一档：同属琥珀家族之外另起冷色，
    // 与 plus 的绿、team 的紫、enterprise 的暖黄都能在卡面上分开。
    case "ultra_lite":
      return {
        bg: paletteToken("info_bg"),
        fg: paletteToken("info"),
        border: paletteToken("info_border"),
      };
    case "pro":
      return {
        bg: paletteToken("accent"),
        fg: paletteToken("on_accent"),
      };
    // Pro 的降配（Pro Lite / PRO 5X）：同色系软底 + 描边，跟实底 Pro 一眼分开。
    case "pro_lite":
      return {
        bg: paletteToken("accent_soft"),
        fg: paletteToken("accent_fg"),
        border: paletteToken("accent_soft_edge"),
      };
    case "plus":
      return {
        bg: paletteToken("ok_bg"),
        fg: paletteToken("ok"),
        border: paletteToken("ok_border"),
      };
    // 入门付费档（Lite / Basic / Standard）：青，与 plus 的绿、pro 的主色分开。
    case "lite":
      return {
        bg: paletteToken("cyan_bg"),
        fg: paletteToken("cyan"),
        border: paletteToken("cyan_border"),
      };
    case "team":
      return {
        bg: withAlpha(paletteToken("violet"), 0.14),
        fg: paletteToken("violet_fg"),
        border: withAlpha(paletteToken("violet"), 0.28),
      };
    case "enterprise":
      return {
        bg: paletteToken("warn_bg"),
        fg: paletteToken("warn"),
        border: paletteToken("warn_border"),
      };
    case "free":
    case "none":
      return {
        bg: paletteToken("well"),
        fg: paletteToken("fg_muted"),
        border: paletteToken("border"),
      };
  }
}

/** 网格视图单账号卡片。 */
export function AccountCard(props: {
  account: AccountView;
  /** 这张卡的 agent 在侧栏的名字（不可切号的提示里点名）。 */
  agentName: string;
  serving: boolean;
  busy: boolean;
  refreshing: boolean;
  deleting: boolean;
  selected: boolean;
  masked: boolean;
  cardWidth: number;
  reorder?: AccountReorderHandle | null;
  onToggleSelect: () => void;
  onRefresh: () => void;
  onActivate: () => void;
  onDelete: () => void;
  onReauth: () => void;
  onCheckIn: () => void;
  onToggleAutoCheckIn: (enabled: boolean) => void;
  /** 花掉一张重置卡；额度区里「N 张」那枚能按时才有这个入口。 */
  onUseResetCard: () => void;
}): JSX.Element {
  const aimed = signal(false);
  return (
    <View
      testID={`acct-card-${props.account.id}`}
      accessibilityState={{ busy: props.refreshing || props.deleting }}
      onMouseEnter={() => aimed.set(true)}
      onMouseLeave={() => aimed.set(false)}
      onContextMenu={(e) =>
        openAccountContextMenu(e, {
          account: props.account,
          serving: props.serving,
          busy: props.busy,
          refreshing: props.refreshing,
          onActivate: props.onActivate,
          onRefresh: props.onRefresh,
          onReauth: props.onReauth,
          onDelete: props.onDelete,
        })
      }
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "column",
        flex: 1,
        gap: 10,
        width: props.cardWidth,
        paddingVertical: 12,
        paddingHorizontal: 14,
        borderRadius: 16,
        borderWidth: 1,
        ...glassSurface(props.selected ? "cardSelected" : "card"),
        ...(props.serving && !props.selected
          ? {
              borderColor: isLight() ? paletteToken("accent") : paletteToken("accent_soft_edge"),
            }
          : {}),
        overflow: "hidden",
      }}
      hoverStyle={{
        ...glassHover(props.selected ? "cardSelected" : "card"),
        ...(props.serving && !props.selected
          ? {
              borderColor: isLight() ? paletteToken("accent") : paletteToken("accent_soft_edge"),
            }
          : {}),
      }}
    >
      <If when={props.reorder != null}>
        <View
          style={{
            position: "absolute",
            left: 3,
            top: 16,
            zIndex: 1,
            pointerEvents: "none",
          }}
        >
          <DragGrip
            testID={`acct-grip-${props.account.id}`}
            shown={() =>
              (props.reorder?.held() ?? false) ||
              (aimed() && !(props.reorder?.anyDragging() ?? false))
            }
          />
        </View>
      </If>

      <View
        testID={`acct-card-head-${props.account.id}`}
        accessibilityHint={props.reorder != null ? t("accountsPage.reorderHint") : undefined}
        pan={props.reorder != null ? props.reorder.pan : undefined}
        panActivation={props.reorder != null ? props.reorder.panActivation : undefined}
        desktop={props.reorder != null ? { windowDrag: false } : undefined}
        onPanStart={props.reorder != null ? props.reorder.onPanStart : undefined}
        onPanEnd={props.reorder != null ? props.reorder.onPanEnd : undefined}
        style={{
          display: "flex",
          flexDirection: "column",
          gap: 10,
          width: "100%",
          cursor:
            props.reorder == null
              ? undefined
              : props.reorder.held()
                ? "grabbing"
                : "grab",
        }}
      >
        <CardTop
          account={props.account}
          serving={props.serving}
          selected={props.selected}
          masked={props.masked}
          onToggleSelect={props.onToggleSelect}
        />

        <LoginSubline account={props.account} masked={props.masked} />
      </View>
      <If when={props.account.requiresReauth}>
        <ReauthRow id={props.account.id} busy={props.busy} onReauth={props.onReauth} />
      </If>

      <QuotaArea
        usage={props.account.usage}
        testID={`acct-quota-${props.account.id}`}
        // 能花卡的账号，「N 张」那枚才是入口；不能花的（只读的那几家）不给，那一枚只是读数。
        onUseResetCard={
          props.account.supportsResetCard === true ? props.onUseResetCard : undefined
        }
        busy={() => props.busy}
      />

      <If when={props.account.supportsCheckIn === true}>
        <CheckInRow
          account={() => props.account}
          busy={props.busy}
          onCheckIn={props.onCheckIn}
          onToggleAuto={props.onToggleAutoCheckIn}
        />
      </If>

      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 8,
          paddingTop: 10,
          borderTopWidth: 1,
          borderTopColor: glassDividerColor(),
        }}
      >
        <AccountFooterMeta account={props.account} />
        <AccountActionButtons
          account={props.account}
          agentName={props.agentName}
          serving={props.serving}
          busy={props.busy}
          refreshing={props.refreshing}
          deleting={props.deleting}
          onRefresh={props.onRefresh}
          onActivate={props.onActivate}
          onDelete={props.onDelete}
        />
      </View>
    </View>
  );
}

function CardTop(props: {
  account: AccountView;
  serving: boolean;
  selected: boolean;
  masked: boolean;
  onToggleSelect: () => void;
}): JSX.Element {
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 6,
        minWidth: 0,
      }}
    >
      <SelectCheckbox
        testID={`acct-select-${props.account.id}`}
        checked={props.selected}
        label={accountName(props.account) || t("accountsPage.noUsername")}
        onPress={props.onToggleSelect}
      />

      <AgentIcon
        testID={`acct-agent-icon-${props.account.id}`}
        id={props.account.agent}
        size={16}
      />

      <Text
        testID={`acct-name-${props.account.id}`}
        style={{
          flexShrink: 1,
          minWidth: 0,
          numberOfLines: 1,
          textOverflow: "ellipsis",
          fontSize: 13,
          fontWeight: "600",
          color: paletteToken("fg"),
        }}
      >
        {accountName(props.account)
          ? maskAccountText(accountName(props.account), props.masked)
          : t("accountsPage.noUsername")}
      </Text>

      <If when={props.serving}>
        <ServingBadge id={props.account.id} />
      </If>

      <If when={Boolean(props.account.usage?.error)}>
        <QuotaErrorBadge id={props.account.id} error={props.account.usage?.error ?? ""} />
      </If>

      <View style={{ marginLeft: "auto", flexShrink: 0 }}>
        <PlanBadge id={props.account.id} account={props.account} />
      </View>
    </View>
  );
}

/** 单行复选按钮，支持卡片 / 列表 / 紧凑视图共用。 */
export function SelectCheckbox(props: {
  testID: string;
  checked: boolean;
  label: string;
  onPress: () => void;
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      role="button"
      accessibilityLabel={props.label}
      accessibilityState={{ checked: props.checked }}
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        width: 22,
        height: 22,
        borderRadius: 6,
        flexShrink: 0,
        cursor: "pointer",
      }}
      hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
      activeStyle={{ backgroundColor: paletteToken("panel_hover"), ...pressScaleStyle(0.94) }}
      focusVisibleStyle={{
        outlineWidth: 2,
        outlineColor: paletteToken("accent"),
        outlineOffset: 1,
      }}
      onPress={props.onPress}
    >
      <Icon
        name={props.checked ? "squareCheck" : "square"}
        size={15}
        color={props.checked ? paletteToken("accent") : paletteToken("fg_faint")}
      />
    </View>
  );
}

/** 绿色「当前」生效标签。 */
export function ServingBadge(props: { id: string; compact?: boolean }): JSX.Element {
  return (
    <View
      testID={`acct-current-${props.id}`}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        paddingHorizontal: props.compact ? 6 : 7,
        height: props.compact ? 18 : 20,
        borderRadius: 999,
        borderWidth: 1,
        borderColor: paletteToken("ok_border"),
        backgroundColor: paletteToken("ok_bg"),
        flexShrink: 0,
      }}
    >
      <Text
        style={{
          fontSize: 10,
          fontWeight: "600",
          color: paletteToken("ok"),
        }}
      >
        {t("accountsPage.current")}
      </Text>
    </View>
  );
}

/** 套餐徽章：顶档（Max / Ultra / Heavy / Pro Max）、次顶（Ultra 5X / Pro+）、pro、plus、lite、team、enterprise、free 各上一色。 */
export function PlanBadge(props: {
  id: string;
  account: AccountView;
  compact?: boolean;
}): JSX.Element {
  const plan = computed(() => planOf(props.account));
  const kind = computed(() => planKind(plan()));
  const colors = () => planColors(kind());

  return (
    <If when={plan() !== ""}>
      <View
        testID={`acct-plan-${props.id}`}
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          paddingHorizontal: props.compact ? 6 : 7,
          height: props.compact ? 18 : 20,
          borderRadius: 999,
          borderWidth: colors().border ? 1 : 0,
          borderColor: colors().border,
          backgroundColor: colors().bg,
          flexShrink: 0,
        }}
      >
        <Text
          style={{
            fontSize: 10,
            fontWeight: "600",
            textTransform: "uppercase",
            color: colors().fg,
          }}
        >
          {planLabel(props.account)}
        </Text>
      </View>
    </If>
  );
}

/** 额度读取失败提示小角标，完整错误收进 tooltip。 */
export function QuotaErrorBadge(props: { id: string; error: string }): JSX.Element {
  return (
    <View tooltip={<Tip text={`${t("accountsPage.quotaFailed")}: ${props.error}`} />}>
      <View
        testID={`acct-quota-error-${props.id}`}
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          width: 20,
          height: 20,
          borderRadius: 999,
          borderWidth: 1,
          borderColor: paletteToken("danger_border"),
          backgroundColor: paletteToken("danger_bg"),
          flexShrink: 0,
        }}
      >
        <Icon name="alertTriangle" size={11} color={paletteToken("danger")} />
      </View>
    </View>
  );
}

/** 邮箱副标题：三个视图都画这一行。有独立邮箱写邮箱，否则写缺的是用户名还是邮箱。 */
export function LoginSubline(props: {
  account: AccountView;
  masked: boolean;
  compact?: boolean;
}): JSX.Element {
  const text = () => {
    const line = accountSubtitle(props.account);
    if (line.kind === "email") return maskAccountText(line.text, props.masked);
    if (line.kind === "missing-username") return t("accountsPage.noUsername");
    return t("accountsPage.noEmail");
  };
  return (
    <Text
      testID={`acct-email-${props.account.id}`}
      style={{
        height: props.compact ? 14 : 16,
        numberOfLines: 1,
        textOverflow: "ellipsis",
        fontSize: props.compact ? 10 : 11,
        fontWeight: "400",
        color: paletteToken("fg_muted"),
      }}
    >
      {text()}
    </Text>
  );
}

/** 登录凭据失效提示与重新授权按钮。 */
export function ReauthRow(props: {
  id: string;
  busy: boolean;
  onReauth: () => void;
}): JSX.Element {
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 8,
        paddingVertical: 5,
        paddingHorizontal: 8,
        borderRadius: 8,
        borderWidth: 1,
        borderColor: paletteToken("danger_border"),
        backgroundColor: paletteToken("danger_bg"),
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
        }}
      >
        <Icon name="alertTriangle" size={12} color={paletteToken("danger")} />
        <Text
          style={{
            flexShrink: 1,
            minWidth: 0,
            numberOfLines: 1,
            textOverflow: "ellipsis",
            fontSize: 10,
            fontWeight: "600",
            color: paletteToken("danger_fg"),
          }}
        >
          {t("accountsPage.reauthNeeded")}
        </Text>
      </View>

      <View
        testID={`acct-reauth-${props.id}`}
        role="button"
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          height: 22,
          paddingHorizontal: 8,
          borderRadius: 6,
          backgroundColor: paletteToken("danger_bg"),
          opacity: props.busy ? 0.5 : 1,
          cursor: props.busy ? "default" : "pointer",
          flexShrink: 0,
        }}
        hoverStyle={props.busy ? undefined : { backgroundColor: paletteToken("danger_hover") }}
        activeStyle={
          props.busy
            ? undefined
            : { backgroundColor: paletteToken("danger_hover"), ...pressScaleStyle(0.97) }
        }
        focusVisibleStyle={{
          outlineWidth: 2,
          outlineColor: paletteToken("accent"),
          outlineOffset: 1,
        }}
        onPress={props.busy ? undefined : props.onReauth}
      >
        <Text
          style={{
            fontSize: 10,
            fontWeight: "600",
            color: paletteToken("danger_fg"),
          }}
        >
          {t("accountsPage.reauthorize")}
        </Text>
      </View>
    </View>
  );
}

/**
 * 底部的订阅到期读数（卡片左下角）：上游给了到期时刻（`usage.subscriptionExpiresAt`）
 * 就读它，过了到期时刻读「已过期」。这家上游不报套餐期限、或还没读到额度时，这一格
 * 空着，不拿别的时间（登录、最近使用）顶替。
 */
export function AccountFooterMeta(props: { account: AccountView }): JSX.Element {
  const expiresAt = () => subscriptionExpiresAt(props.account);
  const dated = computed(() => expiresAt() !== null);
  // 到期读数是墙钟的函数（过了到期时刻换字）：订阅分钟沿，数值用当前时间现算（见
  // minuteClock.ts）；没有读数的卡片不占钟。
  const expired = computed(() => {
    const at = expiresAt();
    if (at === null) return false;
    void minuteNow();
    return at <= nowSecs();
  });
  const text = computed(() => {
    const at = expiresAt();
    if (at === null) return null;
    void minuteNow();
    return subscriptionText(at, nowSecs());
  });
  effect(() => (dated() ? acquireMinuteClock() : undefined));
  const color = () => (expired() ? paletteToken("danger") : paletteToken("fg_faint"));
  return (
    // 空着时留一个不占宽的占位：操作按钮靠两端的 `space-between` 靠右，少了左端会跑到左边去。
    <If when={dated()} else={<View style={{ flexShrink: 1, minWidth: 0 }} />}>
      <View
        testID={`acct-subscription-${props.account.id}`}
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 4,
          minWidth: 0,
        }}
      >
        <Icon name="badgeCheck" size={12} color={color()} />
        <Text
          style={{
            flexShrink: 1,
            minWidth: 0,
            numberOfLines: 1,
            textOverflow: "ellipsis",
            fontSize: 10,
            fontWeight: "400",
            color: color(),
            fontVariant: "tabular-nums",
          }}
        >
          {text()}
        </Text>
      </View>
    </If>
  );
}

/**
 * 账号快捷操作按钮组：切换（播放）/ 刷新 / 删除。切不了号的 agent（客户端的登录
 * 由它自己保管）切换键禁用，提示里说去哪里换账号。
 */
export function AccountActionButtons(props: {
  account: AccountView;
  /** 这张卡的 agent 在侧栏的名字：不可切号的提示里点名。 */
  agentName: string;
  serving: boolean;
  busy: boolean;
  refreshing: boolean;
  deleting: boolean;
  onRefresh: () => void;
  onActivate: () => void;
  onDelete: () => void;
}): JSX.Element {
  const switchable = () => canSwitch(props.account);
  const switchTip = () => {
    if (props.serving) return t("accountsPage.current");
    return switchable()
      ? t("accountsPage.switch")
      : tf("accountsPage.switchUnsupported", { agent: props.agentName });
  };
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 4,
        flexShrink: 0,
      }}
    >
      <ActionIconButton
        testID={`acct-switch-${props.account.id}`}
        icon={props.serving ? "checkCircle" : "play"}
        tip={switchTip()}
        color={switchable() || props.serving ? paletteToken("ok") : paletteToken("fg_muted")}
        disabled={props.serving || props.busy || !switchable()}
        activeHighlight={!props.serving && !props.busy && switchable()}
        onPress={props.onActivate}
      />

      <ActionIconButton
        testID={`acct-refresh-${props.account.id}`}
        icon="refresh"
        tip={t("common.refresh")}
        color={props.refreshing ? paletteToken("accent") : paletteToken("fg_muted")}
        disabled={props.busy || props.refreshing}
        spin={props.refreshing}
        resetKey={props.account.id}
        onPress={props.onRefresh}
      />

      <ActionIconButton
        testID={`acct-delete-${props.account.id}`}
        icon="trash"
        tip={t("common.delete")}
        color={props.deleting ? paletteToken("danger") : paletteToken("fg_muted")}
        dangerHover
        disabled={props.busy || props.refreshing}
        spin={props.deleting}
        resetKey={props.account.id}
        onPress={props.onDelete}
      />
    </View>
  );
}

function ActionIconButton(props: {
  testID: string;
  icon: IconName;
  tip: string;
  color: string;
  disabled: boolean;
  spin?: boolean;
  resetKey?: string;
  activeHighlight?: boolean;
  dangerHover?: boolean;
  onPress: () => void;
}): JSX.Element {
  return (
    <View tooltip={<Tip text={props.tip} />}>
      <View
        testID={props.testID}
        role="button"
        accessibilityLabel={props.tip}
        accessibilityState={{ disabled: props.disabled, busy: props.spin === true }}
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          width: 28,
          height: 28,
          borderRadius: 8,
          borderWidth: 1,
          ...(props.activeHighlight
            ? {
                borderColor: paletteToken("ok_border"),
                backgroundColor: paletteToken("ok_bg"),
              }
            : glassSurface("well")),
          opacity: props.disabled && !props.spin ? 0.48 : 1,
          cursor: props.disabled ? "default" : "pointer",
        }}
        hoverStyle={
          props.disabled
            ? undefined
            : props.dangerHover
              ? {
                  backgroundColor: paletteToken("danger_bg"),
                  borderColor: paletteToken("danger_border"),
                }
              : props.activeHighlight
                ? {
                    backgroundColor: paletteToken("ok_bg"),
                    borderColor: paletteToken("ok"),
                  }
                : {
                    backgroundColor: paletteToken("panel_hover"),
                    borderColor: paletteToken("edge"),
                  }
        }
        activeStyle={
          props.disabled
            ? undefined
            : props.dangerHover
              ? {
                  backgroundColor: paletteToken("danger_bg"),
                  borderColor: paletteToken("danger_border"),
                  ...pressScaleStyle(0.94),
                }
              : props.activeHighlight
                ? {
                    backgroundColor: paletteToken("ok_bg"),
                    borderColor: paletteToken("ok"),
                    ...pressScaleStyle(0.94),
                  }
                : {
                    backgroundColor: paletteToken("panel_hover"),
                    borderColor: paletteToken("edge"),
                    ...pressScaleStyle(0.94),
                  }
        }
        focusVisibleStyle={{
          outlineWidth: 2,
          outlineColor: paletteToken("accent"),
          outlineOffset: 1,
        }}
        onPress={props.disabled ? undefined : props.onPress}
      >
        <If
          when={props.spin !== undefined}
          else={<Icon name={props.icon} size={13} color={props.color} />}
        >
          <IconSpin
            name={props.icon}
            size={13}
            color={props.color}
            spin={props.spin === true}
            resetKey={props.resetKey}
          />
        </If>
      </View>
    </View>
  );
}
