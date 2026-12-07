import { View, type JSX } from "nsh";
import { Icon } from "../../chrome/icons";
import { EASE_IN_OUT, motionEnabled } from "../../chrome/motion";

export function SkillUpdateIcon(props: { busy: boolean; size: number; color: string }): JSX.Element {
  return (
    <If when={props.busy} else={<Icon name="chevronsUp" size={props.size} color={props.color} />}>
      <View
        testID="skill-update-dots"
        style={{
          width: props.size,
          height: props.size,
          flexShrink: 0,
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
        }}
      >
        {[0, 160, 320].map((delay) => (
          <View
            style={{
              width: 3,
              height: 3,
              borderRadius: 2,
              backgroundColor: props.color,
              animationName: motionEnabled() ? "pulse" : "none",
              animationDuration: 960,
              animationDelay: delay,
              animationTimingFunction: EASE_IN_OUT,
              animationIterationCount: "infinite",
              animationFrameRate: 20,
            }}
          />
        ))}
      </View>
    </If>
  );
}
