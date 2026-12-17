//! marketplace 页的 词典。
//!
//! `marketplace.*` / `detailPanel.*` / `publisherDetail.*` / 少量 `common.*` / `toolbar.*`
//! （共 80 条）。查找序照 `mt`：当前语言 → 另一种语言 → 共享 `i18n::t` → 键本身。

use crate::i18n::{self, Locale};
use crate::pages::marketplace::types::SnapshotStatusTag;

/// (key, zh-CN, en) （按 key 的插入序）。
pub const MARKET_STRINGS: [(&str, &str, &str); 80] = [
    ("common.install", "安装", "Install"),
    ("common.uninstall", "卸载", "Uninstall"),
    ("common.update", "更新", "Update"),
    ("common.refresh", "刷新", "Refresh"),
    ("common.retry", "重试", "Retry"),
    ("toolbar.all", "全部", "All"),
    ("toolbar.stars", "下载量 ↓", "Downloads ↓"),
    ("toolbar.updated", "最近更新", "Updated"),
    ("toolbar.viewGrid", "网格", "Grid"),
    ("toolbar.viewList", "列表", "List"),
    ("marketplace.searchPlaceholder", "搜索技能或发布者…", "Search skills or publishers…"),
    ("marketplace.clearSearch", "清除搜索", "Clear Search"),
    ("marketplace.trending", "趋势", "Trending"),
    ("marketplace.hot", "热门", "Hot"),
    ("marketplace.official", "官方", "Official"),
    ("marketplace.officialBadge", "官方", "Official"),
    ("marketplace.officialPublishersTitle", "官方发布者", "Official Publishers"),
    ("marketplace.publishersCount", "{{count}} 个发布者", "{{count}} publishers"),
    ("marketplace.repoCount", "{{count}} 个仓库", "{{count}} repos"),
    ("marketplace.skillCount", "{{count}} 个技能", "{{count}} skills"),
    ("marketplace.skillsCount", "{{count}} 个技能", "{{count}} cards"),
    ("marketplace.refreshingSnapshot", "正在刷新本地快照...", "Refreshing snapshot..."),
    ("marketplace.seedingSnapshot", "正在初始化本地快照...", "Seeding local snapshot..."),
    ("marketplace.snapshotStale", "本地快照已过期", "Snapshot is stale"),
    ("marketplace.snapshotMiss", "本地快照尚未同步", "Snapshot not synced yet"),
    ("marketplace.snapshotErrorFallback", "本地快照不可用，当前展示在线数据", "Local snapshot unavailable — showing online data"),
    ("marketplace.snapshotRemoteError", "更新失败", "Update failed"),
    ("marketplace.snapshotSynced", "快照已同步", "Snapshot synced"),
    ("marketplace.snapshotWarning", "快照异常：{{err}}", "Snapshot warning: {{err}}"),
    ("marketplace.syncNow", "立即同步", "Sync now"),
    ("marketplace.viewErrorDetails", "查看详情", "Details"),
    ("marketplace.hideErrorDetails", "收起详情", "Hide details"),
    ("marketplace.retrying", "正在重试…", "Retrying…"),
    ("marketplace.installedName", "已安装 {{name}}", "Installed {{name}}"),
    ("marketplace.uninstalledName", "已卸载 {{name}}", "Uninstalled {{name}}"),
    ("marketplace.installFailedDetail", "安装失败：{{err}}", "Install failed: {{err}}"),
    ("marketplace.uninstallFailedDetail", "卸载失败：{{err}}", "Uninstall failed: {{err}}"),
    ("marketplace.emptySearchTitle", "没有匹配「{{query}}」的技能", "No cards matching \"{{query}}\""),
    ("marketplace.emptySearchDescription", "换个关键词，或清除搜索。", "Try a different keyword or clear the search."),
    ("marketplace.emptySectionTitle", "这一栏还没有技能", "Nothing in this section yet"),
    ("marketplace.emptySectionDescription", "检查网络，或刷新快照。", "Check the network connection, or refresh the snapshot."),
    ("marketplace.removed", "已下架", "Removed"),
    ("marketplace.detailInstalled", "已安装", "Installed"),
    ("marketplace.detailFailed", "无法读取详情。", "Couldn't load details."),
    ("marketplace.detailSource", "来源", "Source"),
    ("marketplace.detailInstalls", "下载量", "Installs"),
    ("marketplace.detailWeeklyInstalls", "周安装量", "Weekly installs"),
    ("marketplace.detailGithubStars", "GitHub 星标", "GitHub stars"),
    ("marketplace.detailFirstSeen", "首次出现", "First seen"),
    ("marketplace.detailAudits", "安全审计", "Security audits"),
    ("detailPanel.description", "描述", "Description"),
    ("detailPanel.noDescription", "暂无描述。", "No description provided."),
    ("detailPanel.author", "作者", "Author"),
    ("detailPanel.lastUpdated", "最近更新", "Last Updated"),
    ("detailPanel.gitSource", "Git 来源", "Git Source"),
    ("detailPanel.viewSkillMd", "查看 SKILL.md…", "View SKILL.md…"),
    ("detailPanel.viewOnSkillsSh", "在 skills.sh 查看", "View on skills.sh"),
    ("detailPanel.showOriginal", "原文", "Original"),
    ("detailPanel.translate", "翻译", "Translate"),
    ("detailPanel.translationNeedsConfig", "请先在「设置 → 翻译」填写接口地址、API Key 并选择模型，或切回 Google 机翻。", "Configure the base URL, API key, and model in Settings → Translation, or switch back to Google Translate."),
    ("detailPanel.translationFailed", "翻译失败，请检查网络或代理设置后重试。", "Translation failed. Check your network or proxy settings and try again."),
    ("detailPanel.translationRejected", "「{{model}}」拒绝了翻译请求。换一个模型后再试。", "\"{{model}}\" rejected the translation. Pick another model and try again."),
    ("detailPanel.translationRejectedDetail", "「{{model}}」无法翻译：{{detail}}。换一个模型后再试。", "\"{{model}}\" can't translate this: {{detail}}. Pick another model and try again."),
    ("skillCard.noDescription", "暂无描述", "No description"),
    ("publisherDetail.back", "返回", "Back"),
    ("publisherDetail.searchPlaceholder", "在 {{name}} 中搜索...", "Search in {{name}}..."),
    ("publisherDetail.official", "官方", "Official"),
    ("publisherDetail.noneSelected", "还没有打开发布者。请从市场 → 官方进入。", "No publisher selected — open one from Marketplace → Official."),
    ("publisherDetail.noMatch", "没有匹配搜索的技能", "No cards match your search"),
    ("publisherDetail.noReposMatch", "没有匹配搜索的仓库", "No repos match your search"),
    ("publisherDetail.noSkills", "未找到技能", "No cards found"),
    ("publisherDetail.backToTop", "回到顶部", "Back to top"),
    ("marketplace.repositoriesCount", "{{count}} 个仓库", "{{count}} repositories"),
    ("marketplace.skillsTotal", "共 {{count}} 个技能", "{{count}} skills total"),
    ("marketplace.installsCount", "{{count}} 次安装", "{{count}} installs"),
    ("marketplace.snapshotRefreshed", "快照已刷新", "Snapshot refreshed"),
    ("marketplace.directSourceCommand", "识别到安装命令：{{source}}", "Detected install command: {{source}}"),
    ("marketplace.directSourceRepo", "识别到仓库来源：{{source}}", "Detected repository source: {{source}}"),
    ("marketplace.directSourceHint", "可直接前往导入向导扫描并安装该来源的技能", "Open the import wizard to scan and install skills from this source"),
    ("marketplace.directSourceAction", "前往导入安装", "Import Source"),
];

/// `mt(key)`：本表先查（当前语言，空串退另一语言），再回落共享词典。
pub fn mt(locale: Locale, key: &str) -> String {
    if let Some((_, zh, en)) = MARKET_STRINGS.iter().find(|(k, _, _)| *k == key) {
        let current = match locale {
            Locale::ZhCn => zh,
            Locale::En => en,
        };
        if !current.is_empty() {
            return (*current).to_string();
        }
    }
    i18n::t(locale, key).to_string()
}

/// `mtf(key, vars)`：把 `{{name}}` 换掉。
pub fn mtf(locale: Locale, key: &str, vars: &[(&str, &str)]) -> String {
    let mut text = mt(locale, key);
    for (name, value) in vars {
        text = text.replace(&format!("{{{{{name}}}}}"), value);
    }
    text
}

/// 快照状态 → 工具栏弱化文案（刷新中优先；Fresh / unknown 不显示）。
pub fn snapshot_label(
    locale: Locale,
    status: SnapshotStatusTag,
    refreshing: bool,
) -> Option<String> {
    if refreshing {
        return Some(mt(locale, "marketplace.refreshingSnapshot"));
    }
    match status {
        SnapshotStatusTag::Fresh | SnapshotStatusTag::Unknown => None,
        SnapshotStatusTag::Stale => Some(mt(locale, "marketplace.snapshotStale")),
        SnapshotStatusTag::Seeding => Some(mt(locale, "marketplace.seedingSnapshot")),
        SnapshotStatusTag::Miss => Some(mt(locale, "marketplace.snapshotMiss")),
        SnapshotStatusTag::ErrorFallback => {
            Some(mt(locale, "marketplace.snapshotErrorFallback"))
        }
        SnapshotStatusTag::RemoteError => {
            Some(mt(locale, "marketplace.snapshotRemoteError"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn market_strings_has_both_locales_for_every_key() {
        assert_eq!(MARKET_STRINGS.len(), 80);
        for (key, zh, en) in MARKET_STRINGS {
            assert!(!zh.is_empty(), "{key} zh");
            assert!(!en.is_empty(), "{key} en");
        }
        assert_eq!(mt(Locale::ZhCn, "marketplace.trending"), "趋势");
        assert_eq!(mt(Locale::En, "marketplace.trending"), "Trending");
    }

    #[test]
    fn mtf_replaces_placeholders_and_falls_back_to_the_shared_table() {
        assert_eq!(mtf(Locale::En, "marketplace.skillsCount", &[("count", "4")]), "4 cards");
        assert_eq!(mt(Locale::En, "sidebar.skills"), i18n::t(Locale::En, "sidebar.skills"));
    }

    #[test]
    fn snapshot_label_prefers_refreshing_and_hides_fresh() {
        assert!(snapshot_label(Locale::ZhCn, SnapshotStatusTag::Fresh, false).is_none());
        assert!(snapshot_label(Locale::ZhCn, SnapshotStatusTag::Fresh, true).is_some());
        assert_eq!(
            snapshot_label(Locale::ZhCn, SnapshotStatusTag::Stale, false).unwrap(),
            "本地快照已过期"
        );
        assert!(snapshot_label(Locale::ZhCn, SnapshotStatusTag::Unknown, false).is_none());
    }
}
