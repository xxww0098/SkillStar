// 工作台同 Agent 账号拖拽控制器：二维网格（网格 / 紧凑视图）在这里；
// 一维列表视图直接用 chrome 的 createListDrag，与设置页等处的列表拖动是同一份。
// 每个账号按 id 持有独立的 AnimatedValue，避免 <List> 细胞复用与跨行落位时残余位移或动画串行。

import {
  batch,
  createAnimatedValue,
  effect,
  signal,
  type AnimatedValue,
  type ViewStyle,
} from "nsh";
import { DRAG_SPRING, dragLiftStyle } from "../../chrome/dragGrip";
import { createListDrag, type ListDrag } from "../../chrome/listDrag";
import { motionEnabled, motionTransition } from "../../chrome/motion";
import { hexAlpha, paletteToken } from "../../services/themeMode";
import {
  gridNeighborShift,
  gridSlotTravel,
  gridTargetIndex,
  type GridPoint,
} from "./accountOrder";
import type { AccountView } from "./types";

const GRID_LIFT = 1.03;
const FALLBACK_LIST_ROW_H = 64;

const PAN_ACT_2D = { activeOffsetX: 6, activeOffsetY: 6 } as const;
const PAN_ACT_1D = { activeOffsetY: 6, failOffsetX: 16 } as const;

export interface AccountReorderHandle {
  pan: { x?: AnimatedValue; y: AnimatedValue };
  panActivation: { activeOffsetX?: number; activeOffsetY?: number; failOffsetX?: number };
  held: () => boolean;
  anyDragging: () => boolean;
  onPanStart: (event: { origin: { x: number; y: number } }) => void;
  onPanEnd: (event: { cancelled: boolean; translation: { x: number; y: number } }) => void;
}

interface GridDragSession {
  id: string;
  originX: number;
  originY: number;
  dx: number;
  dy: number;
  phase: "drag" | "settle";
}

interface CachedGridPan {
  x: AnimatedValue;
  y: AnimatedValue;
  pan2D: { x: AnimatedValue; y: AnimatedValue };
  pan1D: { y: AnimatedValue };
}

/** 网格视图 / 紧凑视图共用的二维拖拽控制器。 */
export function createGridAccountDrag(opts: {
  agentId: () => string | undefined;
  accounts: () => readonly AccountView[];
  columns: () => number;
  cardWidth: () => number;
  rowHeight: () => number;
  estimatedRowHeight: number;
  gap: number;
  onReorder: () => ((from: number, to: number) => void) | undefined;
}) {
  const drag = signal<GridDragSession | null>(null);
  const panById = new Map<string, CachedGridPan>();
  const handleById = new Map<string, AccountReorderHandle>();
  let epoch = 0;
  let stopHeldPan: (() => void) | null = null;
  let lastAgent: string | undefined;

  const ensurePan = (id: string): CachedGridPan => {
    const existing = panById.get(id);
    if (existing !== undefined) return existing;
    const x = createAnimatedValue(0);
    const y = createAnimatedValue(0);
    const entry: CachedGridPan = { x, y, pan2D: { x, y }, pan1D: { y } };
    panById.set(id, entry);
    return entry;
  };

  effect(() => {
    const agent = opts.agentId();
    if (agent !== lastAgent) {
      lastAgent = agent;
      epoch += 1;
      stopHeldPan?.();
      stopHeldPan = null;
      drag.set(null);
      for (const p of panById.values()) {
        p.x.set(0);
        p.y.set(0);
      }
    }
    const ids = new Set(opts.accounts().map((row) => row.id));
    if (drag() === null) {
      for (const key of Array.from(panById.keys())) {
        if (!ids.has(key)) {
          panById.delete(key);
          handleById.delete(key);
        }
      }
    }
  });

  const colStride = (): number => opts.cardWidth() + opts.gap;
  const rowStride = (): number => {
    const measured = opts.rowHeight();
    return measured > 0 ? measured : opts.estimatedRowHeight;
  };

  const shiftOf = (id: string): GridPoint => {
    const session = drag();
    if (session === null || session.phase !== "drag" || session.id === id) {
      return { x: 0, y: 0 };
    }
    const rows = opts.accounts();
    const from = rows.findIndex((row) => row.id === session.id);
    const index = rows.findIndex((row) => row.id === id);
    if (from < 0 || index < 0) return { x: 0, y: 0 };
    const cols = Math.max(1, opts.columns());
    const cStride = colStride();
    const rStride = rowStride();
    const target = gridTargetIndex(
      from,
      session.dx,
      session.dy,
      cols,
      rows.length,
      cStride,
      rStride,
    );
    return gridNeighborShift(index, from, target, cols, cStride, rStride);
  };

  const onMouseMove = (event: {
    pressedButton: string | null;
    pagePosition: { x: number; y: number };
  }): void => {
    const session = drag();
    if (session === null || session.phase !== "drag" || event.pressedButton !== "left") return;
    const dx = event.pagePosition.x - session.originX;
    const dy = event.pagePosition.y - session.originY;
    if (dx !== session.dx || dy !== session.dy) {
      drag.set({ ...session, dx, dy });
    }
  };

  const rowHasDragged = (row: readonly AccountView[]): boolean => {
    const id = drag()?.id;
    return id !== undefined && row.some((acct) => acct.id === id);
  };

  const slotWrapStyle = (id: string): ViewStyle => {
    const session = drag();
    const held = session?.id === id;
    const sliding = session?.phase === "drag" && session.id !== id;
    const shift = shiftOf(id);
    const p = ensurePan(id);
    let transform: ViewStyle["transform"];
    if (held) {
      transform =
        opts.columns() > 1 ? [{ translateX: p.x }, { translateY: p.y }] : [{ translateY: p.y }];
    } else if (shift.x !== 0 || shift.y !== 0) {
      transform = `translate(${shift.x}px, ${shift.y}px)`;
    }
    return {
      position: "relative",
      zIndex: held ? 3 : undefined,
      transform,
      ...(sliding ? motionTransition() : {}),
    };
  };

  const slotLiftStyle = (id: string): ViewStyle =>
    dragLiftStyle(
      drag()?.id === id,
      GRID_LIFT,
      `0px 10px 24px ${hexAlpha(paletteToken("scrim"), 0.28)}`,
    );

  const handleFor = (id: string): AccountReorderHandle | null => {
    if (opts.onReorder() === undefined || opts.accounts().length <= 1) return null;
    const cached = handleById.get(id);
    if (cached !== undefined) return cached;
    const p = ensurePan(id);
    const handle: AccountReorderHandle = {
      get pan() {
        return opts.columns() > 1 ? p.pan2D : p.pan1D;
      },
      get panActivation() {
        return opts.columns() > 1 ? PAN_ACT_2D : PAN_ACT_1D;
      },
      held: () => drag()?.id === id,
      anyDragging: () => drag() !== null,
      onPanStart: (event) => {
        stopHeldPan?.();
        stopHeldPan = () => {
          void p.x.stop();
          void p.y.stop();
          p.x.set(0);
          p.y.set(0);
        };
        epoch += 1;
        p.x.set(0);
        p.y.set(0);
        drag.set({
          id,
          originX: event.origin.x,
          originY: event.origin.y,
          dx: 0,
          dy: 0,
          phase: "drag",
        });
      },
      onPanEnd: (event) => {
        const multiCol = opts.columns() > 1;
        const dx = event.cancelled || !multiCol ? 0 : event.translation.x;
        const dy = event.cancelled ? 0 : event.translation.y;
        const session = drag();
        if (session?.id !== id || session.phase !== "drag") {
          p.x.set(0);
          p.y.set(0);
          return;
        }
        const rows = opts.accounts();
        const cols = Math.max(1, opts.columns());
        const cStride = colStride();
        const rStride = rowStride();
        const from = rows.findIndex((row) => row.id === id);
        const to =
          event.cancelled || from < 0
            ? from
            : gridTargetIndex(from, dx, dy, cols, rows.length, cStride, rStride);
        const travel =
          from < 0 || to < 0
            ? { x: 0, y: 0 }
            : gridSlotTravel(from, to, cols, cStride, rStride);
        const remX = motionEnabled() && multiCol ? dx - travel.x : 0;
        const remY = motionEnabled() ? dy - travel.y : 0;
        const settling = remX !== 0 || remY !== 0;

        batch(() => {
          if (!event.cancelled && from >= 0 && to !== from) {
            opts.onReorder()?.(from, to);
          }
          drag.set(settling ? { id, originX: 0, originY: 0, dx: 0, dy: 0, phase: "settle" } : null);
        });

        p.x.set(remX);
        p.y.set(remY);
        if (!settling) return;

        const token = epoch;
        const springs = multiCol
          ? Promise.all([p.x.spring(0, DRAG_SPRING), p.y.spring(0, DRAG_SPRING)]).then(
              ([rx, ry]) => rx.finished && ry.finished,
            )
          : p.y.spring(0, DRAG_SPRING).then((ry) => ry.finished);

        void springs.then((finished) => {
          if (!finished || token !== epoch) return;
          p.x.set(0);
          p.y.set(0);
          if (drag()?.id === id && drag()?.phase === "settle") drag.set(null);
        });
      },
    };
    handleById.set(id, handle);
    return handle;
  };

  return {
    onMouseMove,
    rowHasDragged,
    slotWrapStyle,
    slotLiftStyle,
    handleFor,
  };
}

/** 列表视图一维纵向拖拽控制器：chrome 的 `createListDrag`，换 Agent 时中断在途的拖动。 */
export function createListAccountDrag(opts: {
  agentId: () => string | undefined;
  accounts: () => readonly AccountView[];
  onReorder: () => ((from: number, to: number) => void) | undefined;
}): ListDrag {
  return createListDrag({
    ids: () => opts.accounts().map((row) => row.id),
    onReorder: opts.onReorder,
    fallbackHeight: FALLBACK_LIST_ROW_H,
    scope: opts.agentId,
  });
}
