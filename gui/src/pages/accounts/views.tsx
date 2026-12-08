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
import { columnsFor, packCardRows } from "../../chrome/cardShell";
import { Icon } from "../../chrome/icons";
import { glassDividerColor, glassHover, glassSurface } from "../../chrome/liquidGlass";
import { TipLines } from "../../chrome/tooltip";
import { CARD_GAP, CARD_ROW_W, PAGE_PAD, QUOTA_CARD_W, SKILL_CARD_W } from "../../layout";
import { isLight, paletteToken } from "../../services/themeMode";
import { t, tf } from "../../services/translation";
import { createPaneWidth } from "../../shell/nav";
import {
  AccountActionButtons,
  AccountCard,
  AccountFooterMeta,
  LoginSubline,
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
  maskAccountText,
  percentText,
  remainingTone,
  resetCardCount,
  windowLabel,
  windowOrder,
} from "./logic";
import { openAccountContextMenu } from "./accountContextMenu";
import { CheckInRow } from "./checkIn";
import { useResetCardTip } from "./resetCardTip";
import { toneColor, WindowMeter } from "./usageMeter";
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
function useListLanding(opts: {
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

/** 列表行的每个窗口读数：至少 180px 宽才放得下条内倒计时，放得下就并排，放不下换行。 */
const LIST_METER_STYLE = { flex: "1 1 180px", minWidth: 180, maxWidth: 260 } as const;

function extrasSummary(account: AccountView, separator: string): string {
  const parts: string[] = [];
  const credits = account.usage?.credits;
  if (credits) {
    parts.push(`${credits.label}${separator}${formatCreditValue(credits, t("accountsPage.unlimited"))}`);
  }
  const resetCards = resetCardCount(account.usage);
  if (resetCards !== null) {
    parts.push(
      `${t("accountsPage.resetCards")}${separator}${tf("accountsPage.resetCardsCount", { count: resetCards })}`,
    );
  }
  return parts.join(" · ");
}

/** 只有点数与重置卡的账号：两样合成一行，重置卡的过期时刻按类分行挂在提示里。 */
function ExtrasLine(props: { account: Accessor<AccountView>; separator: string }): JSX.Element {
  const tip = useResetCardTip(() => props.account().usage);
  return (
    <View tooltip={tip() === null ? undefined : <TipLines lines={tip()!} />}>
      <Text style={{ fontSize: 10, color: paletteToken("fg_muted") }}>
        {extrasSummary(props.account(), props.separator)}
      </Text>
    </View>
  );
}

function useViewLookups(props: AccountsViewProps) {
  const selectedSet = computed<ReadonlySet<string>>(() =>
    props.selectedIds.length === 0 ? EMPTY_SET : new Set(props.selectedIds),
  );
  const refreshingSet = computed<ReadonlySet<string>>(() =>
    props.refreshingIds.length === 0 ? EMPTY_SET : new Set(props.refreshingIds),
  );
  return { selectedSet, refreshingSet };
}

interface SlotContext {
  account: Accessor<AccountView>;
  selectedSet: Accessor<ReadonlySet<string>>;
  refreshingSet: Accessor<ReadonlySet<string>>;
  props: AccountsViewProps;
}

function useSlotFlags(slot: SlotContext) {
  const serving = computed(() => slot.props.servingId === slot.account().id);
  const selected = computed(() => slot.selectedSet().has(slot.account().id));
  const refreshing = computed(() => slot.refreshingSet().has(slot.account().id));
  const deleting = computed(() => slot.props.deletingId === slot.account().id);
  const busy = computed(
    () => slot.props.busyId === slot.account().id || slot.props.batchBusy || refreshing(),
  );
  return { serving, selected, refreshing, deleting, busy };
}

function openSlotContextMenu(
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
  const error = available ? "" : (usage?.error ?? "").trim().replace(/\s+/g, " ");
  // 有处理入口时原因下面多一颗按钮，卡也跟着高一行。
  const action = usage?.action ? 1 : 0;
  return `${acct.id}|${acct.requiresReauth ? 1 : 0}|${acct.supportsCheckIn ? 1 : 0}|${windows}|${credits}|${resets}|${action}|${error}`;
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
              {(acct) => opts.renderCard(acct, cardWidth, selectedSet, refreshingSet)}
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
      estimatedItemSize={210}
      props={props}
      renderCard={(acct, cardWidth, selectedSet, refreshingSet) => (
        <GridCardSlot
          account={acct}
          cardWidth={cardWidth}
          selectedSet={selectedSet}
          refreshingSet={refreshingSet}
          props={props}
        />
      )}
    />
  );
}

function GridCardSlot(slot: SlotContext & { cardWidth: Accessor<number> }): JSX.Element {
  const { serving, selected, refreshing, deleting, busy } = useSlotFlags(slot);
  return (
    <AccountCard
      account={slot.account()}
      agentName={slot.props.agentName}
      cardWidth={slot.cardWidth()}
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
    />
  );
}

/** 紧凑卡片视图：基于 <List> 按行虚拟化，单卡压缩至姓名+徽章+单行状态芯片+签到行（有签到的才有）+底部操作。 */
export function AccountCompactView(props: AccountsViewProps): JSX.Element {
  return (
    <VirtualizedCardGrid
      testID="acct-compact-view"
      rowKeyPrefix="acct-compact-row-"
      preferredWidth={SKILL_CARD_W}
      estimatedItemSize={152}
      props={props}
      renderCard={(acct, cardWidth, selectedSet, refreshingSet) => (
        <CompactAccountCard
          account={acct}
          cardWidth={cardWidth}
          selectedSet={selectedSet}
          refreshingSet={refreshingSet}
          props={props}
        />
      )}
    />
  );
}

function CompactAccountCard(slot: SlotContext & { cardWidth: Accessor<number> }): JSX.Element {
  const flags = useSlotFlags(slot);
  const { serving, selected, refreshing, deleting, busy } = flags;
  const windows = computed(() =>
    slot.account().usage ? windowOrder(slot.account().usage!.windows) : [],
  );
  const resetCards = computed(() => resetCardCount(slot.account().usage));
  const resetTip = useResetCardTip(() => slot.account().usage);
  const emptyError = () => (slot.account().usage?.error ?? "").trim();

  return (
    <View
      testID={`acct-card-${slot.account().id}`}
      accessibilityState={{ busy: refreshing() || deleting() }}
      onContextMenu={(e) => openSlotContextMenu(e, slot, flags)}
      style={{
        display: "flex",
        flexDirection: "column",
        gap: 8,
        width: slot.cardWidth(),
        paddingVertical: 10,
        paddingHorizontal: 12,
        borderRadius: 12,
        borderWidth: 1,
        ...glassSurface(selected() ? "cardSelected" : "card"),
        ...(serving() && !selected()
          ? {
              borderColor: isLight() ? paletteToken("accent") : paletteToken("accent_soft_edge"),
            }
          : {}),
        overflow: "hidden",
      }}
      hoverStyle={{
        ...glassHover(selected() ? "cardSelected" : "card"),
        ...(serving() && !selected()
          ? {
              borderColor: isLight() ? paletteToken("accent") : paletteToken("accent_soft_edge"),
            }
          : {}),
      }}
    >
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 6,
        }}
      >
        <SelectCheckbox
          testID={`acct-select-${slot.account().id}`}
          checked={selected()}
          label={accountName(slot.account()) || t("accountsPage.noUsername")}
          onPress={() => slot.props.onToggleSelect(slot.account().id)}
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
        <If when={Boolean(slot.account().usage?.error)}>
          <QuotaErrorBadge id={slot.account().id} error={slot.account().usage?.error ?? ""} />
        </If>
        <View style={{ marginLeft: "auto", flexShrink: 0 }}>
          <PlanBadge id={slot.account().id} account={slot.account()} compact />
        </View>
      </View>

      <LoginSubline account={slot.account()} masked={slot.props.masked} compact />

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
                  when={Boolean(slot.account().usage?.credits) || resetCards() !== null}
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
                  <ExtrasLine account={slot.account} separator=" " />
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
                  <CompactResetCardsChip count={() => resetCards()!} tip={resetTip} />
                </If>
              </View>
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

      <If when={slot.account().supportsCheckIn === true}>
        <CheckInRow
          account={slot.account}
          busy={busy()}
          compact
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
          paddingTop: 6,
          borderTopWidth: 1,
          borderTopColor: paletteToken("border_soft"),
        }}
      >
        <AccountFooterMeta account={slot.account()} />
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

function CompactWindowChip(props: { window: Accessor<UsageWindow> }): JSX.Element {
  const color = () => toneColor(remainingTone(props.window().remainingPercent));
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
        borderColor: paletteToken("border_soft"),
        backgroundColor: paletteToken("well"),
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
          color: paletteToken("fg_muted"),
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

function CompactResetCardsChip(props: {
  count: Accessor<number>;
  tip: Accessor<string[] | null>;
}): JSX.Element {
  const positive = () => props.count() > 0;
  return (
    <View
      testID="acct-reset-cards"
      tooltip={props.tip() === null ? undefined : <TipLines lines={props.tip()!} />}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 4,
        paddingHorizontal: 7,
        paddingVertical: 3,
        borderRadius: 6,
        borderWidth: 1,
        borderColor: positive() ? paletteToken("ok_border") : paletteToken("border_soft"),
        backgroundColor: positive() ? paletteToken("ok_bg") : paletteToken("well"),
        flexShrink: 0,
      }}
    >
      <Icon
        name="rotateCcw"
        size={10}
        color={positive() ? paletteToken("ok") : paletteToken("fg_muted")}
      />
      <Text
        style={{
          fontSize: 10,
          color: positive() ? paletteToken("ok") : paletteToken("fg_muted"),
        }}
      >
        {t("accountsPage.resetCards")}
      </Text>
      <Text
        style={{
          fontSize: 10,
          fontWeight: "700",
          color: positive() ? paletteToken("ok") : paletteToken("fg_muted"),
          fontVariant: "tabular-nums",
        }}
      >
        {tf("accountsPage.resetCardsCount", { count: props.count() })}
      </Text>
    </View>
  );
}

/** 列表视图：基于 <List> 虚拟化，紧凑表格式单行展示多窗口进度条、订阅到期（上游没给就空着）与操作列。 */
export function AccountListView(props: AccountsViewProps): JSX.Element {
  const listRef = signal<ListRef | null>(null);
  const { selectedSet, refreshingSet } = useViewLookups(props);
  useListLanding({
    listRef,
    props,
    rowIndexOf: (accountId) => props.accounts.findIndex((acct) => acct.id === accountId),
  });

  return (
    <View
      testID="acct-list-view"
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
        scrollEventThrottle={32}
        style={{ width: "100%", flex: 1, minHeight: 0 }}
      >
        {(acct) => (
          <AccountListRow
            account={acct}
            selectedSet={selectedSet}
            refreshingSet={refreshingSet}
            props={props}
          />
        )}
      </List>
    </View>
  );
}

function AccountListRow(slot: SlotContext): JSX.Element {
  const flags = useSlotFlags(slot);
  const { serving, selected, refreshing, deleting, busy } = flags;
  const quotaAvailable = computed(() => hasQuota(slot.account().usage));
  const windows = computed(() =>
    slot.account().usage ? windowOrder(slot.account().usage!.windows) : [],
  );
  const resetCards = computed(() => resetCardCount(slot.account().usage));
  const resetTip = useResetCardTip(() => slot.account().usage);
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
      onContextMenu={(e) => openSlotContextMenu(e, slot, flags)}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 12,
        minHeight: 56,
        paddingHorizontal: 14,
        paddingVertical: 10,
        borderBottomWidth: 1,
        borderBottomColor: glassDividerColor(),
        backgroundColor: selected() ? paletteToken("card_active") : "transparent",
      }}
      hoverStyle={
        selected()
          ? { backgroundColor: paletteToken("card_active_hover") }
          : glassHover("ghost")
      }
    >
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
                      <CompactResetCardsChip count={() => resetCards()!} tip={resetTip} />
                    </If>
                  </View>
                }
              >
                <ExtrasLine account={slot.account} separator=" · " />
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
