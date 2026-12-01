import { Text, View, computed, type JSX } from "nsh";
import { Menu, MenuItem, MenuSeparator } from "nsh/base";
import { paletteToken } from "../../services/themeMode";
import { Icon } from "../../chrome/icons";
import { IconSpin } from "../../chrome/feedback";
import { pressScaleStyle } from "../../chrome/motion";
import { Tip } from "../../chrome/tooltip";
import { skillCardFrameStyle, skillCardHoverStyle } from "../../chrome/cardShell";
import { openConfirm } from "../../chrome/dialog";
import { SKILL_CARD_W } from "../../layout";
import { dt, dtf } from "./deckStrings";
import {
  deckAgentLinkState,
  type DeckRecord,
} from "./deckQuery";
import { AgentFooterBar, AgentRail, type AgentRailProfile, type AgentRailSlot } from "../../chrome/agentRail";
import { deckGlyph } from "./detailDrawerActions";

// One card per skill group — group_card.rs parity. The deck card shares the
// skill card's skeleton (card_shell's Deck face: rounded-xl, no shadow,
// fixed height), and like the skill card it is a SUMMARY: member skill
// names stay collapsed to one short chips row (4 + "+N more"); the whole
// member list lives in the detail column the card opens on click.
//
// Hover/selected follow the shared market-blue contract (card_face_paint,
// skill_card/shell.rs): hover swaps to the accent border + card_hover fill;
// selected (the drawer is open on this deck) pins the accent border over
// card_active, and hovering then only deepens to card_active_hover. Both
// are zero-frame state styles — no transitions on colors.
//
// nsh reactivity: the component runs once; derived values (glyph, chips,
// missing count, rail slots) ride helper functions called from JSX
// attribute positions, so they recompute when the props they read change.

export interface DeckCardHandle {
  /** The deck-page commands the card triggers (owned by index.tsx). */
  onOpen: (deck: DeckRecord) => void;
  onShare: (deck: DeckRecord) => void;
  onDuplicate: (deck: DeckRecord) => void;
  onDelete: (deck: DeckRecord) => void;
  onToggleAgent: (deck: DeckRecord, agentId: string) => void;
}

export interface DeckCardProps {
  deck: DeckRecord;
  selected: boolean;
  viewList: boolean;
  cardWidth?: number;
  /** This card's copy or delete is in flight. */
  rowBusy: boolean;
  /** In-flight agent toggles, keyed `${deckId}:${agentId}`. */
  linkPending: Readonly<Record<string, true>>;
  installedSkills: ReadonlySet<string>;
  agents: AgentRailProfile[];
  handle: DeckCardHandle;
}

function missingCount(deck: DeckRecord, installed: ReadonlySet<string>): number {
  return deck.skills.reduce(
    (missing, skill) => (installed.has(skill) ? missing : missing + 1),
    0
  );
}

function railSlots(
  deck: DeckRecord,
  agents: AgentRailProfile[],
  pending: Readonly<Record<string, true>>
): AgentRailSlot[] {
  return agents.map((profile) => {
    const state = deckAgentLinkState(deck, profile);
    const labelKey =
      state === "linked"
        ? "skillCards.unlinkAllFrom"
        : state === "mixed"
          ? "skillCards.linkRemainingTo"
          : "skillCards.linkAllTo";
    return {
      profile,
      state,
      pending: pending[`${deck.id}:${profile.id}`] === true,
      label: dtf(labelKey, {
        agent: profile.displayName,
      }),
    };
  });
}

export function DeckCard(props: DeckCardProps): JSX.Element {
  const missing = computed(() => missingCount(props.deck, props.installedSkills));
  const chips = computed(() => props.deck.skills.slice(0, 4));
  const slots = computed(() => railSlots(props.deck, props.agents, props.linkPending));
  const trimmedDesc = computed(() => props.deck.description.trim());
  return (
    <View
      testID={`deck-card-${props.deck.id}`}
      style={{
        ...skillCardFrameStyle(props.selected),
        width: props.viewList ? "100%" : (props.cardWidth ?? SKILL_CARD_W),
        flexShrink: 0,
        alignSelf: "flex-start",
      }}
      hoverStyle={skillCardHoverStyle(props.selected)}
      onPress={() => props.handle.onOpen(props.deck)}
    >
      {/* Header: glyph, name/description, then the deck's one number riding
          with the header actions — beside share, in the slot the skill card
          gives stars (group_card.rs:97-162). */}
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 10,
          paddingHorizontal: 14,
          paddingTop: 12,
          flexShrink: 0,
        }}
      >
        <View
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            width: 32,
            height: 32,
            flexShrink: 0,
            borderRadius: 9,
            backgroundColor: props.selected ? paletteToken("accent_soft") : paletteToken("well"),
            borderWidth: 1,
            borderColor: props.selected ? paletteToken("accent") : paletteToken("border"),
          }}
        >
          <Text style={{ fontSize: 16, lineHeight: 20, color: paletteToken("fg") }}>
            {deckGlyph(props.deck)}
          </Text>
        </View>
        <View style={{ display: "flex", flexDirection: "column", gap: 2, flex: 1, minWidth: 0 }}>
          <Text
            style={{
              fontSize: 14,
              lineHeight: 18,
              fontWeight: "600",
              color: paletteToken("fg"),
              numberOfLines: 1,
            }}
          >
            {props.deck.name}
          </Text>
          <If
            when={trimmedDesc().length > 0}
            else={
              <Text
                style={{
                  fontSize: 11,
                  lineHeight: 15,
                  fontStyle: "italic",
                  color: paletteToken("fg_muted"),
                  opacity: 0.6,
                  numberOfLines: 1,
                }}
              >
                {dt("skillCards.noDescription")}
              </Text>
            }
          >
            <Text
              style={{
                fontSize: 11,
                lineHeight: 15,
                color: paletteToken("fg_muted"),
                numberOfLines: 1,
              }}
            >
              {trimmedDesc()}
            </Text>
          </If>
        </View>
        <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 4, flexShrink: 0 }}>
          <DeckCountBadge count={props.deck.skills.length} />
          <ShareButton deckId={props.deck.id} onPress={() => props.handle.onShare(props.deck)} />
          <DeckActionsMenu
            deck={props.deck}
            rowBusy={props.rowBusy}
            onDuplicate={() => props.handle.onDuplicate(props.deck)}
            onDelete={() => props.handle.onDelete(props.deck)}
          />
        </View>
      </View>

      {/* Body: the missing-skills warning, then the collapsed chips row.
          The card is a summary, so the chips never expand in place
          (group_card.rs:182-229). */}
      <View
        style={{
          flex: 1,
          minHeight: 0,
          overflow: "hidden",
          display: "flex",
          flexDirection: "column",
          justifyContent: "flex-start",
          gap: 4,
          paddingHorizontal: 14,
          paddingTop: 6,
          paddingBottom: 4,
        }}
      >
        <If when={missing() > 0}>
            <View
              style={{
                display: "flex",
                flexDirection: "row",
                alignItems: "center",
                gap: 4,
                paddingHorizontal: 4,
              }}
            >
              <Icon name="alertTriangle" size={12} color={paletteToken("warn")} />
              <Text style={{ fontSize: 12, lineHeight: 16, color: paletteToken("warn") }}>
                {dtf("skillCards.missingCount", {
                  count: missing(),
                })}
              </Text>
            </View>
          </If>
          <View
            testID={`deck-chips-${props.deck.id}`}
            style={{
              display: "flex",
              flexDirection: "row",
              flexWrap: "wrap",
              gap: 4,
              paddingVertical: 2,
            }}
          >
            <Each of={chips()} key="index">
              {(skill: () => string) => {
                const isInstalled = computed(() => props.installedSkills.has(skill()));
                return (
                  <View
                    style={{
                      paddingHorizontal: 8,
                      paddingVertical: 2,
                      borderRadius: 6,
                      borderWidth: 1,
                      borderColor: isInstalled()
                        ? paletteToken("border")
                        : paletteToken("warn_border"),
                      backgroundColor: isInstalled()
                        ? paletteToken("card_hover")
                        : paletteToken("warn_bg"),
                    }}
                  >
                    <Text
                      style={{
                        fontSize: 12,
                        color: isInstalled() ? paletteToken("fg") : paletteToken("warn"),
                      }}
                    >
                      {skill()}
                    </Text>
                  </View>
                );
              }}
            </Each>
            <If when={props.deck.skills.length > 4}>
              <Text
                style={{
                  fontSize: 12,
                  paddingHorizontal: 4,
                  paddingVertical: 2,
                  color: paletteToken("fg_muted"),
                }}
              >
                {dtf("common.moreCount", { count: props.deck.skills.length - 4 })}
              </Text>
            </If>
          </View>
      </View>

      {/* Footer: the same carousel the skill card rides — one slot per
          targetable agent, linked slots highlighted, a click toggles the
          deck's link (批量链接语义). The in-flight slot swallows a second
          press; the card itself does not dim.

          No save-status row on the card face (saving / saved / failed): the
          slot's optimistic flip is already the result, a failure rides the
          pinned notice band (owned by index.tsx), and pressing the same slot
          again is the retry. Same contract as the my-skills SkillCard. */}
      <AgentFooterBar>
        <AgentRail
          scopeKey={props.deck.id}
          slots={slots()}
          pending={false}
          onSlotClick={(slot) => props.handle.onToggleAgent(props.deck, slot.profile.id)}
        />
      </AgentFooterBar>
    </View>
  );
}

/** Ghost icon command (Button ghost small parity): 28px, quiet, tooltip. */
function GhostIconButton(props: {
  testID: string;
  glyph: "share" | "ellipsis" | "loader";
  label: string;
  disabled?: boolean;
  spin?: boolean;
  resetKey?: string;
  onPress: () => void;
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      role="button"
      accessibilityLabel={props.label}
      accessibilityState={{ disabled: props.disabled === true, busy: props.spin === true }}
      tooltip={<Tip text={props.label} />}
      disabled={props.disabled}
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        width: 28,
        height: 28,
        borderRadius: 6,
        cursor: props.disabled ? "default" : "pointer",
        opacity: 1,
      }}
      hoverStyle={props.disabled ? undefined : { backgroundColor: paletteToken("panel_hover") }}
      activeStyle={
        props.disabled
          ? undefined
          : { backgroundColor: paletteToken("panel_hover"), ...pressScaleStyle(0.94) }
      }
      focusVisibleStyle={{
        outlineWidth: 2,
        outlineColor: paletteToken("accent"),
        outlineOffset: 1,
      }}
      onPress={props.disabled ? undefined : props.onPress}
    >
      <If
        when={props.spin === true}
        else={<Icon name={props.glyph} size={14} color={paletteToken("fg_muted")} />}
      >
        <IconSpin
          name={props.glyph}
          size={14}
          color={paletteToken("fg_muted")}
          spin={true}
          resetKey={props.resetKey}
        />
      </If>
    </View>
  );
}

function ShareButton(props: { deckId: string; onPress: () => void }): JSX.Element {
  return (
    <GhostIconButton
      testID={`deck-share-${props.deckId}`}
      glyph="share"
      label={dt("skillCards.shareDeck")}
      onPress={props.onPress}
    />
  );
}

/** 「复制卡组 / 删除卡组…」 — deck_actions_menu parity: the trigger anchors
 * a top-right menu; delete opens the shared name-confirm dialog (destructive)
 * with the Hub-skills-stay note before the job runs. */
function DeckActionsMenu(props: {
  deck: DeckRecord;
  rowBusy: boolean;
  onDuplicate: () => void;
  onDelete: () => void;
}): JSX.Element {
  return (
    <Menu
      placement="top"
      align="end"
      offset={4}
      popupStyle={{
        minWidth: 180,
        paddingVertical: 4,
        borderRadius: 8,
        borderWidth: 1,
        borderColor: paletteToken("border"),
        backgroundColor: paletteToken("card"),
        boxShadow: "0px 8px 16px -6px rgba(0,0,0,0.25)",
      }}
      trigger={
        <GhostIconButton
          testID={`deck-more-${props.deck.id}`}
          glyph={props.rowBusy ? "loader" : "ellipsis"}
          spin={props.rowBusy}
          resetKey={props.deck.id}
          label={dt("common.moreActions")}
          disabled={props.rowBusy}
          onPress={() => {}}
        />
      }
    >
      <MenuItem onSelect={props.onDuplicate}>
        <MenuRow glyph="copy" label={dt("skillCards.duplicateDeck")} tone="fg" />
      </MenuItem>
      <MenuSeparator
        style={{ height: 1, marginVertical: 4, backgroundColor: paletteToken("border") }}
      />
      <MenuItem
        onSelect={() => {
          // The destructive command confirms the deck by name and says the
          // Hub skills survive (group_card.rs:345-368).
          openConfirm({
            title: dtf("skillCards.deleteDeckTitle", { name: props.deck.name }),
            body: dt("skillCards.deleteDeckHint"),
            okText: dt("common.delete"),
            danger: true,
            onOk: props.onDelete,
          });
        }}
      >
        <MenuRow glyph="trash" label={dt("skillCards.deleteDeck")} tone="danger" />
      </MenuItem>
    </Menu>
  );
}

function MenuRow(props: {
  glyph: "copy" | "trash";
  label: string;
  tone: "fg" | "danger";
}): JSX.Element {
  const color = props.tone === "danger" ? paletteToken("danger") : paletteToken("fg");
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 8,
        paddingHorizontal: 12,
        paddingVertical: 6,
      }}
    >
      <Icon name={props.glyph} size={14} color={color} />
      <Text style={{ fontSize: 12, color }}>{props.label}</Text>
    </View>
  );
}

function DeckCountBadge(props: { count: number }): JSX.Element {
  return (
    <View
      testID="deck-count-badge"
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 3,
        paddingHorizontal: 6,
        paddingVertical: 2,
        borderRadius: 999,
        backgroundColor: paletteToken("info_bg"),
        borderWidth: 1,
        borderColor: paletteToken("info_border"),
      }}
    >
      <Icon name="layers" size={11} color={paletteToken("info")} />
      <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("info") }}>
        {String(props.count)}
      </Text>
    </View>
  );
}
