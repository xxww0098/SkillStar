import { expect, test } from "nsh/test";
import {
  applyAgentOrder,
  applyVisibleMove,
  moveItem,
  neighborShift,
  slotTravel,
  targetIndexByCenters,
  targetIndexByStride,
} from "./agentOrder";

const rows = [
  { id: "codex" },
  { id: "claude" },
  { id: "cursor" },
  { id: "grok" },
];

test("applyAgentOrder keeps the registry order until the user has one, then appends newcomers", () => {
  expect(applyAgentOrder(rows, []).map((row) => row.id)).toEqual([
    "codex",
    "claude",
    "cursor",
    "grok",
  ]);
  expect(applyAgentOrder(rows, ["grok", "codex", "missing"]).map((row) => row.id)).toEqual([
    "grok",
    "codex",
    "claude",
    "cursor",
  ]);
  expect(applyAgentOrder(rows, ["grok", "grok", "cursor"]).map((row) => row.id)).toEqual([
    "grok",
    "cursor",
    "codex",
    "claude",
  ]);
});

test("moveItem and applyVisibleMove leave hidden agents beside their old neighbors", () => {
  expect(moveItem(rows, 0, 2).map((row) => row.id)).toEqual([
    "claude",
    "cursor",
    "codex",
    "grok",
  ]);
  expect(moveItem(rows, 0, 0)).toEqual(rows.slice());

  // 可见的是 codex、cursor、grok；claude 没有账号，不在下拉窗里。
  const visible = ["codex", "cursor", "grok"];
  expect(applyVisibleMove(rows, visible, 2, 0).map((row) => row.id)).toEqual([
    "grok",
    "codex",
    "claude",
    "cursor",
  ]);
  expect(applyVisibleMove(rows, visible, 0, 2).map((row) => row.id)).toEqual([
    "claude",
    "cursor",
    "grok",
    "codex",
  ]);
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
