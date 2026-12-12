// 账号页多视图（网格 / 列表 / 紧凑）；状态占位与骨架见 states.tsx。
// 三态视图均走 nsh <List> 行虚拟化 + 按 index/id 复用的 <Each>，并按行级 computed 收窄信号扇出，
// 勾选/单卡刷新/后台更新只刷新受影响卡片的局部绑定，不再整表重建。

import {
  List,
  Text,
  View,
  computed,
  effect,
  signal,
  type Accessor,
  type ContextMenuEvent,
  type JSX,
  type ListRef,
} from "nsh";
import { AgentIcon } from "../../chrome/agentRail";
import { columnsFor, packCardRows } from "../../chrome/cardShell";
import { DragGrip } from "../../chrome/dragGrip";
import { TipLines } from "../../chrome/tooltip";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
import { CARD_GAP, CARD_ROW_W, PAGE_PAD, QUOTA_CARD_W, SKILL_CARD_W } from "../../layout";
import { paletteToken } from "../../services/themeMode";
import { t } from "../../services/translation";
import { createPaneWidth } from "../../shell/nav";
import { createGridAccountDrag, type AccountReorderHandle } from "./accountDrag";
import {
  AgentBrandBackdrop,
  quotaChipSurface,
  usageCardHover,
  usageCardSurface,
  usageCardToken,
} from "./brandBackdrop";
import {
  AccountActionButtons,
  AccountCard,
  AccountFooterMeta,
  AccountTitleText,
  CredentialKindBadge,
  PlanBadge,
  QuotaErrorBadge,
  ReauthRow,
  SelectCheckbox,
  ServingBadge,
} from "./card";
import {
  accountName,
  formatCreditValue,
  hasQuota,
  isApiKey,
  percentText,
  remainingTone,
  resetCardCount,
  windowLabel,
  windowOrder,
} from "./logic";
import { readingRows, readingText } from "./money";
import { openAccountContextMenu } from "./accountContextMenu";
import { CheckInRow } from "./checkIn";
import { ResetCardCount } from "./resetCard";
import { useResetCardTip } from "./resetCardTip";
import { toneColor } from "./usageMeter";
import type { AccountView, UsageWindow } from "./types";

export interface AccountsViewProps {
  active?: () => boolean;
  accounts: AccountView[];
  agentId?: string;
  /** 当前 agent 在侧栏的名字：不可切号的切换提示里点名。 */
  agentName: string;
  servingId: string | null;
  busyId: string | null;
  batchBusy: boolean;
  refreshingIds: string[];
  deletingId: string | null;
  selectedIds: string[];
  masked: boolean;
  onToggleSelect: (id: string) => void;
  onRefresh: (id: string) => void;
  onActivate: (id: string) => void;
  onDelete: (id: string) => void;
  onReauth: (id: string) => void;
  /** 现在问一遍并领今天的签到（卡片与列表视图的签到行）。 */
  onCheckIn: (id: string) => void;
  onToggleAutoCheckIn: (id: string, enabled: boolean) => void;
  /** 花掉一张重置卡：卡上「N 张」那枚能按时才有入口，点了先过共享确认卡。 */
  onUseResetCard: (id: string) => void;
  /** 拖动同 Agent 下账号卡片后的索引重排回调（工作台网格 / 紧凑 / 列表视图共用）。 */
  onReorder?: (from: number, to: number) => void;
  /**
   * 壳层跳转要落到的那张卡（`state.revealAccountId`）：列表把它所在的行滚进视口后
   * 调 `onRevealed` 交回这一次请求。
   */
  revealAccountId?: string | null;
  onRevealed?: () => void;
}

const EMPTY_SET: ReadonlySet<string> = new Set();

/**
 * 列表停在哪儿，两条规则写在同一个 effect 里，免得两个 effect 抢同一次滚动：
 * 换 agent 回到顶上；壳层的跳转（托盘下拉窗的「N 项需关注」）指到哪张卡
 * （`props.revealAccountId`），就把那一行滚进视口。请求一处理就交回（`onRevealed`），
 * 之后的刷新、排序不会再把列表拉回去；那张卡已经不在列表里时，就当一次普通的换 agent。
 */
export function useListLanding(opts: {
  listRef: Accessor<ListRef | null>;
  props: AccountsViewProps;
  rowIndexOf: (accountId: string) => number;
  uniformHeight?: Accessor<number>;
}): void {
  let seenAgent = false;
  let lastAgent: string | undefined;
  let settleTarget: {
    index: number;
    baseHeight: number;
    accounts: readonly AccountView[];
  } | null = null;
  effect(() => {
    const agent = opts.props.agentId;
    const accounts = opts.props.accounts;
    const agentChanged = !seenAgent || agent !== lastAgent;
    seenAgent = true;
    lastAgent = agent;
    const list = opts.listRef();
    const target = opts.props.revealAccountId ?? null;
    if (target !== null) {
      // 列表还没挂上（ref 未就绪）：请求先留着，等它挂上、这一趟重跑再处理。
      if (list === null) return;
      opts.props.onRevealed?.();
      const index = opts.rowIndexOf(target);
      if (index >= 0) {
        settleTarget = opts.uniformHeight
          ? { index, baseHeight: opts.uniformHeight(), accounts }
          : null;
        list.scrollToIndex({ index, animated: false });
        return;
      }
    }
    if (agentChanged || (settleTarget !== null && settleTarget.accounts !== accounts)) {
      settleTarget = null;
    }
    if (agentChanged) list?.scrollToOffset({ offset: 0, animated: false });
  });
  if (opts.uniformHeight) {
    const uniformHeight = opts.uniformHeight;
    effect(() => {
      const height = uniformHeight();
      if (settleTarget === null || height <= settleTarget.baseHeight) return;
      const { index } = settleTarget;
      settleTarget = null;
      opts.listRef()?.scrollToIndex({ index, animated: false });
    });
  }
}

function creditsSummary(account: AccountView, separator: string): string | null {
  const credits = account.usage?.credits;
  if (!credits) return null;
  return `${credits.label}${separator}${formatCreditValue(credits, t("accountsPage.unlimited"))}`;
}

/**
 * 只有点数、金额读数与重置卡的账号：并成一行，重置卡的过期时刻按类分行挂在提示里。金额读数
 * （钱包与花费的账号，如 DeepSeek）一句一行读数：列表视图用分隔符（` · `）把几句连成一句，
 * 放不下整块换行；紧凑视图的分隔符是空格，几句各成一体、整句换行——连成一句会在窄卡上被
 * 裁掉后半句。这家能花卡时重置卡那一段就是花卡的入口（与别处的「N 张」同一枚）；给了
 * `onUseResetCard` 才有。
 */
export function ExtrasLine(props: {
  account: Accessor<AccountView>;
  separator: string;
  onUseResetCard?: () => void;
  busy?: () => boolean;
  onDark?: boolean;
}): JSX.Element {
  const tip = useResetCardTip(() => props.account().usage);
  const credits = computed(() => creditsSummary(props.account(), props.separator));
  const readings = computed(() => readingRows(props.account().usage).map(readingText));
  const resetCards = computed(() => resetCardCount(props.account().usage));
  // 分隔符里有没有看得见的字：有就连成一句（列表视图的「·」），没有就各成一体（紧凑视图）。
  const joint = props.separator.trim();
  const line = () => readings().join(props.separator);
  const muted = () => (props.onDark ? usageCardToken("fg_muted") : paletteToken("fg_muted"));
  return (
    <View
      tooltip={tip() === null ? undefined : <TipLines lines={tip()!} />}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        flexWrap: "wrap",
        minWidth: 0,
      }}
    >
      <If when={credits() !== null}>
        <Text style={{ fontSize: 10, color: muted() }}>
          {resetCards() === null && readings().length === 0
            ? credits()!
            : `${credits()!}${props.separator}`}
        </Text>
      </If>
      <If
        when={readings().length > 0 && joint.length > 0}
        else={
          <If when={readings().length > 0}>
            <View
              testID="acct-readings"
              style={{
                display: "flex",
                flexDirection: "row",
                flexWrap: "wrap",
                alignItems: "center",
                columnGap: 5,
                rowGap: 2,
                minWidth: 0,
                maxWidth: "100%",
              }}
            >
              <Each of={readings()} key="index">
                {(reading) => (
                  <Text
                    style={{
                      fontSize: 10,
                      color: muted(),
                      flexShrink: 1,
                      minWidth: 0,
                      maxWidth: "100%",
                    }}
                  >
                    {reading()}
                  </Text>
                )}
              </Each>
            </View>
          </If>
        }
      >
        <Text
          testID="acct-readings"
          style={{ fontSize: 10, color: muted(), flexShrink: 1, minWidth: 0 }}
        >
          {resetCards() === null ? line() : `${line()}${props.separator}`}
        </Text>
      </If>
      <If when={resetCards() !== null}>
        <ResetCardCount
          look="inline"
          testID="acct-reset-cards"
          count={() => resetCards()!}
          onUse={props.onUseResetCard}
          busy={props.busy}
          onDark={props.onDark}
        />
      </If>
    </View>
  );
}

export function useViewLookups(props: AccountsViewProps) {
  const selectedSet = computed<ReadonlySet<string>>(() =>
    props.selectedIds.length === 0 ? EMPTY_SET : new Set(props.selectedIds),
  );
  const refreshingSet = computed<ReadonlySet<string>>(() =>
    props.refreshingIds.length === 0 ? EMPTY_SET : new Set(props.refreshingIds),
  );
  return { selectedSet, refreshingSet };
}

export interface SlotContext {
  account: Accessor<AccountView>;
  selectedSet: Accessor<ReadonlySet<string>>;
  refreshingSet: Accessor<ReadonlySet<string>>;
  props: AccountsViewProps;
}

export function useSlotFlags(slot: SlotContext) {
  const serving = computed(() => slot.props.servingId === slot.account().id);
  const selected = computed(() => slot.selectedSet().has(slot.account().id));
  const refreshing = computed(() => slot.refreshingSet().has(slot.account().id));
  const deleting = computed(() => slot.props.deletingId === slot.account().id);
  const busy = computed(
    () => slot.props.busyId === slot.account().id || slot.props.batchBusy || refreshing(),
  );
  return { serving, selected, refreshing, deleting, busy };
}

export function openSlotContextMenu(
  e: ContextMenuEvent,
  slot: SlotContext,
  flags: ReturnType<typeof useSlotFlags>,
): void {
  const acct = slot.account();
  openAccountContextMenu(e, {
    account: acct,
    serving: flags.serving(),
    busy: flags.busy(),
    refreshing: flags.refreshing(),
    onActivate: () => slot.props.onActivate(acct.id),
    onRefresh: () => slot.props.onRefresh(acct.id),
    onReauth: () => slot.props.onReauth(acct.id),
    onDelete: () => slot.props.onDelete(acct.id),
  });
}

function accountHeightSignature(acct: AccountView): string {
  const usage = acct.usage;
  const available = hasQuota(usage);
  const windows = available ? (usage?.windows.map((w) => w.label).join(",") ?? "") : "";
  const credits = available && usage?.credits ? 1 : 0;
  const resets = available && resetCardCount(usage) !== null ? 1 : 0;
  // 金额读数一行一行叠在卡上：行数变了，卡的高度也变。
  const readings = available ? readingRows(usage).length : 0;
  const error = available ? "" : (usage?.error ?? "").trim().replace(/\s+/g, " ");
  // 有处理入口时原因下面多一颗按钮，卡也跟着高一行。
  const action = usage?.action ? 1 : 0;
  return `${acct.id}|${acct.requiresReauth ? 1 : 0}|${acct.supportsCheckIn ? 1 : 0}|${windows}|${credits}|${resets}|${action}|${error}|${readings}`;
}

/** 网格与紧凑视图共用的虚拟化多列行列表。 */
function VirtualizedCardGrid(opts: {
  testID: string;
  rowKeyPrefix: string;
  preferredWidth: number;
  estimatedItemSize: number;
  props: AccountsViewProps;
  renderCard: (
    acct: Accessor<AccountView>,
    cardWidth: Accessor<number>,
    selectedSet: Accessor<ReadonlySet<string>>,
    refreshingSet: Accessor<ReadonlySet<string>>,
    reorder: Accessor<AccountReorderHandle | null>,
  ) => JSX.Element;
}): JSX.Element {
  const pane = createPaneWidth({
    active: opts.props.active,
    fromShell: (panelW) => Math.min(CARD_ROW_W, Math.max(0, panelW - PAGE_PAD * 2)),
  });
  const contentWidth = () => pane.width() || CARD_ROW_W;
  const listRef = signal<ListRef | null>(null);
  const { selectedSet, refreshingSet } = useViewLookups(opts.props);

  const columns = computed(() => columnsFor(contentWidth(), opts.preferredWidth));
  const cardWidth = computed(() => Math.min(contentWidth(), opts.preferredWidth));
  const packedRows = computed(() => packCardRows(opts.props.accounts, columns()));
  const rowKeyFor = (row: readonly AccountView[]) =>
    `${opts.props.agentId ?? ""}|${cardWidth()}|${row.map(accountHeightSignature).join(";")}`;
  const rowSignatures = computed(() => packedRows().map((row) => rowKeyFor(row)));
  const rowNatural = new Map<string, number>();
  const uniformRowHeight = signal(0);
  let flushQueued = false;

  const drag = createGridAccountDrag({
    agentId: () => opts.props.agentId,
    accounts: () => opts.props.accounts,
    columns: () => columns(),
    cardWidth: () => cardWidth(),
    rowHeight: () => uniformRowHeight(),
    estimatedRowHeight: opts.estimatedItemSize,
    gap: CARD_GAP,
    onReorder: () => opts.props.onReorder,
  });

  const syncUniformHeight = () => {
    let maxH = 0;
    for (const sig of rowSignatures()) {
      const h = rowNatural.get(sig) ?? 0;
      if (h > maxH) maxH = h;
    }
    if (maxH !== uniformRowHeight()) uniformRowHeight.set(maxH);
  };

  const scheduleSync = () => {
    if (flushQueued) return;
    flushQueued = true;
    queueMicrotask(() => {
      flushQueued = false;
      syncUniformHeight();
    });
  };

  effect(() => {
    const activeSigs = new Set(rowSignatures());
    for (const key of Array.from(rowNatural.keys())) {
      if (!activeSigs.has(key)) rowNatural.delete(key);
    }
    syncUniformHeight();
  });

  useListLanding({
    listRef,
    props: opts.props,
    rowIndexOf: (accountId) =>
      packedRows().findIndex((row) => row.some((acct) => acct.id === accountId)),
    uniformHeight: uniformRowHeight,
  });

  return (
    <View
      testID={opts.testID}
      onMouseMove={drag.onMouseMove}
      style={{ display: "flex", flex: 1, minHeight: 0, width: "100%" }}
      onLayout={pane.onLayout}
    >
      <List
        ref={(node) => listRef.set(node)}
        testID="acct-scroll"
        each={packedRows()}
        keyExtractor={(_row, index) => `${opts.rowKeyPrefix}${index}`}
        estimatedItemSize={uniformRowHeight() > 0 ? uniformRowHeight() : opts.estimatedItemSize}
        smoothWheel
        wheelLineHeight={WHEEL_LINE_HEIGHT}
        scrollEventThrottle={32}
        style={{ width: "100%", height: "100%" }}
        contentStyle={{ paddingBottom: PAGE_PAD - CARD_GAP }}
      >
        {(row) => (
          <View
            onLayout={(e) => {
              if (opts.props.active?.() === false) return;
              const h = Math.ceil(e.bounds.size.height - 0.05);
              if (h <= CARD_GAP) return;
              const applied = uniformRowHeight();
              if (applied === 0 || h !== applied) {
                const sig = rowKeyFor(row());
                if (rowNatural.get(sig) !== h) {
                  rowNatural.set(sig, h);
                  scheduleSync();
                }
              }
            }}
            style={{
              position: "relative",
              zIndex: drag.rowHasDragged(row()) ? 4 : undefined,
              display: "flex",
              flexDirection: "row",
              alignItems: "stretch",
              minHeight: uniformRowHeight() > 0 ? uniformRowHeight() : undefined,
              gap: CARD_GAP,
              paddingBottom: CARD_GAP,
              width: "100%",
            }}
          >
            <Each of={row()} key="index">
              {(acct) => (
                <View
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    width: cardWidth(),
                    ...drag.slotWrapStyle(acct().id),
                  }}
                >
                  <View
                    style={{
                      display: "flex",
                      flexDirection: "column",
                      flex: 1,
                      width: "100%",
                      ...drag.slotLiftStyle(acct().id),
                    }}
                  >
                    {opts.renderCard(
                      acct,
                      cardWidth,
                      selectedSet,
                      refreshingSet,
                      () => drag.handleFor(acct().id),
                    )}
                  </View>
                </View>
              )}
            </Each>
          </View>
        )}
      </List>
    </View>
  );
}

/** 完整额度卡按行虚拟化，默认窗口每行两张。 */
export function AccountGridView(props: AccountsViewProps): JSX.Element {
  return (
    <VirtualizedCardGrid
      testID="acct-grid-view"
      rowKeyPrefix="acct-grid-row-"
      preferredWidth={QUOTA_CARD_W}
      estimatedItemSize={172}
      props={props}
      renderCard={(acct, cardWidth, selectedSet, refreshingSet, reorder) => (
        <GridCardSlot
          account={acct}
          cardWidth={cardWidth}
          selectedSet={selectedSet}
          refreshingSet={refreshingSet}
          reorder={reorder}
          props={props}
        />
      )}
    />
  );
}

function GridCardSlot(
  slot: SlotContext & {
    cardWidth: Accessor<number>;
    reorder: Accessor<AccountReorderHandle | null>;
  },
): JSX.Element {
  const { serving, selected, refreshing, deleting, busy } = useSlotFlags(slot);
  return (
    <AccountCard
      account={slot.account()}
      agentName={slot.props.agentName}
      cardWidth={slot.cardWidth()}
      reorder={slot.reorder()}
      serving={serving()}
      busy={busy()}
      refreshing={refreshing()}
      deleting={deleting()}
      selected={selected()}
      masked={slot.props.masked}
      onToggleSelect={() => slot.props.onToggleSelect(slot.account().id)}
      onRefresh={() => slot.props.onRefresh(slot.account().id)}
      onActivate={() => slot.props.onActivate(slot.account().id)}
      onDelete={() => slot.props.onDelete(slot.account().id)}
      onReauth={() => slot.props.onReauth(slot.account().id)}
      onCheckIn={() => slot.props.onCheckIn(slot.account().id)}
      onToggleAutoCheckIn={(enabled) => slot.props.onToggleAutoCheckIn(slot.account().id, enabled)}
      onUseResetCard={() => slot.props.onUseResetCard(slot.account().id)}
    />
  );
}

/** 紧凑卡片视图：基于 <List> 按行虚拟化，单卡压缩至单行邮箱主标题+徽章+单行状态芯片+签到行+底部操作。 */
export function AccountCompactView(props: AccountsViewProps): JSX.Element {
  return (
    <VirtualizedCardGrid
      testID="acct-compact-view"
      rowKeyPrefix="acct-compact-row-"
      preferredWidth={SKILL_CARD_W}
      estimatedItemSize={116}
      props={props}
      renderCard={(acct, cardWidth, selectedSet, refreshingSet, reorder) => (
        <CompactAccountCard
          account={acct}
          cardWidth={cardWidth}
          selectedSet={selectedSet}
          refreshingSet={refreshingSet}
          reorder={reorder}
          props={props}
        />
      )}
    />
  );
}

function CompactAccountCard(
  slot: SlotContext & {
    cardWidth: Accessor<number>;
    reorder: Accessor<AccountReorderHandle | null>;
  },
): JSX.Element {
  const aimed = signal(false);
  const flags = useSlotFlags(slot);
  const { serving, selected, refreshing, deleting, busy } = flags;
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
  const emptyError = () => (slot.account().usage?.error ?? "").trim();

  return (
    <View
      testID={`acct-card-${slot.account().id}`}
      accessibilityState={{ busy: refreshing() || deleting() }}
      onMouseEnter={() => aimed.set(true)}
      onMouseLeave={() => aimed.set(false)}
      onContextMenu={(e) => openSlotContextMenu(e, slot, flags)}
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "column",
        flex: 1,
        gap: 8,
        width: slot.cardWidth(),
        paddingVertical: 10,
        paddingHorizontal: 12,
        borderRadius: 12,
        borderWidth: 1,
        ...usageCardSurface(selected(), serving(), slot.account().agent),
        overflow: "hidden",
      }}
      hoverStyle={usageCardHover(selected(), serving(), slot.account().agent)}
    >
      <AgentBrandBackdrop
        agentId={slot.account().agent}
        density="compact"
        testID={`acct-backdrop-${slot.account().id}`}
      />

      <If when={slot.reorder() != null}>
        <View
          style={{
            position: "absolute",
            left: 2,
            top: 14,
            zIndex: 1,
            pointerEvents: "none",
          }}
        >
          <DragGrip
            testID={`acct-grip-${slot.account().id}`}
            shown={() =>
              (slot.reorder()?.held() ?? false) ||
              (aimed() && !(slot.reorder()?.anyDragging() ?? false))
            }
          />
        </View>
      </If>

      <View
        testID={`acct-card-head-${slot.account().id}`}
        accessibilityHint={slot.reorder() != null ? t("accountsPage.reorderHint") : undefined}
        pan={slot.reorder() != null ? slot.reorder()!.pan : undefined}
        panActivation={slot.reorder() != null ? slot.reorder()!.panActivation : undefined}
        desktop={slot.reorder() != null ? { windowDrag: false } : undefined}
        onPanStart={slot.reorder() != null ? slot.reorder()!.onPanStart : undefined}
        onPanEnd={slot.reorder() != null ? slot.reorder()!.onPanEnd : undefined}
        style={{
          display: "flex",
          flexDirection: "column",
          width: "100%",
          cursor:
            slot.reorder() == null
              ? undefined
              : slot.reorder()!.held()
                ? "grabbing"
                : "grab",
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
          <SelectCheckbox
            testID={`acct-select-${slot.account().id}`}
            checked={selected()}
            label={accountName(slot.account()) || t("accountsPage.noEmail")}
            onPress={() => slot.props.onToggleSelect(slot.account().id)}
            onDark
          />
          <AgentIcon
            testID={`acct-agent-icon-${slot.account().id}`}
            id={slot.account().agent}
            size={14}
            dark
          />
          <AccountTitleText
            account={slot.account()}
            masked={slot.props.masked}
            fontSize={12}
            onDark
          />
          <If when={serving()}>
            <ServingBadge id={slot.account().id} compact onDark />
          </If>
          <If when={Boolean(slot.account().usage?.error)}>
            <QuotaErrorBadge id={slot.account().id} error={slot.account().usage?.error ?? ""} onDark />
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
            <CredentialKindBadge id={slot.account().id} account={slot.account()} compact onDark />
            <PlanBadge id={slot.account().id} account={slot.account()} compact onDark />
          </View>
        </View>
      </View>

      <View
        style={{
          display: "flex",
          flexDirection: "column",
          flexGrow: 1,
          justifyContent: "flex-start",
          minWidth: 0,
        }}
      >
        <If
          when={slot.account().requiresReauth}
          else={
            <If
              when={windows().length > 0}
              else={
                <If
                  when={
                    Boolean(slot.account().usage?.credits) ||
                    readingRows(slot.account().usage).length > 0 ||
                    resetCards() !== null
                  }
                  else={
                    <Text
                      style={{
                        fontSize: 10,
                        color:
                          emptyError().length > 0
                            ? usageCardToken("danger_fg")
                            : usageCardToken("fg_faint"),
                        numberOfLines: 1,
                        textOverflow: "ellipsis",
                      }}
                    >
                      {emptyError() || t("accountsPage.noQuota")}
                    </Text>
                  }
                >
                  <ExtrasLine
                    account={slot.account}
                    separator=" "
                    onUseResetCard={useResetCard()}
                    busy={() => busy()}
                    onDark
                  />
                </If>
              }
            >
              <View
                style={{
                  display: "flex",
                  flexDirection: "row",
                  flexWrap: "wrap",
                  gap: 6,
                }}
              >
                <Each of={windows()} key="index">
                  {(w) => <CompactWindowChip window={w} />}
                </Each>
                <If when={resetCards() !== null}>
                  <ResetCardCount
                    look="chip"
                    testID="acct-reset-cards"
                    count={() => resetCards()!}
                    tip={resetTip}
                    onUse={useResetCard()}
                    busy={() => busy()}
                    onDark
                  />
                </If>
              </View>
            </If>
          }
        >
          <ReauthRow
            id={slot.account().id}
            apiKey={isApiKey(slot.account())}
            busy={busy()}
            onReauth={() => slot.props.onReauth(slot.account().id)}
            onDark
          />
        </If>
      </View>

      <If when={slot.account().supportsCheckIn === true}>
        <CheckInRow
          account={slot.account}
          busy={busy()}
          compact
          onDark
          onCheckIn={() => slot.props.onCheckIn(slot.account().id)}
          onToggleAuto={(enabled) => slot.props.onToggleAutoCheckIn(slot.account().id, enabled)}
        />
      </If>

      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 6,
          paddingTop: 2,
        }}
      >
        <AccountFooterMeta account={slot.account()} onDark />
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
          onDark
        />
      </View>
    </View>
  );
}

function CompactWindowChip(props: { window: Accessor<UsageWindow> }): JSX.Element {
  const color = () => toneColor(remainingTone(props.window().remainingPercent), true);
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 5,
        maxWidth: "100%",
        minWidth: 0,
        paddingHorizontal: 7,
        paddingVertical: 3,
        borderRadius: 6,
        borderWidth: 1,
        ...quotaChipSurface(),
      }}
    >
      <View
        style={{
          width: 6,
          height: 6,
          borderRadius: 999,
          backgroundColor: color(),
          flexShrink: 0,
        }}
      />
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
        {windowLabel(props.window())}
      </Text>
      <Text
        testID={`acct-pct-${props.window().key}`}
        style={{
          flexShrink: 0,
          fontSize: 10,
          fontWeight: "700",
          color: color(),
          fontVariant: "tabular-nums",
        }}
      >
        {percentText(props.window().remainingPercent)}
      </Text>
    </View>
  );
}

export { AccountListView } from "./listView";
