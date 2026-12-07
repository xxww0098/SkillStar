import { Text, View, computed, signal, type InputRef, type JSX, type ViewStyle } from "nsh";
import { Input } from "nsh/base";
import { BAR_H, PANEL_RADIUS, SHELL_GAP, TOOLBAR_EDGE_GAP, TOOLBAR_H, WORKSPACE_PANE_GAP } from "../layout";
import { PageBarLayout, pageBandPadRight } from "../shell/caption";
import { isLight, paletteToken } from "../services/themeMode";
import { t } from "../services/translation";
import { IconSpin } from "./feedback";
import { Icon, type IconName } from "./icons";
import { glassDividerColor, glassHover, glassPressStyle, glassSurface } from "./liquidGlass";
import { motionTransition, pressScaleStyle } from "./motion";
import { Tip } from "./tooltip";

// The toolbar shares the sidebar canvas. The detail surface starts below it.
// All dynamic props are read inside JSX expressions for nsh reactivity.

export const PAGE_BAR_BAND = {
  minHeight: TOOLBAR_H,
  paddingTop: TOOLBAR_EDGE_GAP - SHELL_GAP,
  paddingBottom: TOOLBAR_EDGE_GAP - WORKSPACE_PANE_GAP,
};

/** One control scale for every page toolbar (all six pages, both themes).
 * A control is 32 tall with a 10 radius whether it is a search box, a menu
 * trigger, a chip or an icon button; a segmented track is the same 32 box
 * around 26-tall slots. Labels are 12px, glyphs 14, menu chevrons 11 — so
 * the accounts, skills, groups, marketplace, publisher and projects bars
 * line up glyph for glyph. Pages never hand-roll their own sizes: they
 * compose BarSearchInput / BarMenuTrigger / BarSegmented / BarCount /
 * BarPrimary / BarSecondary / BarIconButton. */
export { BAR_H };
export const BAR_RADIUS = 10;
/** Horizontal padding of a control that carries a label. */
export const BAR_PAD_X = 10;
/** Glyph ↔ label gap inside a control. */
export const BAR_GAP = 6;
/** Leading glyph of a control. */
export const BAR_ICON = 14;
/** Trailing chevron that marks a menu trigger. */
export const BAR_CHEVRON = 11;
/** Clear (×) glyph of the search box. */
export const BAR_CLEAR_ICON = 12;
/** Every bar label paints at this size. */
export const BAR_FONT = 11;
/** Segmented track: 2px padding around 26-tall, 7-radius slots, 2px apart. */
export const BAR_SLOT_PAD = 2;
export const BAR_SLOT_GAP = 2;
export const BAR_SLOT_H = 26;
export const BAR_SLOT_RADIUS = 7;
/** Glyph-only segmented slot width (the view switch). */
export const BAR_SLOT_W = 28;
/** Preferred search width. A crowded PageBar can narrow it before wrapping. */
export const BAR_SEARCH_W = 190;

/**
 * Top bar of every right-hand detail column (skill, market, deck, MCP,
 * project). The five columns used to hand-roll their own header padding and
 * grew to anywhere between 54 and 100px depending on whether badges or a
 * description were showing; they now share one fixed single-row bar.
 */
export const DETAIL_BAR_H = 56;
export const DETAIL_BAR_PAD_X = 16;
export const DETAIL_BAR_GAP = 10;
/** Leading glyph tile of a detail bar. */
export const DETAIL_BAR_TILE = 32;
/** Close / icon action box of a detail bar. */
export const DETAIL_BAR_CLOSE = 28;

/**
 * The detail bar row itself: fixed height, one gutter, one hairline under it.
 * A function, not a constant, so the divider colour follows the theme at
 * render time. Call it inside a JSX expression (`style={detailBarStyle()}`).
 */
export function detailBarStyle(): ViewStyle {
  return {
    display: "flex",
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: DETAIL_BAR_GAP,
    flexShrink: 0,
    height: DETAIL_BAR_H,
    paddingHorizontal: DETAIL_BAR_PAD_X,
    borderBottomWidth: 1,
    borderBottomColor: glassDividerColor(),
    overflow: "hidden",
  };
}

/** The detail surface starts below the toolbar, including when its controls wrap. */
export function WorkspacePane(props: {
  testID: string;
  column?: boolean;
  children?: JSX.Element;
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      style={{
        display: "flex",
        flexDirection: props.column ? "column" : "row",
        flex: 1,
        minHeight: 0,
        minWidth: 0,
        width: "100%",
        marginTop: WORKSPACE_PANE_GAP,
        borderRadius: PANEL_RADIUS,
        borderWidth: 1,
        overflow: "hidden",
        ...glassSurface("workspace"),
      }}
    >
      {props.children}
    </View>
  );
}

export interface PageBarProps {
  /** Controls that used to sit next to the page title (back button, scope
   * switch, tab bar). The title itself is gone: the rail already names the
   * page, so a second heading at the top-left only duplicated it. */
  titleExtras?: JSX.Element[];
  search?: JSX.Element;
  filters?: JSX.Element[];
  actions?: JSX.Element[];
  /** Unique per page; keys the window-drag layers. */
  dragId?: string;
}

export function PageBar(props: PageBarProps): JSX.Element {
  const titleExtras = computed(() => props.titleExtras);
  const search = computed(() => props.search);
  const filters = computed(() => props.filters);
  return (
    <View
      testID={`${props.dragId ?? "page-toolbar-drag"}-drag`}
      desktop={{ windowDrag: true }}
      onLayout={PageBarLayout()}
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "row",
        ...PAGE_BAR_BAND,
        width: "100%",
        flexShrink: 0,
        // Windows draws its caption buttons over the panel's top right: the
        // controls end beside them (macOS stays 0, flush with WorkspacePane).
        paddingRight: pageBandPadRight(),
      }}
    >
      <View
        style={{
          position: "relative",
          display: "flex",
          flex: 1,
          minWidth: 0,
          flexDirection: "row",
          flexWrap: "wrap",
          alignItems: "center",
          gap: 8,
          ...glassSurface("toolbar"),
        }}
      >
        {/* Kept mounted and toggled with `display` — an <If> around this row
            remounts the tab bar / scope switch with it and breaks the pages
            that anchor overlays to those controls. */}
        <View
          style={{
            display: (titleExtras()?.length ?? 0) > 0 ? "flex" : "none",
            flexDirection: "row",
            alignItems: "center",
            flexShrink: 0,
            height: 32,
          }}
        >
          <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 10 }}>
            {titleExtras()}
          </View>
          <If when={Boolean(search()) || (filters()?.length ?? 0) > 0}>
            <View
              style={{
                width: 1,
                height: 18,
                marginLeft: 12,
                marginRight: 2,
                backgroundColor: glassDividerColor(),
              }}
            />
          </If>
        </View>

        <If when={Boolean(search())}>
          <View style={{ flex: 1, minWidth: 112, maxWidth: BAR_SEARCH_W }}>
            {search()}
          </View>
        </If>
        <If when={(filters()?.length ?? 0) > 0}>
          <View
            accessibilityLabel={t("toolbar.filtersGroup")}
            style={{
              display: "flex",
              flexDirection: "row",
              flexWrap: "wrap",
              alignItems: "center",
              gap: 8,
              maxWidth: "100%",
            }}
          >
            {filters()}
          </View>
        </If>
        <View
          accessibilityLabel={t("toolbar.actionsGroup")}
          style={{
            display: "flex",
            flexDirection: "row",
            flexWrap: "wrap",
            alignItems: "center",
            gap: 8,
            flexShrink: 0,
            maxWidth: "100%",
            marginLeft: "auto",
          }}
        >
          {props.actions}
        </View>
      </View>
    </View>
  );
}

/** Unified toolbar search field with active border highlight and clear button.
 * Shares its preferred width across page bars and fits its available space.
 * `inputRef` hands the text input to a page that focuses it (the market's
 * ⌘F); everything else about the field stays shared. */
export function BarSearchInput(props: {
  value: string;
  placeholder: string;
  onChange: (next: string) => void;
  onClear?: () => void;
  inputTestID: string;
  boxTestID?: string;
  clearTestID?: string;
  inputRef?: (node: InputRef | null) => void;
}): JSX.Element {
  const clearHovered = signal(false);
  return (
    <View
      testID={props.boxTestID}
      desktop={{ windowDrag: false }}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: BAR_GAP,
        width: BAR_SEARCH_W,
        maxWidth: "100%",
        height: BAR_H,
        paddingHorizontal: BAR_PAD_X,
        borderRadius: BAR_RADIUS,
        borderWidth: 1,
        ...glassSurface("well"),
        ...(props.value.length > 0 ? { borderColor: paletteToken("accent_soft_edge") } : {}),
        flexShrink: 0,
      }}
    >
      <Icon
        name="search"
        size={BAR_ICON}
        color={
          props.value.length > 0
            ? isLight()
              ? paletteToken("accent")
              : paletteToken("fg")
            : paletteToken("fg_muted")
        }
      />
      <View style={{ flex: 1, minWidth: 0 }}>
        <Input
          testID={props.inputTestID}
          ref={(node: InputRef) => props.inputRef?.(node)}
          value={props.value}
          placeholder={props.placeholder}
          onChange={(e: { value: string }) => props.onChange(e.value)}
          style={{
            fontSize: BAR_FONT,
            color: paletteToken("fg"),
            padding: 0,
            backgroundColor: "transparent",
            borderWidth: 0,
          }}
        />
      </View>
      <If when={props.value.length > 0}>
        <View
          testID={props.clearTestID}
          role="button"
          accessibilityLabel={t("common.clear")}
          tooltip={clearHovered() ? <Tip text={t("common.clear")} /> : undefined}
          onMouseEnter={() => clearHovered.set(true)}
          onMouseLeave={() => clearHovered.set(false)}
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            width: 18,
            height: 18,
            borderRadius: 9,
            cursor: "pointer",
            flexShrink: 0,
          }}
          hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
          onPress={() => {
            clearHovered.set(false);
            if (props.onClear) props.onClear();
            else props.onChange("");
          }}
        >
          <Icon name="x" size={BAR_CLEAR_ICON} color={paletteToken("fg_muted")} />
        </View>
      </If>
    </View>
  );
}

/** One slot of a bar segmented track: 26 high and 7 radius inside the 32
 * track; BAR_SLOT_W wide for a glyph, label width + BAR_PAD_X for a text slot.
 * `tone` picks the selected treatment — "mode" (this is the current mode:
 * card + border, as on the view switch) or "filter" (a filter is on:
 * accent-soft, as on the agent strip's 全部 tab). */
export function BarSegmentSlot(props: {
  testID: string;
  glyph?: IconName;
  label?: string;
  /** Accessible name / tooltip of a glyph-only slot. */
  accessibilityLabel?: string;
  selected: boolean;
  tone?: "mode" | "filter";
  onPress: () => void;
}): JSX.Element {
  const hovered = signal(false);
  const filter = props.tone === "filter";
  const glyphOnly = props.label === undefined;
  const tip = () => props.accessibilityLabel ?? props.label;
  return (
    <View
      testID={props.testID}
      role="tab"
      accessibilityLabel={tip()}
      accessibilityState={{ selected: props.selected }}
      tooltip={hovered() && tip() ? <Tip text={tip()!} /> : undefined}
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => hovered.set(false)}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        gap: glyphOnly ? 0 : BAR_GAP,
        width: glyphOnly ? BAR_SLOT_W : undefined,
        height: BAR_SLOT_H,
        paddingHorizontal: glyphOnly ? 0 : BAR_PAD_X,
        borderRadius: BAR_SLOT_RADIUS,
        borderCurve: "continuous",
        cursor: "pointer",
        flexShrink: 0,
        borderWidth: filter ? 0 : 1,
        borderColor: "transparent",
        backgroundColor: filter && props.selected ? paletteToken("accent_soft") : "transparent",
        ...(!filter && props.selected ? glassSurface("capsule") : {}),
      }}
      hoverStyle={props.selected ? undefined : glassHover("ghost")}
      focusVisibleStyle={{
        outlineWidth: 2,
        outlineColor: paletteToken("accent"),
        outlineOffset: 1,
      }}
      onPress={props.onPress}
    >
      {props.glyph ? (
        <Icon
          name={props.glyph}
          size={BAR_ICON}
          color={
            props.selected
              ? isLight()
                ? paletteToken("accent")
                : paletteToken("fg")
              : paletteToken("fg_muted")
          }
        />
      ) : null}
      {props.label ? (
        <Text
          style={{
            fontSize: BAR_FONT,
            fontWeight: props.selected ? "600" : "500",
            color: props.selected
              ? filter
                ? paletteToken("accent_fg")
                : isLight()
                  ? paletteToken("accent")
                  : paletteToken("fg")
              : paletteToken("fg_muted"),
          }}
        >
          {props.label}
        </Text>
      ) : null}
    </View>
  );
}

/** Segmented track in the bar scale; every slot reads the same 26px height. */
export function BarSegmented(props: {
  testID?: string;
  slots: JSX.Element[];
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      role="tablist"
      desktop={{ windowDrag: false }}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        height: BAR_H,
        borderRadius: BAR_RADIUS,
        borderWidth: 1,
        ...glassSurface("well"),
        padding: BAR_SLOT_PAD,
        gap: BAR_SLOT_GAP,
        flexShrink: 0,
      }}
    >
      {props.slots}
    </View>
  );
}

/** Shared grid / list mode switcher matching the toolbar geometry, with a
 * gliding card thumb travelling along the two fixed-width glyph slots. */
export function BarViewToggle(props: {
  listMode: boolean;
  onSelect: (listMode: boolean) => void;
  gridTestID: string;
  listTestID: string;
  testID?: string;
}): JSX.Element {
  const thumbStride = BAR_SLOT_W + BAR_SLOT_GAP;
  return (
    <View
      testID={props.testID}
      role="tablist"
      desktop={{ windowDrag: false }}
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        height: BAR_H,
        borderRadius: BAR_RADIUS,
        borderWidth: 1,
        ...glassSurface("well"),
        padding: BAR_SLOT_PAD,
        gap: BAR_SLOT_GAP,
        flexShrink: 0,
      }}
    >
      <View
        style={{
          position: "absolute",
          top: BAR_SLOT_PAD,
          left: BAR_SLOT_PAD,
          width: BAR_SLOT_W,
          height: BAR_SLOT_H,
          borderRadius: BAR_SLOT_RADIUS,
          borderWidth: 1,
          ...glassSurface("capsule"),
          pointerEvents: "none",
          transform: `translateX(${props.listMode ? thumbStride : 0}px)`,
          ...motionTransition(),
        }}
      />
      <ViewToggleGlyphSlot
        testID={props.gridTestID}
        glyph="layoutGrid"
        accessibilityLabel={t("toolbar.viewGrid")}
        selected={!props.listMode}
        onPress={() => props.onSelect(false)}
      />
      <ViewToggleGlyphSlot
        testID={props.listTestID}
        glyph="list"
        accessibilityLabel={t("toolbar.viewList")}
        selected={props.listMode}
        onPress={() => props.onSelect(true)}
      />
    </View>
  );
}

function ViewToggleGlyphSlot(props: {
  testID: string;
  glyph: IconName;
  accessibilityLabel: string;
  selected: boolean;
  onPress: () => void;
}): JSX.Element {
  const hovered = signal(false);
  return (
    <View
      testID={props.testID}
      role="tab"
      accessibilityLabel={props.accessibilityLabel}
      accessibilityState={{ selected: props.selected }}
      tooltip={hovered() ? <Tip text={props.accessibilityLabel} /> : undefined}
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => hovered.set(false)}
      style={{
        position: "relative",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        width: BAR_SLOT_W,
        height: BAR_SLOT_H,
        borderRadius: BAR_SLOT_RADIUS,
        cursor: "pointer",
        flexShrink: 0,
        backgroundColor: "transparent",
      }}
      hoverStyle={props.selected ? undefined : glassHover("ghost")}
      activeStyle={
        props.selected
          ? undefined
          : { ...glassHover("ghost"), ...pressScaleStyle(0.94) }
      }
      focusVisibleStyle={{
        outlineWidth: 2,
        outlineColor: paletteToken("accent"),
        outlineOffset: 1,
      }}
      onPress={props.onPress}
    >
      <Icon
        name={props.glyph}
        size={BAR_ICON}
        color={
          props.selected
            ? isLight()
              ? paletteToken("accent")
              : paletteToken("fg")
            : paletteToken("fg_muted")
        }
      />
    </View>
  );
}

/** `h-8` count chip — matches unified toolbar height & radius. */
export function BarCount(props: { glyph: IconName; label: string }): JSX.Element {
  return (
    <View style={chipStyle()}>
      <Icon
        name={props.glyph}
        size={BAR_ICON}
        color={isLight() ? paletteToken("accent") : paletteToken("accent_fg")}
      />
      <Text style={{ fontSize: BAR_FONT, fontWeight: "500", color: paletteToken("fg") }}>
        {props.label}
      </Text>
    </View>
  );
}

/** Plain text chip in the toolbar track. */
export function BarTextChip(props: { label: string }): JSX.Element {
  return (
    <View style={chipStyle()}>
      <Text style={{ fontSize: BAR_FONT, fontWeight: "500", color: paletteToken("fg") }}>
        {props.label}
      </Text>
    </View>
  );
}

function chipStyle(): ViewStyle {
  return {
    height: BAR_H,
    paddingHorizontal: BAR_PAD_X,
    display: "flex",
    flexDirection: "row",
    alignItems: "center",
    gap: BAR_GAP,
    flexShrink: 0,
    borderRadius: BAR_RADIUS,
    borderWidth: 1,
    ...glassSurface("well"),
  };
}

/** Accent-filled toolbar primary command. */
export function BarPrimary(props: {
  testID?: string;
  glyph?: IconName;
  label: string;
  disabled?: boolean;
  onPress: () => void;
  tip?: string;
}): JSX.Element {
  const hovered = signal(false);
  return (
    <View
      tooltip={hovered() && props.tip ? <Tip text={props.tip} /> : undefined}
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => hovered.set(false)}
    >
      <View
        testID={props.testID}
        role="button"
        disabled={props.disabled}
        desktop={{ windowDrag: false }}
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: BAR_GAP,
          height: BAR_H,
          paddingHorizontal: BAR_PAD_X,
          borderRadius: BAR_RADIUS,
          borderWidth: 1,
          ...glassSurface("primary"),
          opacity: props.disabled ? 0.5 : 1,
          cursor: props.disabled ? "default" : "pointer",
          flexShrink: 0,
        }}
        hoverStyle={props.disabled ? undefined : glassHover("primary")}
        activeStyle={
          props.disabled
            ? undefined
            : { ...glassHover("primary"), ...glassPressStyle(1.03) }
        }
        focusVisibleStyle={{
          outlineWidth: 2,
          outlineColor: paletteToken("accent"),
          outlineOffset: 2,
        }}
        onPress={() => {
          if (!props.disabled) props.onPress();
        }}
      >
        {props.glyph ? <Icon name={props.glyph} size={BAR_ICON} color={paletteToken("on_accent")} /> : null}
        <Text style={{ fontSize: BAR_FONT, color: paletteToken("on_accent"), fontWeight: "500" }}>
          {props.label}
        </Text>
      </View>
    </View>
  );
}

/** Outlined secondary toolbar command with optional glyph + label. */
export function BarSecondary(props: {
  testID?: string;
  glyph?: IconName;
  label: string;
  disabled?: boolean;
  onPress: () => void;
  tip?: string;
}): JSX.Element {
  const hovered = signal(false);
  return (
    <View
      tooltip={hovered() && props.tip ? <Tip text={props.tip} /> : undefined}
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => hovered.set(false)}
    >
      <View
        testID={props.testID}
        role="button"
        disabled={props.disabled}
        desktop={{ windowDrag: false }}
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: BAR_GAP,
          height: BAR_H,
          paddingHorizontal: BAR_PAD_X,
          borderRadius: BAR_RADIUS,
          borderWidth: 1,
          ...glassSurface("control"),
          opacity: props.disabled ? 0.5 : 1,
          cursor: props.disabled ? "default" : "pointer",
          flexShrink: 0,
        }}
        hoverStyle={props.disabled ? undefined : glassHover("control")}
        activeStyle={
          props.disabled
            ? undefined
            : {
                ...glassHover("control"),
                ...glassPressStyle(1.02),
              }
        }
        focusVisibleStyle={{
          outlineWidth: 2,
          outlineColor: paletteToken("accent"),
          outlineOffset: 2,
        }}
        onPress={() => {
          if (!props.disabled) props.onPress();
        }}
      >
        {props.glyph ? (
          <Icon name={props.glyph} size={BAR_ICON} color={paletteToken("fg_muted")} />
        ) : null}
        <Text style={{ fontSize: BAR_FONT, color: paletteToken("fg"), fontWeight: "500" }}>
          {props.label}
        </Text>
      </View>
    </View>
  );
}

/** Square icon command in the bar scale (BAR_H × BAR_H): outlined by
 * default, `active` for a toggled-on state (accent-soft, the filter signal),
 * `tone: "primary"` for the one accent-filled action of a bar, or
 * `tone: "warn"` for warm semantic toolbar actions like Update All (`warn_bg`
 * fill, `warn_border` border, `warn` glyph, `warn_hover` hover on the
 * `control` glass surface, keeping full `BAR_H` square sizing). A named
 * glyph spins while loading. A custom glyph renders its own feedback.
 *
 * The primary paints its accent block one ring narrower (`BAR_H − 2`) inside
 * the same BAR_H hit box: a saturated fill reads larger than an outlined
 * sibling whose 1px border eats that ring, so the inset gives the two the same
 * visible colour area. Both stay BAR_H × BAR_H targets. */
export function BarIconButton(props: {
  testID?: string;
  glyph: IconName | ((color: string) => JSX.Element);
  /** Accessible name; defaults to the tooltip. */
  label?: string;
  loading?: boolean;
  disabled?: boolean;
  active?: boolean | (() => boolean);
  tone?: "default" | "primary" | "warn";
  tip?: string | (() => string);
  onPress: () => void;
}): JSX.Element {
  const hovered = signal(false);
  const active = () =>
    typeof props.active === "function" ? Boolean(props.active()) : Boolean(props.active);
  const primary = () => props.tone === "primary";
  const warn = () => props.tone === "warn";
  const inert = () => Boolean(props.disabled) || Boolean(props.loading);
  const tipText = () => (typeof props.tip === "function" ? props.tip() : props.tip);
  const ink = () =>
    paletteToken(
      primary()
        ? "on_accent"
        : warn()
          ? "warn"
          : props.loading || active()
            ? isLight()
              ? "accent"
              : "fg"
            : "fg_muted",
    );
  return (
    <View
      tooltip={
        hovered() && props.tip !== undefined ? <Tip text={tipText() ?? ""} /> : undefined
      }
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => hovered.set(false)}
    >
      <View
        testID={props.testID}
        role="button"
        accessibilityLabel={props.label ?? tipText()}
        accessibilityState={{ busy: Boolean(props.loading) }}
        disabled={inert()}
        desktop={{ windowDrag: false }}
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          width: BAR_H,
          height: BAR_H,
          opacity: props.disabled && !props.loading ? 0.45 : 1,
          cursor: inert() ? "default" : "pointer",
          flexShrink: 0,
        }}
        focusVisibleStyle={{
          borderRadius: BAR_RADIUS,
          outlineWidth: 2,
          outlineColor: paletteToken("accent"),
          outlineOffset: 1,
        }}
        onPress={() => {
          if (!inert()) props.onPress();
        }}
      >
        <View
          testID={props.testID ? `${props.testID}-face` : undefined}
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            width: primary() ? BAR_H - 2 : BAR_H,
            height: primary() ? BAR_H - 2 : BAR_H,
            borderRadius: primary() ? BAR_RADIUS - 1 : BAR_RADIUS,
            borderCurve: "continuous",
            borderWidth: 1,
            ...(primary()
              ? glassSurface("primary")
              : warn()
                ? {
                    ...glassSurface("control"),
                    backgroundColor: paletteToken("warn_bg"),
                    borderColor: paletteToken("warn_border"),
                  }
                : active()
                  ? {
                      borderColor: paletteToken("accent_soft_edge"),
                      backgroundColor: paletteToken("accent_soft"),
                    }
                  : glassSurface("control")),
          }}
          hoverStyle={
            inert()
              ? undefined
              : primary()
                ? glassHover("primary")
                : warn()
                  ? { backgroundColor: paletteToken("warn_hover") }
                  : active()
                    ? { backgroundColor: paletteToken("accent_soft") }
                    : glassHover("control")
          }
          activeStyle={
            inert()
              ? undefined
              : primary()
                ? { ...glassHover("primary"), ...glassPressStyle(1.03) }
                : warn()
                  ? { backgroundColor: paletteToken("warn_hover"), ...glassPressStyle(1.03) }
                  : active()
                    ? { backgroundColor: paletteToken("accent_soft"), ...pressScaleStyle(0.94) }
                    : {
                        ...glassHover("control"),
                        ...glassPressStyle(1.03),
                      }
          }
        >
          {typeof props.glyph === "function" ? (
            props.glyph(ink())
          ) : (
            <IconSpin name={props.glyph} size={BAR_ICON} color={ink()} spin={Boolean(props.loading)} />
          )}
        </View>
      </View>
    </View>
  );
}
