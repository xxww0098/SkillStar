import { Image, Text, View, type JSX } from "nsh";
import { BrandAssets } from "skillstar-native";
import { tokenColor, type PaletteToken } from "../services/theme";

export function PrimaryButton(props: {
  testID?: string;
  label: string;
  disabled?: boolean;
  onPress: () => void;
  height?: number;
  minWidth?: number;
}) {
  return (
    <View
      testID={props.testID}
      role="button"
      accessibilityLabel={props.label}
      accessibilityState={{ disabled: Boolean(props.disabled) }}
      onPress={() => {
        if (!props.disabled) props.onPress();
      }}
      style={{
        height: props.height ?? 32,
        minWidth: props.minWidth,
        paddingLeft: 12,
        paddingRight: 12,
        borderRadius: 10,
        backgroundColor: tokenColor("accent"),
        opacity: props.disabled ? 0.5 : 1,
        cursor: props.disabled ? "default" : "pointer",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        gap: 6,
      }}
    >
      <Text
        style={{
          fontSize: 12,
          fontWeight: "600",
          color: tokenColor("onAccent"),
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}

export function SecondaryButton(props: {
  testID?: string;
  label: string;
  disabled?: boolean;
  onPress: () => void;
  height?: number;
  minWidth?: number;
}) {
  return (
    <View
      testID={props.testID}
      role="button"
      accessibilityLabel={props.label}
      accessibilityState={{ disabled: Boolean(props.disabled) }}
      onPress={() => {
        if (!props.disabled) props.onPress();
      }}
      style={{
        height: props.height ?? 32,
        minWidth: props.minWidth,
        paddingLeft: 12,
        paddingRight: 12,
        borderRadius: 10,
        borderWidth: 1,
        borderColor: tokenColor("border"),
        backgroundColor: tokenColor("card"),
        opacity: props.disabled ? 0.5 : 1,
        cursor: props.disabled ? "default" : "pointer",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        gap: 6,
      }}
    >
      <Text
        style={{
          fontSize: 12,
          fontWeight: "500",
          color: tokenColor("fg"),
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}

export function DangerButton(props: {
  testID?: string;
  label: string;
  disabled?: boolean;
  onPress: () => void;
  height?: number;
  minWidth?: number;
}) {
  return (
    <View
      testID={props.testID}
      role="button"
      accessibilityLabel={props.label}
      accessibilityState={{ disabled: Boolean(props.disabled) }}
      onPress={() => {
        if (!props.disabled) props.onPress();
      }}
      style={{
        height: props.height ?? 32,
        minWidth: props.minWidth,
        paddingLeft: 12,
        paddingRight: 12,
        borderRadius: 10,
        backgroundColor: tokenColor("danger"),
        opacity: props.disabled ? 0.5 : 1,
        cursor: props.disabled ? "default" : "pointer",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        gap: 6,
      }}
    >
      <Text style={{ fontSize: 12, fontWeight: "600", color: "#ffffff" }}>
        {props.label}
      </Text>
    </View>
  );
}

export function CountPill(props: {
  testID?: string;
  icon?: string;
  count: number;
}) {
  return (
    <View
      testID={props.testID}
      style={{
        height: 32,
        paddingLeft: 10,
        paddingRight: 10,
        borderRadius: 10,
        borderWidth: 1,
        borderColor: tokenColor("border"),
        backgroundColor: tokenColor("well"),
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 5,
      }}
    >
      {props.icon ? (
        <Image
          src={BrandAssets.uiIconUri(props.icon, tokenColor("fgMuted"))}
          style={{ width: 13, height: 13 }}
        />
      ) : null}
      <Text style={{ fontSize: 12, fontWeight: "600", color: tokenColor("fg") }}>
        {String(props.count)}
      </Text>
    </View>
  );
}

export function Badge(props: {
  label: string;
  tone?: "neutral" | "ok" | "warn" | "danger" | "info" | "accent";
}) {
  const tone = props.tone ?? "neutral";
  const bgToken: PaletteToken =
    tone === "ok"
      ? "okBg"
      : tone === "warn"
        ? "warnBg"
        : tone === "danger"
          ? "dangerBg"
          : tone === "info"
            ? "infoBg"
            : tone === "accent"
              ? "accentSoft"
              : "well";
  const fgToken: PaletteToken =
    tone === "ok"
      ? "ok"
      : tone === "warn"
        ? "warn"
        : tone === "danger"
          ? "dangerFg"
          : tone === "info"
            ? "info"
            : tone === "accent"
              ? "accentFg"
              : "fgMuted";
  return (
    <View
      style={{
        paddingLeft: 7,
        paddingRight: 7,
        paddingTop: 2,
        paddingBottom: 2,
        borderRadius: 999,
        backgroundColor: tokenColor(bgToken),
      }}
    >
      <Text style={{ fontSize: 10, fontWeight: "600", color: tokenColor(fgToken) }}>
        {props.label}
      </Text>
    </View>
  );
}

export function EmptyState(props: {
  testID?: string;
  icon?: string;
  title: string;
  description?: string;
  action?: JSX.Element;
}) {
  return (
    <View
      testID={props.testID}
      style={{
        flex: 1,
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        padding: 24,
        gap: 8,
      }}
    >
      {props.icon ? (
        <Image
          src={BrandAssets.uiIconUri(props.icon, tokenColor("fgFaint"))}
          style={{ width: 28, height: 28 }}
        />
      ) : null}
      <Text style={{ fontSize: 14, fontWeight: "600", color: tokenColor("fg") }}>
        {props.title}
      </Text>
      {props.description ? (
        <Text
          style={{
            fontSize: 12,
            color: tokenColor("fgMuted"),
            textAlign: "center",
          }}
        >
          {props.description}
        </Text>
      ) : null}
      {props.action}
    </View>
  );
}

export function SectionCard(props: {
  testID?: string;
  title?: string;
  right?: JSX.Element;
  children?: JSX.Element;
}) {
  return (
    <View
      testID={props.testID}
      style={{
        width: "100%",
        display: "flex",
        flexDirection: "column",
        borderRadius: 12,
        borderWidth: 1,
        borderColor: tokenColor("borderSoft"),
        backgroundColor: tokenColor("card"),
        padding: 14,
        gap: 10,
      }}
    >
      {props.title || props.right ? (
        <View
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 8,
          }}
        >
          <Text style={{ fontSize: 12, fontWeight: "600", color: tokenColor("fg") }}>
            {props.title ?? ""}
          </Text>
          {props.right}
        </View>
      ) : null}
      {props.children}
    </View>
  );
}
