import { UsageMeter } from "skillstar-native";
import { locale } from "../services/i18n";
import { themeMode } from "../services/theme";

export interface UsageWindowPayload {
  key: string;
  label: string;
  remainingPercent: number;
  used?: number;
  total?: number;
  unit?: "percent" | "count" | "usd-cents";
  resetsAt?: number;
  startsAt?: number;
  expiring?: boolean;
  disabled?: boolean;
}

/**
 * Unified quota meter TSX wrapper (AGENTS.md red line):
 * delegates strictly to the single `skillstar-native` `<UsageMeter />`
 * component (bar -> pace line -> countdown/expiry badge).
 */
export function UsageMeterView(props: {
  window: UsageWindowPayload;
  nowSecs: number;
  host?: "card" | "list" | "popover";
}) {
  return (
    <UsageMeter
      windowJson={JSON.stringify(props.window)}
      locale={locale()}
      mode={themeMode()}
      nowSecs={props.nowSecs}
      host={props.host ?? "card"}
    />
  );
}
