import { ErrorBoundary, Scroll, Text, View, computed, effect, keymap, signal, windowSize, type InputRef, type JSX, type ScrollRef } from "nsh";
import { Dialog } from "nsh/base";
import { paletteToken } from "../../services/themeMode";
import { t } from "../../services/translation";
import { DialogHost, promptVeil } from "../../chrome/dialog";
import { BarIconButton } from "../../chrome/toolbar";
import { Icon } from "../../chrome/icons";
import { glassHover, glassSurface } from "../../chrome/liquidGlass";
import { motionTransition } from "../../chrome/motion";
import { requestThemeMode } from "../../shell/events";
import { settingsOpen, createPaneWidth } from "../../shell/nav";
import { SettingsResults, SettingsSearchField, SettingsTarget, searchSettings, settingAnchor, type SettingsMatch } from "./search";
import { st } from "./settingsStrings";
import { realSettingsBridge } from "./bridge";
import { activeSectionFromScroll, createSettingsState, type SettingsState } from "./state";
import {
  SETTINGS_BODY_W,
  SETTINGS_NAV_COLLAPSED_W,
  SETTINGS_NAV_LABELS_MIN_PANE,
  SETTINGS_NAV_MIN_PANE,
  SETTINGS_NAV_W,
  SETTINGS_SECTION_PB,
  SETTINGS_SECTIONS,
  type SettingsSectionEntry,
} from "./sections";
import { GeneralSection, NetworkSection } from "./general";
import { TranslationSection } from "./sections/translation";
import { AgentConnectionsSection } from "./sections/agentConnections";
import { StorageSection } from "./sections/storage";
import { AboutSection } from "./sections/about";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
const pageState = createSettingsState(realSettingsBridge, undefined, { deferLoad: true });

export function SettingsDialog(props: {
  fallback: (error: unknown, reset: () => void) => JSX.Element;
}): JSX.Element {
  const close = () => settingsOpen.set(false);
  const width = () => Math.min(1024, windowSize().width - 48);
  const height = () => Math.min(720, windowSize().height - 48);
  return (
    <Dialog
      open={settingsOpen()}
      animation="none"
      accessibilityLabel={t("sidebar.settings")}
      onOpenChange={close}
      backdropTestID="settings-veil"
      backdropStyle={{ backgroundColor: promptVeil() }}
      style={{
        position: "absolute",
        left: (windowSize().width - width()) / 2,
        top: (windowSize().height - height()) / 2,
        width: width(),
        height: height(),
      }}
    >
      <View
        testID="settings-dialog"
        style={{
          position: "relative", display: "flex", flexDirection: "column",
          width: "100%", height: "100%",
          borderRadius: 22, borderWidth: 1, overflow: "hidden",
          ...glassSurface("elevated"), backgroundColor: paletteToken("panel"),
        }}
      >
        <ErrorBoundary fallback={props.fallback}>
          <SettingsWorkbench state={pageState} lazy />
        </ErrorBoundary>
        <View style={{ position: "absolute", right: 14, top: 12 }}>
          <BarIconButton testID="settings-close" glyph="x" label={t("common.close")} onPress={close} />
        </View>
        <DialogHost />
      </View>
    </Dialog>
  );
}

export function SettingsWorkbench(props: { state: SettingsState; lazy?: boolean }): JSX.Element {
  const state = props.state;
  const pageActive = () => !props.lazy || settingsOpen();
  const pane = createPaneWidth({ active: pageActive });
  let started = false;
  effect(() => {
    if (!pageActive() || started) return;
    started = true;
    state.start();
  });
  effect(() =>
    requestThemeMode.subscribe((style) => {
      state.setBackgroundStyle(style);
    })
  );
  return (
    <View
      style={{ display: "flex", flexDirection: "column", flex: 1, minHeight: 0, width: "100%" }}
      onLayout={pane.onLayout}
    >
      <SettingsRow state={state} paneWidth={pane.width} pageActive={pageActive} lazy={props.lazy} />
    </View>
  );
}

function SettingsRow(props: {
  state: SettingsState;
  paneWidth: () => number;
  pageActive: () => boolean;
  lazy?: boolean;
}): JSX.Element {
  const state = props.state;
  const query = signal("");
  const directory = signal(false);
  const target = signal<string | null>(null);
  const resultsOpen = () => directory() || query().trim().length > 0;
  const matches = computed(() => searchSettings(query()));
  const labels = () => props.paneWidth() >= SETTINGS_NAV_LABELS_MIN_PANE;
  const hasRail = () => props.paneWidth() >= SETTINGS_NAV_MIN_PANE;
  const section = computed(() => SETTINGS_SECTIONS.find((item) => item.id === state.activeSection()) ?? SETTINGS_SECTIONS[0]);
  const breadcrumb = () => resultsOpen() ? t("common.search") : st(section().labelKey);
  let searchInput: InputRef | null = null;
  let scroller: ScrollRef | null = null;
  keymap.bind("/", () => searchInput?.focus(), { when: "notEditing" });

  function choose(match: SettingsMatch): void {
    directory.set(false);
    query.set("");
    searchInput?.blur();
    state.activateSection(match.section.id);
    if (match.key === "settings.networkProxy") state.setProxyExpanded(true);
    const top = hasRail() ? 0 : state.sectionTops()[SETTINGS_SECTIONS.indexOf(match.section)] ?? 0;
    scroller?.scrollTo({ y: top, animated: false });
    target.set(st(match.key));
  }

  const field = () => (
    <SettingsSearchField value={query()} inputRef={(node) => { searchInput = node; }}
      onChange={(value) => { target.set(null); directory.set(false); query.set(value); }}
      onSubmit={() => { if (resultsOpen() && matches()[0]) choose(matches()[0]); }} />
  );
  return (
    <SettingsTarget.Provider value={target}>
      <View style={{ display: "flex", flexDirection: "row", flex: 1, minHeight: 0, width: "100%" }}>
        <If when={hasRail()}>
          <View style={{
            display: "flex", flexDirection: "column", flexShrink: 0, alignSelf: "stretch",
            width: labels() ? SETTINGS_NAV_W : SETTINGS_NAV_COLLAPSED_W,
            backgroundColor: paletteToken("bg"), borderRightWidth: 1, borderRightColor: paletteToken("border_soft"),
          }}>
            <If when={labels()}>
              <View style={{ height: 48, justifyContent: "center", paddingHorizontal: 6 }}>{field()}</View>
            </If>
            <SettingsNav
              state={state} labels={labels()} browsing={resultsOpen()}
              onSelect={(item) => choose({ section: item, key: item.labelKey })}
            />
          </View>
        </If>
        <View style={{ display: "flex", flexDirection: "column", flex: 1, minWidth: 0, minHeight: 0 }}>
          <View style={{
            display: "flex", flexDirection: "row", alignItems: "center", gap: 8, height: 48,
            flexShrink: 0, paddingLeft: 18, paddingRight: 58, borderBottomWidth: 1, borderBottomColor: paletteToken("border_soft"),
          }}>
            <View testID="settings-breadcrumb-root" role="button" focusable accessibilityLabel={t("sidebar.settings")}
              onPress={() => { target.set(null); query.set(""); directory.set(true); searchInput?.focus(); }}
              style={{ cursor: "pointer", paddingVertical: 4 }}>
              <Text style={{ fontSize: 13, fontWeight: "500", color: paletteToken("fg_muted") }}>{t("sidebar.settings")}</Text>
            </View>
            <If when={!directory()}>
              <Text style={{ fontSize: 13, color: paletteToken("fg_faint") }}>/</Text>
              <Text testID="settings-breadcrumb-current" accessibilityLabel={breadcrumb()} style={{ fontSize: 13, fontWeight: "600", color: paletteToken("fg"), numberOfLines: 1 }}>
                {breadcrumb()}
              </Text>
            </If>
            <If when={!labels()}>
              <View style={{ flex: 1, minWidth: 0, maxWidth: 180, marginLeft: 4 }}>{field()}</View>
            </If>
          </View>
          <View style={{
            display: resultsOpen() ? "none" : "flex", flex: 1, minHeight: 0, paddingTop: 18, paddingHorizontal: 24,
          }}>
            <SettingsColumn state={state} paneWidth={props.paneWidth}
              scrollRef={(node) => { scroller = node; }}
              pageActive={() => props.pageActive() && !resultsOpen()} lazy={props.lazy} />
          </View>
          <If when={resultsOpen()}>
            <SettingsResults matches={matches()} onSelect={choose} />
          </If>
        </View>
      </View>
    </SettingsTarget.Provider>
  );
}

const SETTINGS_NAV_ROW_H = 38;
const SETTINGS_NAV_GAP = 4;
const SETTINGS_NAV_STRIDE = SETTINGS_NAV_ROW_H + SETTINGS_NAV_GAP;

/** The settings rail spans the dialog and keeps its selection independent of the workbench. */
function SettingsNav(props: {
  state: SettingsState;
  labels: boolean;
  browsing: boolean;
  onSelect: (item: SettingsSectionEntry) => void;
}): JSX.Element {
  const state = props.state;
  const activeIndex = () => {
    const id = state.activeSection();
    const idx = SETTINGS_SECTIONS.findIndex((section) => section.id === id);
    return idx >= 0 ? idx : 0;
  };
  return (
    <View
      style={{
        alignSelf: "stretch",
        flexShrink: 0,
        display: "flex",
        flexDirection: "column",
        paddingHorizontal: props.labels ? 8 : 6,
        paddingVertical: props.labels ? 8 : 18,
      }}
    >
      <View style={{ position: "relative", width: "100%" }}>
        <View
          testID="settings-nav-box"
          style={{
            position: "absolute",
            left: 0,
            top: 0,
            width: "100%",
            height: SETTINGS_NAV_ROW_H,
            borderRadius: 10,
            borderWidth: 1,
            ...glassSurface("cardSelected"),
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            paddingLeft: props.labels ? 5 : 0,
            pointerEvents: "none",
            opacity: props.browsing ? 0 : 1,
            transform: `translateY(${activeIndex() * SETTINGS_NAV_STRIDE}px)`,
            ...motionTransition(),
          }}
        />
        <View style={{ display: "flex", flexDirection: "column", gap: SETTINGS_NAV_GAP, width: "100%" }}>
          {SETTINGS_SECTIONS.map((section) => (
            <SettingsNavItem
              domId={section.domId}
              labelKey={section.labelKey}
              icon={section.icon}
              labels={props.labels}
              active={!props.browsing && state.activeSection() === section.id}
              onPress={() => props.onSelect(section)}
            />
          ))}
        </View>
      </View>
    </View>
  );
}

function SettingsNavItem(props: {
  domId: string;
  labelKey: string;
  icon: Parameters<typeof Icon>[0]["name"];
  labels: boolean;
  active: boolean;
  onPress: () => void;
}): JSX.Element {
  return (
    <View
      testID={props.domId}
      role="button"
      accessibilityLabel={t(props.labelKey)}
      accessibilityState={{ selected: props.active }}
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: props.labels ? "flex-start" : "center",
        gap: 8,
        height: SETTINGS_NAV_ROW_H,
        width: "100%",
        borderRadius: 10,
        backgroundColor: "transparent",
        cursor: "pointer",
        flexShrink: 0,
        ...(props.labels ? { paddingLeft: 6, paddingRight: 10 } : {}),
      }}
      hoverStyle={
        props.active
          ? undefined
          : glassHover("ghost")
      }
      activeStyle={
        props.active
          ? undefined
          : glassHover("ghost")
      }
      focusVisibleStyle={{
        outlineWidth: 2,
        outlineColor: paletteToken("accent"),
        outlineOffset: 1,
      }}
      onPress={props.onPress}
    >
      <View
        style={{
          width: props.labels ? 24 : 28,
          height: props.labels ? 24 : 28,
          borderRadius: 7,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <Icon
          name={props.icon}
          size={15}
          color={paletteToken(props.active ? "fg" : "fg_muted")}
        />
      </View>
      <If when={props.labels}>
        <Text
          style={{
            minWidth: 0,
            flex: 1,
            fontSize: 12,
            fontWeight: props.active ? "600" : "500",
            color: props.active ? paletteToken("fg") : paletteToken("fg_muted"),
            numberOfLines: 1,
          }}
        >
          {t(props.labelKey)}
        </Text>
      </If>
    </View>
  );
}

function SettingsColumn(props: {
  state: SettingsState;
  paneWidth: () => number;
  scrollRef: (node: ScrollRef) => void;
  pageActive: () => boolean;
  lazy?: boolean;
}): JSX.Element {
  const state = props.state;
  const narrowMode = computed(() => props.paneWidth() > 0 && props.paneWidth() < SETTINGS_NAV_MIN_PANE);
  return (
    <Scroll
      smoothWheel
      wheelLineHeight={WHEEL_LINE_HEIGHT}
      scrollEventThrottle={32}
      style={{ width: "100%", height: "100%" }}
      contentStyle={{
        display: "flex",
        flexDirection: "column",
        paddingTop: 4,
        paddingBottom: 32,
        paddingRight: 8,
      }}
      ref={props.scrollRef}
      onScroll={(event) => {
        if (props.pageActive() && narrowMode()) {
          const index = activeSectionFromScroll(
            state.sectionTops(),
            event.offset.y,
            event.contentSize.height,
            event.size.height,
          );
          state.activateSection(SETTINGS_SECTIONS[index].id);
        }
      }}
    >
      {SETTINGS_SECTIONS.map((section, index) => {
        const mounted = signal(!props.lazy);
        const anchor = settingAnchor(() => st(section.labelKey));
        effect(() => {
          if (mounted() || !props.pageActive()) return;
          if (narrowMode() || state.activeSection() === section.id) {
            mounted.set(true);
          }
        });
        return (
          <View
            ref={anchor}
            style={{
              width: "100%",
              maxWidth: SETTINGS_BODY_W,
              flexShrink: 0,
              paddingBottom: narrowMode() ? SETTINGS_SECTION_PB : 0,
              display:
                narrowMode() || state.activeSection() === section.id
                  ? "flex"
                  : "none",
              flexDirection: "column",
            }}
            onLayout={(event) => state.reportSectionTop(index, event.bounds.origin.y)}
          >
            <If when={mounted()}>
              <SectionBody state={state} id={section.id} />
            </If>
          </View>
        );
      })}
    </Scroll>
  );
}

function SectionBody(props: { state: SettingsState; id: string }): JSX.Element {
  const state = props.state;
  switch (props.id) {
    case "agents":
      return <AgentConnectionsSection />;
    case "general":
      return <GeneralSection state={state} />;
    case "network":
      return <NetworkSection state={state} />;
    case "translation":
      return <TranslationSection />;
    case "storage":
      return <StorageSection />;
    case "about":
      return <AboutSection />;
    default:
      return <AgentConnectionsSection />;
  }
}
