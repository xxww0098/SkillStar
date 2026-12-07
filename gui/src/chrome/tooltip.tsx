import { Text, View, type JSX, type TextStyle, type ViewStyle } from "nsh";

// Hover tip — chrome::tooltip parity (chrome/mod.rs:45-58). Black surface,
// white text, in BOTH modes; menus, popovers and search suggestions keep the
// card color instead. The nsh `tooltip` prop on any View takes this bubble.
//
// Usage: wrap the trigger in <View tooltip={<Tip text={...} />}>. A tip that
// reads as a short list (one line per reset-card kind) takes `TipLines`.
export function Tip(props: { text: string }): JSX.Element {
  return (
    <View style={TIP_STYLE}>
      <Text style={TIP_TEXT}>{props.text}</Text>
    </View>
  );
}

// Several lines in one bubble, 2px apart: the same surface as `Tip`, for a
// tip that is a short list rather than a sentence.
export function TipLines(props: { lines: readonly string[] }): JSX.Element {
  return (
    <View style={TIP_LINES_STYLE}>
      <Each of={props.lines} key="index">
        {(line) => <Text style={TIP_TEXT}>{line()}</Text>}
      </Each>
    </View>
  );
}

// The tip is mode-invariant by contract (tooltip hard rule): constants, not
// palette lookups, so a theme flip cannot repaint an open tip.
const TIP_FG = "#ffffff";
const TIP_TEXT: TextStyle = { fontSize: 11, color: TIP_FG };
const TIP_STYLE: ViewStyle = {
  backgroundColor: "#000000",
  paddingHorizontal: 8,
  paddingVertical: 4,
  borderRadius: 6,
  borderWidth: 1,
  borderColor: "rgba(255,255,255,0.16)",
};
const TIP_LINES_STYLE: ViewStyle = { ...TIP_STYLE, gap: 2 };
