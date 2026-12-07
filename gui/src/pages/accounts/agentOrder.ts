// 侧栏与额度下拉窗共用的 Agent 顺序。注册表顺序是默认值；用户拖动后的
// id 列表盖在上面。没出现在偏好里的新 Agent 接在末尾。

export interface DragSlot {
  top: number;
  height: number;
}

/** 把 `rows` 排成 `order` 里的先后；偏好里没有的 id 按 `rows` 原序接在末尾。 */
export function applyAgentOrder<T extends { id: string }>(
  rows: readonly T[],
  order: readonly string[],
): T[] {
  if (order.length === 0 || rows.length < 2) return rows.slice();
  const byId = new Map(rows.map((row) => [row.id, row]));
  const seen = new Set<string>();
  const next: T[] = [];
  for (const id of order) {
    const row = byId.get(id);
    if (row === undefined || seen.has(id)) continue;
    next.push(row);
    seen.add(id);
  }
  for (const row of rows) {
    if (!seen.has(row.id)) next.push(row);
  }
  return next;
}

/** 把下标 `from` 的一项挪到下标 `to`（松开时的槽位，不是「插到它前面」）。 */
export function moveItem<T>(items: readonly T[], from: number, to: number): T[] {
  if (
    from === to ||
    from < 0 ||
    to < 0 ||
    from >= items.length ||
    to >= items.length
  ) {
    return items.slice();
  }
  const next = items.slice();
  const [item] = next.splice(from, 1);
  next.splice(to, 0, item);
  return next;
}

/**
 * 只重排 `visibleIds` 里能看见的几项，看不见的留在原邻居旁边。
 * `from` / `to` 是可见列表里的下标。
 */
export function applyVisibleMove<T extends { id: string }>(
  items: readonly T[],
  visibleIds: readonly string[],
  from: number,
  to: number,
): T[] {
  if (
    from === to ||
    from < 0 ||
    to < 0 ||
    from >= visibleIds.length ||
    to >= visibleIds.length
  ) {
    return items.slice();
  }
  const movingId = visibleIds[from];
  const targetId = visibleIds[to];
  const moving = items.find((item) => item.id === movingId);
  if (moving === undefined) return items.slice();
  const without = items.filter((item) => item.id !== movingId);
  const anchor = without.findIndex((item) => item.id === targetId);
  if (anchor < 0) return items.slice();
  const insertAt = from < to ? anchor + 1 : anchor;
  const next = without.slice();
  next.splice(insertAt, 0, moving);
  return next;
}

/** 等高行：手指位移除以行距，四舍五入后夹在列表里。 */
export function targetIndexByStride(
  from: number,
  dy: number,
  stride: number,
  count: number,
): number {
  if (count <= 1 || stride <= 0) return Math.max(0, from);
  const next = Math.round(from + dy / stride);
  return Math.max(0, Math.min(count - 1, next));
}

/**
 * 不等高卡片：拖动项的中心越过谁的中心，谁就让位。
 * 返回值是松开后在这份列表里的下标。
 */
export function targetIndexByCenters(
  slots: readonly DragSlot[],
  from: number,
  dy: number,
): number {
  const origin = slots[from];
  if (origin === undefined || slots.length <= 1) return from;
  const center = origin.top + origin.height / 2 + dy;
  let target = 0;
  for (let i = 0; i < slots.length; i += 1) {
    if (i === from) continue;
    const mid = slots[i].top + slots[i].height / 2;
    if (mid < center) target += 1;
  }
  return Math.max(0, Math.min(slots.length - 1, target));
}

/**
 * 拖动项从 `from` 落到 `to` 时，它的布局顶边移动多少。
 * 经过的是别人的高度加间距，不含自己的高度。
 */
export function slotTravel(
  heights: readonly number[],
  from: number,
  to: number,
  gap: number,
): number {
  if (
    from === to ||
    from < 0 ||
    to < 0 ||
    from >= heights.length ||
    to >= heights.length
  ) {
    return 0;
  }
  const step = from < to ? 1 : -1;
  let dy = 0;
  for (let i = from + step; step > 0 ? i <= to : i >= to; i += step) {
    dy += step * ((heights[i] ?? 0) + gap);
  }
  return dy;
}

/** 被挤开的那几行要让出的位移。拖着的那一行自己跟手指，这里给 0。 */
export function neighborShift(
  index: number,
  from: number,
  target: number,
  span: number,
): number {
  if (index === from || span === 0 || from === target) return 0;
  if (from < target && index > from && index <= target) return -span;
  if (from > target && index >= target && index < from) return span;
  return 0;
}
