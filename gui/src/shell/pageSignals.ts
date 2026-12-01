import { computed, type Accessor } from "nsh";

/** A keep-alive page reads its sources while visible and retains the last projection while hidden. */
export function createPageGate(active: Accessor<boolean>) {
  return function gated<T>(
    read: Accessor<T>,
    fallback: T,
    equals?: (previous: T, next: T) => boolean,
  ): Accessor<T> {
    return computed<T>(
      (previous) => active() ? read() : previous === undefined ? fallback : previous,
      equals ? { equals } : undefined,
    );
  };
}

export function sameElements<T>(a: readonly T[], b: readonly T[]): boolean {
  if (a === b) return true;
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i += 1) {
    if (a[i] !== b[i]) return false;
  }
  return true;
}

export function stringArraysEqual(a: readonly string[] | null, b: readonly string[] | null): boolean {
  return a === b || (a !== null && b !== null && sameElements(a, b));
}

export function setsEqual<T>(a: ReadonlySet<T>, b: ReadonlySet<T>): boolean {
  if (a === b) return true;
  if (a.size !== b.size) return false;
  for (const member of a) {
    if (!b.has(member)) return false;
  }
  return true;
}
