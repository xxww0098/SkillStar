import { Overlay, Scroll, Text, View, cleanup, effect, signal, type JSX } from "nsh";
import { Input } from "nsh/base";
import { Alert } from "../../chrome/alerts";
import { promptVeil } from "../../chrome/dialog";
import { RotatingChevron } from "../../chrome/feedback";
import { Icon } from "../../chrome/icons";
import { glassSurface } from "../../chrome/liquidGlass";
import { createModalMotion, createVeilMotion } from "../../chrome/motion";
import { SlideSwitch } from "../../chrome/slideSwitch";
import { paletteToken } from "../../services/themeMode";
import { BackupsModalBody, ImportConflictModalBody } from "./backupsModal";
import {
  formatShellArgs,
  parseEnvLines,
  parseHeaderLines,
  parseShellArgs,
  parseTimeoutSec,
  validateServerDraft,
} from "./editorValidation";
import { ms } from "./mcpStrings";
import type { McpState } from "./state";
import {
  FieldLabel,
  ModalFooter,
  ModalHeader,
  StoreInstallModalBody,
  fieldStyle,
} from "./storeInstallModal";
import type { McpServerRecord, McpTransport } from "./types";
import { WHEEL_LINE_HEIGHT } from "../../chrome/wheel";
const MODAL_SCROLL_MAX_H = 440;

export function McpModalHost(props: { state: McpState }): JSX.Element {
  return (
    <If when={props.state.modal() !== null}>
      {() => <McpModalDialog state={props.state} />}
    </If>
  );
}

function McpModalDialog(props: { state: McpState }): JSX.Element {
  const veilMotion = createVeilMotion();
  const cardMotion = createModalMotion();
  cleanup(() => {
    veilMotion.stop();
    cardMotion.stop();
  });
  return (
    <Overlay
      style={{
        position: "fixed",
        top: 0,
        left: 0,
        right: 0,
        bottom: 0,
        zIndex: 55,
      }}
      onCancel={() => props.state.modal.set(null)}
      onPress={() => props.state.modal.set(null)}
    >
      <View
        testID="mcp-modal-backdrop"
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          right: 0,
          bottom: 0,
          backgroundColor: promptVeil(),
          opacity: veilMotion.opacity,
        }}
      />
      <View
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          right: 0,
          bottom: 0,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          padding: 24,
        }}
      >
        <View
          style={{
            width: props.state.modal()?.kind === "backups" ? 640 : 560,
            maxWidth: "100%",
            maxHeight: "90%",
            borderRadius: 16,
            borderWidth: 1,
            ...glassSurface("elevated"),
            display: "flex",
            flexDirection: "column",
            overflow: "hidden",
            ...cardMotion.style,
          }}
          onPress={() => {
            // Swallow press inside card so backdrop click does not dismiss.
          }}
        >
          <If when={props.state.modal()?.kind === "editor"}>
            <EditorModalBody state={props.state} />
          </If>
          <If when={props.state.modal()?.kind === "storeInstall"}>
            <StoreInstallModalBody state={props.state} />
          </If>
          <If when={props.state.modal()?.kind === "importConflict"}>
            <ImportConflictModalBody state={props.state} />
          </If>
          <If when={props.state.modal()?.kind === "backups"}>
            <BackupsModalBody state={props.state} />
          </If>
        </View>
      </View>
    </Overlay>
  );
}

/**
 * Unified Add / Edit MCP Server dialog.
 * When adding (`originalName === null`), offers Paste Config vs Manual Setup.
 * Advanced options (loopback routing + startup timeout) collapse cleanly by default
 * for new entries and auto-expand when editing an entry that uses them.
 */
function EditorModalBody(props: { state: McpState }): JSX.Element {
  const modalVal = () => {
    const m = props.state.modal();
    return m?.kind === "editor" ? m : null;
  };
  const isNew = () => modalVal()?.originalName === null;
  const isPasteMode = () => isNew() && modalVal()?.addMode === "paste";

  const validationError = signal<string | null>(null);
  const advancedOpen = signal(false);
  const argsText = signal("");
  const envText = signal("");
  const headersText = signal("");
  const timeoutText = signal("");

  const updateDraft = (patch: Partial<McpServerRecord>) => {
    const m = modalVal();
    if (!m) return;
    validationError.set(null);
    props.state.modal.set({
      ...m,
      draft: { ...m.draft, ...patch },
    });
  };

  let lastSeed: {
    originalName: string | null;
    argsRef: string[];
    envRef: Record<string, string>;
    headersRef: Record<string, string>;
    timeoutVal: number | undefined;
  } | null = null;
  let lastSessionKey: string | null = null;

  effect(() => {
    const m = modalVal();
    if (!m) {
      lastSeed = null;
      lastSessionKey = null;
      validationError.set(null);
      return;
    }

    const sessionKey = m.originalName ?? "__new__";
    if (lastSessionKey !== sessionKey) {
      lastSessionKey = sessionKey;
      advancedOpen.set(
        m.originalName !== null &&
          (m.draft.route === true || m.draft.startupTimeoutSec !== undefined),
      );
    }

    const changed =
      lastSeed === null ||
      lastSeed.originalName !== m.originalName ||
      lastSeed.argsRef !== m.draft.args ||
      lastSeed.envRef !== m.draft.env ||
      lastSeed.headersRef !== m.draft.headers ||
      lastSeed.timeoutVal !== m.draft.startupTimeoutSec;
    if (!changed) return;

    lastSeed = {
      originalName: m.originalName,
      argsRef: m.draft.args,
      envRef: m.draft.env,
      headersRef: m.draft.headers,
      timeoutVal: m.draft.startupTimeoutSec,
    };
    argsText.set(formatShellArgs(m.draft.args));
    envText.set(
      Object.entries(m.draft.env)
        .map(([k, v]) => `${k}=${v}`)
        .join("\n"),
    );
    headersText.set(
      Object.entries(m.draft.headers)
        .map(([k, v]) => `${k}: ${v}`)
        .join("\n"),
    );
    timeoutText.set(
      m.draft.startupTimeoutSec !== undefined ? String(m.draft.startupTimeoutSec) : "",
    );
    validationError.set(null);
  });

  const submitSave = () => {
    const m = modalVal();
    if (!m) return;
    const draftErr = validateServerDraft(m.draft);
    if (draftErr) {
      validationError.set(draftErr);
      return;
    }

    const argsRes = parseShellArgs(argsText());
    if (argsRes.error) {
      validationError.set(argsRes.error);
      return;
    }
    const envRes = parseEnvLines(envText());
    if (envRes.error) {
      validationError.set(envRes.error);
      return;
    }
    const hdrRes = parseHeaderLines(headersText());
    if (hdrRes.error) {
      validationError.set(hdrRes.error);
      return;
    }
    const timeoutRes = parseTimeoutSec(timeoutText());
    if (timeoutRes.error) {
      validationError.set(timeoutRes.error);
      advancedOpen.set(true);
      return;
    }

    validationError.set(null);
    void props.state.saveEditedServer(
      {
        ...m.draft,
        name: m.draft.name.trim(),
        command: m.draft.command.trim(),
        url: m.draft.url.trim(),
        args: argsRes.args,
        env: envRes.env,
        headers: hdrRes.headers,
        startupTimeoutSec: timeoutRes.timeout,
        route: m.draft.transport === "sse" ? false : m.draft.route,
      },
      m.originalName,
    );
  };

  const advancedSummary = () => {
    const parts: string[] = [];
    const m = modalVal();
    if (m && m.draft.transport !== "sse" && m.draft.route) {
      parts.push(ms().callsRouteOn);
    }
    const tVal = timeoutText().trim();
    if (tVal.length > 0) {
      parts.push(`${tVal}s`);
    }
    return parts.join(" · ");
  };

  return (
    <View style={{ display: "flex", flexDirection: "column" }}>
      <ModalHeader
        title={() => (isNew() ? ms().modalNewTitle : ms().modalEditTitle)}
        closeTestID="mcp-editor-close"
        onClose={() => props.state.modal.set(null)}
      />

      <If when={isNew()}>
        <View
          style={{
            display: "flex",
            flexDirection: "row",
            gap: 6,
            paddingHorizontal: 18,
            paddingTop: 12,
          }}
        >
          <View
            style={{
              display: "flex",
              flexDirection: "row",
              gap: 3,
              padding: 3,
              borderRadius: 10,
              borderWidth: 1,
              borderColor: paletteToken("border"),
              backgroundColor: paletteToken("bg"),
              flex: 1,
            }}
          >
            <AddModeButton
              testID="mcp-add-mode-paste"
              icon="clipboard"
              label={ms().addModePaste}
              active={modalVal()?.addMode === "paste"}
              onPress={() => {
                const m = modalVal();
                if (m) props.state.modal.set({ ...m, addMode: "paste", pasteError: null });
              }}
            />
            <AddModeButton
              testID="mcp-add-mode-manual"
              icon="sliders"
              label={ms().addModeManual}
              active={modalVal()?.addMode === "manual"}
              onPress={() => {
                const m = modalVal();
                if (m) props.state.modal.set({ ...m, addMode: "manual", pasteError: null });
              }}
            />
          </View>
        </View>
      </If>

      <If
        when={isPasteMode()}
        else={
          <>
            <Scroll
              smoothWheel
              wheelLineHeight={WHEEL_LINE_HEIGHT}
              style={{ maxHeight: MODAL_SCROLL_MAX_H }}
              contentStyle={{ display: "flex", flexDirection: "column", padding: 18, gap: 12 }}
            >
              <If when={Boolean(modalVal()?.pasteHint)}>
                <Alert tone="info" message={modalVal()?.pasteHint ?? ""} />
              </If>

              <View
                style={{
                  display: "flex",
                  flexDirection: "row",
                  alignItems: "flex-end",
                  gap: 12,
                }}
              >
                <View style={{ display: "flex", flexDirection: "column", gap: 5, flex: 1, minWidth: 0 }}>
                  <FieldLabel text={() => ms().modalNameLabel} />
                  <Input
                    testID="mcp-editor-name"
                    value={modalVal()?.draft.name ?? ""}
                    onChange={(e: { value: string }) => updateDraft({ name: e.value })}
                    style={fieldStyle(true)}
                  />
                </View>

                <View style={{ display: "flex", flexDirection: "column", gap: 5, flexShrink: 0 }}>
                  <FieldLabel text={() => ms().modalTransportLabel} />
                  <View
                    style={{
                      display: "flex",
                      flexDirection: "row",
                      alignItems: "center",
                      gap: 3,
                      padding: 2,
                      height: 32,
                      borderRadius: 9,
                      borderWidth: 1,
                      borderColor: paletteToken("border"),
                      backgroundColor: paletteToken("bg"),
                    }}
                  >
                    {(["stdio", "http", "sse"] as McpTransport[]).map((tr) => (
                      <View
                        testID={`mcp-editor-transport-${tr}`}
                        role="button"
                        style={{
                          display: "flex",
                          alignItems: "center",
                          justifyContent: "center",
                          height: 26,
                          paddingHorizontal: 10,
                          borderRadius: 7,
                          borderWidth: 1,
                          borderColor:
                            modalVal()?.draft.transport === tr
                              ? paletteToken("accent_soft_edge")
                              : "transparent",
                          backgroundColor:
                            modalVal()?.draft.transport === tr
                              ? paletteToken("accent_soft")
                              : "transparent",
                          cursor: "pointer",
                        }}
                        hoverStyle={
                          modalVal()?.draft.transport === tr
                            ? undefined
                            : { backgroundColor: paletteToken("panel_hover") }
                        }
                        onPress={() => updateDraft({ transport: tr })}
                      >
                        <Text
                          style={{
                            fontSize: 10,
                            fontWeight: "600",
                            fontFamily: "monospace",
                            color:
                              modalVal()?.draft.transport === tr
                                ? paletteToken("accent_fg")
                                : paletteToken("fg_muted"),
                          }}
                        >
                          {tr.toUpperCase()}
                        </Text>
                      </View>
                    ))}
                  </View>
                </View>
              </View>

              <If when={modalVal()?.draft.transport === "stdio"}>
                <View style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                  <View style={{ display: "flex", flexDirection: "column", gap: 5 }}>
                    <FieldLabel text={() => ms().modalCommandLabel} />
                    <Input
                      testID="mcp-editor-command"
                      value={modalVal()?.draft.command ?? ""}
                      onChange={(e: { value: string }) => updateDraft({ command: e.value })}
                      style={fieldStyle(true)}
                    />
                  </View>
                  <View style={{ display: "flex", flexDirection: "column", gap: 5 }}>
                    <FieldLabel text={() => ms().modalArgsLabel} />
                    <Input
                      testID="mcp-editor-args"
                      multiline
                      value={argsText()}
                      onChange={(e: { value: string }) => {
                        validationError.set(null);
                        argsText.set(e.value);
                      }}
                      style={fieldStyle(true, true)}
                    />
                  </View>
                  <View style={{ display: "flex", flexDirection: "column", gap: 5 }}>
                    <FieldLabel text={() => ms().modalEnvLabel} />
                    <Input
                      testID="mcp-editor-env"
                      multiline
                      value={envText()}
                      onChange={(e: { value: string }) => {
                        validationError.set(null);
                        envText.set(e.value);
                      }}
                      style={fieldStyle(true, true)}
                    />
                  </View>
                </View>
              </If>

              <If when={modalVal()?.draft.transport !== "stdio"}>
                <View style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                  <View style={{ display: "flex", flexDirection: "column", gap: 5 }}>
                    <FieldLabel text={() => ms().modalUrlLabel} />
                    <Input
                      testID="mcp-editor-url"
                      value={modalVal()?.draft.url ?? ""}
                      onChange={(e: { value: string }) => {
                        validationError.set(null);
                        updateDraft({ url: e.value });
                      }}
                      style={fieldStyle(true)}
                    />
                  </View>
                  <View style={{ display: "flex", flexDirection: "column", gap: 5 }}>
                    <FieldLabel text={() => ms().modalHeadersLabel} />
                    <Input
                      testID="mcp-editor-headers"
                      multiline
                      value={headersText()}
                      onChange={(e: { value: string }) => {
                        validationError.set(null);
                        headersText.set(e.value);
                      }}
                      style={fieldStyle(true, true)}
                    />
                  </View>
                </View>
              </If>

              {/* Collapsible Advanced Options */}
              <View
                style={{
                  display: "flex",
                  flexDirection: "column",
                  gap: 10,
                  paddingTop: 10,
                  borderTopWidth: 1,
                  borderTopColor: paletteToken("border_soft"),
                }}
              >
                <View
                  testID="mcp-editor-advanced-toggle"
                  role="button"
                  accessibilityState={{ expanded: advancedOpen() }}
                  style={{
                    display: "flex",
                    flexDirection: "row",
                    alignItems: "center",
                    gap: 6,
                    height: 26,
                    paddingHorizontal: 6,
                    borderRadius: 7,
                    cursor: "pointer",
                  }}
                  hoverStyle={{ backgroundColor: paletteToken("panel_hover") }}
                  onPress={() => advancedOpen.set(!advancedOpen())}
                >
                  <RotatingChevron
                    open={advancedOpen()}
                    base="right"
                    size={12}
                    color={paletteToken("fg_muted")}
                  />
                  <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("fg_muted") }}>
                    {ms().modalAdvancedToggle}
                  </Text>
                  <View style={{ flex: 1, minWidth: 0 }} />
                  <If when={!advancedOpen() && advancedSummary().length > 0}>
                    <Text
                      style={{
                        fontSize: 10,
                        fontFamily: "monospace",
                        color: paletteToken("accent_fg"),
                      }}
                    >
                      {advancedSummary()}
                    </Text>
                  </If>
                </View>

                <If when={advancedOpen()}>
                  <View style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                    <RoutingField
                      state={props.state}
                      draft={() => modalVal()?.draft ?? null}
                      updateDraft={updateDraft}
                    />

                    <View style={{ display: "flex", flexDirection: "column", gap: 5 }}>
                      <FieldLabel text={() => ms().modalTimeoutLabel} />
                      <Input
                        testID="mcp-editor-timeout"
                        value={timeoutText()}
                        placeholder="30"
                        onChange={(e: { value: string }) => {
                          validationError.set(null);
                          timeoutText.set(e.value);
                        }}
                        style={fieldStyle(true)}
                      />
                    </View>
                  </View>
                </If>
              </View>
            </Scroll>

            <If when={validationError() !== null}>
              <View testID="mcp-editor-error" style={{ paddingHorizontal: 18, paddingBottom: 10 }}>
                <Alert tone="error" message={validationError() ?? ""} />
              </View>
            </If>

            <ModalFooter
              submitTestID="mcp-editor-save"
              submitLabel={() => ms().modalSaveBtn}
              onCancel={() => props.state.modal.set(null)}
              onSubmit={submitSave}
            />
          </>
        }
      >
        <View style={{ display: "flex", flexDirection: "column", padding: 18, gap: 10 }}>
          <Text style={{ fontSize: 11, lineHeight: 18, color: paletteToken("fg_muted") }}>
            {ms().modalPasteHintText}
          </Text>
          <Input
            testID="mcp-paste-input"
            multiline
            value={modalVal()?.pasteRaw ?? ""}
            placeholder={ms().modalPastePlaceholder}
            onChange={(e: { value: string }) => {
              const m = modalVal();
              if (m) props.state.modal.set({ ...m, pasteRaw: e.value, pasteError: null });
            }}
            style={{
              minHeight: 140,
              padding: 12,
              fontSize: 11,
              fontFamily: "monospace",
              borderRadius: 10,
              borderWidth: 1,
              borderColor: paletteToken("border"),
              backgroundColor: paletteToken("bg"),
              color: paletteToken("fg"),
            }}
          />
          <If when={modalVal()?.pasteError !== null}>
            <Alert tone="error" message={modalVal()?.pasteError ?? ""} />
          </If>
        </View>
        <ModalFooter
          submitTestID="mcp-paste-submit"
          submitLabel={() => ms().modalPasteParseBtn}
          onCancel={() => props.state.modal.set(null)}
          onSubmit={() => void props.state.applyPaste(modalVal()?.pasteRaw ?? "")}
        />
      </If>
    </View>
  );
}

function AddModeButton(props: {
  testID: string;
  icon: "clipboard" | "sliders";
  label: string;
  active: boolean;
  onPress: () => void;
}): JSX.Element {
  return (
    <View
      testID={props.testID}
      role="tab"
      accessibilityState={{ selected: props.active }}
      style={{
        flex: 1,
        height: 28,
        borderRadius: 7,
        borderWidth: 1,
        borderColor: props.active ? paletteToken("border") : "transparent",
        backgroundColor: props.active ? paletteToken("card") : "transparent",
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "center",
        gap: 6,
        cursor: "pointer",
      }}
      hoverStyle={props.active ? undefined : { backgroundColor: paletteToken("panel_hover") }}
      onPress={props.onPress}
    >
      <Icon
        name={props.icon}
        size={13}
        color={props.active ? paletteToken("accent_fg") : paletteToken("fg_muted")}
      />
      <Text
        style={{
          fontSize: 11,
          fontWeight: props.active ? "600" : "500",
          color: props.active ? paletteToken("fg") : paletteToken("fg_muted"),
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}

function RoutingField(props: {
  state: McpState;
  draft: () => McpServerRecord | null;
  updateDraft: (patch: Partial<McpServerRecord>) => void;
}): JSX.Element {
  const isSse = () => props.draft()?.transport === "sse";
  const on = () => !isSse() && props.draft()?.route === true;
  const hint = () => {
    if (isSse()) return ms().callsRouteSseHint;
    const port = props.state.routerStatus()?.port;
    return port === undefined
      ? ms().callsRouteHintNoPort
      : ms().callsRouteHint.replace("{port}", String(port));
  };

  return (
    <View
      style={{
        display: "flex",
        flexDirection: "column",
        gap: 6,
        padding: 10,
        borderRadius: 10,
        borderWidth: 1,
        borderColor: paletteToken("border_soft"),
        backgroundColor: paletteToken("well"),
      }}
    >
      <View style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 8 }}>
        <Icon
          name="server"
          size={13}
          color={on() ? paletteToken("accent_fg") : paletteToken("fg_muted")}
        />
        <Text style={{ fontSize: 11, fontWeight: "600", color: paletteToken("fg") }}>
          {ms().callsRouteToggle}
        </Text>
        <View style={{ flex: 1, minWidth: 0 }} />
        <If when={isSse()}>
          <Text style={{ fontSize: 10, color: paletteToken("fg_faint"), flexShrink: 0 }}>
            {ms().callsRouteOff}
          </Text>
        </If>
        <SlideSwitch
          testID="mcp-editor-route"
          checked={on()}
          disabled={isSse()}
          accessibilityLabel={ms().callsRouteToggle}
          onChange={(checked) => {
            if (isSse()) return;
            props.updateDraft({ route: checked });
          }}
        />
      </View>
      <Text style={{ fontSize: 10, lineHeight: 16, color: paletteToken("fg_muted") }}>
        {hint()}
      </Text>
    </View>
  );
}
