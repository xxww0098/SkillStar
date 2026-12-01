import { signal } from "nsh";
import { expect, test } from "nsh/test";
import { createPageGate, sameElements, setsEqual, stringArraysEqual } from "./pageSignals";

test("a hidden page preserves null and reads new state when reopened", () => {
  const active = signal(false);
  const source = signal<string | null>("first");
  let reads = 0;
  const value = createPageGate(active)(() => {
    reads++;
    return source();
  }, "initial");
  expect(value()).toBe("initial");
  expect(reads).toBe(0);
  active.set(true);
  expect(value()).toBe("first");
  source.set(null);
  expect(value()).toBe(null);
  active.set(false);
  const before = reads;
  source.set("latest");
  expect(value()).toBe(null);
  expect(reads).toBe(before);
  active.set(true);
  expect(value()).toBe("latest");
});

test("row projections compare identity and order while set projections compare membership", () => {
  const a = { id: "a" };
  const b = { id: "b" };
  expect(sameElements([a, b], [a, b])).toBe(true);
  expect(sameElements([a, b], [b, a])).toBe(false);
  expect(sameElements([a], [{ id: "a" }])).toBe(false);
  expect(stringArraysEqual(null, [])).toBe(false);
  expect(setsEqual(new Set([a, b]), new Set([b, a]))).toBe(true);
  expect(setsEqual(new Set([a]), new Set([b]))).toBe(false);
});
