import {
  Easing,
  View,
  createAnimatedValue,
  effect,
  signal,
  untracked,
  type JSX,
  type ViewStyle,
} from "nsh";
import { hexAlpha, paletteToken } from "../services/themeMode";
import { createSpinnerGate, realTimer } from "./delayedFlag";
import { EASE_IN_OUT, motionEnabled, motionTransition } from "./motion";
import { Icon, type IconName } from "./icons";

// Loading feedback — chrome::Pulse / icon_spin / icon_sweep parity
// (chrome/mod.rs:85-238).
//
// - Skeleton bars pulse on a stepped cadence (PULSE_FPS 20 in GPUI; the
//   native `pulse` keyframes here sample below refresh on purpose) and stay
//   static under Reduce Motion.
// - Spinners turn 0.8s per revolution (SPIN_MS) and stop on a turn
//   boundary. A `loader` glyph waits 300ms and, until then, is an empty
//   box of the same size so a fast probe does not flash the glyph.
//   Reduce Motion shows the glyph with the flag and does not spin.
// - A glyph whose work is not a refresh breathes instead of turning
//   (IconPulse): it keeps its shape and fades to half and back (PULSE_MS).
//   Reduce Motion leaves it still.
// - The translate button's laser sweeps a glyph left to right once per
//   second (SWEEP_PASS_MS) and the glyph dims under it (IconSweep).
//
// nsh 纪律：组件体只执行一次，所以「按 props 换形」一律走 JSX 的 <If>
// 表达式，不在函数顶部对 props 做一次性判断——那样 prop 之后再变，组件
// 不会重画（首帧是静止字形就永远是静止字形）。

/** Spinner cadence: 0.8s per revolution. */
export const SPIN_MS = 800;

/** One sweep pass across the glyph (GPUI's Animation::new(1s)). */
export const SWEEP_PASS_MS = 1000;

/** One breath of a busy glyph: full, half, full. */
export const PULSE_MS = 1200;

/** Beam width: a fading tail plus SWEEP_CORE_W of bright leading edge
 * (chrome/mod.rs SWEEP_BEAM_W / SWEEP_CORE_W). */
const SWEEP_BEAM_W = 10;
const SWEEP_CORE_W = 2;

/**
 * A spinning glyph. Action icons turn from the press and coast to the next
 * upright stop (and at least 500ms). `name="loader"` waits 300ms unless
 * `defer` is false, and paints an empty box until the frame exists.
 * `reserve={false}` drops that box out of flow so a short label is not
 * padded by a blank well; the turning frame still takes `size` and coasts.
 * `spin` false under Reduce Motion drops the frame on that tick.
 */
export function IconSpin(props: {
  name: IconName;
  size?: number;
  color: string;
  spin: boolean;
  /**
   * When omitted, only `loader` waits 300ms. Pass false to turn a loader
   * from the first frame (the corner job card already waited).
   */
  defer?: boolean;
  /**
   * Recycled-slot entity identity. Changing this key disposes the in-flight
   * SpinnerGate and drops the spinning frame immediately without coasting so a
   * newly bound card never inherits the old card's spinner.
   */
  resetKey?: string;
  /** Test id on the turning frame (the spinning half only). */
  testID?: string;
  /**
   * Deferred loaders keep a same-size empty box by default so siblings do not
   * jump. `false` parks that box out of flow; the turning frame (including the
   * coast after `spin` drops) still occupies `size`.
   */
  reserve?: boolean;
}): JSX.Element {
  const size = props.size ?? 16;
  const frame = signal(false);
  // 懒分配 SpinnerGate：静止图标在首次 spin 为 true 前不建定时器、不订 reduceMotion、
  // 卸载也不排 setTimeout(..., 0) 清理，避免大列表滚动回收时堆积空转开销。
  let gate: ReturnType<typeof createSpinnerGate> | null = null;
  let kill: ReturnType<typeof setTimeout> | null = null;
  let lastResetKey = untracked(() => props.resetKey);
  effect(() => {
    if (kill) {
      clearTimeout(kill);
      kill = null;
    }
    const nextKey = props.resetKey;
    const want = props.spin;
    if (nextKey !== lastResetKey) {
      lastResetKey = nextKey;
      gate?.dispose();
      gate = null;
      // Drop the spinning frame immediately whenever the newly bound entity
      // will not synchronously reveal on this same tick (`!want`, or a
      // deferred loader waiting `APPEAR_MS` under normal motion). When an
      // immediate action icon recycles busy -> busy, the fresh gate reveals
      // synchronously below so we avoid an unmount/remount churn; idle slots
      // still avoid subscribing to `reduceMotion` before first spin.
      if (untracked(frame)) {
        const defer = props.defer ?? props.name === "loader";
        if (!want || (defer && motionEnabled())) {
          frame.set(false);
        }
      }
    }
    if (!want && gate === null) {
      return;
    }
    if (gate === null) {
      gate = createSpinnerGate({
        timer: realTimer(),
        onFrame: (visible) => frame.set(visible),
      });
    }
    const defer = props.defer ?? props.name === "loader";
    gate.setWant(want, defer, !motionEnabled());
    return () => {
      kill = setTimeout(() => {
        kill = null;
        gate?.dispose();
        gate = null;
      }, 0);
    };
  });
  const blankLoader = () => props.name === "loader" && props.defer !== false;
  return (
    <If
      when={frame()}
      else={
        blankLoader() ? (
          <View
            style={{
              width: props.reserve === false ? 0 : size,
              height: props.reserve === false ? 0 : size,
              flexShrink: 0,
              position: props.reserve === false ? "absolute" : "relative",
            }}
          />
        ) : (
          <Icon name={props.name} size={size} color={props.color} />
        )
      }
    >
      <View
        testID={props.testID}
        style={{
          width: size,
          height: size,
          flexShrink: 0,
          ...spinStyle(),
        }}
      >
        <Icon name={props.name} size={size} color={props.color} />
      </View>
    </If>
  );
}

/** A swept glyph — icon_sweep parity (chrome/mod.rs:113-162). While `sweep`
 * is set a laser beam crosses the glyph left to right once per second and the
 * glyph dims to 0.35, so the beam reads as the moving part; the pass stops (and
 * settles out of sight) as soon as the flag drops, and Reduce Motion skips the
 * pass, leaving the dimmed glyph. The beam is an animated `translateX` on a
 * clipped one-glyph frame, so its frames never lay the page out again. */
export function IconSweep(props: {
  name: IconName;
  size?: number;
  color: string;
  sweep: boolean;
  /** Test id on the laser beam (the sweeping half only). */
  testID?: string;
}): JSX.Element {
  const size = props.size ?? 16;
  const beam = createAnimatedValue(-SWEEP_BEAM_W);
  effect(() => {
    // props.sweep 在 effect 里读取：pending 从无到有、从有到无都重新起停。
    if (!props.sweep || !motionEnabled()) return;
    beam.set(-SWEEP_BEAM_W);
    void beam.keyframes([-SWEEP_BEAM_W, size], {
      duration: SWEEP_PASS_MS,
      easing: Easing.linear,
      iterations: "infinite",
    });
    return () => {
      void beam.stop();
      // 停扫并停回画面外：系统降低动态效果或 pending 收走时，光束不会冻
      // 在字形中间（GPUI 的 icon_sweep 同样「收起在看不见的地方」）。
      beam.set(-SWEEP_BEAM_W);
    };
  });
  const laser = () => paletteToken("accent");
  return (
    <If
      when={props.sweep}
      else={<Icon name={props.name} size={size} color={props.color} />}
    >
      <View
        style={{
          position: "relative",
          width: size,
          height: size,
          flexShrink: 0,
          overflow: "hidden",
        }}
      >
        <View style={{ width: "100%", height: "100%", opacity: 0.35 }}>
          <Icon name={props.name} size={size} color={props.color} />
        </View>
        <View
          testID={props.testID}
          style={{
            position: "absolute",
            top: 0,
            bottom: 0,
            left: 0,
            width: SWEEP_BEAM_W,
            transform: [{ translateX: beam }],
          }}
        >
          <View
            style={{
              position: "absolute",
              top: 0,
              bottom: 0,
              left: 0,
              width: SWEEP_BEAM_W - SWEEP_CORE_W,
              backgroundImage: `linear-gradient(90deg, ${hexAlpha(laser(), 0)}, ${hexAlpha(
                laser(),
                0.65,
              )})`,
            }}
          />
          <View
            style={{
              position: "absolute",
              top: 0,
              bottom: 0,
              right: 0,
              width: SWEEP_CORE_W,
              backgroundColor: hexAlpha(laser(), 0.95),
            }}
          />
        </View>
      </View>
    </If>
  );
}

function spinStyle(): ViewStyle {
  if (!motionEnabled()) return {};
  return {
    animationName: "spin",
    animationDuration: SPIN_MS,
    animationIterationCount: "infinite",
    animationTimingFunction: "linear",
  };
}

/**
 * A breathing glyph, for work that is not a refresh. `IconSpin` turns action
 * icons, and a turning glyph beside the refresh button reads as a second
 * refresh; here the glyph keeps its shape and only fades in and out, so it
 * stays "that button, busy". Reduce Motion leaves it still.
 */
export function IconPulse(props: {
  name: IconName;
  size?: number;
  color: string;
  pulse: boolean;
  /** Test id on the breathing frame (the pulsing half only). */
  testID?: string;
}): JSX.Element {
  const size = props.size ?? 16;
  return (
    <If
      when={props.pulse}
      else={<Icon name={props.name} size={size} color={props.color} />}
    >
      <View
        testID={props.testID}
        style={{ width: size, height: size, flexShrink: 0, ...pulseStyle(PULSE_MS) }}
      >
        <Icon name={props.name} size={size} color={props.color} />
      </View>
    </If>
  );
}

/** Skeleton bar. `secondary` halves the fill's presence. Pulse stops under RM. */
export function Pulse(props: {
  id: string;
  secondary?: boolean;
  style?: ViewStyle;
}): JSX.Element {
  return (
    <View
      testID={props.id}
      style={{
        width: "100%",
        height: 16,
        backgroundColor: paletteToken("well"),
        opacity: props.secondary ? 0.5 : 1,
        ...pulseStyle(),
        ...props.style,
      }}
    />
  );
}

/** `duration` is one full → half → full pass (skeletons take the slow 2s). */
function pulseStyle(duration = 2000): ViewStyle {
  if (!motionEnabled()) return {};
  return {
    animationName: "pulse",
    animationDuration: duration,
    animationIterationCount: "infinite",
    animationTimingFunction: EASE_IN_OUT,
    animationFrameRate: 20,
  };
}

/**
 * Shared GPU-rotated disclosure chevron:
 * - `base="right"` (default): rotates `0deg → 90deg` when open.
 * - `base="down"`: rotates `0deg → 180deg` when open.
 * Runs strictly on `transform` (`motionTransition()`) and snaps under Reduce Motion.
 */
export function RotatingChevron(props: {
  open: boolean;
  base?: "right" | "down";
  size?: number;
  color?: string;
  /** 箭头所在行的光标；不设就沿用外层。 */
  cursor?: ViewStyle["cursor"];
}): JSX.Element {
  const size = () => props.size ?? 14;
  const base = () => props.base ?? "right";
  const angle = () => (props.open ? (base() === "right" ? "90deg" : "180deg") : "0deg");
  return (
    <View
      style={{
        width: size(),
        height: size(),
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        flexShrink: 0,
        cursor: props.cursor,
        transform: `rotate(${angle()})`,
        ...motionTransition(),
      }}
    >
      <Icon
        name={base() === "right" ? "chevronRight" : "chevronDown"}
        size={size()}
        color={props.color ?? paletteToken("fg_muted")}
      />
    </View>
  );
}
