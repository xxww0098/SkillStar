import { expect, test } from "nsh/test";
import { applyAgentOrder, applyVisibleMove } from "./agentOrder";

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

test("applyVisibleMove leaves hidden agents beside their old neighbors", () => {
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
