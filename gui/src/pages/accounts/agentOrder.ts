// 侧栏与额度下拉窗共用的 Agent 顺序。注册表顺序是默认值；用户拖动后的
// id 列表盖在上面。没出现在偏好里的新 Agent 接在末尾。
// 落点、让位与行程的几何在 `chrome/dragOrder.ts`。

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
