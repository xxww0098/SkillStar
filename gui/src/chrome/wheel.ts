import { platform } from "nsh";

// How far one line of a mouse wheel moves SkillStar's scroll containers.
// Every `<Scroll>` / `<List>` that takes a wheel passes
// `wheelLineHeight={WHEEL_LINE_HEIGHT}` beside its `smoothWheel`, so the
// wheel is tuned here alone and feels the same on every page.
//
// A notched wheel reports lines (macOS accelerates a quick run: more lines
// per notch). nsh's default is the platform's own line, 10 points on
// macOS (measured: AppKit's own `NSScrollView` moves 10 for a one-line
// event, at once). Chromium moves 40 for that event
// (`ui/events/cocoa/cocoa_event_utils.h`, `kScrollbarPixelsPerCocoaTick`,
// which its source sets against the system's 10), and `smoothWheel` glides
// a notch on Chromium's curve. Gliding a quarter of the step that curve was
// made for read as slow next to a browser or an editor, so on macOS a line
// moves Chromium's 40; elsewhere 0 keeps the platform's own.
//
// Only a notched wheel reads this: a trackpad's gesture is the system's.

/** Points one wheel line moves on macOS (Chromium's `kScrollbarPixelsPerCocoaTick`). */
export const MACOS_WHEEL_LINE_PT = 40;

/** `wheelLineHeight` of every scroll container; 0 is the platform's own. */
export const WHEEL_LINE_HEIGHT: number =
  platform.os === "macos" ? MACOS_WHEEL_LINE_PT : 0;
