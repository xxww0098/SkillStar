import { View, type JSX } from "nsh";
import { PANEL_RADIUS } from "../services/layout";
import { tokenColor } from "../services/theme";

/** Rounded cloud workspace pane shared across all TSX pages. */
export function WorkspacePane(props: {
  testID?: string;
  children?: JSX.Element;
}) {
  return (
    <View
      testID={props.testID}
      style={{
        display: "flex",
        flexDirection: "column",
        flex: 1,
        minHeight: 0,
        minWidth: 0,
        marginTop: 0,
        borderRadius: PANEL_RADIUS,
        borderWidth: 1,
        borderColor: tokenColor("borderSoft"),
        backgroundColor: tokenColor("panel"),
        overflow: "hidden",
      }}
    >
      {props.children}
    </View>
  );
}
