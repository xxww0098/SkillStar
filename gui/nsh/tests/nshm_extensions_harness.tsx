import { mount, Text, View } from "nsh";
import { DragOrder, MarkdownView, SettingsDomain, SkyBackdrop } from "skillstar-native";
import { UsageMeterView } from "../src/chrome/UsageMeterView";
import { applyThemeMode, tokenColor } from "../src/services/theme";

const NOW = 1_760_000_000;

function ExtensionsHarness() {
  applyThemeMode("current");

  const listDrop = DragOrder.listDropIndex(
    0,
    3,
    130,
    JSON.stringify([0, 50, 100]),
    JSON.stringify([44, 44, 44]),
  );
  const gridDrop = DragOrder.gridDropIndex(
    0,
    4,
    210,
    130,
    JSON.stringify([
      { x: 0, y: 0, w: 120, h: 80 },
      { x: 140, y: 0, w: 120, h: 80 },
      { x: 0, y: 100, w: 120, h: 80 },
      { x: 140, y: 100, w: 120, h: 80 },
    ]),
  );

  return (
    <View
      testID="ext-root"
      style={{
        flex: 1,
        position: "relative",
        display: "flex",
        flexDirection: "column",
        gap: 12,
        padding: 16,
        backgroundColor: tokenColor("bg"),
      }}
    >
      <SkyBackdrop mode="current" active={false} />
      <Text testID="ext-ready">ext-ready</Text>
      <Text>{JSON.parse(SettingsDomain.runtimeSummary()).mode}</Text>
      <Text testID="drag-results">{`list=${listDrop} grid=${gridDrop}`}</Text>

      <UsageMeterView
        nowSecs={NOW}
        host="card"
        window={{
          key: "five-hour",
          label: "5h window",
          remainingPercent: 62,
          used: 38,
          total: 100,
          unit: "percent",
          startsAt: NOW - 3600,
          resetsAt: NOW + 14400,
        }}
      />

      <UsageMeterView
        nowSecs={NOW}
        host="list"
        window={{
          key: "bonus-credits",
          label: "Bonus credits",
          remainingPercent: 40,
          used: 60,
          total: 100,
          unit: "count",
          resetsAt: NOW + 86400 * 10,
          expiring: true,
        }}
      />

      <MarkdownView
        mode="current"
        markdown={"# SkillStar Extensions\n\nParagraph with `inline code`."}
      />
    </View>
  );
}

mount(ExtensionsHarness);
