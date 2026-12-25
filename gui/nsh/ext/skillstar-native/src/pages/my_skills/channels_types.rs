//! 共享频道域 JSON 形状。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
pub enum SharedChannelRole {
    Owner,
    Publisher,
    Subscriber,
}

impl SharedChannelRole {
#[allow(dead_code, reason = "Kit 同形（Kit 里 pages 是公开模块、不报未使用）；这里产品和单测都没有人调，原样搬来保持与 Kit 一致")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Publisher => "publisher",
            Self::Subscriber => "subscriber",
        }
    }
    #[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn parse(text: &str) -> Self {
        match text {
            "owner" => Self::Owner,
            "publisher" => Self::Publisher,
            _ => Self::Subscriber,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/channels_types.rs 里同样无人调）；原样搬来保持与 Kit 一致")]
pub enum SharedChannelStatus {
    AwaitingAppInstallation,
    AwaitingInvitationAcceptance,
    Active,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedChannelDescriptor {
    pub descriptor_version: u64,
    pub repository_id: u64,
    pub organization_id: u64,
    pub owner: String,
    pub name: String,
    pub html_url: String,
    pub clone_url: String,
    pub role: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelReleaseTarget {
    pub revision: u64,
    pub tag_name: String,
    pub commit_sha: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelAutoUpdateState {
    pub enabled: bool,
    pub last_run_at: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelSubscriptionRemoteState {
    pub status: String,
    pub checked_at: Option<String>,
    pub message: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelSkillPin {
    pub skill_id: String,
    pub target: ChannelReleaseTarget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "Kit 同形（Kit 的 pages/my_skills/channels_types.rs 里产品同样无人调）；这里只有单测读一个变体的字符串口径")]
pub enum ChannelUpdateItemState {
    Current,
    Available,
    Applied,
    Blocked,
    Failed,
    Notification,
    RemovedFromChannel,
}

impl ChannelUpdateItemState {
#[allow(dead_code, reason = "只有单测在用；Kit 里 pages 是公开模块、不报未使用，这里原样搬来")]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Available => "available",
            Self::Applied => "applied",
            Self::Blocked => "blocked",
            Self::Failed => "failed",
            Self::Notification => "notification",
            Self::RemovedFromChannel => "removed_from_channel",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelUpdateItem {
    pub id: String,
    pub change: String,
    pub state: String,
    pub selected: bool,
    pub from_content_hash: Option<String>,
    pub to_content_hash: Option<String>,
    pub block_reason: Option<String>,
    pub suggested_local_name: Option<String>,
    pub error: Option<String>,
    pub pinned_target: Option<ChannelReleaseTarget>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GithubUserRef {
    pub id: u64,
    pub login: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelUpdateSnapshot {
    pub target: ChannelReleaseTarget,
    pub title: String,
    pub notes: String,
    pub publisher: GithubUserRef,
    pub published_at: String,
    pub checked_at: String,
    pub status: String,
    pub acknowledgement_required: bool,
    pub items: Vec<ChannelUpdateItem>,
    pub check_error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelSubscriptionView {
    pub schema_version: u64,
    pub descriptor_version: u64,
    pub repository_id: u64,
    pub organization_id: Option<u64>,
    pub target: Option<ChannelReleaseTarget>,
    pub selected_skill_ids: Vec<String>,
    pub auto_update: ChannelAutoUpdateState,
    pub remote_state: ChannelSubscriptionRemoteState,
    pub read_only: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalSubscriptionRecord {
    pub view: ChannelSubscriptionView,
    pub update_snapshot: Option<ChannelUpdateSnapshot>,
    pub pins: Vec<ChannelSkillPin>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalChannelsSnapshot {
    pub channels: Vec<SharedChannelDescriptor>,
    pub subscriptions: Vec<LocalSubscriptionRecord>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitHubOrgSummary {
    pub id: u64,
    pub login: String,
    pub viewer_is_admin: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegistrationCandidateRepo {
    pub repository_id: u64,
    pub owner: String,
    pub name: String,
    pub role: String,
    pub already_registered: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegistrationScanRepository {
    pub repository_id: u64,
    pub organization_id: u64,
    pub owner: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegistrationScanSkill {
    pub id: String,
    pub relative_dir: String,
    pub name: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegistrationScanPreview {
    pub session_id: String,
    pub repository: RegistrationScanRepository,
    pub total_files: u64,
    pub unclassified_files: Vec<String>,
    pub skills: Vec<RegistrationScanSkill>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublishPreviewSkill {
    pub id: String,
    pub status: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublishPreview {
    pub session_id: String,
    pub repository_id: u64,
    pub tag_name: String,
    pub commit_sha: String,
    pub skills: Vec<PublishPreviewSkill>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelMemberRecord {
    pub user: GithubUserRef,
    pub role: String,
    pub github_role_name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelInvitationRecord {
    pub id: u64,
    pub invitee: Option<GithubUserRef>,
    pub role: String,
    pub status: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelMembershipSnapshot {
    pub members: Vec<ChannelMemberRecord>,
    pub invitations: Vec<ChannelInvitationRecord>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InboxInvitation {
    pub id: u64,
    pub repository_id: u64,
    pub owner: String,
    pub repository_name: String,
    pub inviter: Option<GithubUserRef>,
    pub effective_role: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelReviewSkill {
    pub id: String,
    pub status: String,
    pub relative_dir: Option<String>,
    pub content_hash: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelReview {
    pub repository_id: u64,
    pub target: ChannelReleaseTarget,
    pub title: String,
    pub notes: String,
    pub publisher: GithubUserRef,
    pub skills: Vec<ChannelReviewSkill>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RollbackTargetItem {
    pub target: ChannelReleaseTarget,
    pub title: String,
    pub published_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DivergenceChoice {
    Preserve { local_name: String },
    Discard,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillUpdateResolutionInput {
    pub skill_id: String,
    pub resolution: DivergenceChoice,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelMarketplaceExportResult {
    pub root: String,
    pub repository_id: u64,
    pub revision: u64,
    pub plugin_names: Vec<String>,
    pub files: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActiveModal {
    Create,
    Register,
    Review { repository_id: u64 },
    Publish { repository_id: u64 },
    Members { repository_id: u64 },
    Rollback { repository_id: u64, skill_id: String },
    ConvertLocal { repository_id: u64, skill_id: String, revoked: bool },
    ExportMarketplace { repository_id: u64 },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelListEntry {
    pub repository_id: u64,
    pub descriptor: Option<SharedChannelDescriptor>,
    pub subscription: Option<LocalSubscriptionRecord>,
    pub display_name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_and_item_state_wire_strings() {
        assert_eq!(SharedChannelRole::parse("owner"), SharedChannelRole::Owner);
        assert_eq!(SharedChannelRole::parse("x"), SharedChannelRole::Subscriber);
        assert_eq!(ChannelUpdateItemState::RemovedFromChannel.as_str(), "removed_from_channel");
    }

    #[test]
    fn descriptors_round_trip_default_shapes() {
        let descriptor = SharedChannelDescriptor { owner: "o".into(), ..Default::default() };
        let snapshot = LocalChannelsSnapshot { channels: vec![descriptor], ..Default::default() };
        assert_eq!(snapshot.channels.len(), 1);
        let entry = ChannelListEntry { repository_id: 9, ..Default::default() };
        assert_eq!(entry.repository_id, 9);
        assert_eq!(ActiveModal::Create, ActiveModal::Create);
    }
}
