import { Image, Text, View, type InputRef, type JSX } from "nsh";
import { Input } from "nsh/base";
import { BrandAssets } from "skillstar-native";
import { t } from "../services/i18n";
import { tokenColor } from "../services/theme";

/**
 * Standard top toolbar adhering to docs/features/frontend/README.md:
 * 10pt top/bottom clearance, 32pt control height, 10pt radius, 190×32 search
 * box with clear button, window drag whitespace, and layout height reporting.
 */
export function PageBar(props: {
  testID?: string;
  searchValue?: string;
  searchPlaceholder?: string;
  searchTestID?: string;
  searchRef?: (ref: InputRef | null) => void;
  onSearchChange?: (next: string) => void;
  left?: JSX.Element;
  right?: JSX.Element;
  onMeasureHeight?: (height: number) => void;
}) {
  const hasSearch = () => props.onSearchChange !== undefined;
  const query = () => props.searchValue ?? "";
  const active = () => query().length > 0;

  return (
    <View
      testID={props.testID}
      desktop={{ windowDrag: true }}
      onLayout={(e) => {
        if (props.onMeasureHeight && e.bounds.size.height > 0) {
          props.onMeasureHeight(e.bounds.size.height);
        }
      }}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 8,
        paddingTop: 2,
        paddingBottom: 10,
        minHeight: 44,
        flexShrink: 0,
      }}
    >
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
          flexShrink: 1,
          minWidth: 0,
        }}
      >
        {hasSearch() ? (
          <View
            style={{
              display: "flex",
              flexDirection: "row",
              alignItems: "center",
              width: 190,
              height: 32,
              paddingLeft: 9,
              paddingRight: 6,
              gap: 6,
              borderRadius: 10,
              borderWidth: 1,
              borderColor: active() ? tokenColor("accent") : tokenColor("border"),
              backgroundColor: tokenColor("well"),
            }}
          >
            <Image
              src={BrandAssets.uiIconUri(
                "search",
                active() ? tokenColor("accentFg") : tokenColor("fgFaint"),
              )}
              style={{ width: 14, height: 14, flexShrink: 0 }}
            />
            <Input
              ref={props.searchRef}
              testID={props.searchTestID ?? "page-bar-search"}
              value={query()}
              placeholder={props.searchPlaceholder ?? t("common.search")}
              onChange={(e) => props.onSearchChange?.(e.value)}
              autoCorrect={false}
              autoCapitalize="none"
              style={{
                flex: 1,
                minWidth: 0,
                fontSize: 12,
                color: tokenColor("fg"),
                height: 28,
              }}
            />
            {active() ? (
              <View
                testID={`${props.searchTestID ?? "page-bar-search"}-clear`}
                role="button"
                accessibilityLabel={t("common.clear")}
                onPress={() => props.onSearchChange?.("")}
                style={{
                  width: 18,
                  height: 18,
                  borderRadius: 9,
                  alignItems: "center",
                  justifyContent: "center",
                  backgroundColor: tokenColor("panelActive"),
                  cursor: "pointer",
                }}
              >
                <Image
                  src={BrandAssets.uiIconUri("x", tokenColor("fgMuted"))}
                  style={{ width: 11, height: 11 }}
                />
              </View>
            ) : null}
          </View>
        ) : null}
        {props.left}
      </View>

      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 8,
          flexShrink: 0,
        }}
      >
        {props.right}
      </View>
    </View>
  );
}

/** Shared toolbar heading text helper. */
export function BarTitle(props: { text: string }) {
  return (
    <Text style={{ fontSize: 13, fontWeight: "600", color: tokenColor("fg") }}>
      {props.text}
    </Text>
  );
}
