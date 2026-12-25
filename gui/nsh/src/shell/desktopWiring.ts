import { effect, keymap, platform, signal } from "nsh";
import {
  Application,
  GlobalShortcut,
  isAvailable as isDesktopAvailable,
  Menu,
  Tray,
  Window,
  type MenuItem,
} from "nsh/desktop";
import { BrandAssets, Platform, Runtime, ShellBridge } from "skillstar-native";
import {
  currentPage,
  guiPrefs,
  hasCancellableJobs,
  hostOs,
  interruptConfirm,
  lastQuitCopy,
  lastRestartCopy,
  quotaOpen,
  quotaPlacement,
  quotaRows,
  railCollapsed,
  selectPage,
  settingsOpen,
  SKILLS_NAV,
  tsxPageFocusSearch,
  tsxPageKeyHandler,
  tsxPageModalOpen,
  type PageId,
} from "../services/events";
import { locale, t } from "../services/i18n";
import { isLightMode, themeMode, toggleThemeMode } from "../services/theme";

const GLOBAL_QUOTA_SHORTCUT = "alt+shift+q";
const TRAY_ICON_SVG = BrandAssets.trayIconSvg();

const dockStowed = signal(false);

export function syncDockPolicy(): void {
  const prefs = guiPrefs();
  Platform.applyDockPolicy(prefs.dockIcon, dockStowed());
}

export function revealMain(): void {
  if (dockStowed()) {
    dockStowed.set(false);
    syncDockPolicy();
  }
  const main = Window.get("main");
  main?.show();
  main?.focus();
  Platform.activateApp();
}

export function stowMain(): void {
  dockStowed.set(true);
  Platform.hideApp();
  syncDockPolicy();
}

export function saveCurrentPrefs(): void {
  const prefs = guiPrefs();
  try {
    Runtime.savePrefs(JSON.stringify(prefs));
  } catch (error) {
    console.warn("Could not save GUI preferences", error);
  }
}

export function switchTheme(): void {
  const next = toggleThemeMode();
  guiPrefs.set({ ...guiPrefs(), backgroundStyle: next });
  saveCurrentPrefs();
}

export function toggleQuota(bounds?: { x: number; y: number; width: number; height: number }): void {
  const prefs = guiPrefs();
  if (prefs.trayQuotaEnabled) {
    if (quotaOpen()) {
      quotaOpen.set(false);
      ShellBridge.dismissAllPopovers();
      return;
    }
    void ShellBridge.prepareQuotaWindow(
      bounds?.x ?? 0,
      bounds?.y ?? 0,
      bounds?.width ?? 0,
      bounds?.height ?? 0,
      Boolean(bounds),
    ).then((raw) => {
      try {
        const parsed = JSON.parse(raw) as {
          ready?: boolean;
          width?: number;
          maxHeight?: number;
          originX?: number;
          originY?: number;
          hasBottom?: boolean;
          bottomY?: number;
        };
        if (parsed.ready) {
          quotaPlacement.set({
            width: parsed.width ?? 340,
            maxHeight: parsed.maxHeight ?? 468,
            originX: parsed.originX ?? 0,
            originY: parsed.originY ?? 0,
            hasBottom: Boolean(parsed.hasBottom),
            bottomY: parsed.bottomY ?? 0,
          });
          quotaOpen.set(true);
        }
      } catch {
        // Ignore malformed placement payloads.
      }
    });
    return;
  }
  revealMain();
  ShellBridge.toggleInPageQuota();
}

export function requestQuitOrConfirm(kind: "quit" | "restart"): void {
  ShellBridge.dismissAllPopovers();
  quotaOpen.set(false);
  if (hasCancellableJobs()) {
    const copy = kind === "quit" ? lastQuitCopy() : lastRestartCopy();
    interruptConfirm.set({
      title: copy.title,
      body: copy.body,
      okText: copy.okText,
      kind,
    });
    return;
  }
  if (kind === "quit") {
    ShellBridge.willExitAll();
    Application.quit();
    return;
  }
  void runUpdateRestart();
}

export function confirmInterrupt(): void {
  const pending = interruptConfirm();
  if (!pending) return;
  interruptConfirm.set(null);
  ShellBridge.cancelAllJobs();
  if (pending.kind === "quit") {
    ShellBridge.willExitAll();
    Application.quit();
  } else {
    void runUpdateRestart();
  }
}

async function runUpdateRestart(): Promise<void> {
  try {
    const started = await ShellBridge.requestUpdateRestart();
    if (started) {
      ShellBridge.willExitAll();
      Application.quit();
    }
  } catch {
    // Failure notice is published by the native updater channel.
  }
}

export function dispatchShellKey(key: string, shift: boolean): void {
  if (interruptConfirm()) {
    if (key === "escape") {
      interruptConfirm.set(null);
    }
    return;
  }
  if (quotaOpen() && key === "escape") {
    quotaOpen.set(false);
    ShellBridge.dismissAllPopovers();
    return;
  }
  const tsxHandler = tsxPageKeyHandler();
  if (tsxPageModalOpen() && tsxHandler) {
    if (key === "escape") {
      tsxHandler("escape", shift);
    }
    return;
  }
  void ShellBridge.dispatchPageKey(currentPage(), settingsOpen(), key, shift).then(
    (handled) => {
      if (handled) {
        return;
      }
      if (tsxHandler && tsxHandler(key, shift)) {
        return;
      }
      if (key === "escape" && !shift) {
        if (settingsOpen()) {
          settingsOpen.set(false);
        }
        return;
      }
      if (key === "," && !shift) {
        settingsOpen.set(true);
        return;
      }
      if (key === "b" && !shift) {
        railCollapsed.set(!railCollapsed());
        return;
      }
      if (key === "l" && shift) {
        switchTheme();
        return;
      }
      if (key === "u" && shift) {
        settingsOpen.set(false);
        toggleQuota();
        return;
      }
      if (key === "f" && !shift) {
        const page = currentPage();
        if (!settingsOpen() && !quotaOpen()) {
          if (page === "projects") {
            tsxPageFocusSearch()?.(page);
          } else if (page === "marketplace") {
            ShellBridge.focusPageSearch(page);
          }
        }
        return;
      }
      const pageMap: Record<string, PageId> = {
        "1": "my_skills",
        "2": "marketplace",
        "3": "skill_cards",
        "4": "projects",
        "5": "mcp",
        "6": "accounts",
      };
      const target = pageMap[key];
      if (target && !shift) {
        selectPage(target);
      }
    },
  );
}

/**
 * Install desktop menus, tray icon, global shortcut, keyboard shortcuts, and
 * application lifecycle hooks inside the root component scope.
 */
export function installDesktopWiring(): void {
  keymap.bind("escape", () => {
    dispatchShellKey("escape", false);
  }, { when: "always" });

  keymap.bind("mod+f", () => {
    dispatchShellKey("f", false);
  });

  keymap.bind("/", () => {
    if (settingsOpen()) {
      ShellBridge.focusSettingsSearch();
    }
  }, { when: "notEditing" });

  if (!isDesktopAvailable) {
    return;
  }

  // AppKit creates the Dock tile after the bare executable starts.
  syncDockPolicy();

  Application.on("quitRequest", () => {
    requestQuitOrConfirm("quit");
  });

  Application.on("reopen", () => {
    revealMain();
  });

  let menuInstalled = false;
  // Reactive application menu (SkillStar / Edit / View / Window).
  effect(() => {
    const loc = locale();
    const active = currentPage();
    const collapsed = railCollapsed();
    const light = isLightMode(themeMode());
    const run = (key: string, shift = false) => () => {
      if (dockStowed() && !(key === "u" && shift)) {
        revealMain();
      }
      dispatchShellKey(key, shift);
    };
    const appItems: MenuItem[] = [
      {
        label: t("menu.appAbout", loc),
        onSelect: () => {
          revealMain();
          settingsOpen.set(true);
          ShellBridge.showSettingsAbout();
        },
      },
      { type: "separator" },
      { label: `${t("sidebar.settings", loc)}…`, shortcut: "mod+,", onSelect: run(",") },
      { type: "separator" },
      { role: "hide", label: t("menu.appHide", loc) },
      ...(platform.os === "macos"
        ? ([
            { role: "hideOthers", label: t("menu.appHideOthers", loc) },
            { role: "showAll", label: t("menu.appShowAll", loc) },
          ] as MenuItem[])
        : []),
      { type: "separator" },
      { role: "quit", label: t("menu.appQuit", loc) },
    ];
    const editItems: MenuItem[] = [
      { role: "undo", label: t("menu.editUndo", loc) },
      { role: "redo", label: t("menu.editRedo", loc) },
      { type: "separator" },
      { role: "cut", label: t("menu.editCut", loc) },
      { role: "copy", label: t("menu.editCopy", loc) },
      { role: "paste", label: t("menu.editPaste", loc) },
      { role: "selectAll", label: t("menu.editSelectAll", loc) },
    ];
    const viewItems: MenuItem[] = [
      ...SKILLS_NAV.map((item) => ({
        label: t(item.labelKey, loc),
        shortcut: item.shortcut,
        checked: active === item.id || (item.id === "marketplace" && active === "publisher_detail"),
        onSelect: run(item.shortcut.replace("mod+", "")),
      })),
      {
        label: t("sidebar.accounts", loc),
        shortcut: "mod+6",
        checked: active === "accounts",
        onSelect: run("6"),
      },
      { type: "separator" },
      { label: t("menu.quota", loc), shortcut: "mod+shift+u", onSelect: run("u", true) },
      {
        label: t(collapsed ? "sidebar.expand" : "sidebar.collapse", loc),
        shortcut: "mod+b",
        when: "notEditing",
        onSelect: run("b"),
      },
      {
        label: t("menu.theme", loc),
        shortcut: "mod+shift+l",
        checked: light,
        onSelect: run("l", true),
      },
    ];
    const windowItems: MenuItem[] = [
      { role: "minimize", label: t("menu.windowMinimize", loc) },
      { role: "zoom", label: t("menu.windowZoom", loc) },
      { role: "toggleFullScreen", label: t("menu.windowFullScreen", loc) },
      { type: "separator" },
      {
        label: t("menu.windowClose", loc),
        shortcut: "mod+w",
        onSelect: () => {
          if (quotaOpen()) {
            quotaOpen.set(false);
            ShellBridge.dismissAllPopovers();
            return;
          }
          if (guiPrefs().backgroundRun) {
            stowMain();
          } else {
            requestQuitOrConfirm("quit");
          }
        },
      },
    ];
    const install = () => Menu.setApplicationMenu([
      { label: "SkillStar", submenu: appItems },
      { label: t("menu.edit", loc), submenu: editItems },
      { label: t("menu.view", loc), submenu: viewItems },
      { label: t("menu.window", loc), submenu: windowItems },
    ]);
    if (!menuInstalled) {
      menuInstalled = true;
      install();
      return;
    }
    const timer = setTimeout(install, 180);
    return () => clearTimeout(timer);
  });

  // Reactive tray icon, tray menu, and global quota shortcut.
  let shortcutRegistered = false;
  effect(() => {
    const loc = locale();
    const prefs = guiPrefs();
    const quotas = prefs.trayQuotaEnabled;
    const rows = quotaRows();
    const keepWithoutQuotas = hostOs() !== "macos" || !prefs.dockIcon || dockStowed();
    const showTray = quotas || keepWithoutQuotas;

    if (quotas !== shortcutRegistered) {
      shortcutRegistered = quotas;
      if (quotas) {
        void GlobalShortcut.register(GLOBAL_QUOTA_SHORTCUT, () => {
          toggleQuota();
        });
      } else {
        GlobalShortcut.unregister(GLOBAL_QUOTA_SHORTCUT);
      }
    }

    if (!showTray) {
      Tray.set(null);
      return;
    }

    const menu: MenuItem[] = [
      {
        label: t("tray.showMain", loc),
        onSelect: () => {
          quotaOpen.set(false);
          ShellBridge.dismissAllPopovers();
          revealMain();
        },
      },
      ...(quotas
        ? ([
            {
              label: t("tray.openAccounts", loc),
              onSelect: () => {
                quotaOpen.set(false);
                ShellBridge.dismissAllPopovers();
                selectPage("accounts");
                revealMain();
              },
            },
            {
              label: t("tray.refreshAll", loc),
              disabled: rows === 0,
              onSelect: () => {
                ShellBridge.refreshAllQuotas();
              },
            },
          ] as MenuItem[])
        : []),
      { type: "separator" },
      {
        label: t("tray.quit", loc),
        onSelect: () => {
          requestQuitOrConfirm("quit");
        },
      },
    ];

    Tray.set({
      icon: `data:image/svg+xml,${encodeURIComponent(TRAY_ICON_SVG)}`,
      tooltip: "SkillStar",
      menu,
      onClick: (event) => {
        if (!guiPrefs().trayQuotaEnabled) {
          revealMain();
          return;
        }
        const b = event.bounds;
        toggleQuota(
          b
            ? { x: b.origin.x, y: b.origin.y, width: b.size.width, height: b.size.height }
            : undefined,
        );
      },
    });
  });
}
