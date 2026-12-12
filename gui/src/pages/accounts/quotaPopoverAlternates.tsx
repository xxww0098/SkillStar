// 全局账号额度下拉窗子部件：手风琴展开区的备选账号单行（支持上下拖拽调序）与紧凑配额胶囊。

import {
  Text,
  View,
  batch,
  computed,
  createAnimatedValue,
  signal,
  type AnimatedValue,
  type JSX,
} from "nsh";
import { DRAG_SPRING, DragGrip, dragLiftStyle } from "../../chrome/dragGrip";
import { neighborShift, slotTravel, targetIndexByCenters, type DragSlot } from "../../chrome/dragOrder";
import { IconSpin } from "../../chrome/feedback";
import { motionEnabled, motionTransition } from "../../chrome/motion";
import { Tip } from "../../chrome/tooltip";
import { hexAlpha, paletteToken } from "../../services/themeMode";
import { t, tf } from "../../services/translation";
import { openAccountContextMenu } from "./accountContextMenu";
import {
  quotaActionButtonSurface,
  quotaChipSurface,
  quotaWellSurface,
  usageCardToken,
} from "./brandBackdrop";
import { CredentialKindBadge, PlanBadge } from "./card";
import {
  accountTitleTip,
  canSwitch,
  clampPercent,
  formatCreditValue,
  percentText,
  remainingTone,
  reauthCopyKeys,
} from "./logic";
import { readingRows, readingValue } from "./money";
import { toneColor } from "./usageMeter";
import { compactIdentity } from "./quotaPopoverLogic";
import type { AccountView, Credits } from "./types";

const ALT_GAP = 4;
const ALT_LIFT = 1.02;
const FALLBACK_ALT_STRIDE = 36;

export interface AlternateReorderHandle {
  panY: AnimatedValue;
  held: () => boolean;
  anyDragging: () => boolean;
  onPanStart: (event: { origin: { x: number; y: number } }) => void;
  onPanEnd: (event: { cancelled: boolean; translation: { x: number; y: number } }) => void;
}

interface AltDragSession {
  id: string;
  originY: number;
  dy: number;
  phase: "drag" | "settle";
}

/** 备选账号手风琴列表内的纵向拖拽排序容器（与卡片组拖拽共用几何原语）。 */
export function DraggableAlternateRows(props: {
  alternates: () => readonly AccountView[];
  enabled: () => boolean;
  onReorder: (from: number, to: number) => void;
  renderRow: (
    account: () => AccountView,
    reorder: () => AlternateReorderHandle | null,
  ) => JSX.Element;
}): JSX.Element {
  const drag = signal<AltDragSession | null>(null);
  const measures = new Map<string, DragSlot>();
  let stopHeldPan: (() => void) | null = null;

  const shiftOf = (id: string): number => {
    const session = drag();
    if (session === null || session.phase !== "drag" || session.id === id) return 0;
    const visible = props.alternates().map((alt) => alt.id);
    const from = visible.indexOf(session.id);
    const index = visible.indexOf(id);
    if (from < 0 || index < 0) return 0;
    const slots = visible.map((altId) => measures.get(altId));
    const origin = slots[from];
    if (origin === undefined || origin.height <= 0) return 0;
    const target = slots.every((slot) => slot !== undefined && slot.height > 0)
      ? targetIndexByCenters(slots as DragSlot[], from, session.dy)
      : Math.max(
          0,
          Math.min(visible.length - 1, Math.round(from + session.dy / FALLBACK_ALT_STRIDE)),
        );
    return neighborShift(index, from, target, origin.height + ALT_GAP);
  };

  const finish = (id: string, dy: number, cancelled: boolean): number => {
    const session = drag();
    if (session?.id !== id || session.phase !== "drag") return 0;
    const visible = props.alternates().map((alt) => alt.id);
    const from = visible.indexOf(id);
    const slots = visible.map((altId) => measures.get(altId));
    const measured = slots.every(
      (slot): slot is DragSlot => slot !== undefined && slot.height > 0,
    );
    const to =
      cancelled || from < 0
        ? from
        : measured
          ? targetIndexByCenters(slots, from, dy)
          : Math.max(
              0,
              Math.min(visible.length - 1, Math.round(from + dy / FALLBACK_ALT_STRIDE)),
            );
    if (!cancelled && from >= 0 && to !== from) {
      props.onReorder(from, to);
    }
    if (from < 0 || to < 0) return 0;
    return measured
      ? slotTravel(
          slots.map((slot) => slot?.height ?? 0),
          from,
          to,
          ALT_GAP,
        )
      : (to - from) * FALLBACK_ALT_STRIDE;
  };

  return (
    <View
      onMouseMove={(event) => {
        const session = drag();
        if (session === null || session.phase !== "drag" || event.pressedButton !== "left") return;
        const dy = event.pagePosition.y - session.originY;
        if (dy !== session.dy) drag.set({ ...session, dy });
      }}
      style={{
        display: "flex",
        flexDirection: "column",
        gap: ALT_GAP,
        width: "100%",
      }}
    >
      <Each of={props.alternates()} key={(alt) => alt.id}>
        {(alt) => (
          <AlternateDragSlot
            account={alt}
            enabled={props.enabled}
            dragging={() => drag()?.id === alt().id}
            anyDragging={() => drag() !== null}
            sliding={() => drag()?.phase === "drag" && drag()?.id !== alt().id}
            shift={() => shiftOf(alt().id)}
            onMeasure={(id, slot) => {
              measures.set(id, slot);
            }}
            onDragStart={(id, originY, stop) => {
              stopHeldPan?.();
              stopHeldPan = stop;
              drag.set({ id, originY, dy: 0, phase: "drag" });
            }}
            onDragEnd={(id, dy, cancelled) => {
              let target = 0;
              batch(() => {
                target = finish(id, dy, cancelled);
                const remainder = motionEnabled() ? dy - target : 0;
                drag.set(
                  remainder === 0 ? null : { id, originY: 0, dy: 0, phase: "settle" },
                );
              });
              return motionEnabled() ? dy - target : 0;
            }}
            onSettleDone={(id) => {
              if (drag()?.id === id && drag()?.phase === "settle") drag.set(null);
            }}
            render={props.renderRow}
          />
        )}
      </Each>
    </View>
  );
}

function AlternateDragSlot(props: {
  account: () => AccountView;
  enabled: () => boolean;
  dragging: () => boolean;
  anyDragging: () => boolean;
  sliding: () => boolean;
  shift: () => number;
  onMeasure: (id: string, slot: DragSlot) => void;
  onDragStart: (id: string, originY: number, stop: () => void) => void;
  onDragEnd: (id: string, dy: number, cancelled: boolean) => number;
  onSettleDone: (id: string) => void;
  render: (
    account: () => AccountView,
    reorder: () => AlternateReorderHandle | null,
  ) => JSX.Element;
}): JSX.Element {
  const panY = createAnimatedValue(0);
  let epoch = 0;
  const handle: AlternateReorderHandle = {
    panY,
    held: () => props.dragging(),
    anyDragging: () => props.anyDragging(),
    onPanStart: (event) => {
      epoch += 1;
      panY.set(0);
      props.onDragStart(props.account().id, event.origin.y, () => {
        void panY.stop();
        panY.set(0);
      });
    },
    onPanEnd: (event) => {
      const dy = event.cancelled ? 0 : event.translation.y;
      const id = props.account().id;
      const remainder = props.onDragEnd(id, dy, event.cancelled);
      panY.set(remainder);
      if (remainder === 0) return;
      const token = epoch;
      void panY.spring(0, DRAG_SPRING).then((result) => {
        if (!result.finished || token !== epoch) return;
        panY.set(0);
        props.onSettleDone(id);
      });
    },
  };
  return (
    <View
      onLayout={(event) => {
        props.onMeasure(props.account().id, {
          top: event.bounds.origin.y,
          height: event.bounds.size.height,
        });
      }}
      style={{
        width: "100%",
        position: "relative",
        zIndex: props.dragging() ? 2 : undefined,
        transform: props.dragging()
          ? [{ translateY: panY }]
          : props.shift() === 0
            ? undefined
            : `translateY(${props.shift()}px)`,
        ...(props.sliding() ? motionTransition() : {}),
      }}
    >
      <View
        style={{
          width: "100%",
          ...dragLiftStyle(
            props.dragging(),
            ALT_LIFT,
            `0px 6px 14px ${hexAlpha(paletteToken("scrim"), 0.24)}`,
          ),
        }}
      >
        {props.render(props.account, () => (props.enabled() ? handle : null))}
      </View>
    </View>
  );
}

export function AlternateAccountRow(props: {
  account: AccountView;
  /** 这一组的 agent 名字：不可切号的切换提示里点名。 */
  agentName: string;
  masked: boolean;
  glass?: boolean;
  reorder?: AlternateReorderHandle | null;
  switching: boolean;
  refreshing: boolean;
  disabled: boolean;
  onActivate: () => void;
  onRefresh: () => void;
  onReauth: () => void;
  onOpenAgent: () => void;
}): JSX.Element {
  const aimed = signal(false);
  // 切不了号的 agent（登录由客户端自己保管）：播放键禁用，提示里说去哪里换账号。
  const switchable = () => canSwitch(props.account);
  const switchDisabled = () => props.disabled || !switchable();
  const switchTip = () =>
    switchable()
      ? t("accountsPage.switch")
      : tf("accountsPage.switchUnsupported", { agent: props.agentName });
  const nameTip = () => accountTitleTip(props.account, props.masked);
  return (
    <View
      testID={`quota-alt-${props.account.id}`}
      accessibilityHint={props.reorder != null ? t("accountsPage.reorderHint") : undefined}
      pan={props.reorder != null ? { y: props.reorder.panY } : undefined}
      panActivation={
        props.reorder != null ? { activeOffsetY: 6, failOffsetX: 16 } : undefined
      }
      desktop={props.reorder != null ? { windowDrag: false } : undefined}
      onMouseEnter={() => aimed.set(true)}
      onMouseLeave={() => aimed.set(false)}
      onPanStart={props.reorder != null ? props.reorder.onPanStart : undefined}
      onPanEnd={props.reorder != null ? props.reorder.onPanEnd : undefined}
      onContextMenu={(e) =>
        openAccountContextMenu(e, {
          account: props.account,
          serving: false,
          busy: props.disabled,
          refreshing: props.refreshing,
          onActivate: props.onActivate,
          onRefresh: props.onRefresh,
          onReauth: props.onReauth,
          onOpenAgent: props.onOpenAgent,
        })
      }
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 6,
        minHeight: 32,
        paddingLeft: props.reorder != null ? 13 : 7,
        paddingRight: 7,
        paddingVertical: 4,
        borderRadius: 7,
        borderWidth: 1,
        ...quotaWellSurface(),
        cursor:
          props.reorder == null
            ? undefined
            : props.reorder.held()
              ? "grabbing"
              : "grab",
        overflow: "hidden",
      }}
      hoverStyle={props.reorder?.held() ? undefined : { backgroundColor: usageCardToken("panel_hover") }}
    >
      <If when={props.reorder != null}>
        <View
          style={{
            position: "absolute",
            left: 2,
            top: 0,
            bottom: 0,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            pointerEvents: "none",
          }}
        >
          <DragGrip
            testID={`quota-alt-grip-${props.account.id}`}
            shown={() =>
              (props.reorder?.held() ?? false) ||
              (aimed() && !(props.reorder?.anyDragging() ?? false))
            }
          />
        </View>
      </If>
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
        <View
          tooltip={nameTip() !== null ? <Tip text={nameTip()!} /> : undefined}
          style={{ flexShrink: 1, minWidth: 0 }}
        >
          <Text
            style={{
              numberOfLines: 1,
              textOverflow: "ellipsis-middle",
              fontSize: 10,
              fontWeight: "500",
              color: usageCardToken("fg"),
            }}
          >
            {compactIdentity(props.account, props.masked)}
          </Text>
        </View>
        <CredentialKindBadge id={`pop-alt-${props.account.id}`} account={props.account} compact onDark />
        <PlanBadge id={`pop-alt-${props.account.id}`} account={props.account} compact onDark />
      </View>

      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 5,
          flexShrink: 0,
        }}
      >
        <If
          when={props.account.requiresReauth}
          else={<AlternateQuotaPills account={props.account} />}
        >
          <View
            testID={`quota-alt-reauth-${props.account.id}`}
            role="button"
            style={{
              paddingHorizontal: 6,
              height: 20,
              borderRadius: 5,
              backgroundColor: usageCardToken("danger_bg"),
              borderWidth: 1,
              borderColor: usageCardToken("danger_border"),
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              cursor: "pointer",
            }}
            onPress={props.onReauth}
          >
            <Text style={{ fontSize: 10, fontWeight: "600", color: usageCardToken("danger_fg") }}>
              {t(reauthCopyKeys(props.account).action)}
            </Text>
          </View>
        </If>

        <View
          testID={`quota-switch-${props.account.id}`}
          role="button"
          tooltip={<Tip text={switchTip()} />}
          accessibilityLabel={switchTip()}
          accessibilityState={{ disabled: switchDisabled(), busy: props.switching }}
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            width: 24,
            height: 24,
            borderRadius: 6,
            borderWidth: 1,
            ...(switchable()
              ? {
                  borderColor: usageCardToken("ok_border"),
                  backgroundColor: usageCardToken("ok_bg"),
                }
              : quotaActionButtonSurface()),
            opacity: switchDisabled() && !props.switching ? 0.48 : 1,
            cursor: switchDisabled() ? "default" : "pointer",
            flexShrink: 0,
          }}
          hoverStyle={
            switchDisabled()
              ? undefined
              : {
                  backgroundColor: usageCardToken("ok_hover"),
                  borderColor: usageCardToken("ok"),
                }
          }
          onPress={switchDisabled() ? undefined : props.onActivate}
        >
          <IconSpin
            name="play"
            size={11}
            color={switchable() ? usageCardToken("ok") : usageCardToken("fg_muted")}
            spin={props.switching}
          />
        </View>
      </View>
    </View>
  );
}

function AlternateQuotaPills(props: { account: AccountView }): JSX.Element {
  const topWindows = computed(() => (props.account.usage?.windows ?? []).slice(0, 2));
  let lastCredits: Credits | null = null;
  const credits = computed(() => {
    if (topWindows().length > 0) return null;
    const next = props.account.usage?.credits ?? null;
    if (next !== null) lastCredits = next;
    return next;
  });
  const creditsOrLast = computed(() => credits() ?? lastCredits);
  // 钱包与花费的账号（DeepSeek）没有窗口也没有点数：这一行放不下几行读数，只读头一行的
  // 钱包余额（充值余额 / 赠金余额）。
  const reading = computed(() => {
    if (topWindows().length > 0 || credits() !== null) return null;
    const first = readingRows(props.account.usage)[0];
    return first === undefined ? null : readingValue(first);
  });

  return (
    <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 4 }}>
      <If
        when={topWindows().length > 0}
        else={
          <>
            <If when={credits() !== null}>
              <Text
                style={{
                  fontSize: 10,
                  fontWeight: "600",
                  fontVariant: "tabular-nums",
                  color: usageCardToken("fg_muted"),
                }}
              >
                {formatCreditValue(creditsOrLast()!, t("accountsPage.unlimited"))}
              </Text>
            </If>
            <If when={reading() !== null}>
              <Text
                testID={`quota-alt-reading-${props.account.id}`}
                style={{
                  fontSize: 10,
                  fontWeight: "600",
                  fontVariant: "tabular-nums",
                  color: usageCardToken("fg_muted"),
                }}
              >
                {reading()!}
              </Text>
            </If>
          </>
        }
      >
        <Each of={topWindows()} key={(w) => w.key}>
          {(w) => {
            const pct = computed(() => clampPercent(w().remainingPercent));
            const color = computed(() => toneColor(remainingTone(pct()), true));
            return (
              <View
                style={{
                  display: "flex",
                  flexDirection: "row",
                  alignItems: "center",
                  gap: 3,
                  paddingHorizontal: 5,
                  height: 18,
                  borderRadius: 5,
                  borderWidth: 1,
                  ...quotaChipSurface(),
                }}
              >
                <View
                  style={{
                    width: 5,
                    height: 5,
                    borderRadius: 999,
                    backgroundColor: color(),
                  }}
                />
                <Text
                  style={{
                    fontSize: 10,
                    fontWeight: "700",
                    fontVariant: "tabular-nums",
                    color: color(),
                  }}
                >
                  {percentText(pct())}
                </Text>
              </View>
            );
          }}
        </Each>
      </If>
    </View>
  );
}
