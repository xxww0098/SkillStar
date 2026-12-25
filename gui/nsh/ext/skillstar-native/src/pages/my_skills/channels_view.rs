//! 频道列表项 id 与少量标签。

use crate::i18n::Locale;
use crate::pages::my_skills::channels_strings::{ct, ctf};
use crate::pages::my_skills::channels_types::{ChannelListEntry, ChannelUpdateItem};

/// `channels-item-{repositoryId}` 的 testID 字形。
pub fn channels_item_id(repo_id: u64) -> String {
    format!("channels-item-{repo_id}")
}

/// 自动升级开关的当前读数（`ch.autoUpdateOn` / `ch.autoUpdateOff`）。
pub fn auto_update_label(locale: Locale, enabled: bool) -> String {
    ct(
        locale,
        if enabled {
            "ch.autoUpdateOn"
        } else {
            "ch.autoUpdateOff"
        },
    )
}

/// 收件箱标题（`ch.inboxTitle`，带 {{count}}）。
pub fn inbox_title(locale: Locale, count: usize) -> String {
    ctf(locale, "ch.inboxTitle", &[("count", &count.to_string())])
}

/// 频道列表为空 → 显示 `channels-empty-local`。
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub fn channels_list_empty(entries_len: usize) -> bool {
    entries_len == 0
}

/// `ChannelSkillsSection` 的 items：update_snapshot.items 非空用它们，否则
/// 把 selected_skill_ids 折成 current 项。
pub fn channel_skill_items(entry: &ChannelListEntry) -> Vec<ChannelUpdateItem> {
    let Some(subscription) = &entry.subscription else {
        return Vec::new();
    };
    if let Some(update) = &subscription.update_snapshot
        && !update.items.is_empty()
    {
        return update.items.clone();
    }
    subscription
        .view
        .selected_skill_ids
        .iter()
        .map(|id| ChannelUpdateItem {
            id: id.clone(),
            change: "unchanged".into(),
            state: "current".into(),
            selected: true,
            ..Default::default()
        })
        .collect()
}

/// `itemStateLabel`：7 个 state 文案。
pub fn channel_item_state_label(locale: Locale, state: &str) -> String {
    let key = match state {
        "current" => "ch.statusCurrent",
        "available" => "ch.statusAvailable",
        "applied" => "ch.statusApplied",
        "blocked" => "ch.statusBlocked",
        "failed" => "ch.statusFailed",
        "notification" => "ch.statusNotification",
        "removed_from_channel" => "ch.statusRemoved",
        _ => "ch.statusCurrent",
    };
    ct(locale, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_view_labels_and_ids() {
        assert_eq!(channels_item_id(42), "channels-item-42");
        assert_eq!(auto_update_label(Locale::En, true), ct(Locale::En, "ch.autoUpdateOn"));
        assert_eq!(auto_update_label(Locale::En, false), ct(Locale::En, "ch.autoUpdateOff"));
        let title = inbox_title(Locale::En, 2);
        assert!(title.contains('2'), "got {title}");
        assert!(channels_list_empty(0));
        assert!(!channels_list_empty(1));
    }

    #[test]
    fn channel_skill_items_fallbacks_to_selected_ids_and_state_labels() {
        use crate::pages::my_skills::channels_types::{
            ChannelSubscriptionView, LocalSubscriptionRecord,
        };
        let entry = ChannelListEntry {
            subscription: Some(LocalSubscriptionRecord {
                view: ChannelSubscriptionView {
                    selected_skill_ids: vec!["s1".into()],
                    ..Default::default()
                },
                ..Default::default()
            }),
            ..Default::default()
        };
        let items = channel_skill_items(&entry);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "s1");
        assert_eq!(items[0].state, "current");
        assert_eq!(channel_item_state_label(Locale::En, "blocked"), ct(Locale::En, "ch.statusBlocked"));
        assert_eq!(channel_item_state_label(Locale::En, "removed_from_channel"), ct(Locale::En, "ch.statusRemoved"));
        assert!(channel_skill_items(&ChannelListEntry::default()).is_empty());
    }
}
