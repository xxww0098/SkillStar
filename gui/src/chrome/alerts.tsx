import { Text, View, type JSX } from "nsh";
import { hexAlpha, isLight, paletteToken } from "../services/themeMode";
import { Icon, type IconName } from "./icons";

// Tone callouts — chrome::info_alert & co parity (chrome/mod.rs:59-122).
// Light mode pins each tone to its opaque palette surface (the 4%-alpha wash
// the kit derives would float over page content); dark mode keeps the subtle
// tone-tinted wash. Shared by the notice band and in-page error callouts.

export type AlertTone = "info" | "success" | "warning" | "error";

interface ToneSurface {
  icon: IconName;
  ink: string;
  bg: string;
  border: string;
}

function toneSurface(tone: AlertTone): ToneSurface {
  if (isLight()) {
    // Light mode: opaque palette pairs (theme.rs contrast tests guard them).
    switch (tone) {
      case "info":
        return {
          icon: "info",
          ink: paletteToken("info"),
          bg: paletteToken("info_bg"),
          border: paletteToken("info_border"),
        };
      case "success":
        return {
          icon: "checkCircle",
          ink: paletteToken("ok"),
          bg: paletteToken("ok_bg"),
          border: paletteToken("ok_border"),
        };
      case "warning":
        return {
          icon: "alertTriangle",
          ink: paletteToken("warn"),
          bg: paletteToken("warn_bg"),
          border: paletteToken("warn_border"),
        };
      case "error":
        return {
          icon: "xCircle",
          ink: paletteToken("danger_fg"),
          bg: paletteToken("danger_bg"),
          border: paletteToken("danger_border"),
        };
    }
  }
  // Dark mode: the tone's soft wash derived from active palette tokens (no neon RGBs).
  switch (tone) {
    case "info":
      return {
        icon: "info",
        ink: paletteToken("info"),
        bg: hexAlpha(paletteToken("info"), 0.1),
        border: hexAlpha(paletteToken("info"), 0.28),
      };
    case "success":
      return {
        icon: "checkCircle",
        ink: paletteToken("ok"),
        bg: hexAlpha(paletteToken("ok"), 0.1),
        border: hexAlpha(paletteToken("ok"), 0.28),
      };
    case "warning":
      return {
        icon: "alertTriangle",
        ink: paletteToken("warn"),
        bg: hexAlpha(paletteToken("warn"), 0.1),
        border: hexAlpha(paletteToken("warn"), 0.28),
      };
    case "error":
      return {
        icon: "xCircle",
        ink: paletteToken("danger_fg"),
        bg: hexAlpha(paletteToken("danger"), 0.1),
        border: hexAlpha(paletteToken("danger"), 0.28),
      };
  }
}

export function Alert(props: {
  tone: AlertTone;
  message: string;
  /** Copy ceiling for band rows (NOTICE_MAX_W = 560). */
  maxWidth?: number;
  onClose?: () => void;
}): JSX.Element {
  const surface = () => toneSurface(props.tone);
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 8,
        paddingHorizontal: 12,
        paddingVertical: 8,
        borderRadius: 8,
        borderWidth: 1,
        backgroundColor: surface().bg,
        borderColor: surface().border,
        maxWidth: props.maxWidth,
      }}
    >
      <Icon name={surface().icon} size={14} color={surface().ink} />
      <Text style={{ fontSize: 11, lineHeight: 18, color: surface().ink }}>{props.message}</Text>
      {props.onClose ? (
        <View
          style={{ display: "flex", padding: 2, cursor: "pointer" }}
          hoverStyle={{ opacity: 0.7 }}
          onPress={props.onClose}
        >
          <Icon name="x" size={12} color={surface().ink} />
        </View>
      ) : null}
    </View>
  );
}

// In-page callout shortcut (the pages' error banners use this shape).
export function errorAlert(message: string): JSX.Element {
  return <Alert tone="error" message={message} />;
}
