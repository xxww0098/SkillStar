import {
  createAnimatedValue,
  reduceMotion,
  type AnimatedValue,
  type LayoutAnimationAnimation,
  type ViewRef,
  type ViewStyle,
} from "nsh";

// Motion tokens. The spec is docs/features/frontend/README.md「动画」.
// Call sites use the helpers below and do not pick their own curves.
//
// nsh parses timing functions itself (keywords, `cubic-bezier()`, and
// native physical `spring(stiffness, damping[, mass])`), does not resolve
// `var()`, and theme.json drops values that are not colors, fonts or
// lengths, so the `--ease-*` / `--duration-*` names live as these
// constants. CSS `linear()` is still rejected; physical springs use
// `spring(stiffness, damping[, mass])` instead (`EASE_SPRING`), where nsh
// derives the settle duration from the spring physics and ignores
// `transitionDuration`.
//
// Mount-time entrances (`createModalMotion`, `createVeilMotion`,
// `createPopoverMotion`, `createFloatMotion`, `createSheetMotion`) run
// natively on the UI thread via minimal `createAnimatedValue` channels
// (1–3 nodes instead of `createMotion`'s 11-node full matrix) so 60/120Hz
// refresh never blocks on JS frames and native nodes release immediately on
// unmount without lingering until cycle GC.

/** `--ease-out`: entrances. */
export const EASE_OUT = "cubic-bezier(0, 0, .58, 1)";

/** `--ease-out-strong`: a small part settling right after a click. */
export const EASE_OUT_STRONG = "cubic-bezier(.22, 1, .36, 1)";

/** `--ease-in`: exits only. */
export const EASE_IN = "cubic-bezier(.42, 0, 1, 1)";

/** `--ease-in-out`: on-screen moves. Not for entrances. */
export const EASE_IN_OUT = "cubic-bezier(.42, 0, .58, 1)";

/** `--ease-overshoot`: about 10% past, then back. Sub-64px confirmations. */
export const EASE_OVERSHOOT = "cubic-bezier(.34, 1.56, .64, 1)";

/** Cubic-bezier tuples mirroring the shared tokens for native UI-thread animations. */
export const BEZIER_OUT: [number, number, number, number] = [0, 0, 0.58, 1];
export const BEZIER_OUT_STRONG: [number, number, number, number] = [0.22, 1, 0.36, 1];
export const BEZIER_IN: [number, number, number, number] = [0.42, 0, 1, 1];
export const BEZIER_IN_OUT: [number, number, number, number] = [0.42, 0, 0.58, 1];

/**
 * `--ease-spring`: nsh 0.6+ native physical spring (`zeta ≈ 0.598` -> ~9.6%
 * overshoot, `settle_ms ≈ 300ms` matching `DURATION_SETTLE`). Self-timed
 * natively; `transitionDuration` is unused when paired with this curve.
 */
export const EASE_SPRING = "spring(1480, 46)";

/** `--duration-sm`: small UI entrances and short on-screen moves. */
export const DURATION_SM = 200;

/** `--duration-md`: dialogs and popovers with content. */
export const DURATION_MD = 300;

/** `--duration-lg`: sheets and the toast entrance. */
export const DURATION_LG = 400;

/** Small exits. Shorter than `--duration-sm`, inside 120–200ms. */
export const DURATION_SM_OUT = 160;

/** Hover and press, inside 100–150ms. */
export const DURATION_PRESS = 120;

/** Reduce Motion fade. Movement and scale are dropped around it. */
export const DURATION_REDUCED = 150;

/** Overshoot settle: 1.5× `--duration-sm`, so the return has time. */
export const DURATION_SETTLE = Math.round(DURATION_SM * 1.5);

/**
 * Segmented stretch. A touch slower than the slide (`DURATION_SM`) so the
 * capsule leads and settles after the glide. The 12% scale is unchanged.
 */
export const DURATION_STRETCH = DURATION_SM + 50;

/** On-screen move duration. The segmented stretch starts back after this. */
export const MOTION_MS = DURATION_SM;

export type MotionScale = "sm" | "md" | "lg";
export type MotionPhase = "enter" | "exit";

export { reduceMotion };

/** True when travel and scale are allowed (the inverse of the system setting). */
export function motionEnabled(): boolean {
  return !reduceMotion();
}

function durationOf(phase: MotionPhase, scale: MotionScale): number {
  if (phase === "exit") {
    // Shorter than the matching entrance, and still inside that size's band
    // where the band allows it (small exits are 120–200).
    if (scale === "sm") return DURATION_SM_OUT;
    if (scale === "md") return DURATION_SM;
    return DURATION_MD;
  }
  if (scale === "sm") return DURATION_SM;
  if (scale === "md") return DURATION_MD;
  return DURATION_LG;
}

function reducedFade(): ViewStyle {
  return {
    transitionProperty: "opacity",
    transitionDuration: DURATION_REDUCED,
    transitionTimingFunction: EASE_OUT,
  };
}

/**
 * Enter or leave. `move` adds transform to the opacity channel. Reduce
 * Motion keeps the fade and drops the transform channel.
 */
export function phaseTransition(
  phase: MotionPhase,
  scale: MotionScale = "md",
  move = false,
): ViewStyle {
  if (!motionEnabled()) return reducedFade();
  return {
    transitionProperty: move ? "opacity, transform" : "opacity",
    transitionDuration: durationOf(phase, scale),
    transitionTimingFunction: phase === "exit" ? EASE_IN : EASE_OUT,
  };
}

/**
 * Dialog / popover entrance: opacity, plus transform when `move` is set.
 * Medium duration. Never animate width, height or margin through this.
 */
export function fadeTransition(move = false): ViewStyle {
  return phaseTransition("enter", "md", move);
}

/** On-screen move: transform only, `--ease-in-out`. Empty under Reduce Motion. */
export function motionTransition(): ViewStyle {
  if (!motionEnabled()) return {};
  return {
    transitionProperty: "transform",
    transitionDuration: DURATION_SM,
    transitionTimingFunction: EASE_IN_OUT,
  };
}

/** Segmented capsule stretch: transform only, a touch slower than the slide. */
export function stretchTransition(): ViewStyle {
  if (!motionEnabled()) return {};
  return {
    transitionProperty: "transform",
    transitionDuration: DURATION_STRETCH,
    transitionTimingFunction: EASE_IN_OUT,
  };
}

/**
 * Native physical spring transition (`spring(stiffness, damping[, mass])`).
 * Reduce Motion snaps immediately with an empty style.
 */
export function springTransition(
  property = "transform",
  timing: `spring(${string})` = EASE_SPRING,
): ViewStyle {
  if (!motionEnabled()) return {};
  return {
    transitionProperty: property,
    transitionTimingFunction: timing,
  };
}

/**
 * Switch knob and other sub-64px confirms. Uses nsh's native physical
 * spring (`EASE_SPRING`, ~10% overshoot, ~300ms settle). Reduce Motion lands
 * immediately: the knob has no opacity to keep.
 */
export function settleTransition(): ViewStyle {
  return springTransition("transform", EASE_SPRING);
}

/**
 * The uninstall control's fill. Hover/press band, `--ease-out`. This is the
 * only color transition; every other hover stays zero-frame. Reduce Motion
 * snaps the fill.
 */
export function pressTransition(): ViewStyle {
  if (!motionEnabled()) return {};
  return {
    transitionProperty: "background-color, border-color",
    transitionDuration: DURATION_PRESS,
    transitionTimingFunction: EASE_OUT,
  };
}

/**
 * Keep-alive layer crossfade (pages, sidebar mode rails, scope panes).
 * Pure GPU alpha blend — zero layout work, and Reduce Motion retains the
 * gentle 150ms fade per the accessibility contract.
 */
export function crossfadeTransition(): ViewStyle {
  return {
    transitionProperty: "opacity",
    transitionDuration: motionEnabled() ? DURATION_SM_OUT : DURATION_REDUCED,
    transitionTimingFunction: EASE_OUT,
  };
}

/**
 * Gliding navigation indicator (SkillsNav, AccountsProviderMenu, SettingsNav):
 * slides on `transform` (`--ease-in-out`, `--duration-sm`) and fades cleanly
 * on `opacity` when entering/leaving unhighlighted routes such as Settings.
 */
export function navBoxTransition(): ViewStyle {
  if (!motionEnabled()) return reducedFade();
  return {
    transitionProperty: "transform, opacity",
    transitionDuration: DURATION_SM,
    transitionTimingFunction: EASE_IN_OUT,
  };
}

/**
 * GPU-composited progress bar fill (`scaleX` from left origin) instead of
 * layout-reflowing `width` percentage changes.
 */
export function progressBarTransition(): ViewStyle {
  if (!motionEnabled()) return {};
  return {
    transitionProperty: "transform",
    transitionDuration: DURATION_SM,
    transitionTimingFunction: EASE_OUT,
  };
}

/**
 * Native zero-JS tactile press compression for `activeStyle` on buttons and
 * compact switches. Omits transform under Reduce Motion while preserving color
 * state feedback.
 */
export function pressScaleStyle(scale = 0.97): ViewStyle {
  if (!motionEnabled()) return {};
  return { transform: `scale(${scale})` };
}

/**
 * Single-layout native frame glide for `ViewRef.animateLayout` (e.g. sidebar
 * width collapse/expand — `--ease-in-out`, `--duration-sm`).
 */
export function layoutGlideConfig(): LayoutAnimationAnimation {
  return {
    type: "bezier",
    duration: DURATION_SM,
    bezier: BEZIER_IN_OUT,
  };
}

/**
 * Schedule `ViewRef.animateLayout(layoutGlideConfig())` on each live ref when
 * motion is enabled; suppressed under Reduce Motion so layout snaps directly.
 */
export function glideLayout(
  refs: readonly (Pick<ViewRef, "animateLayout"> | null | undefined)[],
): boolean {
  if (!motionEnabled()) return false;
  const glide = layoutGlideConfig();
  for (const ref of refs) {
    ref?.animateLayout(glide);
  }
  return true;
}

/** Minimal UI-thread entrance handle: spread `.style` into the target View and
 * call `.stop()` inside `cleanup()`. */
export interface EntranceMotion {
  readonly style: ViewStyle;
  stop(): void;
}

interface EntranceConfig {
  opacityDuration: number;
  travelDuration: number;
  translateX?: number;
  translateY?: number;
  scale?: number;
}

function createEntranceMotion(config: EntranceConfig): EntranceMotion {
  const opacity = createAnimatedValue(0);
  if (!motionEnabled()) {
    void opacity.timing(1, {
      duration: DURATION_REDUCED,
      easing: BEZIER_OUT,
    });
    return {
      style: { opacity },
      stop: () => {
        void opacity.stop();
      },
    };
  }

  const values: AnimatedValue[] = [opacity];
  const transform: NonNullable<ViewStyle["transform"]> & unknown[] = [];

  void opacity.timing(1, {
    duration: config.opacityDuration,
    easing: BEZIER_OUT,
  });

  if (config.translateX !== undefined && config.translateX !== 0) {
    const tx = createAnimatedValue(config.translateX);
    values.push(tx);
    transform.push({ translateX: tx });
    void tx.timing(0, {
      duration: config.travelDuration,
      easing: BEZIER_OUT_STRONG,
    });
  }

  if (config.translateY !== undefined && config.translateY !== 0) {
    const ty = createAnimatedValue(config.translateY);
    values.push(ty);
    transform.push({ translateY: ty });
    void ty.timing(0, {
      duration: config.travelDuration,
      easing: BEZIER_OUT_STRONG,
    });
  }

  if (config.scale !== undefined && config.scale !== 1) {
    const sc = createAnimatedValue(config.scale);
    values.push(sc);
    transform.push({ scale: sc });
    void sc.timing(1, {
      duration: config.travelDuration,
      easing: BEZIER_OUT_STRONG,
    });
  }

  const style: ViewStyle =
    transform.length > 0
      ? { opacity, transform: transform as ViewStyle["transform"] }
      : { opacity };

  return {
    style,
    stop: () => {
      for (const value of values) {
        void value.stop();
      }
    },
  };
}

/**
 * Native UI-thread backdrop veil fade (`0 → 1` opacity). Spread `.opacity`
 * into the veil `View`'s style.
 */
export function createVeilMotion(): { opacity: AnimatedValue; stop: () => void } {
  const opacity = createAnimatedValue(0);
  void opacity.timing(1, {
    duration: motionEnabled() ? DURATION_SM : DURATION_REDUCED,
    easing: BEZIER_OUT,
  });
  return {
    opacity,
    stop: () => {
      void opacity.stop();
    },
  };
}

/**
 * Native UI-thread modal/dialog card entrance: subtle rise-in & scale settle
 * (`translateY: +10 → 0`, `scale: 0.97 → 1` over `--duration-md` /
 * `--ease-out-strong`; `opacity: 0 → 1` completes slightly earlier over
 * `--duration-sm` / `--ease-out`). Reduce Motion fades opacity only over 150ms.
 */
export function createModalMotion(): EntranceMotion {
  return createEntranceMotion({
    opacityDuration: DURATION_SM,
    travelDuration: DURATION_MD,
    translateY: 10,
    scale: 0.97,
  });
}

/**
 * Native UI-thread anchored menu/popover entrance from its trigger edge
 * (`direction: "down"` drops 6px from top; `"up"` rises 6px from bottom;
 * opacity completes slightly earlier over 160ms).
 */
export function createPopoverMotion(direction: "down" | "up" = "down"): EntranceMotion {
  return createEntranceMotion({
    opacityDuration: DURATION_SM_OUT,
    travelDuration: DURATION_SM,
    translateY: direction === "down" ? -6 : 6,
    scale: 0.97,
  });
}

/**
 * Native UI-thread floating control entrance (BackToTopButton, SelectionBar,
 * JobCard). Runs strictly on transform + opacity without touching layout.
 */
export function createFloatMotion(from: "bottom" | "right" = "bottom"): EntranceMotion {
  return createEntranceMotion(
    from === "bottom"
      ? {
          opacityDuration: DURATION_SM_OUT,
          travelDuration: DURATION_SM,
          translateY: 14,
          scale: 0.95,
        }
      : {
          opacityDuration: DURATION_SM_OUT,
          travelDuration: DURATION_SM,
          translateX: 16,
          scale: 0.97,
        },
  );
}

/**
 * Native UI-thread reveal for floating detail sheets (`chrome/sheet.tsx`):
 * the outer track reserves `DETAIL_COLUMN_W` in Frame 1 with zero width
 * animation while the inner floating card glides 12px horizontally into place.
 */
export function createSheetMotion(): EntranceMotion {
  return createEntranceMotion({
    opacityDuration: DURATION_SM_OUT,
    travelDuration: DURATION_SM,
    translateX: 12,
  });
}

function hexToRgb(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 0xff, (n >> 8) & 0xff, n & 0xff];
}

export function mixHex(from: string, to: string, t: number): string {
  const a = hexToRgb(from);
  const b = hexToRgb(to);
  const ch = (i: number) =>
    Math.round(Math.min(255, Math.max(0, a[i] + (b[i] - a[i]) * t)))
      .toString(16)
      .padStart(2, "0");
  return `#${ch(0)}${ch(1)}${ch(2)}`;
}
