import { computed, Image, lifecycle, reduceMotion, Text, View, type JSX } from "nsh";
import {
  BrandAssets,
  ConfirmDialogSurface,
  NativeHostRoot,
  NoticeBandSurface,
  PageLayerSurface,
  SettingsSurface,
  SkyBackdrop,
} from "skillstar-native";
import {
  ALL_PAGES,
  agentsVersion,
  barHeight,
  currentPage,
  currentRailWidth,
  guiPrefs,
  hasCancellableJobs,
  interruptConfirm,
  isBandHidden,
  lastQuitCopy,
  lastRestartCopy,
  modalKind,
  quotaRows,
  selectPage,
  settingsOpen,
  skillsVersion,
  tsxPageModalOpen,
  type PageId,
} from "../services/events";
import { locale, normalizeLocale, t } from "../services/i18n";
import {
  SETTINGS_MARGIN,
  SETTINGS_MAX_H,
  SETTINGS_MAX_W,
  SETTINGS_RADIUS,
  SHELL_GAP,
  TOOLBAR_H,
} from "../services/layout";
import { applyThemeMode, themeMode, tokenColor } from "../services/theme";
import { ModalBackdrop } from "../chrome/Modal";
import { CaptionGutters } from "./CaptionGutters";
import { confirmInterrupt, requestQuitOrConfirm, revealMain, syncDockPolicy } from "./desktopWiring";
import { Sidebar } from "./Sidebar";
import { Workspace } from "./Workspace";

interface SyncSnapshot {
  barHeight: number;
  modalKind: "none" | "window" | "pane";
  hasCancellableJobs: boolean;
  quotaRows: number;
  events: Array<{
    kind: string;
    page?: PageId;
    mode?: "current" | "paper";
    prefs?: {
      language: string;
      backgroundStyle: string;
      backgroundRun: boolean;
      trayQuotaEnabled: boolean;
      dockIcon: boolean;
    };
  }>;
  quitConfirmCopy: { title: string; body: string; okText: string };
  restartConfirmCopy: { title: string; body: string; okText: string };
}

function applySyncSnapshot(raw: string): void {
  let snap: SyncSnapshot;
  try {
    snap = JSON.parse(raw) as SyncSnapshot;
  } catch {
    return;
  }
  barHeight.set(snap.barHeight || TOOLBAR_H);
  modalKind.set(snap.modalKind ?? "none");
  hasCancellableJobs.set(Boolean(snap.hasCancellableJobs));
  quotaRows.set(snap.quotaRows ?? 0);
  lastQuitCopy.set(snap.quitConfirmCopy);
  lastRestartCopy.set(snap.restartConfirmCopy);

  for (const ev of snap.events ?? []) {
    if (ev.kind === "selectPage" && ev.page) {
      selectPage(ev.page);
    } else if (ev.kind === "requestThemeMode" && ev.mode) {
      applyThemeMode(ev.mode);
      guiPrefs.set({ ...guiPrefs(), backgroundStyle: ev.mode });
    } else if (ev.kind === "prefsChanged" && ev.prefs) {
      const nextMode = ev.prefs.backgroundStyle === "paper" ? "paper" : "current";
      const nextLocale = normalizeLocale(ev.prefs.language);
      const dockChanged = guiPrefs().dockIcon !== ev.prefs.dockIcon;
      guiPrefs.set({
        language: nextLocale,
        backgroundStyle: nextMode,
        backgroundRun: ev.prefs.backgroundRun,
        trayQuotaEnabled: ev.prefs.trayQuotaEnabled,
        dockIcon: ev.prefs.dockIcon,
      });
      locale.set(nextLocale);
      applyThemeMode(nextMode);
      if (dockChanged) syncDockPolicy();
    } else if (ev.kind === "restartForUpdate") {
      requestQuitOrConfirm("restart");
    } else if (ev.kind === "skillsChanged") {
      skillsVersion.update((n) => n + 1);
    } else if (ev.kind === "agentsChanged") {
      agentsVersion.update((n) => n + 1);
    }
  }
}

/**
 * Primary desktop shell built in TSX UI DSL:
 * - Animated deep-space backdrop (`SkyBackdrop` Rust canvas `nshm` component)
 * - TSX `Sidebar` + keep-alive `Workspace` + `CaptionGutters`
 * - Rust modal/overlay layers (`PageLayerSurface`)
 * - TSX `SettingsOverlay` with live theme adaptation & notice band overlay
 * - Interrupt confirm modal for active cancellable tasks
 */
export function Shell(
  props: {
    warmupAccounts?: boolean;
    renderTsxPage?: (page: PageId) => JSX.Element | null;
  } = {},
) {
  let settingsEverOpened = settingsOpen();
  const settingsMounted = computed(() => {
    if (settingsOpen()) settingsEverOpened = true;
    return settingsEverOpened;
  });
  return (
    <View
      testID="shell-root"
      style={{
        display: "flex",
        flexDirection: "row",
        width: "100%",
        height: "100%",
        position: "relative",
        backgroundColor: tokenColor("bg"),
      }}
    >
      {/* Invisible Rust lifecycle anchor running inside the reactive runtime */}
      <NativeHostRoot
        warmupAccounts={Boolean(props.warmupAccounts)}
        currentPage={currentPage()}
        settingsOpen={settingsOpen()}
        locale={locale()}
        prefsJson={JSON.stringify(guiPrefs())}
        bandHidden={isBandHidden()}
        railWidth={currentRailWidth()}
        onReopen={revealMain}
        onSync={(event) => applySyncSnapshot(event.snapshot)}
      />

      {/* Static radial gradient and animated 20fps starfield */}
      <SkyBackdrop
        mode={themeMode()}
        active={
          themeMode() === "current" && lifecycle() === "active" && !reduceMotion() &&
          !isBandHidden()
        }
      />

      <Sidebar />
      <Workspace renderTsxPage={props.renderTsxPage} />
      <CaptionGutters />

      {/* The TSX project dialog is inside the workspace. Cover the remaining rail. */}
      <View
        testID="sidebar-modal-veil"
        style={{
          position: "absolute",
          left: 0,
          top: 0,
          bottom: 0,
          width: currentRailWidth() + 2 * SHELL_GAP,
          display: tsxPageModalOpen() ? "flex" : "none",
        }}
      >
        {tsxPageModalOpen() ? <ModalBackdrop /> : null}
      </View>

      {/* Rust page overlay/modal layers */}
      {ALL_PAGES.filter((pageId) => !props.renderTsxPage || pageId !== "projects").map((pageId) => (
        <PageLayerSurface pageId={pageId} />
      ))}

      {/* Settings modal overlay (max 1024×720, 24pt margin, reactive theme) */}
      <View
        testID="modal-veil"
        accessibilityElementsHidden={!settingsOpen()}
        onPress={() => settingsOpen.set(false)}
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          right: 0,
          bottom: 0,
          visibility: settingsOpen() ? "visible" : "hidden",
          pointerEvents: settingsOpen() ? "auto" : "none",
          alignItems: "center",
          justifyContent: "center",
          padding: SETTINGS_MARGIN,
        }}
      >
        {/* Drop the native filter when closed. The workbench paints its own
            rounded corners, so scrolling needs no second full-card clip. */}
        {settingsOpen() ? <ModalBackdrop testID="settings-backdrop" /> : null}
        <View
          testID="settings-dialog"
          onPress={() => {
            // Absorb presses so the card does not dismiss the veil.
          }}
          style={{
            position: "relative",
            width: "100%",
            height: "100%",
            maxWidth: SETTINGS_MAX_W,
            maxHeight: SETTINGS_MAX_H,
            borderRadius: SETTINGS_RADIUS,
            borderWidth: 1,
            borderColor: tokenColor("border"),
            backgroundColor: tokenColor("card"),
          }}
        >
          {() => {
            return settingsMounted() ? <SettingsSurface /> : null;
          }}
          <View
            testID="settings-close"
            role="button"
            accessibilityLabel={t("common.close")}
            onPress={() => settingsOpen.set(false)}
            style={{
              position: "absolute",
              right: 14,
              top: 12,
              width: 32,
              height: 32,
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              borderRadius: 10,
              borderWidth: 1,
              borderColor: tokenColor("border"),
              backgroundColor: tokenColor("card"),
              cursor: "pointer",
            }}
          >
            <Image
              src={BrandAssets.uiIconUri("x", tokenColor("fgMuted"))}
              style={{ width: 16, height: 16 }}
            />
          </View>
        </View>

        {/* Notice band elevated above the Settings dialog */}
        <View
          testID="notice-band-above-host"
          style={{
            pointerEvents: "box-none",
            position: "absolute",
            top: SHELL_GAP + barHeight() - TOOLBAR_H,
            left: 2 * SHELL_GAP + currentRailWidth(),
            right: SHELL_GAP,
          }}
        >
          <NoticeBandSurface />
        </View>
      </View>

      {/* Interrupt confirmation modal for quit / update restart */}
      <View
        testID="interrupt-confirm-veil"
        onPress={() => interruptConfirm.set(null)}
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          right: 0,
          bottom: 0,
          display: interruptConfirm() ? "flex" : "none",
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        {interruptConfirm() ? <ModalBackdrop /> : null}
        <View
          onPress={() => {}}
          style={{
            width: 420,
            padding: 20,
            borderRadius: 16,
            borderWidth: 1,
            borderColor: tokenColor("border"),
            backgroundColor: tokenColor("card"),
            gap: 12,
          }}
        >
          <Text style={{ fontSize: 15, fontWeight: "600", color: tokenColor("fg") }}>
            {interruptConfirm()?.title ?? ""}
          </Text>
          <Text style={{ fontSize: 11, lineHeight: 18, color: tokenColor("fgMuted") }}>
            {interruptConfirm()?.body ?? ""}
          </Text>
          <View style={{ display: "flex", flexDirection: "row", justifyContent: "center", gap: 8, marginTop: 4 }}>
            <View
              testID="interrupt-cancel"
              role="button"
              onPress={() => interruptConfirm.set(null)}
              style={{
                minWidth: 88,
                height: 28,
                paddingLeft: 12,
                paddingRight: 12,
                borderRadius: 8,
                borderWidth: 1,
                borderColor: tokenColor("border"),
                alignItems: "center",
                justifyContent: "center",
                cursor: "pointer",
              }}
            >
              <Text style={{ fontSize: 12, color: tokenColor("fg") }}>{t("common.cancel")}</Text>
            </View>
            <View
              testID="interrupt-ok"
              role="button"
              onPress={confirmInterrupt}
              style={{
                minWidth: 88,
                height: 28,
                paddingLeft: 12,
                paddingRight: 12,
                borderRadius: 8,
                backgroundColor: tokenColor("danger"),
                alignItems: "center",
                justifyContent: "center",
                cursor: "pointer",
              }}
            >
              <Text style={{ fontSize: 12, fontWeight: "600", color: "#ffffff" }}>
                {interruptConfirm()?.okText ?? ""}
              </Text>
            </View>
          </View>
        </View>
      </View>

      {/* Native confirmation dialog layer (used by Rust pages) */}
      <ConfirmDialogSurface locale={locale()} />
    </View>
  );
}
