import { Scroll, Text, View, signal, type JSX, type TextStyle } from "nsh";
import { Input } from "nsh/base";
import { AgentIcon } from "../../chrome/agentRail";
import { Alert } from "../../chrome/alerts";
import { Icon } from "../../chrome/icons";
import { glassHover, glassSurface } from "../../chrome/liquidGlass";
import { paletteToken } from "../../services/themeMode";
import { t } from "../../services/translation";
import { ms } from "./mcpStrings";
import type { McpState } from "./state";
import type { McpAgentTarget, StoreInputSpec } from "./types";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
const MODAL_SCROLL_MAX_H = 440;

export function ModalHeader(props: {
  title: () => string;
  closeTestID?: string;
  onClose: () => void;
}): JSX.Element {
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 12,
        paddingHorizontal: 18,
        paddingTop: 16,
        paddingBottom: 12,
        borderBottomWidth: 1,
        borderBottomColor: paletteToken("border_soft"),
        flexShrink: 0,
      }}
    >
      <Text
        style={{
          fontSize: 14,
          fontWeight: "600",
          color: paletteToken("fg"),
          flex: 1,
          minWidth: 0,
          numberOfLines: 1,
          textOverflow: "ellipsis",
        }}
      >
        {props.title()}
      </Text>
      <View
        testID={props.closeTestID}
        role="button"
        accessibilityLabel={t("common.close")}
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          width: 26,
          height: 26,
          borderRadius: 7,
          cursor: "pointer",
          flexShrink: 0,
        }}
        hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
        onPress={props.onClose}
      >
        <Icon name="x" size={15} color={paletteToken("fg_muted")} />
      </View>
    </View>
  );
}

export function ModalFooter(props: {
  submitTestID: string;
  submitLabel: () => string;
  onCancel: () => void;
  onSubmit: () => void;
}): JSX.Element {
  return (
    <View
      style={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "flex-end",
        gap: 8,
        paddingHorizontal: 18,
        paddingVertical: 12,
        borderTopWidth: 1,
        borderTopColor: paletteToken("border_soft"),
        backgroundColor: paletteToken("well"),
        flexShrink: 0,
      }}
    >
      <View
        role="button"
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          height: 32,
          paddingHorizontal: 14,
          borderRadius: 8,
          borderWidth: 1,
          borderColor: paletteToken("border"),
          backgroundColor: paletteToken("card"),
          cursor: "pointer",
        }}
        hoverStyle={{ backgroundColor: paletteToken("panel_hover"), borderColor: paletteToken("edge") }}
        onPress={props.onCancel}
      >
        <Text style={{ fontSize: 11, fontWeight: "500", color: paletteToken("fg") }}>
          {t("common.cancel")}
        </Text>
      </View>
      <View
        testID={props.submitTestID}
        role="button"
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          height: 32,
          paddingHorizontal: 14,
          borderRadius: 8,
          borderWidth: 1,
          ...glassSurface("primary"),
          cursor: "pointer",
        }}
        hoverStyle={glassHover("primary")}
        onPress={props.onSubmit}
      >
        <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("on_accent") }}>
          {props.submitLabel()}
        </Text>
      </View>
    </View>
  );
}

export function FieldLabel(props: { text: () => string }): JSX.Element {
  return (
    <Text style={{ fontSize: 10, fontWeight: "600", color: paletteToken("fg_muted") }}>
      {props.text()}
    </Text>
  );
}

function HeaderLink(props: {
  testID?: string;
  label: () => string;
  onPress: () => void;
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      role="button"
      style={{
        height: 22,
        paddingHorizontal: 8,
        borderRadius: 6,
        cursor: "pointer",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
      }}
      hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
      onPress={props.onPress}
    >
      <Text style={{ fontSize: 10, fontWeight: "500", color: paletteToken("fg_muted") }}>
        {props.label()}
      </Text>
    </View>
  );
}

export function fieldStyle(mono = false, multi = false): TextStyle {
  return {
    paddingHorizontal: 10,
    paddingVertical: 8,
    minHeight: multi ? 64 : undefined,
    fontSize: 11,
    fontFamily: mono ? "monospace" : undefined,
    borderRadius: 8,
    borderWidth: 1,
    borderColor: paletteToken("border"),
    backgroundColor: paletteToken("bg"),
    color: paletteToken("fg"),
  };
}

export function StoreInstallModalBody(props: { state: McpState }): JSX.Element {
  const showAllAgents = signal(false);
  const modalVal = () => {
    const m = props.state.modal();
    return m?.kind === "storeInstall" ? m : null;
  };
  const agentList = () =>
    showAllAgents() ? props.state.agents() : props.state.visibleAgents();
  // 只改当前列出的智能体。收起「仅已装」时，列表外已经勾上的目标保留。
  const setListedAgents = (select: boolean) => {
    const current = modalVal();
    if (!current) return;
    const listed = new Set(agentList().map((agent) => agent.id));
    const next = select
      ? [...new Set([...current.agents, ...listed])]
      : current.agents.filter((id) => !listed.has(id));
    props.state.modal.set({ ...current, error: null, agents: next });
  };

  return (
    <View style={{ display: "flex", flexDirection: "column" }}>
      <ModalHeader
        title={() => `${ms().storeInstallModalTitle}: ${modalVal()?.item.title ?? ""}`}
        closeTestID="mcp-store-install-close"
        onClose={() => props.state.modal.set(null)}
      />

      <Scroll
        smoothWheel
        wheelLineHeight={WHEEL_LINE_HEIGHT}
        style={{ maxHeight: MODAL_SCROLL_MAX_H }}
        contentStyle={{ display: "flex", flexDirection: "column", padding: 18, gap: 12 }}
      >
        <If when={Boolean(modalVal()?.item.description)}>
          <View
            style={{
              padding: 10,
              borderRadius: 10,
              borderWidth: 1,
              borderColor: paletteToken("border_soft"),
              backgroundColor: paletteToken("well"),
            }}
          >
            <Text style={{ fontSize: 11, lineHeight: 18, color: paletteToken("fg_muted") }}>
              {modalVal()?.item.description ?? ""}
            </Text>
          </View>
        </If>

        <View style={{ display: "flex", flexDirection: "column", gap: 5 }}>
          <FieldLabel text={() => ms().storeNameLabel} />
          <Input
            testID="mcp-store-install-name"
            value={modalVal()?.customName ?? ""}
            onChange={(e: { value: string }) => {
              const m = modalVal();
              if (m) props.state.modal.set({ ...m, customName: e.value });
            }}
            style={fieldStyle(true)}
          />
        </View>

        <Each of={modalVal()?.item.inputs ?? []} key={(inp: StoreInputSpec) => inp.key}>
          {(inp: () => StoreInputSpec) => (
            <View style={{ display: "flex", flexDirection: "column", gap: 5 }}>
              <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 6 }}>
                <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("fg") }}>
                  {inp().label}
                </Text>
                <If when={inp().required}>
                  <View
                    style={{
                      paddingHorizontal: 6,
                      paddingVertical: 1,
                      borderRadius: 5,
                      backgroundColor: paletteToken("accent_soft"),
                    }}
                  >
                    <Text style={{ fontSize: 10, fontWeight: "600", color: paletteToken("accent_fg") }}>
                      {ms().storeInstallRequiredTag}
                    </Text>
                  </View>
                </If>
              </View>
              <If when={inp().description.length > 0}>
                <Text style={{ fontSize: 10, color: paletteToken("fg_muted") }}>
                  {inp().description}
                </Text>
              </If>
              <Input
                testID={`mcp-store-input-${inp().key}`}
                masked={inp().secret}
                value={modalVal()?.values[inp().key] ?? ""}
                placeholder={inp().placeholder}
                onChange={(e: { value: string }) => {
                  const m = modalVal();
                  if (m) {
                    props.state.modal.set({
                      ...m,
                      error: null,
                      values: { ...m.values, [inp().key]: e.value },
                    });
                  }
                }}
                style={fieldStyle()}
              />
            </View>
          )}
        </Each>

        <View style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 8 }}>
            <FieldLabel text={() => ms().storeAgentsLabel} />
            <View style={{ flex: 1, minWidth: 0 }} />
            <HeaderLink
              testID="mcp-store-agents-select-all"
              label={() => t("common.selectAll")}
              onPress={() => setListedAgents(true)}
            />
            <HeaderLink
              testID="mcp-store-agents-deselect-all"
              label={() => t("common.deselectAll")}
              onPress={() => setListedAgents(false)}
            />
            <HeaderLink
              testID="mcp-store-agent-scope"
              label={() =>
                showAllAgents()
                  ? ms().agentScopeInstalled
                  : ms().agentScopeAll.replace("{n}", String(props.state.agents().length))
              }
              onPress={() => showAllAgents.set(!showAllAgents())}
            />
          </View>
          <View style={{ display: "flex", flexDirection: "row", flexWrap: "wrap", gap: 6 }}>
            <Each of={agentList()} key={(a: McpAgentTarget) => a.id}>
              {(agent: () => McpAgentTarget) => (
                <View
                  testID={`mcp-store-agent-${agent().id}`}
                  role="button"
                  style={{
                    display: "flex",
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 6,
                    paddingHorizontal: 9,
                    paddingVertical: 6,
                    borderRadius: 8,
                    borderWidth: 1,
                    borderColor: modalVal()?.agents.includes(agent().id)
                      ? paletteToken("accent_soft_edge")
                      : paletteToken("border"),
                    backgroundColor: modalVal()?.agents.includes(agent().id)
                      ? paletteToken("accent_soft")
                      : paletteToken("bg"),
                    cursor: "pointer",
                  }}
                  hoverStyle={
                    modalVal()?.agents.includes(agent().id)
                      ? undefined
                      : { backgroundColor: paletteToken("panel_hover"), borderColor: paletteToken("edge") }
                  }
                  onPress={() => {
                    const m = modalVal();
                    if (!m) return;
                    const has = m.agents.includes(agent().id);
                    const next = has
                      ? m.agents.filter((a) => a !== agent().id)
                      : [...m.agents, agent().id];
                    props.state.modal.set({ ...m, error: null, agents: next });
                  }}
                >
                  <AgentIcon id={agent().id} size={14} />
                  <Text
                    style={{
                      fontSize: 10,
                      fontWeight: modalVal()?.agents.includes(agent().id) ? "600" : "500",
                      color: modalVal()?.agents.includes(agent().id)
                        ? paletteToken("accent_fg")
                        : paletteToken("fg"),
                    }}
                  >
                    {agent().name}
                  </Text>
                </View>
              )}
            </Each>
          </View>
        </View>
      </Scroll>

      <If when={Boolean(modalVal()?.error)}>
        <View testID="mcp-store-install-error" style={{ paddingHorizontal: 18, paddingBottom: 10 }}>
          <Alert tone="error" message={modalVal()?.error ?? ""} />
        </View>
      </If>

      <ModalFooter
        submitTestID="mcp-store-install-confirm"
        submitLabel={() => ms().storeInstall}
        onCancel={() => props.state.modal.set(null)}
        onSubmit={() => {
          const m = modalVal();
          if (m) {
            void props.state.installStoreItem(m.item, m.customName, m.values, m.agents);
          }
        }}
      />
    </View>
  );
}
