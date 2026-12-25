import { mount, View } from "nsh";
import { Window } from "nsh/desktop";
import { GallerySurface, Runtime } from "skillstar-native";
import { guiPrefs, hostOs, productVersion } from "./src/services/events";
import { normalizeLocale, locale } from "./src/services/i18n";
import { WINDOW_H, WINDOW_MIN_H, WINDOW_MIN_W, WINDOW_W } from "./src/services/layout";
import { applyThemeMode } from "./src/services/theme";
import { installDesktopWiring, stowMain, requestQuitOrConfirm } from "./src/shell/desktopWiring";
import { QuotaWindow } from "./src/shell/QuotaWindow";
import { Shell } from "./src/shell/Shell";
import { ProjectsPage } from "./src/pages/projects";

interface BootSnapshot {
  version: string;
  os: string;
  prefs: {
    language: string;
    backgroundStyle: string;
    backgroundRun: boolean;
    trayQuotaEnabled: boolean;
    dockIcon: boolean;
  };
  debugPage?: string | null;
  debugGallery?: boolean;
  debugAt?: { x: number; y: number } | null;
  noBackground?: boolean;
  motionEnabled: boolean;
}

const bootRaw = Runtime.boot("");
let boot: BootSnapshot = {
  version: "",
  os: "macos",
  prefs: {
    language: "zh-CN",
    backgroundStyle: "current",
    backgroundRun: false,
    trayQuotaEnabled: true,
    dockIcon: true,
  },
  debugGallery: false,
  motionEnabled: true,
};

try {
  boot = JSON.parse(bootRaw) as BootSnapshot;
} catch {
  // Keep safe defaults if runtime JSON ever changes unexpectedly.
}

const initialLocale = normalizeLocale(boot.prefs.language);
const initialMode = boot.prefs.backgroundStyle === "paper" ? "paper" : "current";

productVersion.set(boot.version);
hostOs.set(boot.os);
locale.set(initialLocale);
guiPrefs.set({
  language: initialLocale,
  backgroundStyle: initialMode,
  backgroundRun: boot.prefs.backgroundRun,
  trayQuotaEnabled: boot.prefs.trayQuotaEnabled,
  dockIcon: boot.prefs.dockIcon,
});

function App() {
  applyThemeMode(initialMode);
  if (boot.debugGallery) {
    return (
      <View style={{ flex: 1 }}>
        <GallerySurface />
      </View>
    );
  }

  const warmupAccounts = boot.prefs.trayQuotaEnabled && !boot.noBackground;
  installDesktopWiring();

  return (
    <View style={{ flex: 1, display: "flex", flexDirection: "column" }}>
      <Window
        id="main"
        title="SkillStar"
        defaultSize={{ width: WINDOW_W, height: WINDOW_H }}
        minSize={{ width: WINDOW_MIN_W, height: WINDOW_MIN_H }}
        titleBar={{ style: "hidden", controlsOffset: { x: 12, y: 12 } }}
        closeOnPress={false}
        onClosePress={() => {
          if (guiPrefs().backgroundRun) {
            stowMain();
          } else {
            requestQuitOrConfirm("quit");
          }
        }}
      >
        <Shell
          warmupAccounts={warmupAccounts}
          renderTsxPage={(page) => (page === "projects" ? <ProjectsPage /> : null)}
        />
      </Window>
      <QuotaWindow />
    </View>
  );
}

mount(App);
