// 关于页的升级卡。检测结果来自 release_check，这里只展示并打开浏览器。
// 应用不下载、不替换二进制（D-103）。安装包只有 Windows、macOS、Linux。

import { Text, View, computed, openUrl, type JSX } from "nsh";
import { paletteToken } from "../../../services/themeMode";
import { t, tf } from "../../../services/translation";
import { SettingsButton } from "../parts";
import type { AboutState, ReleaseOutcomeDto } from "./aboutState";

type Offer = Extract<ReleaseOutcomeDto, { kind: "available" }>;

/** `published_at` 只取日历日。不是 ISO 时间就留空，卡片不显示乱码。 */
export function releaseDay(publishedAt: string | undefined): string {
  const match = /^(\d{4}-\d{2}-\d{2})/.exec((publishedAt ?? "").trim());
  return match?.[1] ?? "";
}

/** 有本机安装包时打开那个文件，否则打开发布页。 */
export function upgradeUrl(offer: Offer): string {
  const asset = offer.asset_url ?? "";
  if (asset !== "") return asset;
  return offer.url;
}

export function UpgradePanel(props: { state: AboutState }): JSX.Element {
  const offer = computed(() => {
    const outcome = props.state.releaseCheck()?.outcome ?? null;
    return outcome?.kind === "available" ? outcome : null;
  });
  const day = computed(() => releaseDay(offer()?.published_at));
  const assetName = computed(() => offer()?.asset_name ?? "");
  const hasAsset = computed(() => (offer()?.asset_url ?? "") !== "");
  const notes = computed(() => offer()?.notes ?? "");
  const titleName = computed(() => {
    const current = offer();
    if (current === null) return "";
    const name = current.name ?? "";
    return name !== "" && name !== current.tag ? name : "";
  });
  return (
    <If when={offer() !== null}>
      <View
        testID="about-upgrade"
        style={{
          paddingHorizontal: 18,
          paddingTop: 4,
          paddingBottom: 16,
          display: "flex",
          flexDirection: "column",
          gap: 8,
          borderTopWidth: 1,
          borderTopColor: paletteToken("border_soft"),
        }}
      >
        <Text style={{ fontSize: 13, fontWeight: "600", color: paletteToken("fg") }}>
          {tf("settings.updateAvailableTitle", { version: offer()?.tag ?? "" })}
        </Text>
        <If when={titleName() !== ""}>
          <Text style={{ fontSize: 12, color: paletteToken("fg_muted") }}>{titleName()}</Text>
        </If>
        <If when={notes() !== ""}>
          <Text
            style={{
              fontSize: 12,
              lineHeight: 18,
              color: paletteToken("fg"),
              numberOfLines: 4,
            }}
          >
            {notes()}
          </Text>
        </If>
        <If when={day() !== "" || assetName() !== ""}>
          <Text style={{ fontSize: 11, color: paletteToken("fg_muted") }}>
            {day() !== "" ? tf("settings.updatePublished", { date: day() }) : ""}
            {day() !== "" && assetName() !== "" ? " · " : ""}
            {assetName() !== "" ? tf("settings.updateAsset", { name: assetName() }) : ""}
          </Text>
        </If>
        <View style={{ display: "flex", flexDirection: "row", flexWrap: "wrap", gap: 8 }}>
          <If
            when={hasAsset()}
            else={
              <SettingsButton
                testID="about-view-release"
                label={t("settings.updateViewRelease")}
                icon="externalLink"
                variant="accent"
                size="sm"
                onPress={() => {
                  const current = offer();
                  if (current !== null && current.url !== "") void openUrl(current.url);
                }}
              />
            }
          >
            <SettingsButton
              testID="about-download"
              label={t("settings.updateDownload")}
              icon="download"
              variant="accent"
              size="sm"
              onPress={() => {
                const current = offer();
                if (current !== null) void openUrl(upgradeUrl(current));
              }}
            />
          </If>
          <If when={hasAsset()}>
            <SettingsButton
              testID="about-view-release"
              label={t("settings.updateViewRelease")}
              icon="externalLink"
              variant="secondary"
              size="sm"
              onPress={() => {
                const current = offer();
                if (current !== null && current.url !== "") void openUrl(current.url);
              }}
            />
          </If>
        </View>
        <If when={!hasAsset()}>
          <Text style={{ fontSize: 11, lineHeight: 16, color: paletteToken("fg_muted") }}>
            {t("settings.updateNoAsset")}
          </Text>
        </If>
      </View>
    </If>
  );
}

/** 检查失败时把域侧原因放在版本行下面，胶囊本身只说「失败」。 */
export function UpdateFailureNote(props: { state: AboutState }): JSX.Element {
  const reason = computed(() => {
    const outcome = props.state.releaseCheck()?.outcome;
    return outcome?.kind === "failed" ? outcome.reason : "";
  });
  return (
    <If when={reason() !== ""}>
      <Text
        testID="about-update-failed"
        style={{
          paddingHorizontal: 18,
          paddingBottom: 14,
          fontSize: 11,
          lineHeight: 16,
          color: paletteToken("fg_muted"),
          numberOfLines: 2,
        }}
      >
        {reason()}
      </Text>
    </If>
  );
}
