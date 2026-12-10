// 账号页列表视图：基于 <List> 虚拟化，紧凑表格式单行展示多窗口进度条、订阅到期（上游没给就空着）
// 与操作列，支持按行一维上下拖拽重排。

import { List, Text, View, computed, signal, type JSX, type ListRef } from "nsh";
import { AgentIcon } from "../../chrome/agentRail";
import { DragGrip } from "../../chrome/dragGrip";
import { glassDividerColor, glassHover, glassSurface } from "../../chrome/liquidGlass";
import { paletteToken } from "../../services/themeMode";
import { t } from "../../services/translation";
import { createListAccountDrag, type AccountReorderHandle } from "./accountDrag";
import {
  AccountActionButtons,
  AccountFooterMeta,
  LoginSubline,
  PlanBadge,
  QuotaErrorBadge,
  ReauthRow,
  SelectCheckbox,
  ServingBadge,
} from "./card";
import { CheckInRow } from "./checkIn";
import { accountName, hasQuota, maskAccountText, resetCardCount, windowOrder } from "./logic";
import { ResetCardCount } from "./resetCard";
import { useResetCardTip } from "./resetCardTip";
import { WindowMeter } from "./usageMeter";
import {
  ExtrasLine,
  openSlotContextMenu,
  useListLanding,
  useSlotFlags,
  useViewLookups,
  type AccountsViewProps,
  type SlotContext,
} from "./views";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
/** 列表行的每个窗口读数：至少 180px 宽才放得下条内倒计时，放得下就并排，放不下换行。 */
const LIST_METER_STYLE = { flex: "1 1 180px", minWidth: 180, maxWidth: 260 } as const;

/** 列表视图：基于 <List> 虚拟化，紧凑表格式单行展示多窗口进度条、订阅到期（上游没给就空着）与操作列。 */
export function AccountListView(props: AccountsViewProps): JSX.Element {
  const listRef = signal<ListRef | null>(null);
  const { selectedSet, refreshingSet } = useViewLookups(props);
  const drag = createListAccountDrag({
    agentId: () => props.agentId,
    accounts: () => props.accounts,
    onReorder: () => props.onReorder,
  });

  useListLanding({
    listRef,
    props,
    rowIndexOf: (accountId) => props.accounts.findIndex((acct) => acct.id === accountId),
  });

  return (
    <View
      testID="acct-list-view"
      onMouseMove={drag.onMouseMove}
      style={{
        display: "flex",
        flexDirection: "column",
        flex: 1,
        minHeight: 0,
        width: "100%",
        borderRadius: 14,
        borderWidth: 1,
        ...glassSurface("card"),
        overflow: "hidden",
      }}
    >
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 12,
          height: 36,
          flexShrink: 0,
          paddingHorizontal: 14,
          backgroundColor: paletteToken("well"),
          borderBottomWidth: 1,
          borderBottomColor: glassDividerColor(),
        }}
      >
        <View style={{ width: 22, flexShrink: 0 }} />
        <Text
          style={{
            flex: 2.2,
            minWidth: 180,
            fontSize: 10,
            fontWeight: "600",
            color: paletteToken("fg_muted"),
          }}
        >
          {t("accountsPage.colAccount")}
        </Text>
        <Text
          style={{
            flex: 3,
            minWidth: 220,
            fontSize: 10,
            fontWeight: "600",
            color: paletteToken("fg_muted"),
          }}
        >
          {t("accountsPage.colQuota")}
        </Text>
        <Text
          style={{
            width: 116,
            flexShrink: 0,
            fontSize: 10,
            fontWeight: "600",
            color: paletteToken("fg_muted"),
          }}
        >
          {t("accountsPage.colSubscription")}
        </Text>
        <Text
          style={{
            width: 100,
            flexShrink: 0,
            textAlign: "right",
            fontSize: 10,
            fontWeight: "600",
            color: paletteToken("fg_muted"),
          }}
        >
          {t("accountsPage.colActions")}
        </Text>
      </View>

      <List
        ref={(node) => listRef.set(node)}
        testID="acct-scroll"
        each={props.accounts}
        keyExtractor={(acct) => acct.id}
        estimatedItemSize={64}
        smoothWheel
        wheelLineHeight={WHEEL_LINE_HEIGHT}
        scrollEventThrottle={32}
        style={{ width: "100%", flex: 1, minHeight: 0 }}
      >
        {(acct) => (
          <View
            onLayout={(e) => drag.recordHeight(acct().id, e.bounds.size.height)}
            style={{
              width: "100%",
              ...drag.slotWrapStyle(acct().id),
            }}
          >
            <View
              style={{
                width: "100%",
                ...drag.slotLiftStyle(acct().id),
              }}
            >
              <AccountListRow
                account={acct}
                selectedSet={selectedSet}
                refreshingSet={refreshingSet}
                props={props}
                reorder={drag.handleFor(acct().id)}
              />
            </View>
          </View>
        )}
      </List>
    </View>
  );
}

function AccountListRow(slot: SlotContext & { reorder?: AccountReorderHandle | null }): JSX.Element {
  const aimed = signal(false);
  const flags = useSlotFlags(slot);
  const { serving, selected, refreshing, deleting, busy } = flags;
  const quotaAvailable = computed(() => hasQuota(slot.account().usage));
  const windows = computed(() =>
    slot.account().usage ? windowOrder(slot.account().usage!.windows) : [],
  );
  const resetCards = computed(() => resetCardCount(slot.account().usage));
  const resetTip = useResetCardTip(() => slot.account().usage);
  // 能花卡的账号，「N 张」那枚才是入口；不能花的（只读的那几家）不给，那一枚只是读数。
  const useResetCard = (): (() => void) | undefined =>
    slot.account().supportsResetCard === true
      ? () => slot.props.onUseResetCard(slot.account().id)
      : undefined;
  const creditsOnly = computed(
    () =>
      Boolean(slot.account().usage) &&
      slot.account().usage!.windows.length === 0 &&
      (Boolean(slot.account().usage!.credits) || resetCards() !== null),
  );
  const emptyError = () => (slot.account().usage?.error ?? "").trim();

  return (
    <View
      testID={`acct-card-${slot.account().id}`}
      accessibilityState={{ busy: refreshing() || deleting() }}
      accessibilityHint={slot.reorder != null ? t("accountsPage.reorderHint") : undefined}
      pan={slot.reorder != null ? slot.reorder.pan : undefined}
      panActivation={slot.reorder != null ? slot.reorder.panActivation : undefined}
      desktop={slot.reorder != null ? { windowDrag: false } : undefined}
      onMouseEnter={() => aimed.set(true)}
      onMouseLeave={() => aimed.set(false)}
      onPanStart={slot.reorder != null ? slot.reorder.onPanStart : undefined}
      onPanEnd={slot.reorder != null ? slot.reorder.onPanEnd : undefined}
      onContextMenu={(e) => openSlotContextMenu(e, slot, flags)}
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 12,
        minHeight: 56,
        paddingHorizontal: 14,
        paddingVertical: 10,
        borderBottomWidth: 1,
        borderBottomColor: glassDividerColor(),
        backgroundColor: slot.reorder?.held()
          ? paletteToken("card")
          : selected()
            ? paletteToken("card_active")
            : "transparent",
        cursor:
          slot.reorder == null
            ? undefined
            : slot.reorder.held()
              ? "grabbing"
              : "grab",
      }}
      hoverStyle={
        slot.reorder?.held()
          ? undefined
          : selected()
            ? { backgroundColor: paletteToken("card_active_hover") }
            : glassHover("ghost")
      }
    >
      <If when={slot.reorder != null}>
        <View
          style={{
            position: "absolute",
            left: 3,
            top: 0,
            bottom: 0,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            pointerEvents: "none",
          }}
        >
          <DragGrip
            testID={`acct-grip-${slot.account().id}`}
            shown={() =>
              (slot.reorder?.held() ?? false) ||
              (aimed() && !(slot.reorder?.anyDragging() ?? false))
            }
          />
        </View>
      </If>

      <SelectCheckbox
        testID={`acct-select-${slot.account().id}`}
        checked={selected()}
        label={accountName(slot.account()) || t("accountsPage.noUsername")}
        onPress={() => slot.props.onToggleSelect(slot.account().id)}
      />

      <View
        style={{
          display: "flex",
          flexDirection: "column",
          gap: 2,
          flex: 2.2,
          minWidth: 180,
        }}
      >
        <View
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 6,
            minWidth: 0,
          }}
        >
          <AgentIcon
            testID={`acct-agent-icon-${slot.account().id}`}
            id={slot.account().agent}
            size={14}
          />
          <Text
            testID={`acct-name-${slot.account().id}`}
            style={{
              flexShrink: 1,
              minWidth: 0,
              numberOfLines: 1,
              textOverflow: "ellipsis",
              fontSize: 12,
              fontWeight: "600",
              color: paletteToken("fg"),
            }}
          >
            {accountName(slot.account())
              ? maskAccountText(accountName(slot.account()), slot.props.masked)
              : t("accountsPage.noUsername")}
          </Text>
          <If when={serving()}>
            <ServingBadge id={slot.account().id} compact />
          </If>
          <PlanBadge id={slot.account().id} account={slot.account()} compact />
          <If when={Boolean(slot.account().usage?.error)}>
            <QuotaErrorBadge id={slot.account().id} error={slot.account().usage?.error ?? ""} />
          </If>
        </View>
        <LoginSubline account={slot.account()} masked={slot.props.masked} compact />
        <If when={slot.account().supportsCheckIn === true}>
          <CheckInRow
            account={slot.account}
            busy={busy()}
            compact
            onCheckIn={() => slot.props.onCheckIn(slot.account().id)}
            onToggleAuto={(enabled) => slot.props.onToggleAutoCheckIn(slot.account().id, enabled)}
          />
        </If>
      </View>

      <View style={{ flex: 3, minWidth: 220 }}>
        <If
          when={slot.account().requiresReauth}
          else={
            <If
              when={quotaAvailable()}
              else={
                <Text
                  style={{
                    fontSize: 10,
                    color:
                      emptyError().length > 0
                        ? paletteToken("danger_fg")
                        : paletteToken("fg_faint"),
                    numberOfLines: 1,
                    textOverflow: "ellipsis",
                  }}
                >
                  {emptyError() || t("accountsPage.noQuota")}
                </Text>
              }
            >
              <If
                when={creditsOnly()}
                else={
                  <View
                    style={{
                      display: "flex",
                      flexDirection: "row",
                      alignItems: "center",
                      flexWrap: "wrap",
                      gap: 10,
                    }}
                  >
                    <Each of={windows()} key="index">
                      {(w) => (
                        <View style={LIST_METER_STYLE}>
                          <WindowMeter window={w} />
                        </View>
                      )}
                    </Each>
                    <If when={resetCards() !== null}>
                      <ResetCardCount
                        look="chip"
                        testID="acct-reset-cards"
                        count={() => resetCards()!}
                        tip={resetTip}
                        onUse={useResetCard()}
                        busy={() => busy()}
                      />
                    </If>
                  </View>
                }
              >
                <ExtrasLine
                  account={slot.account}
                  separator=" · "
                  onUseResetCard={useResetCard()}
                  busy={() => busy()}
                />
              </If>
            </If>
          }
        >
          <ReauthRow
            id={slot.account().id}
            busy={busy()}
            onReauth={() => slot.props.onReauth(slot.account().id)}
          />
        </If>
      </View>

      <View style={{ width: 116, flexShrink: 0 }}>
        <AccountFooterMeta account={slot.account()} />
      </View>

      <View
        style={{
          display: "flex",
          flexDirection: "row",
          justifyContent: "flex-end",
          width: 100,
          flexShrink: 0,
        }}
      >
        <AccountActionButtons
          account={slot.account()}
          agentName={slot.props.agentName}
          serving={serving()}
          busy={busy()}
          refreshing={refreshing()}
          deleting={deleting()}
          onRefresh={() => slot.props.onRefresh(slot.account().id)}
          onActivate={() => slot.props.onActivate(slot.account().id)}
          onDelete={() => slot.props.onDelete(slot.account().id)}
        />
      </View>
    </View>
  );
}
