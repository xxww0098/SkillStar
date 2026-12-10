import { Clipboard, Scroll, Text, View, effect, signal, type JSX } from "nsh";
import { AgentIcon } from "../../chrome/agentRail";
import { Icon } from "../../chrome/icons";
import { glassDividerColor, glassHover, glassSurface } from "../../chrome/liquidGlass";
import { PAGE_PAD } from "../../layout";
import { paletteToken } from "../../services/themeMode";
import { toast } from "../../shell/events";
import { ms } from "./mcpStrings";
import type { McpState } from "./state";
import type { ProjectSnippet } from "./types";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
/**
 * Single-column Project Config Snippets view:
 * Horizontal agent capsule strip (installed agents first) above one full-width
 * config preview card with path, format badge, and copy action.
 */
export function ProjectSnippetsView(props: { state: McpState }): JSX.Element {
  const copiedAgent = signal<string | null>(null);
  let copyResetTimer: ReturnType<typeof setTimeout> | null = null;
  const clearCopyTimer = () => {
    if (copyResetTimer !== null) {
      clearTimeout(copyResetTimer);
      copyResetTimer = null;
    }
  };
  effect(() => {
    void props.state.selectedProjectAgent();
    copiedAgent.set(null);
    clearCopyTimer();
    return clearCopyTimer;
  });

  const activeSnippet = (): ProjectSnippet | undefined => {
    const list = props.state.sortedProjectSnippets();
    return list.find((s) => s.agentId === props.state.selectedProjectAgent()) ?? list[0];
  };

  const activeCount = () => props.state.servers().filter((s) => !s.paused).length;

  return (
    <View
      testID="mcp-project-view"
      style={{
        display: "flex",
        flexDirection: "column",
        alignItems: "stretch",
        flex: 1,
        minHeight: 0,
        width: "100%",
        overflow: "hidden",
      }}
    >
      <If
        when={props.state.sortedProjectSnippets().length > 0}
        else={<ProjectEmptyState state={props.state} />}
      >
        <>
          <View
            style={{
              display: "flex",
              flexDirection: "column",
              gap: 10,
              paddingHorizontal: PAGE_PAD,
              paddingTop: 14,
              paddingBottom: 10,
              flexShrink: 0,
            }}
          >
            <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 8 }}>
              <Text style={{ fontSize: 13, fontWeight: "600", color: paletteToken("fg") }}>
                {ms().projectTitle}
              </Text>
              <View
                style={{
                  height: 20,
                  paddingHorizontal: 8,
                  borderRadius: 999,
                  borderWidth: 1,
                  borderColor: paletteToken("border_soft"),
                  backgroundColor: paletteToken("well"),
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                }}
              >
                <Text
                  style={{
                    fontSize: 10,
                    fontWeight: "500",
                    fontVariant: ["tabular-nums"],
                    color: paletteToken("fg_muted"),
                  }}
                >
                  {ms().projectCountBadge.replace("{n}", String(activeCount()))}
                </Text>
              </View>
            </View>

            <Scroll
              horizontal
              scrollbar={false}
              bounces={false}
              style={{ width: "100%", flexShrink: 0 }}
              contentStyle={{
                display: "flex",
                flexDirection: "row",
                alignItems: "center",
                gap: 8,
              }}
            >
              <Each of={props.state.sortedProjectSnippets()} key={(s: ProjectSnippet) => s.agentId}>
                {(snip: () => ProjectSnippet) => (
                  <ProjectAgentPill
                    snippet={snip}
                    installed={() =>
                      props.state.agentById().get(snip().agentId)?.installed === true
                    }
                    selected={() => activeSnippet()?.agentId === snip().agentId}
                    onSelect={() => props.state.selectProjectAgent(snip().agentId)}
                  />
                )}
              </Each>
            </Scroll>
          </View>

          <ProjectCodePane
            snippet={activeSnippet}
            copied={() => {
              const cur = activeSnippet();
              return cur !== undefined && copiedAgent() === cur.agentId;
            }}
            onCopy={() => {
              const snip = activeSnippet();
              if (!snip) return;
              clearCopyTimer();
              copiedAgent.set(snip.agentId);
              copyResetTimer = setTimeout(() => {
                copyResetTimer = null;
                if (copiedAgent() === snip.agentId) copiedAgent.set(null);
              }, 1600);
              void Clipboard.writeText(snip.content).then(() =>
                toast(ms().projectCopied, "success"),
              );
            }}
          />
        </>
      </If>
    </View>
  );
}

function ProjectAgentPill(props: {
  snippet: () => ProjectSnippet;
  installed: () => boolean;
  selected: () => boolean;
  onSelect: () => void;
}): JSX.Element {
  return (
    <View
      testID={`mcp-project-agent-${props.snippet().agentId}`}
      role="tab"
      accessibilityState={{ selected: props.selected() }}
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 7,
        height: 34,
        paddingHorizontal: 11,
        borderRadius: 10,
        borderCurve: "continuous",
        borderWidth: 1,
        ...(props.selected()
          ? {
              borderColor: paletteToken("accent_soft_edge"),
              backgroundColor: paletteToken("accent_soft"),
            }
          : glassSurface("card")),
        cursor: "pointer",
        flexShrink: 0,
      }}
      hoverStyle={
        props.selected()
          ? undefined
          : glassHover("card")
      }
      onPress={props.onSelect}
    >
      <AgentIcon id={props.snippet().agentId} size={16} />
      <Text
        style={{
          fontSize: 11,
          fontWeight: props.selected() ? "600" : "500",
          color: props.selected() ? paletteToken("accent_fg") : paletteToken("fg"),
          numberOfLines: 1,
        }}
      >
        {props.snippet().agentName}
      </Text>
      <If when={props.installed()}>
        <View
          style={{
            width: 6,
            height: 6,
            borderRadius: 3,
            backgroundColor: paletteToken("ok"),
            flexShrink: 0,
          }}
        />
      </If>
    </View>
  );
}

function ProjectCodePane(props: {
  snippet: () => ProjectSnippet | undefined;
  copied: () => boolean;
  onCopy: () => void;
}): JSX.Element {
  return (
    <View
      style={{
        flex: 1,
        minWidth: 0,
        minHeight: 0,
        display: "flex",
        flexDirection: "column",
        marginHorizontal: PAGE_PAD,
        marginBottom: 16,
        borderRadius: 14,
        borderWidth: 1,
        ...glassSurface("card"),
        overflow: "hidden",
      }}
    >
      <View
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 10,
          paddingHorizontal: 14,
          paddingVertical: 10,
          borderBottomWidth: 1,
          borderBottomColor: glassDividerColor(),
          flexShrink: 0,
        }}
      >
        <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 8, flex: 1, minWidth: 0 }}>
          <Icon name="fileText" size={14} color={paletteToken("accent")} />
          <Text
            style={{
              fontSize: 12,
              fontWeight: "600",
              fontFamily: "monospace",
              color: paletteToken("fg"),
              numberOfLines: 1,
              textOverflow: "ellipsis",
              flexShrink: 1,
              minWidth: 0,
            }}
          >
            {props.snippet()?.relPath ?? ""}
          </Text>
          <If when={(props.snippet()?.format ?? "").length > 0}>
            <View
              style={{
                paddingHorizontal: 7,
                paddingVertical: 2,
                borderRadius: 6,
                borderWidth: 1,
                borderColor: paletteToken("border_soft"),
                backgroundColor: paletteToken("well"),
                flexShrink: 0,
              }}
            >
              <Text
                style={{
                  fontSize: 10,
                  fontWeight: "600",
                  fontFamily: "monospace",
                  color: paletteToken("fg_muted"),
                }}
              >
                {(props.snippet()?.format ?? "").toUpperCase()}
              </Text>
            </View>
          </If>
        </View>

        <View
          testID="mcp-project-copy"
          role="button"
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 5,
            height: 28,
            paddingHorizontal: 11,
            borderRadius: 8,
            borderWidth: 1,
            ...(props.copied()
              ? {
                  borderColor: paletteToken("ok_border"),
                  backgroundColor: paletteToken("ok"),
                }
              : glassSurface("primary")),
            cursor: "pointer",
            flexShrink: 0,
          }}
          hoverStyle={props.copied() ? { backgroundColor: paletteToken("ok") } : glassHover("primary")}
          onPress={props.onCopy}
        >
          <Icon
            name={props.copied() ? "check" : "copy"}
            size={12}
            color={paletteToken("on_accent")}
          />
          <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("on_accent") }}>
            {props.copied() ? ms().detailCopied : ms().projectCopyBtn}
          </Text>
        </View>
      </View>

      <Scroll
        smoothWheel
        wheelLineHeight={WHEEL_LINE_HEIGHT}
        style={{
          flex: 1,
          minHeight: 0,
          backgroundColor: paletteToken("well"),
        }}
        contentStyle={{ padding: 14 }}
      >
        <Text
          style={{
            fontSize: 11,
            lineHeight: 19,
            fontFamily: "monospace",
            color: paletteToken("fg"),
          }}
        >
          {props.snippet()?.content ?? ""}
        </Text>
      </Scroll>

      <View
        style={{
          paddingHorizontal: 14,
          paddingVertical: 8,
          borderTopWidth: 1,
          borderTopColor: glassDividerColor(),
          backgroundColor: "transparent",
          flexShrink: 0,
        }}
      >
        <Text style={{ fontSize: 10, color: paletteToken("fg_muted") }}>
          {ms().projectSubtitle}
        </Text>
      </View>
    </View>
  );
}

function ProjectEmptyState(props: { state: McpState }): JSX.Element {
  return (
    <View
      style={{
        display: "flex",
        flex: 1,
        width: "100%",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 10,
        paddingHorizontal: PAGE_PAD,
      }}
    >
      <View
        style={{
          width: 56,
          height: 56,
          borderRadius: 999,
          backgroundColor: paletteToken("well"),
          borderWidth: 1,
          borderColor: paletteToken("border"),
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <Icon name="fileText" size={22} color={paletteToken("fg_muted")} />
      </View>
      <Text style={{ fontSize: 13, fontWeight: "600", color: paletteToken("fg") }}>
        {ms().projectTitle}
      </Text>
      <Text
        style={{
          fontSize: 11,
          color: paletteToken("fg_muted"),
          textAlign: "center",
          maxWidth: 380,
        }}
      >
        {ms().projectEmpty}
      </Text>
      <View
        testID="mcp-project-go-servers"
        role="button"
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          gap: 6,
          height: 32,
          paddingHorizontal: 14,
          borderRadius: 8,
          borderWidth: 1,
          ...glassSurface("primary"),
          cursor: "pointer",
          marginTop: 4,
        }}
        hoverStyle={glassHover("primary")}
        onPress={() => props.state.tab.set("managed")}
      >
        <Icon name="server" size={13} color={paletteToken("on_accent")} />
        <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("on_accent") }}>
          {ms().projectGoServersBtn}
        </Text>
      </View>
    </View>
  );
}
