//! 共享频道页实体字段 + 条目合并/选中。

use std::collections::BTreeMap;

use crate::i18n::Locale;
use crate::pages::my_skills::channels_strings::ctf;
use crate::pages::my_skills::channels_types::{
    ActiveModal, ChannelListEntry, ChannelMembershipSnapshot, ChannelReview, ChannelUpdateSnapshot,
    DivergenceChoice, GitHubOrgSummary, InboxInvitation, LocalChannelsSnapshot, PublishPreview,
    RegistrationCandidateRepo, RegistrationScanPreview, RollbackTargetItem,
    SkillUpdateResolutionInput,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChannelsState {
    pub snapshot: LocalChannelsSnapshot,
    pub inbox: Vec<InboxInvitation>,
    pub selected_repo_id: Option<u64>,
    pub loading: bool,
    pub busy_key: Option<String>,
    pub error_message: Option<String>,
    pub resolutions: BTreeMap<String, DivergenceChoice>,
    pub modal: Option<ActiveModal>,
    pub modal_busy: bool,
    pub committing: bool,
    pub modal_epoch: u64,
    pub inbox_epoch: u64,
    pub preview_session: Option<String>,
    pub modal_error: Option<String>,
    pub orgs: Vec<GitHubOrgSummary>,
    pub create_org: String,
    pub create_name: String,
    pub create_desc: String,
    pub register_org_id: Option<u64>,
    pub register_candidates: Vec<RegistrationCandidateRepo>,
    pub register_preview: Option<RegistrationScanPreview>,
    pub review_data: Option<ChannelReview>,
    pub review_selected: BTreeMap<String, bool>,
    pub publish_preview_data: Option<PublishPreview>,
    pub publish_title: String,
    pub publish_notes: String,
    pub membership_data: Option<ChannelMembershipSnapshot>,
    pub invite_username: String,
    pub invite_role: String,
    pub rollback_targets: Vec<RollbackTargetItem>,
    pub rollback_revision: Option<u64>,
    pub rollback_divergence: String,
    pub convert_local_name: String,
    pub export_out_dir: String,
}

impl ChannelsState {
    /// `combinedEntries`：descriptor 表 + subscription 合并，缺 descriptor 用 repoId 文案。
    pub fn combined_entries(&self, locale: Locale) -> Vec<ChannelListEntry> {
        let mut out: Vec<ChannelListEntry> = Vec::new();
        for channel in &self.snapshot.channels {
            out.push(ChannelListEntry {
                repository_id: channel.repository_id,
                descriptor: Some(channel.clone()),
                subscription: None,
                display_name: format!("{}/{}", channel.owner, channel.name),
            });
        }
        for subscription in &self.snapshot.subscriptions {
            let id = subscription.view.repository_id;
            if let Some(existing) = out.iter_mut().find(|entry| entry.repository_id == id) {
                existing.subscription = Some(subscription.clone());
            } else {
                out.push(ChannelListEntry {
                    repository_id: id,
                    descriptor: None,
                    subscription: Some(subscription.clone()),
                    display_name: ctf(locale, "ch.repoId", &[("id", &id.to_string())]),
                });
            }
        }
        out
    }

    /// `selectedEntry`：空列表 null；找不到选中 id 时回落第一条。
    pub fn selected_entry(&self, locale: Locale) -> Option<ChannelListEntry> {
        let list = self.combined_entries(locale);
        if list.is_empty() {
            return None;
        }
        if let Some(id) = self.selected_repo_id
            && let Some(entry) = list.iter().find(|entry| entry.repository_id == id)
        {
            return Some(entry.clone());
        }
        list.into_iter().next()
    }

    /// `refreshLocalSnapshot` 的成功分支：换 snapshot、清错、修选中 id。
    pub fn apply_local_snapshot(&mut self, next: LocalChannelsSnapshot, locale: Locale) {
        // A decision to discard local changes only covers the reviewed snapshot.
        self.resolutions.clear();
        self.snapshot = next;
        self.error_message = None;
        let list = self.combined_entries(locale);
        if !list.is_empty()
            && !list
                .iter()
                .any(|entry| Some(entry.repository_id) == self.selected_repo_id)
        {
            self.selected_repo_id = Some(list[0].repository_id);
        }
    }

    /// `handleError` 的主干：AUTH_REQUIRED 前缀剥掉后仍是文案。
    pub fn handle_error_message(raw: &str) -> (String, bool) {
        if let Some(rest) = raw.strip_prefix("AUTH_REQUIRED:") {
            (rest.trim_start().to_string(), true)
        } else {
            (raw.to_string(), false)
        }
    }

    /// `closeModal`：清 modal/busy/error 与两个 preview。
    pub fn close_modal(&mut self) {
        self.modal_epoch = self.modal_epoch.wrapping_add(1);
        self.preview_session = None;
        self.committing = false;
        self.modal = None;
        self.modal_busy = false;
        self.modal_error = None;
        self.register_preview = None;
        self.publish_preview_data = None;
    }
}

/// `${repoId}:${skillId}` 的 resolution 键。
pub fn resolution_key(repo_id: u64, skill_id: &str) -> String {
    format!("{repo_id}:{skill_id}")
}

/// `openReviewModal` 的初始勾选：removed 之外默认全选。
pub fn initial_review_selection(review: &ChannelReview) -> BTreeMap<String, bool> {
    let mut selection = BTreeMap::new();
    for skill in &review.skills {
        if skill.status != "removed" {
            selection.insert(skill.id.clone(), true);
        }
    }
    selection
}

/// `confirmSubscribe` 的 selectedIds：未 removed 且勾选框 === true。
pub fn selected_review_ids(
    review: &ChannelReview,
    selected: &BTreeMap<String, bool>,
) -> Vec<String> {
    review
        .skills
        .iter()
        .filter(|skill| skill.status != "removed" && selected.get(&skill.id) == Some(&true))
        .map(|skill| skill.id.clone())
        .collect()
}

/// `applyUpdates` 的前置：blocked 项必须都有 resolution，否则 `ch.conflictNeedsChoice`。
pub fn apply_update_resolutions(
    repo_id: u64,
    update_snap: &ChannelUpdateSnapshot,
    resolutions: &BTreeMap<String, DivergenceChoice>,
) -> Result<Vec<SkillUpdateResolutionInput>, &'static str> {
    let mut inputs = Vec::new();
    for item in update_snap
        .items
        .iter()
        .filter(|item| item.state == "blocked")
    {
        let Some(choice) = resolutions.get(&resolution_key(repo_id, &item.id)) else {
            return Err("ch.conflictNeedsChoice");
        };
        inputs.push(SkillUpdateResolutionInput {
            skill_id: item.id.clone(),
            resolution: choice.clone(),
        });
    }
    Ok(inputs)
}

/// `confirmPublish`：标题 trim 后空则回落到 preview.tag_name。
pub fn confirm_publish_title(preview: &PublishPreview, title: &str) -> String {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        preview.tag_name.clone()
    } else {
        trimmed.to_string()
    }
}

/// `submitCreate` 的前置：org 与 name 都非空（trim 后）。
pub fn can_submit_create(org: &str, name: &str) -> bool {
    !org.trim().is_empty() && !name.trim().is_empty()
}

impl ChannelsState {
    pub fn set_resolution(&mut self, repo_id: u64, skill_id: &str, choice: DivergenceChoice) {
        self.resolutions
            .insert(resolution_key(repo_id, skill_id), choice);
    }

    pub fn get_resolution(&self, repo_id: u64, skill_id: &str) -> Option<&DivergenceChoice> {
        self.resolutions.get(&resolution_key(repo_id, skill_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::my_skills::channels_types::{
        ChannelSubscriptionView, LocalSubscriptionRecord, SharedChannelDescriptor,
    };

    fn state_with() -> ChannelsState {
        let mut state = ChannelsState::default();
        state.snapshot.channels = vec![SharedChannelDescriptor {
            repository_id: 1,
            owner: "o".into(),
            name: "n".into(),
            ..Default::default()
        }];
        state.snapshot.subscriptions = vec![LocalSubscriptionRecord {
            view: ChannelSubscriptionView {
                repository_id: 1,
                ..Default::default()
            },
            ..Default::default()
        }];
        state
    }

    #[test]
    fn combined_entries_merges_descriptor_and_subscription() {
        let state = state_with();
        let entries = state.combined_entries(Locale::En);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].display_name, "o/n");
        assert!(entries[0].subscription.is_some());
    }

    #[test]
    fn selected_entry_falls_back_to_first_and_subscription_only_uses_repo_id_text() {
        let mut state = state_with();
        state.snapshot.channels.clear();
        state.snapshot.subscriptions[0].view.repository_id = 7;
        let entry = state.selected_entry(Locale::En).unwrap();
        assert_eq!(entry.repository_id, 7);
        assert!(!entry.display_name.is_empty());
    }

    #[test]
    fn apply_snapshot_repairs_selection_and_error_strips_auth_prefix() {
        let mut state = state_with();
        state.selected_repo_id = Some(99);
        state.apply_local_snapshot(state.snapshot.clone(), Locale::En);
        assert_eq!(state.selected_repo_id, Some(1));
        assert_eq!(
            ChannelsState::handle_error_message("AUTH_REQUIRED: x"),
            ("x".to_string(), true)
        );
    }

    #[test]
    fn review_selection_and_apply_update_resolutions_follow_the_ts_rules() {
        let review = ChannelReview {
            skills: vec![
                crate::pages::my_skills::channels_types::ChannelReviewSkill {
                    id: "a".into(),
                    status: "active".into(),
                    ..Default::default()
                },
                crate::pages::my_skills::channels_types::ChannelReviewSkill {
                    id: "r".into(),
                    status: "removed".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let selection = initial_review_selection(&review);
        assert!(selection.get("a") == Some(&true));
        assert!(!selection.contains_key("r"));
        assert_eq!(
            selected_review_ids(&review, &selection),
            vec!["a".to_string()]
        );

        let snap = ChannelUpdateSnapshot {
            items: vec![crate::pages::my_skills::channels_types::ChannelUpdateItem {
                id: "a".into(),
                state: "blocked".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(
            apply_update_resolutions(1, &snap, &BTreeMap::new()).unwrap_err(),
            "ch.conflictNeedsChoice"
        );
        let mut resolutions = BTreeMap::new();
        resolutions.insert(resolution_key(1, "a"), DivergenceChoice::Discard);
        assert_eq!(
            apply_update_resolutions(1, &snap, &resolutions)
                .unwrap()
                .len(),
            1
        );

        let preview = PublishPreview {
            tag_name: "v1".into(),
            ..Default::default()
        };
        assert_eq!(confirm_publish_title(&preview, "  "), "v1");
        assert_eq!(confirm_publish_title(&preview, " x "), "x");
        assert!(can_submit_create("o", "n"));
        assert!(!can_submit_create(" ", "n"));
    }
}
