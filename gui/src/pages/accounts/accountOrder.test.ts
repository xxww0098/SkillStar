import { expect, test } from "nsh/test";
import {
  applyAccountOrder,
  gridCellOrigin,
  gridNeighborShift,
  gridSlotTravel,
  gridTargetIndex,
  hasActiveAccountOrder,
  reorderAccountIds,
} from "./accountOrder";

const rows = [
  { id: "a1" },
  { id: "a2" },
  { id: "a3" },
  { id: "a4" },
];

test("hasActiveAccountOrder and applyAccountOrder ignore stale ids and append newcomers", () => {
  expect(hasActiveAccountOrder(rows, undefined)).toBe(false);
  expect(hasActiveAccountOrder(rows, [])).toBe(false);
  expect(hasActiveAccountOrder(rows, ["deleted-1", "deleted-2"])).toBe(false);
  expect(hasActiveAccountOrder([], ["a1"])).toBe(false);
  expect(hasActiveAccountOrder(rows, ["deleted-1", "a3"])).toBe(true);

  expect(applyAccountOrder(rows, ["a3", "missing", "a1", "a3"]).map((r) => r.id)).toEqual([
    "a3",
    "a1",
    "a2",
    "a4",
  ]);
});

test("reorderAccountIds moves visible items while leaving filtered items beside old neighbors", () => {
  const full = [{ id: "a1" }, { id: "hidden" }, { id: "a2" }, { id: "a3" }];
  expect(reorderAccountIds(full, ["a1", "a2", "a3"], 2, 0)).toEqual([
    "a3",
    "a1",
    "hidden",
    "a2",
  ]);
  expect(reorderAccountIds(full, ["a1", "a2", "a3"], 0, 2)).toEqual([
    "hidden",
    "a2",
    "a3",
    "a1",
  ]);
});

test("2D grid geometry handles 2-col, 3-col, diagonal drags, cross-row wraps, and incomplete last rows", () => {
  const colStride = 528;
  const rowStride = 226;

  expect(gridCellOrigin(0, 2, colStride, rowStride)).toEqual({ x: 0, y: 0 });
  expect(gridCellOrigin(1, 2, colStride, rowStride)).toEqual({ x: 528, y: 0 });
  expect(gridCellOrigin(2, 2, colStride, rowStride)).toEqual({ x: 0, y: 226 });
  expect(gridCellOrigin(3, 2, colStride, rowStride)).toEqual({ x: 528, y: 226 });

  // Horizontal swap in 2-col row 0: 0 -> 1.
  expect(gridTargetIndex(0, colStride, 0, 2, 5, colStride, rowStride)).toBe(1);
  // Diagonal drag from 0 -> 3 (row 1 col 1).
  expect(gridTargetIndex(0, colStride, rowStride, 2, 5, colStride, rowStride)).toBe(3);
  // Incomplete last row (count = 5, 2 cols): dragging from index 1 down to col 1 row 2 clamps to last item (index 4).
  expect(gridTargetIndex(1, 0, 2 * rowStride, 2, 5, colStride, rowStride)).toBe(4);
  // 3-column grid: drag 0 -> 4 (row 1 col 1).
  expect(gridTargetIndex(0, 352, 168, 3, 7, 352, 168)).toBe(4);

  // Neighbor shifts across rows when dragging 0 -> 3 in 2-col grid:
  // item 1 shifts left to 0; item 2 wraps from (0, row1) up-right to (col1, row0); item 3 shifts left to 2; item 4 stays.
  expect(gridNeighborShift(0, 0, 3, 2, colStride, rowStride)).toEqual({ x: 0, y: 0 });
  expect(gridNeighborShift(1, 0, 3, 2, colStride, rowStride)).toEqual({ x: -colStride, y: 0 });
  expect(gridNeighborShift(2, 0, 3, 2, colStride, rowStride)).toEqual({
    x: colStride,
    y: -rowStride,
  });
  expect(gridNeighborShift(3, 0, 3, 2, colStride, rowStride)).toEqual({ x: -colStride, y: 0 });
  expect(gridNeighborShift(4, 0, 3, 2, colStride, rowStride)).toEqual({ x: 0, y: 0 });

  // Reverse wrap when dragging 3 -> 0 in 2-col grid: item 1 wraps down-left to row 1 col 0.
  expect(gridNeighborShift(1, 3, 0, 2, colStride, rowStride)).toEqual({
    x: -colStride,
    y: rowStride,
  });

  // Exact slot travel from 0 -> 3 and back 3 -> 0.
  expect(gridSlotTravel(0, 3, 2, colStride, rowStride)).toEqual({ x: colStride, y: rowStride });
  expect(gridSlotTravel(3, 0, 2, colStride, rowStride)).toEqual({ x: -colStride, y: -rowStride });
  expect(gridSlotTravel(2, 2, 2, colStride, rowStride)).toEqual({ x: 0, y: 0 });
});
