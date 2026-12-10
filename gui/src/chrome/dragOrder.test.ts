import { expect, test } from "nsh/test";
import {
  cumulativeSlots,
  moveItem,
  neighborShift,
  slotTravel,
  targetIndexByCenters,
  targetIndexByStride,
} from "./dragOrder";

const ids = ["codex", "claude", "cursor", "grok"];

test("moveItem drops an item at the slot it is released on, and leaves the rest in order", () => {
  expect(moveItem(ids, 0, 2)).toEqual(["claude", "cursor", "codex", "grok"]);
  expect(moveItem(ids, 3, 0)).toEqual(["grok", "codex", "claude", "cursor"]);
  expect(moveItem(ids, 1, 1)).toEqual(ids.slice());
  expect(moveItem(ids, 0, 9)).toEqual(ids.slice());
});

test("drop index follows the pointer for equal rows and for measured cards", () => {
  expect(targetIndexByStride(0, 80, 36, 4)).toBe(2);
  expect(targetIndexByStride(3, -100, 36, 4)).toBe(0);
  expect(targetIndexByStride(1, 8, 36, 4)).toBe(1);

  const slots = [
    { top: 0, height: 100 },
    { top: 107, height: 100 },
    { top: 214, height: 80 },
  ];
  expect(targetIndexByCenters(slots, 0, 120)).toBe(1);
  expect(targetIndexByCenters(slots, 0, 300)).toBe(2);
  expect(targetIndexByCenters(slots, 2, -200)).toBe(1);
  expect(neighborShift(1, 0, 2, 107)).toBe(-107);
  expect(neighborShift(0, 0, 2, 107)).toBe(0);
  expect(neighborShift(1, 2, 0, 107)).toBe(107);

  expect(slotTravel([32, 32, 32, 32], 0, 2, 4)).toBe(72);
  expect(slotTravel([100, 200, 80], 0, 1, 7)).toBe(207);
  expect(slotTravel([100, 200, 80], 2, 0, 7)).toBe(-(100 + 7 + 200 + 7));
  expect(slotTravel([100, 200], 0, 0, 7)).toBe(0);
});

test("cumulativeSlots builds sequential list bounds from measured heights and fallback", () => {
  const heights = new Map<string, number>([
    ["a1", 72],
    ["a3", 90],
  ]);
  expect(cumulativeSlots(["a1", "a2", "a3"], heights, 64, 4)).toEqual([
    { top: 0, height: 72 },
    { top: 76, height: 64 },
    { top: 144, height: 90 },
  ]);
});

test("a displaced row yields by the dragged row's height plus the gap, whatever its own height", () => {
  // 三行高 56 / 90 / 40，间距 8。
  const rows = ["a", "b", "c"];
  const heights = new Map<string, number>([
    ["a", 56],
    ["b", 90],
    ["c", 40],
  ]);
  const slots = cumulativeSlots(rows, heights, 48, 8);
  expect(slots).toEqual([
    { top: 0, height: 56 },
    { top: 64, height: 90 },
    { top: 162, height: 40 },
  ]);

  // 往下拖 a：越过 b 的中心（109）落到第 2 槽，越过 c 的中心（182）落到第 3 槽。
  expect(targetIndexByCenters(slots, 0, 60)).toBe(0);
  expect(targetIndexByCenters(slots, 0, 90)).toBe(1);
  expect(targetIndexByCenters(slots, 0, 160)).toBe(2);
  // a 的新顶边是 b、c 连同各自间距之和；b、c 各让出 a 的高度加间距。
  expect(slotTravel([56, 90, 40], 0, 2, 8)).toBe(146);
  expect(neighborShift(1, 0, 2, 56 + 8)).toBe(-64);
  expect(neighborShift(2, 0, 2, 56 + 8)).toBe(-64);

  // 往上拖 c：c 的新顶边回到 0；a、b 各让出 c 的高度加间距，虽然 a、b 都比 c 高。
  expect(slotTravel([56, 90, 40], 2, 0, 8)).toBe(-162);
  expect(neighborShift(0, 2, 0, 40 + 8)).toBe(48);
  expect(neighborShift(1, 2, 0, 40 + 8)).toBe(48);
});
