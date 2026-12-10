// 同 Agent 下账号卡片排序与拖拽几何：工作台（网格/紧凑/列表）与托盘下拉窗
// 备选列表共用同一份自定义顺序；纯计算、无副作用，可直接单测锁定几何与排序语义。

import { applyAgentOrder, applyVisibleMove } from "./agentOrder";

/** 按 agentId 存各自账号卡片的顺序（只保存拖过序的 agent）。 */
export type AccountOrderMap = Record<string, string[]>;

/** 二维网格位移或目标坐标。 */
export interface GridPoint {
  x: number;
  y: number;
}

/** 该组账号当前是否命中了一套非空的自定义顺序（旧 id 全被删光则退回默认序）。 */
export function hasActiveAccountOrder<T extends { id: string }>(
  rows: readonly T[],
  order: readonly string[] | undefined,
): boolean {
  if (order === undefined || order.length === 0 || rows.length === 0) return false;
  const saved = new Set(order);
  return rows.some((row) => saved.has(row.id));
}

/** 按 `order` 排好同 Agent 的账号；新入库或未列出的账号接在末尾。 */
export function applyAccountOrder<T extends { id: string }>(
  rows: readonly T[],
  order: readonly string[] | undefined,
): T[] {
  return applyAgentOrder(rows, order ?? []);
}

/** 只重排 `visibleIds` 里当前可见的账号，筛选或搜索隐藏的账号留在原邻居旁边。 */
export function reorderAccountIds<T extends { id: string }>(
  fullOrderedRows: readonly T[],
  visibleIds: readonly string[],
  from: number,
  to: number,
): string[] {
  return applyVisibleMove(fullOrderedRows, visibleIds, from, to).map((row) => row.id);
}

/** 网格第 `index` 格的左上角偏移（相对第 0 格）。 */
export function gridCellOrigin(
  index: number,
  columns: number,
  colStride: number,
  rowStride: number,
): GridPoint {
  const cols = Math.max(1, columns);
  return {
    x: (index % cols) * colStride,
    y: Math.floor(index / cols) * rowStride,
  };
}

/**
 * 二维网格松手落点：按拖动项当前偏移后的单元格原点四舍五入到最近列与行，
 * 再夹紧到 `[0, count - 1]`，兼容尾行不满列的情况。
 */
export function gridTargetIndex(
  from: number,
  dx: number,
  dy: number,
  columns: number,
  count: number,
  colStride: number,
  rowStride: number,
): number {
  if (count <= 1 || from < 0 || from >= count || colStride <= 0 || rowStride <= 0) {
    return Math.max(0, Math.min(count - 1, from));
  }
  const cols = Math.max(1, columns);
  const origin = gridCellOrigin(from, cols, colStride, rowStride);
  const maxRow = Math.floor((count - 1) / cols);
  const col = Math.max(0, Math.min(cols - 1, Math.round((origin.x + dx) / colStride)));
  const row = Math.max(0, Math.min(maxRow, Math.round((origin.y + dy) / rowStride)));
  return Math.min(count - 1, row * cols + col);
}

/**
 * 二维网格被挤开卡片的让位位移（支持跨行折返）：拖着的那张本身由手势跟手，这里返回 `(0, 0)`。
 */
export function gridNeighborShift(
  index: number,
  from: number,
  target: number,
  columns: number,
  colStride: number,
  rowStride: number,
): GridPoint {
  if (index === from || from === target) return { x: 0, y: 0 };
  let dest = index;
  if (from < target && index > from && index <= target) dest = index - 1;
  else if (from > target && index >= target && index < from) dest = index + 1;
  else return { x: 0, y: 0 };

  const cur = gridCellOrigin(index, columns, colStride, rowStride);
  const next = gridCellOrigin(dest, columns, colStride, rowStride);
  return { x: next.x - cur.x, y: next.y - cur.y };
}

/** 拖动项从 `from` 格落到 `to` 格的二维布局位移。 */
export function gridSlotTravel(
  from: number,
  to: number,
  columns: number,
  colStride: number,
  rowStride: number,
): GridPoint {
  if (from === to || from < 0 || to < 0) return { x: 0, y: 0 };
  const start = gridCellOrigin(from, columns, colStride, rowStride);
  const end = gridCellOrigin(to, columns, colStride, rowStride);
  return { x: end.x - start.x, y: end.y - start.y };
}
