import { Input } from "nsh/base";
import { Scroll, Text, View, context, effect, signal, type Accessor, type InputRef, type JSX, type ViewRef } from "nsh";
import { Icon } from "../../chrome/icons";
import { glassHover } from "../../chrome/liquidGlass";
import { paletteToken } from "../../services/themeMode";
import { t } from "../../services/translation";
import { SETTINGS_SECTIONS, type SettingsSectionEntry, type SettingsSectionId } from "./sections";
import { st } from "./settingsStrings";

// Each row names a destination using its existing settings title, followed by searchable copy.
const entries: Record<SettingsSectionId, string[][]> = {
  agents: [
    ["defaultDeployMode", "defaultDeployModeHint", "deployModeSymlink", "deployModeCopy"],
    ["agentConnections", "searchAgentsPlaceholder", "agentDeployMode"],
  ],
  general: [
    ["backgroundStyle", "appearanceHint", "group.appearance", "backgroundPaper", "backgroundCurrent"],
    ["language", "languageHint"],
    ["backgroundRun", "backgroundRunHint"],
    ["trayQuota", "trayQuotaHint"],
    ["skillUpdates", "skillUpdatesHint", "skillUpdatesAuto", "skillUpdatesInterval"],
  ],
  network: [
    ["networkProxy", "proxyHint", "proxyType", "proxyHost", "proxyPort", "proxyUsername", "proxyPassword", "proxyBypass"],
    ["githubMirror", "githubMirrorConfig", "mirrorHint", "mirrorTest"],
    ["networkDoctor", "networkDoctorHint"],
  ],
  translation: [
    ["tranDescriptions", "tranDescriptionsHint"], ["tranSkillMd", "tranSkillMdHint"],
    ["tranTarget", "tranTargetHint"],
    ["group.translationEngine", "tranEngine", "tranEngineMachineHint", "tranEngineLlmHint", "tranLlmBaseUrl", "tranLlmKey", "tranLlmModel"],
  ],
  storage: [
    ["storageTotal", "storageRootData", "storageRootHub", "viewPathStructure"],
    ["group.storageDirectories", "repoCache", "cleanAllCaches"],
    ["skillHealth", "repairHint", "intakeAdopt"],
    ["backupsTitle", "backupsSubtitle", "backupsRestore"],
  ],
  about: [
    ["checkUpdate", "updateAvailableTitle", "updateDownload", "updateViewRelease", "sub.about"],
    ["group.toolchain", "gitInstall", "ghInstall"],
  ],
};

export interface SettingsMatch {
  section: SettingsSectionEntry;
  key: string;
}

export function searchSettings(query: string): SettingsMatch[] {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const matches: SettingsMatch[] = [];
  for (const section of SETTINGS_SECTIONS) {
    const sectionName = st(section.labelKey);
    const contains = (parts: string[]) => {
      const text = parts.join(" ").toLowerCase();
      return words.every((word) => text.includes(word));
    };
    if (!words.length || contains([sectionName, section.id])) {
      matches.push({ section, key: section.labelKey });
      continue;
    }
    for (const [title, ...terms] of entries[section.id]) {
      const keys = [title, ...terms];
      if (contains([sectionName, ...keys, ...keys.map((key) => st(`settings.${key}`))])) {
        matches.push({ section, key: `settings.${title}` });
      }
    }
  }
  return matches;
}

// reveal() queues the scroll after layout, including a section mounted by this same navigation.
export const SettingsTarget = context<Accessor<string | null> | null>(null);

export function settingAnchor(title: () => string | undefined): (view: ViewRef) => void {
  const target = SettingsTarget();
  if (!target) return () => {};
  const ref = signal<ViewRef | null>(null);
  effect(() => {
    const requested = target();
    if (requested && requested === title()) ref()?.reveal({ vertical: "start", animated: false });
  });
  return (view) => ref.set(view);
}

export function SettingsSearchField(props: {
  value: string;
  onChange: (value: string) => void;
  onSubmit: () => void;
  inputRef: (node: InputRef) => void;
}): JSX.Element {
  let input: InputRef | null = null;
  return (
    <View onPress={() => input?.focus()} style={{
      display: "flex", flexDirection: "row", alignItems: "center", gap: 6,
      width: "100%", height: 32, paddingHorizontal: 8, borderRadius: 7,
    }} focusWithinStyle={{ backgroundColor: paletteToken("well") }}>
      <Icon name="search" size={15} color={paletteToken("fg_faint")} />
      <Input
        testID="settings-search" accessibilityLabel={t("common.search")}
        ref={(node) => { input = node; props.inputRef(node); }} value={props.value} placeholder={t("common.search")}
        onChange={(event) => props.onChange(event.value)} onSubmit={props.onSubmit}
        style={{ flex: 1, minWidth: 0, fontSize: 13, color: paletteToken("fg"), padding: 0, borderWidth: 0, backgroundColor: "transparent" }}
      />
      <If when={props.value.length === 0} else={
        <View testID="settings-search-clear" role="button" accessibilityLabel={t("common.clear")}
          onPress={() => props.onChange("")} style={{ padding: 4, cursor: "pointer" }}>
          <Icon name="x" size={12} color={paletteToken("fg_muted")} />
        </View>
      }>
        <Text style={{ paddingHorizontal: 6, paddingVertical: 1, borderRadius: 4, fontSize: 12, color: paletteToken("fg_muted"), backgroundColor: paletteToken("panel_active") }}>/</Text>
      </If>
    </View>
  );
}

export function SettingsResults(props: {
  matches: SettingsMatch[];
  onSelect: (match: SettingsMatch) => void;
}): JSX.Element {
  return (
    <Scroll testID="settings-results" style={{ flex: 1, minHeight: 0 }} contentStyle={{ padding: 16, gap: 3 }}>
      <If when={props.matches.length === 0}>
        <Text testID="settings-search-empty" style={{ padding: 12, fontSize: 13, color: paletteToken("fg_muted") }}>
          {t("common.noResults")}
        </Text>
      </If>
      <Each of={props.matches} key={(match) => match.key}>
        {(match) => (
          <View testID={`settings-result-${match().key}`} role="button" focusable
            accessibilityLabel={`${st(match().section.labelKey)} / ${st(match().key)}`}
            onPress={() => props.onSelect(match())}
            hoverStyle={glassHover("ghost")}
            focusVisibleStyle={{ outlineWidth: 2, outlineColor: paletteToken("accent") }}
            style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 10, padding: 10, borderRadius: 8, cursor: "pointer" }}>
            <Icon name={match().section.icon} size={15} color={paletteToken("fg_muted")} />
            <Text style={{ flex: 1, minWidth: 0, fontSize: 13, color: paletteToken("fg"), numberOfLines: 1 }}>{st(match().key)}</Text>
            <If when={match().key !== match().section.labelKey}>
              <Text style={{ fontSize: 11, color: paletteToken("fg_faint") }}>{st(match().section.labelKey)}</Text>
            </If>
          </View>
        )}
      </Each>
    </Scroll>
  );
}
