import { Image, openUrl, platform, reduceMotion, Scroll, Text, View } from "nsh";
import { Tooltip } from "nsh/base";
import {
  AccountsRailSurface,
  BrandAssets,
  GitHubEntrySurface,
} from "skillstar-native";
import {
  currentPage,
  railCollapsed,
  railMode,
  railPage,
  selectPage,
  settingsOpen,
  SKILLS_NAV,
} from "../services/events";
import { t } from "../services/i18n";
import {
  LANE_TRIM,
  NAV_GAP,
  NAV_ROW_H,
  NAV_STRIDE,
  RAIL_COLLAPSED_W,
  RAIL_W,
  SHELL_GAP,
  TRAFFIC_LIGHT_LANE_MACOS,
} from "../services/layout";
import { isLightMode, tokenColor } from "../services/theme";
import { switchTheme } from "./desktopWiring";

const REPOSITORY_URL = "https://github.com/xxww0098/SkillStar";
const BRAND_URI = BrandAssets.brandLogoUri();

function glyphUri(name: string, colorHex: string): string {
  return BrandAssets.uiIconUri(name, colorHex);
}

/**
 * Application sidebar implemented in TSX UI DSL:
 * - macOS traffic-light clearance drag lane
 * - Brand mark (opens GitHub repository)
 * - Sliding Skills / Accounts mode switcher capsule
 * - Skills navigation list & Rust-backed Accounts provider rail
 * - GitHub sign-in entry & footer controls (collapse / theme / settings)
 */
export function Sidebar() {
  const isMac = platform.os === "macos";
  const selectedIndex = () => SKILLS_NAV.findIndex((item) => item.id === railPage(currentPage()));
  const railW = () => (railCollapsed() ? RAIL_COLLAPSED_W : RAIL_W);
  const trackW = () => railW() - (railCollapsed() ? 12 : 24);
  const slotW = () => (railCollapsed() ? trackW() - 10 : (trackW() - 12) / 2);

  return (
    <View
      testID="shell-sidebar"
      style={{
        display: "flex",
        flexDirection: "column",
        width: railW(),
        height: "100%",
        marginLeft: SHELL_GAP,
        padding: SHELL_GAP,
        gap: 2,
      }}
    >
      {/* macOS traffic-light clearance drag strip */}
      <View
        testID="sidebar-top-drag"
        desktop={{ windowDrag: true }}
        style={{
          flexShrink: 0,
          height: isMac ? TRAFFIC_LIGHT_LANE_MACOS - SHELL_GAP + LANE_TRIM : 0,
          width: "100%",
          display: isMac ? "flex" : "none",
        }}
      />

      {/* Brand row */}
      <View
        desktop={{ windowDrag: true }}
        style={{
          flexShrink: 0,
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "center",
          gap: 10,
          paddingLeft: railCollapsed() ? 0 : 12,
          paddingRight: railCollapsed() ? 0 : 12,
          paddingBottom: 8,
        }}
      >
        <View
          testID="sidebar-brand-mark"
          role="button"
          accessibilityLabel={t("sidebar.openRepository")}
          desktop={{ windowDrag: false }}
          onPress={() => {
            void openUrl(REPOSITORY_URL);
          }}
          style={{
            width: 32,
            height: 32,
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            borderRadius: 8,
            overflow: "hidden",
            borderWidth: 1,
            borderColor: tokenColor("border"),
            backgroundColor: tokenColor("card"),
            cursor: "pointer",
          }}
        >
          <Image
            src={BRAND_URI}
            style={{ width: 40, height: 40, flexShrink: 0, marginTop: -4 }}
          />
        </View>
        <View
          style={{
            display: railCollapsed() ? "none" : "flex",
            flexDirection: "column",
            minWidth: 0,
          }}
        >
          <Text
            style={{
              fontSize: 13,
              fontWeight: "700",
              color: tokenColor("fg"),
            }}
          >
            SkillStar
          </Text>
          <Text
            style={{
              fontSize: 11,
              color: tokenColor("fgMuted"),
              marginTop: -2,
            }}
          >
            {t("sidebar.tagline")}
          </Text>
        </View>
      </View>

      {/* Skills / Accounts mode capsule */}
      <View
        style={{
          position: "relative",
          display: "flex",
          flexDirection: railCollapsed() ? "column" : "row",
          marginLeft: railCollapsed() ? -2 : 4,
          width: trackW(),
          height: railCollapsed() ? 76 : 42,
          padding: 4,
          gap: 2,
          flexShrink: 0,
          borderRadius: 21,
          borderWidth: 1,
          borderColor: tokenColor("border"),
          backgroundColor: tokenColor("well"),
        }}
      >
        {/* Sliding selected capsule */}
        <View
          testID="mode-switch-motion"
          style={{
            position: "absolute",
            pointerEvents: "none",
            left: 4,
            top: 4,
            width: slotW(),
            height: 32,
            borderRadius: 16,
            borderWidth: 1,
            borderColor: tokenColor("border"),
            backgroundColor: tokenColor("segmentSelected"),
            transitionProperty: "transform",
            transitionDuration: reduceMotion() ? 0 : 200,
            transitionTimingFunction: "ease-in-out",
            transform: railCollapsed()
              ? [{ translateY: 34 * (railMode() === "accounts" ? 1 : 0) }]
              : [{ translateX: (slotW() + 2) * (railMode() === "accounts" ? 1 : 0) }],
          }}
        />
        <ModeButton
          testID="mode-skills"
          labelKey="sidebar.modeSkills"
          icon="layoutGrid"
          active={railMode() === "skills"}
          onPress={() => {
            railMode.set("skills");
            if (currentPage() === "accounts") {
              selectPage("my_skills");
            }
          }}
        />
        <ModeButton
          testID="mode-accounts"
          labelKey="sidebar.modeAccounts"
          icon="users"
          active={railMode() === "accounts"}
          onPress={() => {
            selectPage("accounts");
          }}
        />
      </View>

      {/* Skills navigation rows */}
      <View
        testID="sidebar-skills-nav"
        style={{
          display: railMode() === "skills" ? "flex" : "none",
          flexDirection: "column",
          position: "relative",
          marginTop: 8,
          gap: NAV_GAP,
          flexShrink: 0,
        }}
      >
        <View
          testID="skills-nav-motion"
          style={{
            position: "absolute",
            pointerEvents: "none",
            top: 0,
            left: 0,
            right: 0,
            height: NAV_ROW_H,
            borderRadius: 9,
            borderWidth: 1,
            borderColor: tokenColor("border"),
            backgroundColor: tokenColor("panelActive"),
            transform: [{ translateY: NAV_STRIDE * Math.max(0, selectedIndex()) }],
            transitionProperty: "transform",
            transitionDuration: reduceMotion() ? 0 : 200,
            transitionTimingFunction: "ease-in-out",
          }}
        />
        {SKILLS_NAV.map((item) => {
          const isActive = () => railPage(currentPage()) === item.id;
          return (
            <View
              testID={item.testID}
              role="tab"
              accessibilityLabel={t(item.labelKey)}
              accessibilityState={{ selected: isActive() }}
              onPress={() => selectPage(item.id)}
              tooltip={railCollapsed() ? <Tooltip>{t(item.labelKey)}</Tooltip> : undefined}
              hoverStyle={{ backgroundColor: isActive() ? "transparent" : tokenColor("panelHover") }}
              style={{
                height: NAV_ROW_H,
                display: "flex",
                flexDirection: "row",
                alignItems: "center",
                justifyContent: railCollapsed() ? "center" : "flex-start",
                gap: 10,
                paddingLeft: railCollapsed() ? 0 : 10,
                paddingRight: railCollapsed() ? 0 : 10,
                borderRadius: 9,
                cursor: "pointer",
              }}
            >
              <Image
                src={glyphUri(
                  item.icon,
                  isActive() ? tokenColor(item.accentToken) : tokenColor("fgMuted"),
                )}
                style={{ width: 16, height: 16, flexShrink: 0 }}
              />
              <Text
                style={{
                  numberOfLines: 1,
                  display: railCollapsed() ? "none" : "flex",
                  fontSize: 13,
                  fontWeight: isActive() ? "600" : "400",
                  color: isActive() ? tokenColor("fg") : tokenColor("fgMuted"),
                }}
              >
                {t(item.labelKey)}
              </Text>
            </View>
          );
        })}
      </View>

      {/* Accounts provider rail (scrolling slot) */}
      <Scroll
        testID="sidebar-accounts-slot"
        style={{
          flex: 1,
          flexDirection: "column",
          minHeight: 0,
          marginTop: 8,
          display: railMode() === "accounts" ? "flex" : "none",
        }}
      >
        <View style={{ width: railW() - 2 * SHELL_GAP, flexShrink: 0 }}>
          <AccountsRailSurface collapsed={railCollapsed()} />
        </View>
      </Scroll>

      {/* Spacer in Skills mode keeps bottom controls anchored */}
      <View
        style={{
          flex: 1,
          display: railMode() === "skills" ? "flex" : "none",
        }}
      />

      {/* GitHub login status entry provided by skillstar-native */}
      <GitHubEntrySurface collapsed={railCollapsed()} />

      {/* Footer buttons: collapse, theme, settings */}
      <View
        testID="sidebar-footer"
        style={{
          flexShrink: 0,
          display: "flex",
          flexDirection: railCollapsed() ? "column" : "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 4,
          paddingTop: 6,
          borderTopWidth: 1,
          borderTopColor: tokenColor("borderSoft"),
        }}
      >
        <FooterButton
          testID="sidebar-collapse"
          label={railCollapsed() ? t("sidebar.expand") : t("sidebar.collapse")}
          icon={railCollapsed() ? "panelLeftOpen" : "panelLeftClose"}
          onPress={() => railCollapsed.set(!railCollapsed())}
        />
        <FooterButton
          testID="sidebar-theme"
          label={isLightMode() ? t("sidebar.themeToDark") : t("sidebar.themeToLight")}
          icon={isLightMode() ? "sun" : "moon"}
          onPress={switchTheme}
        />
        <FooterButton
          testID="sidebar-settings"
          label={t("sidebar.settings")}
          icon="settings"
          onPress={() => settingsOpen.set(true)}
        />
      </View>
    </View>
  );
}

function ModeButton(props: {
  testID: string;
  labelKey: string;
  icon: string;
  active: boolean;
  onPress: () => void;
}) {
  return (
    <View
      testID={props.testID}
      role="tab"
      accessibilityLabel={t(props.labelKey)}
      accessibilityState={{ selected: props.active }}
      onPress={props.onPress}
      style={{
        flex: 1,
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        gap: 4,
        borderRadius: 16,
        cursor: "pointer",
      }}
    >
      <Image
        src={glyphUri(props.icon, props.active ? tokenColor("accentFg") : tokenColor("fgMuted"))}
        style={{ width: 14, height: 14, flexShrink: 0 }}
      />
      <Text
        style={{
          numberOfLines: 1,
          display: railCollapsed() ? "none" : "flex",
          fontSize: 12,
          fontWeight: props.active ? "600" : "400",
          color: props.active ? tokenColor("fg") : tokenColor("fgMuted"),
        }}
      >
        {t(props.labelKey)}
      </Text>
    </View>
  );
}

function FooterButton(props: {
  testID: string;
  label: string;
  icon: string;
  onPress: () => void;
}) {
  return (
    <View
      testID={props.testID}
      role="button"
      accessibilityLabel={props.label}
      tooltip={<Tooltip>{props.label}</Tooltip>}
      hoverStyle={{ backgroundColor: tokenColor("panelHover") }}
      onPress={props.onPress}
      style={{
        width: railCollapsed() ? 36 : 0,
        // Numeric flex resets the main-axis basis to zero, including in a column.
        flex: railCollapsed() ? "none" : 1,
        height: 32,
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        borderRadius: 8,
        cursor: "pointer",
      }}
    >
      <Image
        src={glyphUri(props.icon, tokenColor("fgMuted"))}
        style={{ width: 16, height: 16, flexShrink: 0 }}
      />
    </View>
  );
}
