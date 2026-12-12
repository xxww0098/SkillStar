// 单账号名片式额度卡与共享视觉原语（复选框、单行邮箱优先主标题、套餐徽章、当前标签、紧凑快捷操作）。
// 卡片结构：顶部单行（选择 + 品牌图标 + 邮箱优先主标题[中间省略 + 用户名 Tooltip] + 当前 + 套餐） /
// 按需重授权条 / 高通透次级细条名片舱 / 按需签到行 / 紧凑无分割线底栏。

import { Text, View, computed, effect, signal, type JSX } from "nsh";
import { AgentIcon } from "../../chrome/agentRail";
import { DragGrip } from "../../chrome/dragGrip";
import { IconSpin } from "../../chrome/feedback";
import { Icon, type IconName } from "../../chrome/icons";
import { pressScaleStyle } from "../../chrome/motion";
import { Tip } from "../../chrome/tooltip";
import { paletteToken } from "../../services/themeMode";
import { t, tf } from "../../services/translation";
import type { AccountReorderHandle } from "./accountDrag";
import {
  accountName,
  accountTitleTip,
  canSwitch,
  isApiKey,
  maskAccountText,
  nowSecs,
  planKind,
  planLabel,
  planOf,
  withAlpha,
  type PlanKind,
} from "./logic";
import { openAccountContextMenu } from "./accountContextMenu";
import {
  AgentBrandBackdrop,
  quotaActionButtonSurface,
  usageCardHover,
  usageCardSurface,
  usageCardToken,
  type UsageCardToken,
} from "./brandBackdrop";
import { CheckInRow } from "./checkIn";
import { acquireMinuteClock, minuteNow } from "./minuteClock";
import { QuotaArea } from "./meters";
import type { AccountView } from "./types";
import { subscriptionExpiresAt, subscriptionText } from "./windowPace";

/** 套餐徽章配色，全部来自语义 token 以兼容暗/亮主题对比度。 */
export function planColors(
  kind: PlanKind,
  onDark?: boolean,
): { bg: string; fg: string; border?: string } {
  const tok = (key: UsageCardToken) => (onDark ? usageCardToken(key) : paletteToken(key));
  switch (kind) {
    case "ultra":
      return {
        bg: tok("amber_bg"),
        fg: tok("amber_fg"),
        border: tok("amber_border"),
      };
    case "ultra_lite":
      return {
        bg: tok("info_bg"),
        fg: tok("info"),
        border: tok("info_border"),
      };
    case "pro":
      return {
        bg: tok("accent"),
        fg: tok("on_accent"),
      };
    case "pro_lite":
      return {
        bg: tok("accent_soft"),
        fg: tok("accent_fg"),
        border: tok("accent_soft_edge"),
      };
    case "plus":
      return {
        bg: tok("ok_bg"),
        fg: tok("ok"),
        border: tok("ok_border"),
      };
    case "lite":
      return {
        bg: tok("cyan_bg"),
        fg: tok("cyan"),
        border: tok("cyan_border"),
      };
    case "team":
      return {
        bg: withAlpha(tok("violet"), 0.14),
        fg: tok("violet_fg"),
        border: withAlpha(tok("violet"), 0.28),
      };
    case "enterprise":
      return {
        bg: tok("warn_bg"),
        fg: tok("warn"),
        border: tok("warn_border"),
      };
    case "free":
    case "none":
      return {
        bg: onDark ? "rgba(255, 255, 255, 0.10)" : tok("well"),
        fg: tok("fg_muted"),
        border: onDark ? "rgba(255, 255, 255, 0.16)" : tok("border"),
      };
  }
}

/** 单行邮箱优先主标题（支持无邮箱回退、中间省略截断与用户名悬停提示），供三态视图共用。 */
export function AccountTitleText(props: {
  account: AccountView;
  masked: boolean;
  fontSize: number;
  onDark?: boolean;
}): JSX.Element {
  const raw = () => accountName(props.account);
  const label = () => (raw() ? maskAccountText(raw(), props.masked) : t("accountsPage.noEmail"));
  const tip = () => accountTitleTip(props.account, props.masked);
  const color = () =>
    raw()
      ? props.onDark
        ? usageCardToken("fg")
        : paletteToken("fg")
      : props.onDark
        ? usageCardToken("fg_muted")
        : paletteToken("fg_muted");

  return (
    <View
      tooltip={tip() !== null ? <Tip text={tip()!} /> : undefined}
      style={{ flexShrink: 1, minWidth: 0 }}
    >
      <Text
        testID={`acct-name-${props.account.id}`}
        style={{
          numberOfLines: 1,
          textOverflow: "ellipsis-middle",
          fontSize: props.fontSize,
          fontWeight: "600",
          color: color(),
        }}
      >
        {label()}
      </Text>
    </View>
  );
}

/** 网格视图单账号名片式额度卡。 */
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
        gap: 6,
        width: props.cardWidth,
        paddingTop: 10,
        paddingBottom: 9,
        paddingHorizontal: 12,
        borderRadius: 12,
        borderWidth: 1,
        ...usageCardSurface(props.selected, props.serving, props.account.agent),
        overflow: "hidden",
      }}
      hoverStyle={usageCardHover(props.selected, props.serving, props.account.agent)}
    >
      <AgentBrandBackdrop
        agentId={props.account.agent}
        testID={`acct-backdrop-${props.account.id}`}
      />

      <If when={props.reorder != null}>
        <View
          style={{
            position: "absolute",
            left: 2,
            top: 11,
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
      </View>

      <If when={props.account.requiresReauth}>
        <ReauthRow
          id={props.account.id}
          apiKey={isApiKey(props.account)}
          busy={props.busy}
          onReauth={props.onReauth}
          onDark
        />
      </If>

      <QuotaArea
        agentId={props.account.agent}
        frostedOffsetTop={props.account.requiresReauth ? 74 : 34}
        usage={props.account.usage}
        testID={`acct-quota-${props.account.id}`}
        onUseResetCard={
          props.account.supportsResetCard === true ? props.onUseResetCard : undefined
        }
        busy={() => props.busy}
      />

      <If when={props.account.supportsCheckIn === true}>
        <CheckInRow
          account={() => props.account}
          busy={props.busy}
          onDark
          onCheckIn={props.onCheckIn}
          onToggleAuto={props.onToggleAutoCheckIn}
        />
      </If>

      {/* 精致名片底栏：省去横跨整卡的分割线，按钮收至 22pt 通透胶囊 */}
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 6,
          paddingTop: 3,
        }}
      >
        <AccountFooterMeta account={props.account} onDark />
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
          onDark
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
        gap: 5,
        minWidth: 0,
      }}
    >
      <SelectCheckbox
        testID={`acct-select-${props.account.id}`}
        checked={props.selected}
        label={accountName(props.account) || t("accountsPage.noEmail")}
        onPress={props.onToggleSelect}
        onDark
      />

      <AgentIcon
        testID={`acct-agent-icon-${props.account.id}`}
        id={props.account.agent}
        size={14}
        dark
      />

      <AccountTitleText
        account={props.account}
        masked={props.masked}
        fontSize={13}
        onDark
      />

      <If when={props.serving}>
        <ServingBadge id={props.account.id} onDark />
      </If>

      <If when={Boolean(props.account.usage?.error)}>
        <QuotaErrorBadge id={props.account.id} error={props.account.usage?.error ?? ""} onDark />
      </If>

      <View
        style={{
          marginLeft: "auto",
          flexShrink: 0,
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 4,
        }}
      >
        <CredentialKindBadge id={props.account.id} account={props.account} onDark />
        <PlanBadge id={props.account.id} account={props.account} onDark />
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
  onDark?: boolean;
}): JSX.Element {
  const tok = (key: UsageCardToken) => (props.onDark ? usageCardToken(key) : paletteToken(key));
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
        width: 18,
        height: 18,
        borderRadius: 5,
        flexShrink: 0,
        cursor: "pointer",
      }}
      hoverStyle={{ backgroundColor: props.onDark ? "rgba(255, 255, 255, 0.10)" : tok("panel_hover") }}
      activeStyle={{
        backgroundColor: props.onDark ? "rgba(255, 255, 255, 0.12)" : tok("panel_hover"),
        ...pressScaleStyle(0.94),
      }}
      focusVisibleStyle={{
        outlineWidth: 2,
        outlineColor: tok("accent"),
        outlineOffset: 1,
      }}
      onPress={props.onPress}
    >
      <Icon
        name={props.checked ? "squareCheck" : "square"}
        size={14}
        color={props.checked ? tok("accent") : tok("fg_faint")}
      />
    </View>
  );
}

/** 绿色「当前」生效标签。 */
export function ServingBadge(props: { id: string; compact?: boolean; onDark?: boolean }): JSX.Element {
  const tok = (key: UsageCardToken) => (props.onDark ? usageCardToken(key) : paletteToken(key));
  return (
    <View
      testID={`acct-current-${props.id}`}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        paddingHorizontal: props.compact ? 5 : 6,
        height: props.compact ? 17 : 18,
        borderRadius: 999,
        borderWidth: 1,
        borderColor: tok("ok_border"),
        backgroundColor: tok("ok_bg"),
        flexShrink: 0,
      }}
    >
      <Text
        style={{
          fontSize: 10,
          fontWeight: "600",
          color: tok("ok"),
        }}
      >
        {t("accountsPage.current")}
      </Text>
    </View>
  );
}

/**
 * 凭据种类徽章：这一行是粘贴进来的 API key，不是浏览器登录得来的。只有 API key 的行才出
 * （登录是常态，不标）。中性的灰白胶囊，不与套餐徽章的配色抢眼。
 */
export function CredentialKindBadge(props: {
  id: string;
  account: AccountView;
  compact?: boolean;
  onDark?: boolean;
}): JSX.Element {
  const apiKey = computed(() => isApiKey(props.account));
  const tok = (key: UsageCardToken) => (props.onDark ? usageCardToken(key) : paletteToken(key));
  return (
    <If when={apiKey()}>
      <View
        testID={`acct-credential-${props.id}`}
        tooltip={<Tip text={t("accountsPage.apiKeyBadgeTip")} />}
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          paddingHorizontal: props.compact ? 5 : 6,
          height: props.compact ? 17 : 18,
          borderRadius: 999,
          backgroundColor: "rgba(255, 255, 255, 0.10)",
          flexShrink: 0,
        }}
      >
        <Text
          style={{
            fontSize: 10,
            fontWeight: "600",
            letterSpacing: 0.3,
            color: tok("fg_muted"),
          }}
        >
          API key
        </Text>
      </View>
    </If>
  );
}

/** 套餐徽章：顶档（Max / Ultra / Heavy / Pro Max）、次顶（Ultra 5X / Pro+）、pro、plus、lite、team、enterprise、free 各上一色。 */
export function PlanBadge(props: {
  id: string;
  account: AccountView;
  compact?: boolean;
  onDark?: boolean;
}): JSX.Element {
  const plan = computed(() => planOf(props.account));
  const kind = computed(() => planKind(plan()));
  const colors = () => planColors(kind(), props.onDark);

  return (
    <If when={plan() !== ""}>
      <View
        testID={`acct-plan-${props.id}`}
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          paddingHorizontal: props.compact ? 5 : 6,
          height: props.compact ? 17 : 18,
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
            letterSpacing: 0.3,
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
export function QuotaErrorBadge(props: { id: string; error: string; onDark?: boolean }): JSX.Element {
  const tok = (key: UsageCardToken) => (props.onDark ? usageCardToken(key) : paletteToken(key));
  return (
    <View tooltip={<Tip text={`${t("accountsPage.quotaFailed")}: ${props.error}`} />}>
      <View
        testID={`acct-quota-error-${props.id}`}
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          width: 18,
          height: 18,
          borderRadius: 999,
          borderWidth: 1,
          borderColor: tok("danger_border"),
          backgroundColor: tok("danger_bg"),
          flexShrink: 0,
        }}
      >
        <Icon name="alertTriangle" size={10} color={tok("danger")} />
      </View>
    </View>
  );
}

/**
 * 登录凭据失效提示与重新授权按钮。API key 的行说的是「API key 已失效 / 重新粘贴」：key
 * 不走浏览器授权，失效了只能再贴一枚（`state.reauth` 对它开的是粘贴页）。
 */
export function ReauthRow(props: {
  id: string;
  /** 这一行是 API key：两句都换成粘贴的说法。 */
  apiKey?: boolean;
  busy: boolean;
  onReauth: () => void;
  onDark?: boolean;
}): JSX.Element {
  const tok = (key: UsageCardToken) => (props.onDark ? usageCardToken(key) : paletteToken(key));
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
        gap: 8,
        paddingVertical: 5,
        paddingHorizontal: 8,
        borderRadius: 8,
        borderWidth: 1,
        borderColor: tok("danger_border"),
        backgroundColor: tok("danger_bg"),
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
        <Icon name="alertTriangle" size={12} color={tok("danger")} />
        <Text
          style={{
            flexShrink: 1,
            minWidth: 0,
            numberOfLines: 1,
            textOverflow: "ellipsis",
            fontSize: 10,
            fontWeight: "600",
            color: tok("danger_fg"),
          }}
        >
          {copy().needed}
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
          backgroundColor: tok("danger_bg"),
          opacity: props.busy ? 0.5 : 1,
          cursor: props.busy ? "default" : "pointer",
          flexShrink: 0,
        }}
        hoverStyle={props.busy ? undefined : { backgroundColor: tok("danger_hover") }}
        activeStyle={
          props.busy
            ? undefined
            : { backgroundColor: tok("danger_hover"), ...pressScaleStyle(0.97) }
        }
        focusVisibleStyle={{
          outlineWidth: 2,
          outlineColor: tok("accent"),
          outlineOffset: 1,
        }}
        onPress={props.busy ? undefined : props.onReauth}
      >
        <Text
          style={{
            fontSize: 10,
            fontWeight: "600",
            color: tok("danger_fg"),
          }}
        >
          {copy().action}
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
export function AccountFooterMeta(props: { account: AccountView; onDark?: boolean }): JSX.Element {
  const tok = (key: UsageCardToken) => (props.onDark ? usageCardToken(key) : paletteToken(key));
  const expiresAt = () => subscriptionExpiresAt(props.account);
  const dated = computed(() => expiresAt() !== null);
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
  const color = () => (expired() ? tok("danger") : tok("fg_faint"));
  return (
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
 * 账号快捷操作按钮组：切换（播放）/ 刷新 / 删除。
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
  onDark?: boolean;
}): JSX.Element {
  const tok = (key: UsageCardToken) => (props.onDark ? usageCardToken(key) : paletteToken(key));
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
        color={switchable() || props.serving ? tok("ok") : tok("fg_muted")}
        disabled={props.serving || props.busy || !switchable()}
        activeHighlight={!props.serving && !props.busy && switchable()}
        onDark={props.onDark}
        onPress={props.onActivate}
      />

      <ActionIconButton
        testID={`acct-refresh-${props.account.id}`}
        icon="refresh"
        tip={t("common.refresh")}
        color={props.refreshing ? tok("accent_fg") : tok("fg_muted")}
        disabled={props.busy || props.refreshing}
        spin={props.refreshing}
        resetKey={props.account.id}
        onDark={props.onDark}
        onPress={props.onRefresh}
      />

      <ActionIconButton
        testID={`acct-delete-${props.account.id}`}
        icon="trash"
        tip={t("common.delete")}
        color={props.deleting ? tok("danger") : tok("fg_muted")}
        dangerHover
        disabled={props.busy || props.refreshing}
        spin={props.deleting}
        resetKey={props.account.id}
        onDark={props.onDark}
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
  onDark?: boolean;
  onPress: () => void;
}): JSX.Element {
  const tok = (key: UsageCardToken) => (props.onDark ? usageCardToken(key) : paletteToken(key));
  const size = () => (props.onDark ? 22 : 28);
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
          width: size(),
          height: size(),
          borderRadius: props.onDark ? 6 : 8,
          borderWidth: 1,
          ...(props.activeHighlight
            ? {
                borderColor: tok("ok_border"),
                backgroundColor: tok("ok_bg"),
              }
            : props.onDark
              ? quotaActionButtonSurface()
              : {
                  borderColor: paletteToken("border_soft"),
                  backgroundColor: paletteToken("well"),
                }),
          opacity: props.disabled && !props.spin ? 0.44 : 1,
          cursor: props.disabled ? "default" : "pointer",
        }}
        hoverStyle={
          props.disabled
            ? undefined
            : props.dangerHover
              ? {
                  backgroundColor: tok("danger_bg"),
                  borderColor: tok("danger_border"),
                }
              : props.activeHighlight
                ? {
                    backgroundColor: tok("ok_hover"),
                    borderColor: tok("ok"),
                  }
                : {
                    backgroundColor: props.onDark
                      ? "rgba(255, 255, 255, 0.12)"
                      : tok("panel_hover"),
                    borderColor: tok("edge"),
                  }
        }
        activeStyle={
          props.disabled
            ? undefined
            : props.dangerHover
              ? {
                  backgroundColor: tok("danger_bg"),
                  borderColor: tok("danger_border"),
                  ...pressScaleStyle(0.94),
                }
              : props.activeHighlight
                ? {
                    backgroundColor: tok("ok_hover"),
                    borderColor: tok("ok"),
                    ...pressScaleStyle(0.94),
                  }
                : {
                    backgroundColor: props.onDark
                      ? "rgba(255, 255, 255, 0.14)"
                      : tok("panel_hover"),
                    borderColor: tok("edge"),
                    ...pressScaleStyle(0.94),
                  }
        }
        focusVisibleStyle={{
          outlineWidth: 2,
          outlineColor: tok("accent"),
          outlineOffset: 1,
        }}
        onPress={props.disabled ? undefined : props.onPress}
      >
        <If
          when={props.spin !== undefined}
          else={<Icon name={props.icon} size={props.onDark ? 11 : 13} color={props.color} />}
        >
          <IconSpin
            name={props.icon}
            size={props.onDark ? 11 : 13}
            color={props.color}
            spin={props.spin === true}
            resetKey={props.resetKey}
          />
        </If>
      </View>
    </View>
  );
}
