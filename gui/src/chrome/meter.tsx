// 统一进度条：三件互相独立的层，叠在同一轨道上，叠在上面的层都不改动条。
//   Meter      递减进度条：有的部分（填充）从左端一整条铺到 value%，空的部分（斜纹
//              消耗区）从那里首尾相接、一整条铺到右端。条在最底层，不认识叠在它上
//              的层，也不论标线落在哪都不断开。
//   MeterLine  竖标线：叠在条上的一条前景色竖线，比条高出一点（上下各探出轨道
//              METER_LINE_OVERSHOOT）。位置只由 at% 决定；不切条——填充与斜纹照常
//              从线底下铺过去。
//   MeterBadge 尾牌：浮在条右端的小圆角牌，叠在标线之上——线落到牌底下时牌盖住它，
//              只有探出条上下的那一截露在牌外。
// 三件按需取用、互不认识，谁也不让谁、谁也不改谁。层级按挂载先后，自下而上是
// 条 → 线 → 尾牌。位置一律用「百分比」表达；颜色只在访问器里经 paletteToken()
// 读，组件体内不预读 props。

import {
  Canvas,
  View,
  type CanvasRenderingContext2D,
  type CanvasSize,
  type JSX,
} from "nsh";
import { hexAlpha, paletteToken } from "../services/themeMode";

/** 轨道高与圆角。 */
const METER_H = 20;
const METER_RADIUS = 6;

/** 斜纹消耗区：45° 细线沿水平方向的间距、线宽与透明度。 */
const HATCH_PERIOD = 7;
const HATCH_STROKE = 1.4;
const HATCH_ALPHA = 0.13;

/** 标线的宽，以及上下各探出轨道多少。 */
const METER_LINE_W = 2;
const METER_LINE_OVERSHOOT = 2;

/** 尾牌的缩进、水平内边距与圆角。 */
const METER_BADGE_INSET = 2;
const METER_BADGE_PAD_X = 7;
const METER_BADGE_RADIUS = 4;

/** 内层的 testID：轨道有 testID 时才给内层命名，测试按它取读数。 */
function partID(testID: string | undefined, part: string): string | undefined {
  return testID === undefined ? undefined : `${testID}-${part}`;
}

/**
 * 斜纹消耗区自画：nsh 的 `repeating-linear-gradient(45deg, …)` 在 macOS 上遇到又宽又扁的
 * 盒子会画成近乎水平的线（角度不被遵守），画布画的 45° 细线各平台一致。
 */
function drawHatch(
  cx: CanvasRenderingContext2D,
  size: CanvasSize,
  stroke: string,
): void {
  const { width, height } = size;
  cx.strokeStyle = stroke;
  cx.lineWidth = HATCH_STROKE;
  cx.beginPath();
  for (let x = -height; x < width; x += HATCH_PERIOD) {
    // 一条斜线自左下 (x, height) 走到右上 (x + height, 0)。
    cx.moveTo(x, height);
    cx.lineTo(x + height, 0);
  }
  cx.stroke();
}

function hatchBrush(dark?: boolean) {
  const stroke = hexAlpha(dark ? "#ffffff" : paletteToken("fg"), HATCH_ALPHA);
  return (cx: CanvasRenderingContext2D, size: CanvasSize) => drawHatch(cx, size, stroke);
}

/**
 * 递减进度条。`value` 是填充占比（0..=100），`color` 是填充的最终色值。
 * 条不认识叠在它上的层：填充与斜纹各是一整条，不论标线落在哪都不断开。
 * `children` 是叠在条上的层（标线、尾牌），按先后压在条上；它们画在轨道的圆角
 * 裁切之外——标线探出条上下，尾牌照旧缩进在条里。
 */
export function Meter(props: {
  value: () => number;
  color: () => string;
  dark?: boolean;
  testID?: string;
  children?: JSX.Element | JSX.Element[];
}): JSX.Element {
  const value = () => Math.max(0, Math.min(100, props.value()));
  return (
    <View
      testID={props.testID}
      style={{ position: "relative", width: "100%", height: METER_H }}
    >
      {/* 条自己：圆角轨道裁掉填充左端与斜纹右端的直角。 */}
      <View
        style={{
          position: "absolute",
          left: 0,
          top: 0,
          right: 0,
          bottom: 0,
          borderRadius: METER_RADIUS,
          overflow: "hidden",
        }}
      >
        {/* 有的部分：从左端一整条铺到 value%。 */}
        <View
          testID={partID(props.testID, "fill")}
          style={{
            position: "absolute",
            left: 0,
            top: 0,
            bottom: 0,
            width: `${value()}%`,
            backgroundColor: props.color(),
          }}
        />
        {/* 空的部分：从填充末端首尾相接，一整条铺到轨道右端。 */}
        <View
          testID={partID(props.testID, "hatch")}
          style={{
            position: "absolute",
            left: `${value()}%`,
            right: 0,
            top: 0,
            bottom: 0,
            overflow: "hidden",
          }}
        >
          <Canvas
            style={{ width: "100%", height: "100%" }}
            draw={hatchBrush(props.dark)}
          />
        </View>
      </View>
      {props.children}
    </View>
  );
}

/**
 * 竖标线：叠在条上的一条前景色竖线，线心落在 `at`%，上下各探出轨道一点；`at` 为
 * null 时不画。线不切条，也不认尾牌——真实位置落到尾牌底下时线被牌盖住，只有探出
 * 条上下的那一截露在牌外。
 */
export function MeterLine(props: { at: () => number | null; dark?: boolean; testID?: string }): JSX.Element {
  return (
    <If when={props.at() !== null}>
      <View
        testID={props.testID}
        style={{
          position: "absolute",
          left: `${props.at() ?? 0}%`,
          width: METER_LINE_W,
          top: -METER_LINE_OVERSHOOT,
          bottom: -METER_LINE_OVERSHOOT,
          borderRadius: 999,
          backgroundColor: props.dark ? "#ffffff" : paletteToken("fg"),
          transform: `translateX(${-METER_LINE_W / 2}px)`,
        }}
      />
    </If>
  );
}

/** 尾牌：浮在条右端的小圆角牌；牌里的内容由调用方给。压在它底下的层照常铺过去。 */
export function MeterBadge(props: {
  dark?: boolean;
  testID?: string;
  children: JSX.Element | JSX.Element[];
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      style={{
        position: "absolute",
        right: METER_BADGE_INSET,
        top: METER_BADGE_INSET,
        bottom: METER_BADGE_INSET,
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 4,
        paddingHorizontal: METER_BADGE_PAD_X,
        backgroundColor: props.dark ? "rgba(22, 20, 27, 0.86)" : paletteToken("card"),
        borderWidth: 1,
        borderColor: props.dark ? "rgba(255, 255, 255, 0.20)" : paletteToken("edge"),
        borderRadius: METER_BADGE_RADIUS,
      }}
    >
      {props.children}
    </View>
  );
}
