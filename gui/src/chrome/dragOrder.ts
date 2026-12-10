// 拖动排序的几何：落点、让位与行程都是纯计算，侧栏、卡片、列表和设置页的行共用。
// 等高行按行距算；不等高的行按实测高度累加出槽位，拖动项的中心越过谁的中心，谁就让位。

/** 一项在列表里占的纵向槽位。 */
export interface DragSlot {
  top: number;
  height: number;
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

/**
 * 被挤开的那几行要让出的位移。拖着的那一行自己跟手，这里给 0。
 * `span` 是拖动项连间距在内占的高度：不管让位的那行多高，它让出的都是这一段。
 */
export function neighborShift(index: number, from: number, target: number, span: number): number {
  if (index === from || span === 0 || from === target) return 0;
  if (from < target && index > from && index <= target) return -span;
  if (from > target && index >= target && index < from) return span;
  return 0;
}

/** 按 `ids` 的顺序把实测高度累加成槽位；没量到的行按 `fallbackHeight` 算。 */
export function cumulativeSlots(
  ids: readonly string[],
  heights: ReadonlyMap<string, number>,
  fallbackHeight: number,
  gap = 0,
): DragSlot[] {
  const slots: DragSlot[] = [];
  let top = 0;
  for (const id of ids) {
    const measured = heights.get(id);
    const height = measured !== undefined && measured > 0 ? measured : fallbackHeight;
    slots.push({ top, height });
    top += height + gap;
  }
  return slots;
}
