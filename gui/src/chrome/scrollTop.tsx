import { View, cleanup, createAnimatedValue, type JSX, type ListRef, type ScrollRef } from "nsh";
import { paletteToken } from "../services/themeMode";
import { Icon } from "./icons";
import { Tip } from "./tooltip";
import {
  BEZIER_OUT_STRONG,
  createFloatMotion,
  motionEnabled,
  pressScaleStyle,
} from "./motion";

// Floating back-to-top control — chrome::back_to_top_button parity
// (chrome/scroll_top.rs). Mount inside a `position: relative` page body; it
// pins to the bottom-right corner (`bottom-8 right-8`). The caller tracks
// scroll (an `onScroll` handler updating a signal — the render must not read
// the scroll offset per wheel tick); mount this only while scrolled past
// 300px (SHOW_AFTER_PX). A click hops the arrow, then scrolls the ref to
// the top. Reduce Motion skips the hop.

export const SHOW_AFTER_PX = 300;

const CLICK_POP_MS = 160;

export function BackToTopButton(props: {
  label: string;
  scrollRef?: ScrollRef | null;
  listRef?: ListRef | null;
  onClick?: () => void;
}): JSX.Element {
  const enterMotion = createFloatMotion("bottom");
  const arrowY = createAnimatedValue(0);
  cleanup(() => {
    enterMotion.stop();
    void arrowY.stop();
  });
  return (
    <View
      style={{
        position: "absolute",
        bottom: 32,
        right: 32,
        width: 40,
        height: 40,
        zIndex: 20,
        ...enterMotion.style,
      }}
    >
      <View
        testID="back-to-top"
        role="button"
        accessibilityLabel={props.label}
        tooltip={<Tip text={props.label} />}
        style={{
          width: "100%",
          height: "100%",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          borderRadius: 999,
          borderWidth: 1,
          borderColor: paletteToken("border"),
          backgroundColor: paletteToken("card"),
          cursor: "pointer",
        }}
        hoverStyle={{ backgroundColor: paletteToken("card_hover") }}
        activeStyle={{
          backgroundColor: paletteToken("card_hover"),
          ...pressScaleStyle(0.94),
        }}
        focusVisibleStyle={{
          outlineWidth: 2,
          outlineColor: paletteToken("accent"),
          outlineOffset: 1,
        }}
        onPress={() => {
          if (motionEnabled()) {
            void arrowY.keyframes([0, -5, 0], {
              duration: CLICK_POP_MS,
              easing: BEZIER_OUT_STRONG,
            });
          }
          props.onClick?.();
          if (props.listRef) {
            props.listRef.scrollToOffset({ offset: 0, animated: motionEnabled() });
            return;
          }
          props.scrollRef?.scrollTo({ y: 0, animated: motionEnabled() });
        }}
      >
        <View style={{ transform: [{ translateY: arrowY }] }}>
          <Icon name="arrowUp" size={16} color={paletteToken("fg_muted")} />
        </View>
      </View>
    </View>
  );
}

/** The hop the arrow plays before the list scrolls — a plain glyph
 * transform; its duration is exported for callers that chain the scroll
 * after it (scroll_top.rs CLICK_POP). */
export const CLICK_POP = CLICK_POP_MS;
