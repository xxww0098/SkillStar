import type { JSX } from "nsh";
import { Switch } from "nsh/base";
import { paletteToken } from "../services/themeMode";
import { settleTransition } from "./motion";

// The settings switch (常规 → 后台运行 / 托盘额度), reused everywhere a
// slide switch appears. Same geometry: 38×22 track, 16 thumb, 3 padding.
//
// nsh lays out a view that sets no `display` as a column, and the thumb only
// moves on X. The thumb is exactly the inner height of this border-box track,
// so the 3px padding is the gap on every side. `translateX` is the only move.

const TRACK_W = 38;
const TRACK_H = 22;
const THUMB = 16;
const INSET = 3;
const TRAVEL = TRACK_W - THUMB - INSET * 2;

export type SlideSwitchTone = "ok" | "accent";

export function SlideSwitch(props: {
  testID?: string;
  checked: boolean;
  /** Partial link: warn track, warn thumb, parked in the middle. */
  mixed?: boolean;
  disabled?: boolean;
  /** On-state track. Publish privacy uses accent; everything else uses ok. */
  tone?: SlideSwitchTone;
  accessibilityLabel?: string;
  onChange: (checked: boolean) => void;
}): JSX.Element {
  const off = () => props.disabled === true;
  const travel = () => (props.mixed === true ? TRAVEL / 2 : props.checked ? TRAVEL : 0);
  const track = () => {
    if (props.mixed === true) return paletteToken("warn_bg");
    if (props.checked) return paletteToken(props.tone === "accent" ? "accent" : "ok");
    return paletteToken("edge");
  };
  return (
    <Switch
      testID={props.testID}
      checked={props.checked}
      disabled={off()}
      accessibilityLabel={props.accessibilityLabel}
      hitSlop={{ top: 8, bottom: 8, left: 4, right: 4 }}
      style={{
        flexShrink: 0,
        opacity: off() ? 0.45 : 1,
        cursor: off() ? "default" : "pointer",
      }}
      hoverStyle={off() ? undefined : { opacity: 0.9 }}
      focusVisibleStyle={{
        outlineWidth: 2,
        outlineColor: paletteToken("accent"),
        outlineOffset: 1,
      }}
      trackStyle={{
        boxSizing: "border-box",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        width: TRACK_W,
        height: TRACK_H,
        padding: INSET,
        borderRadius: TRACK_H / 2,
        backgroundColor: track(),
        boxShadow: "inset 0px 1px 2px rgba(0, 0, 0, 0.16)",
        flexShrink: 0,
      }}
      thumbStyle={{
        width: THUMB,
        height: THUMB,
        borderRadius: THUMB / 2,
        flexShrink: 0,
        backgroundColor: props.mixed === true ? paletteToken("warn") : "#ffffff",
        boxShadow: "inset 0px 0.5px 0px rgba(255, 255, 255, 0.96), 0px 1px 3px rgba(0, 0, 0, 0.24)",
        transform: `translateX(${travel()}px)`,
        ...settleTransition(),
      }}
      onChange={(event: { checked: boolean }) => props.onChange(event.checked)}
    />
  );
}
