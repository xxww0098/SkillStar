// 一维列表的纵向拖动排序：被拖的行跟手并浮起，中心越过谁谁就让位，松手后按落点重排，
// 多出来的那几像素用弹簧收进槽位。行高按实测累加，不等高的行也让得准。
// 调用方把 `onMouseMove` 挂在列表容器上；每行套两层——外层是槽位（`slotWrapStyle`），
// 内层浮起（`slotLiftStyle`），手势与光标落在行自己身上（`handleFor`）。

import {
  batch,
  createAnimatedValue,
  effect,
  signal,
  untracked,
  type AnimatedValue,
  type PanActivation,
  type ViewStyle,
} from "nsh";
import { hexAlpha, paletteToken } from "../services/themeMode";
import { DRAG_SPRING, dragLiftStyle } from "./dragGrip";
import {
  cumulativeSlots,
  neighborShift,
  slotTravel,
  targetIndexByCenters,
} from "./dragOrder";
import { motionEnabled, motionTransition } from "./motion";

/** 纵向走 6 pt 起拖；横向先走 16 pt 就判失败，让给滚动和输入框里的选字。 */
export const LIST_PAN_ACTIVATION: PanActivation = { activeOffsetY: 6, failOffsetX: 16 };

/** 列表行被拖起时的放大。行比卡片宽，同样的比例会多放大出不少像素，所以更保守。 */
const LIST_LIFT = 1.01;
const DEFAULT_FALLBACK_HEIGHT = 48;

interface DragSession {
  id: string;
  originY: number;
  dy: number;
  phase: "drag" | "settle";
}

/** 绑到行上的手势：`pan` 让行跟手，`onPanStart` / `onPanEnd` 定起落。 */
export interface ListDragHandle {
  pan: { y: AnimatedValue };
  panActivation: PanActivation;
  held: () => boolean;
  anyDragging: () => boolean;
  onPanStart: (event: { origin: { x: number; y: number } }) => void;
  onPanEnd: (event: { cancelled: boolean; translation: { x: number; y: number } }) => void;
}

export interface ListDrag {
  /** 行量到高度时记下：不等高的行按实测算槽位。 */
  recordHeight: (id: string, height: number) => void;
  /** 挂在列表容器上：拖动中按指针位置算让位。 */
  onMouseMove: (event: {
    pressedButton: string | null;
    pagePosition: { x: number; y: number };
  }) => void;
  /** 行的外层（槽位）：被拖时跟手，其余行按让位平移。 */
  slotWrapStyle: (id: string) => ViewStyle;
  /** 行的内层（浮起）：被拖时放大并带阴影。 */
  slotLiftStyle: (id: string) => ViewStyle;
  /** 行的手势；少于两行或没有重排回调时为 null。 */
  handleFor: (id: string) => ListDragHandle | null;
}

export function createListDrag(opts: {
  /** 行 id，按显示顺序。 */
  ids: () => readonly string[];
  /** 松手后的重排，参数是显示顺序里的下标；返回 undefined 表示现在不可拖。 */
  onReorder: () => ((from: number, to: number) => void) | undefined;
  /** 行间距。 */
  gap?: number;
  /** 没量到高度的行按这个高度算槽位。 */
  fallbackHeight?: number;
  /** 换了就中断在途的拖动并清掉量过的高度（例如切到另一组行）。 */
  scope?: () => unknown;
}): ListDrag {
  const gap = opts.gap ?? 0;
  const fallbackHeight = opts.fallbackHeight ?? DEFAULT_FALLBACK_HEIGHT;
  const drag = signal<DragSession | null>(null);
  const heights = new Map<string, number>();
  const panById = new Map<string, AnimatedValue>();
  const handleById = new Map<string, ListDragHandle>();
  let epoch = 0;
  let stopHeldPan: (() => void) | null = null;
  let lastScope: unknown;

  const ensurePan = (id: string): AnimatedValue => {
    let pan = panById.get(id);
    if (pan === undefined) {
      pan = createAnimatedValue(0);
      panById.set(id, pan);
    }
    return pan;
  };

  // 换了范围就中断在途的拖动；没在拖的时候清掉已经不在列表里的行。
  effect(() => {
    const scope = opts.scope?.();
    if (scope !== lastScope) {
      lastScope = scope;
      epoch += 1;
      stopHeldPan?.();
      stopHeldPan = null;
      drag.set(null);
      heights.clear();
      for (const pan of panById.values()) pan.set(0);
    }
    const ids = new Set(opts.ids());
    if (untracked(drag) !== null) return;
    for (const key of Array.from(panById.keys())) {
      if (!ids.has(key)) {
        panById.delete(key);
        handleById.delete(key);
        heights.delete(key);
      }
    }
  });

  const recordHeight = (id: string, height: number): void => {
    if (height > 0) heights.set(id, height);
  };

  /** 让位预览：其余行按拖动项的目标下标平移一段「拖动项的高度加间距」。 */
  const shiftOf = (id: string): number => {
    const session = drag();
    if (session === null || session.phase !== "drag" || session.id === id) return 0;
    const ids = opts.ids();
    const from = ids.indexOf(session.id);
    const index = ids.indexOf(id);
    if (from < 0 || index < 0) return 0;
    const slots = cumulativeSlots(ids, heights, fallbackHeight, gap);
    const origin = slots[from];
    if (origin === undefined) return 0;
    const target = targetIndexByCenters(slots, from, session.dy);
    return neighborShift(index, from, target, origin.height + gap);
  };

  const onMouseMove: ListDrag["onMouseMove"] = (event) => {
    const session = drag();
    if (session === null || session.phase !== "drag" || event.pressedButton !== "left") return;
    const dy = event.pagePosition.y - session.originY;
    if (dy !== session.dy) drag.set({ ...session, dy });
  };

  const slotWrapStyle = (id: string): ViewStyle => {
    const session = drag();
    const held = session?.id === id;
    const shift = shiftOf(id);
    let transform: ViewStyle["transform"];
    if (held) transform = [{ translateY: ensurePan(id) }];
    else if (shift !== 0) transform = `translateY(${shift}px)`;
    return {
      position: "relative",
      zIndex: held ? 3 : undefined,
      transform,
      ...(session?.phase === "drag" && !held ? motionTransition() : {}),
    };
  };

  const slotLiftStyle = (id: string): ViewStyle =>
    dragLiftStyle(
      drag()?.id === id,
      LIST_LIFT,
      `0px 8px 18px ${hexAlpha(paletteToken("scrim"), 0.22)}`,
    );

  const handleFor = (id: string): ListDragHandle | null => {
    if (opts.onReorder() === undefined || opts.ids().length <= 1) return null;
    const cached = handleById.get(id);
    if (cached !== undefined) return cached;
    const pan = ensurePan(id);
    const handle: ListDragHandle = {
      pan: { y: pan },
      panActivation: LIST_PAN_ACTIVATION,
      held: () => drag()?.id === id,
      anyDragging: () => drag() !== null,
      onPanStart: (event) => {
        stopHeldPan?.();
        stopHeldPan = () => {
          void pan.stop();
          pan.set(0);
        };
        epoch += 1;
        pan.set(0);
        drag.set({ id, originY: event.origin.y, dy: 0, phase: "drag" });
      },
      onPanEnd: (event) => {
        const dy = event.cancelled ? 0 : event.translation.y;
        const session = drag();
        if (session?.id !== id || session.phase !== "drag") {
          pan.set(0);
          return;
        }
        const ids = opts.ids();
        const from = ids.indexOf(id);
        const slots = cumulativeSlots(ids, heights, fallbackHeight, gap);
        const to = event.cancelled || from < 0 ? from : targetIndexByCenters(slots, from, dy);
        const travel =
          from < 0 || to < 0
            ? 0
            : slotTravel(
                slots.map((slot) => slot.height),
                from,
                to,
                gap,
              );
        // 行已经挪到新槽位，指针却还差一段没走完：这段留给弹簧收。
        const remainder = motionEnabled() ? dy - travel : 0;

        batch(() => {
          if (!event.cancelled && from >= 0 && to !== from) opts.onReorder()?.(from, to);
          drag.set(remainder === 0 ? null : { id, originY: 0, dy: 0, phase: "settle" });
        });

        pan.set(remainder);
        if (remainder === 0) return;

        const token = epoch;
        void pan.spring(0, DRAG_SPRING).then((result) => {
          if (!result.finished || token !== epoch) return;
          pan.set(0);
          if (drag()?.id === id && drag()?.phase === "settle") drag.set(null);
        });
      },
    };
    handleById.set(id, handle);
    return handle;
  };

  return { recordHeight, onMouseMove, slotWrapStyle, slotLiftStyle, handleFor };
}
