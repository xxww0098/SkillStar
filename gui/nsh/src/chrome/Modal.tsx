import { Text, View, type JSX } from "nsh";
import { SHELL_GAP } from "../services/layout";
import { tokenColor, veilColor, VEIL_FILTER } from "../services/theme";

// An opaque mask selects native Gaussian blur instead of a tinted system
// material on macOS. Keep the card outside the filtered layer.
export function ModalBackdrop(props: { workspace?: boolean; testID?: string } = {}) {
  const edge = props.workspace ? -SHELL_GAP : 0;
  return (
    <View
      testID={props.testID}
      style={{
        position: "absolute",
        top: edge,
        left: 0,
        right: edge,
        bottom: edge,
        pointerEvents: "none",
        maskImage: "linear-gradient(white, white)",
        backdropFilter: VEIL_FILTER,
        backgroundColor: veilColor(),
      }}
    />
  );
}

/** Workspace modal overlay with dimmed veil, centered card, and click-outside dismiss. */
export function Modal(props: {
  open: boolean;
  onClose: () => void;
  width?: number;
  title?: string;
  testID?: string;
  children?: JSX.Element;
  footer?: JSX.Element;
}) {
  return (
    <View
      testID="modal-veil"
      onPress={props.onClose}
      style={{
        position: "absolute",
        top: 0,
        left: 0,
        right: 0,
        bottom: 0,
        display: props.open ? "flex" : "none",
        alignItems: "center",
        justifyContent: "center",
        padding: 24,
      }}
    >
      {props.open ? <ModalBackdrop workspace /> : null}
      <View
        testID={props.testID ?? "modal-card"}
        onPress={() => {
          // Absorb presses inside the card so the veil does not dismiss.
        }}
        style={{
          width: props.width ?? 420,
          maxWidth: "95%",
          maxHeight: "94%",
          padding: 20,
          borderRadius: 16,
          borderWidth: 1,
          borderColor: tokenColor("border"),
          backgroundColor: tokenColor("card"),
          gap: 12,
        }}
      >
        {props.title ? (
          <Text style={{ fontSize: 15, fontWeight: "600", color: tokenColor("fg") }}>
            {props.title}
          </Text>
        ) : null}
        {props.children}
        {props.footer ? (
          <View
            style={{
              display: "flex",
              flexDirection: "row",
              justifyContent: "center",
              gap: 8,
              marginTop: 4,
            }}
          >
            {props.footer}
          </View>
        ) : null}
      </View>
    </View>
  );
}
