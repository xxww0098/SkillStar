import { Shader, View, lifecycle, reduceMotion, shadersAvailable, type JSX } from "nsh";
import { hexAlpha, isLight, paletteToken } from "../services/themeMode";

const fillWindow = {
  position: "absolute",
  top: 0,
  left: 0,
  right: 0,
  bottom: 0,
  pointerEvents: "none",
} as const;

export function CanvasBackdrop(): JSX.Element {
  return (
    <View
      testID="canvas-backdrop"
      accessibilityElementsHidden
      style={{ ...fillWindow, backgroundColor: paletteToken("bg") }}
    >
      <If when={!isLight()}>
        <If
          when={shadersAvailable()}
          else={
            <View
              testID="deep-space-fallback"
              style={{
                ...fillWindow,
                backgroundImage: `radial-gradient(115% 105% at 56% 45%, ${hexAlpha(paletteToken("info"), 0.08)}, transparent 62%)`,
              }}
            />
          }
        >
          <Shader
            testID="deep-space-shader"
            source={DEEP_SPACE_WGSL}
            uniforms={{ canvas: paletteToken("bg") }}
            paused={reduceMotion() || lifecycle() === "background"}
            style={fillWindow}
          />
        </If>
      </If>
    </View>
  );
}

const DEEP_SPACE_WGSL = /* wgsl */ `
struct Uniforms { canvas: vec4f, }

fn ds_hash21(p: vec2f) -> f32 {
  var p3 = fract(vec3f(p.x, p.y, p.x) * 0.1031);
  p3 = p3 + vec3f(dot(p3, vec3f(p3.y + 33.33, p3.z + 33.33, p3.x + 33.33)));
  return fract((p3.x + p3.y) * p3.z);
}

fn ds_hash22(p: vec2f) -> vec2f {
  var p3 = fract(vec3f(p.x, p.y, p.x) * vec3f(0.1031, 0.1030, 0.0973));
  p3 = p3 + vec3f(dot(p3, vec3f(p3.y + 33.33, p3.z + 33.33, p3.x + 33.33)));
  return fract((vec2f(p3.x, p3.x) + vec2f(p3.y, p3.z)) * vec2f(p3.z, p3.y));
}

fn ds_rot(p: vec2f, a: f32) -> vec2f {
  let c = cos(a);
  let s = sin(a);
  return vec2f(c * p.x - s * p.y, s * p.x + c * p.y);
}

fn ds_noise(p: vec2f) -> f32 {
  let i = floor(p);
  let f = fract(p);
  let u = f * f * (vec2f(3.0) - 2.0 * f);
  let a = ds_hash21(i);
  let b = ds_hash21(i + vec2f(1.0, 0.0));
  let c = ds_hash21(i + vec2f(0.0, 1.0));
  let d = ds_hash21(i + vec2f(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn ds_fbm(p_in: vec2f) -> f32 {
  var p = p_in;
  var acc = 0.0;
  var amp = 0.5;
  for (var i: i32 = 0; i < 3; i = i + 1) {
    acc = acc + amp * ds_noise(p);
    p = ds_rot(p, 0.6435) * 2.04 + vec2f(11.3, 5.7);
    amp = amp * 0.5;
  }
  return acc;
}

fn shade(uv: vec2f) -> vec4f {
  let res = max(nsh.size, vec2f(1.0, 1.0));
  let min_dim = max(min(res.x, res.y), 1.0);
  let t = nsh.time;

  let drift = vec2f(sin(t * 0.055) * 0.018, cos(t * 0.045) * 0.012);
  let origin = vec2f(0.56, 0.45) + drift;
  let p = (uv - origin) * (res / min_dim);
  let r = length(p);
  let dir = select(vec2f(0.0, 1.0), p / r, r > 0.0001);

  // 1. Abyssal obsidian void with ultra-subtle deep midnight cobalt horizon.
  let void_base = vec3f(0.005, 0.007, 0.014);
  let deep_horizon = vec3f(0.022, 0.038, 0.075);
  var col = mix(void_base, deep_horizon, exp(-r * 1.9));

  // 2. Subliminal cold interstellar veil sculpted by dark dust lanes.
  for (var k: i32 = 0; k < 2; k = k + 1) {
    let fk = f32(k);
    let phase = fract(t * 0.014 + fk * 0.5);
    let scale_k = mix(2.6, 0.65, phase);
    let fade_k = smoothstep(0.0, 0.38, phase) * (1.0 - smoothstep(0.62, 1.0, phase));
    let np = ds_rot(p, fk * 0.92 + phase * 0.05) * scale_k + vec2f(fk * 19.3 + 2.1, fk * 7.1 - 3.4);

    let n1 = ds_fbm(np * 1.15);
    let warp = vec2f(n1 * 0.65, -n1 * 0.45) + vec2f(3.7, 9.2);
    let n2 = ds_fbm(np * 1.75 + warp);
    let mist = smoothstep(0.38, 0.85, n2);

    let mist_col = mix(vec3f(0.028, 0.048, 0.095), vec3f(0.045, 0.056, 0.105), n1);
    let dust_cut = smoothstep(0.36, 0.72, ds_fbm(np * 1.55 + vec2f(11.4, -5.2)));

    col = col * (1.0 - 0.55 * dust_cut * fade_k);
    col = col + mist_col * (mist * fade_k * 0.62 * (1.0 - 0.65 * dust_cut));
  }

  // 3. 4-layer sparse pinpoint starfield advancing forward (radially windowed).
  let center_clear = smoothstep(0.015, 0.095, r);
  for (var i: i32 = 0; i < 4; i = i + 1) {
    let fi = f32(i);
    let z = fract(t * 0.030 + fi * 0.25);
    let depth = mix(15.5, 0.65, z);
    let ang = fi * 0.618 + 0.15;
    let sp = ds_rot(p, ang) * depth + vec2f(fi * 31.7, fi * 17.3);

    let cell = floor(sp);
    let f = fract(sp) - vec2f(0.5);
    let rnd = ds_hash22(cell + vec2f(fi * 13.1, fi * 29.7));

    let present = step(0.74, rnd.x);
    let offset = (rnd - vec2f(0.5)) * 0.34;
    let d_vec = f - offset;
    let raw_d2 = dot(d_vec, d_vec);
    let cell_win = (1.0 - smoothstep(0.012, 0.090, raw_d2));

    let dir_rot = ds_rot(dir, ang);
    let perp_rot = vec2f(-dir_rot.y, dir_rot.x);
    let along = dot(d_vec, dir_rot);
    let across = dot(d_vec, perp_rot);
    let streak = 1.0 + smoothstep(0.58, 1.0, z) * min(r, 1.1) * 0.55;
    let d2 = (along / streak) * (along / streak) + across * across;

    let star_size = mix(0.48, 1.05, rnd.y) * mix(0.55, 1.08, z);
    let core = exp(-d2 * (1450.0 / (star_size * star_size)));
    let halo = exp(-d2 * (180.0 / star_size)) * (0.045 + 0.045 * z);

    let twinkle = 0.88 + 0.12 * sin(t * (1.1 + rnd.x * 1.8) + rnd.y * 40.0);
    let env = smoothstep(0.0, 0.24, z) * (1.0 - smoothstep(0.85, 1.0, z)) * center_clear;
    let mag = mix(0.14, 0.85, pow(clamp((rnd.x - 0.74) / 0.26, 0.0, 1.0), 2.6));
    let star_tint = mix(vec3f(0.76, 0.84, 0.98), vec3f(0.98, 0.95, 0.88), smoothstep(0.45, 0.92, rnd.y));

    col = col + star_tint * ((core + halo) * cell_win * present * env * twinkle * mag * 0.92);
  }

  // 4. 2-layer delicate, dim cosmic micro-dust drifting forward.
  for (var j: i32 = 0; j < 2; j = j + 1) {
    let fj = f32(j);
    let z = fract(t * 0.046 + fj * 0.5);
    let depth = mix(9.5, 0.55, z);
    let ang = fj * 1.05 + 0.4;
    let swirl = vec2f(sin(t * 0.16 + fj * 2.1), cos(t * 0.14 + fj * 1.7)) * 0.04;
    let dp = ds_rot(p + swirl * (1.0 - z * 0.35), ang) * depth + vec2f(fj * 43.3, fj * 23.9);

    let cell = floor(dp);
    let f = fract(dp) - vec2f(0.5);
    let rnd = ds_hash22(cell + vec2f(fj * 19.7 + 5.0, fj * 37.3 + 2.0));

    let present = step(0.78, rnd.x);
    let offset = (rnd - vec2f(0.5)) * 0.34;
    let d_vec = f - offset;
    let d2 = dot(d_vec, d_vec);
    let cell_win = (1.0 - smoothstep(0.014, 0.090, d2));

    let mote = exp(-d2 * mix(820.0, 260.0, z)) * cell_win;
    let env = smoothstep(0.0, 0.28, z) * (1.0 - smoothstep(0.78, 1.0, z)) * smoothstep(0.03, 0.14, r);
    let dust_col = mix(vec3f(0.38, 0.46, 0.60), vec3f(0.56, 0.50, 0.42), step(0.72, rnd.y));

    col = col + dust_col * (mote * present * env * mix(0.10, 0.22, rnd.y));
  }

  // Deep abyssal vignette + OLED anti-banding micro-dither.
  let vig = clamp(1.0 - smoothstep(0.48, 1.45, r) * 0.52, 0.42, 1.0);
  col = col * vig;

  let dither = (ds_hash21(uv * res + vec2f(fract(t) * 13.7, 0.0)) - 0.5) * (0.9 / 255.0);
  col = col + vec3f(dither);

  // Screen the starlight over the current window colour.
  let light = clamp(col, vec3f(0.0), vec3f(1.0));
  return vec4f(mix(uniforms.canvas.rgb, vec3f(1.0), light), 1.0);
}
`;
