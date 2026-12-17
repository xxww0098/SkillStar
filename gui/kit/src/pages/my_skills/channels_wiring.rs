//! channels 工作区真实动作桥 —— 把本地 on_click 主链接到 ss-app::channel_ops。
//!
//! `channels_workspace_view.rs` 原先把 21 个 on_click 全部只改 `this.channels.*`
//! 本地 state。本模块提供 [`ChannelsBridge`]（页面只依赖 trait，测试可注入假桥）
//! 与 [`RealChannelsBridge`]（走 `ss_app::channel_ops` 的 ss-channels production
//! facade）；`channels_wiring_actions.rs` 的 `run_channels_*` 是页面动作。
//! 产品入口由 `actions::wire_real_actions` 调 [`wire_channels`] 注入。

use std::rc::Rc;

use crate::pages::my_skills::channels_types::{
    ChannelAutoUpdateState, ChannelInvitationRecord, ChannelMarketplaceExportResult,
    ChannelMemberRecord, ChannelMembershipSnapshot, ChannelReleaseTarget, ChannelReview,
    ChannelReviewSkill, ChannelSkillPin, ChannelSubscriptionRemoteState, ChannelSubscriptionView,
    ChannelUpdateItem, ChannelUpdateSnapshot, DivergenceChoice, GitHubOrgSummary, GithubUserRef,
    InboxInvitation, LocalChannelsSnapshot, LocalSubscriptionRecord, PublishPreview,
    PublishPreviewSkill, RegistrationCandidateRepo, RegistrationScanPreview,
    RegistrationScanRepository, RegistrationScanSkill, RollbackTargetItem, SharedChannelDescriptor,
    SkillUpdateResolutionInput,
};
use crate::pages::my_skills::view::MySkillsPage;
use crate::sidebar_github::SidebarGitHubBridge as _;
use ss_app::channel_ops as channels_api;

/// `apply_update` 的回包（页面只用 snapshot 与应用计数）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelApplyUpdateOutcome {
    pub snapshot: ChannelUpdateSnapshot,
    pub applied_skill_ids: Vec<String>,
}

/// `rollback_skill` 的回包。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelSkillRollbackOutcome {
    pub snapshot: ChannelUpdateSnapshot,
    pub pin: ChannelSkillPin,
}

/// channels 工作区的域桥：本地快照 + 主链动作。
///
/// `Err` 都是页面要显示
/// 的文本（`AUTH_REQUIRED:` 前缀由 `ChannelsState::handle_error_message` 剥出
/// auth 过期态）。测试可注入假桥；`not_wired` 给未接能力一个统一兜底文本。
pub trait ChannelsBridge {
    /// Production calls use the application runtime. Test bridges can stay on the UI thread.
    fn worker(&self) -> Option<Box<dyn ChannelsBridge + Send>> {
        None
    }
    /// 本地频道/订阅只读快照（离线可用）。
    fn snapshot(&self) -> Result<LocalChannelsSnapshot, String>;
    /// 收件箱邀请列表。
    fn list_inbox(&self) -> Result<Vec<InboxInvitation>, String>;
    /// 逐频道自动升级开关：`set_channel_auto_update_enabled`。
    fn set_auto_update(
        &self,
        repository_id: u64,
        enabled: bool,
    ) -> Result<ChannelAutoUpdateState, String>;
    /// 检查更新：`ChannelSubscriptionFacade::check_update`。
    fn check_update(&self, repository_id: u64) -> Result<ChannelUpdateSnapshot, String>;
    /// 评审最新发布版：`ChannelSubscriptionFacade::review`。
    fn review_channel(&self, repository_id: u64) -> Result<ChannelReview, String>;
    /// 订阅已评审的 release：`ChannelSubscriptionFacade::subscribe`。
    fn subscribe_channel(
        &self,
        repository_id: u64,
        target: &ChannelReleaseTarget,
        selected_skill_ids: &[String],
    ) -> Result<ChannelReleaseTarget, String>;
    /// 接受邀请并导入频道：`ChannelMembershipFacade::accept`。
    fn accept_invitation(&self, invitation_id: u64) -> Result<SharedChannelDescriptor, String>;
    /// 拒绝邀请：`ChannelMembershipFacade::decline`。
    fn decline_invitation(&self, invitation_id: u64) -> Result<(), String>;
    /// 回滚目标列表：`list_skill_rollback_targets`。
    fn list_rollback_targets(
        &self,
        repository_id: u64,
        skill_id: &str,
    ) -> Result<Vec<RollbackTargetItem>, String>;
    /// 回滚：`rollback_skill`。
    fn rollback_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
        target: &ChannelReleaseTarget,
        resolution: Option<DivergenceChoice>,
    ) -> Result<ChannelSkillRollbackOutcome, String>;
    /// 发布预览：`ChannelPublicationFacade::preview`。
    fn publish_preview(
        &self,
        repository_id: u64,
        session_id: &str,
    ) -> Result<PublishPreview, String>;
    /// 发布：`ChannelPublicationFacade::publish` → tag_name。
    fn publish_release(&self, session_id: &str, title: &str, notes: &str)
    -> Result<String, String>;
    /// 取消发布 session：`ChannelPublicationFacade::cancel`。
    fn cancel_publish(&self, session_id: &str) -> bool;
    /// 导出 Claude Code 插件市场：`export_channel_marketplace`。
    fn export_marketplace(
        &self,
        repository_id: u64,
        out_dir: &str,
    ) -> Result<ChannelMarketplaceExportResult, String>;
    /// 应用更新：`ChannelSubscriptionFacade::apply_update`。
    fn apply_update(
        &self,
        repository_id: u64,
        target: &ChannelReleaseTarget,
        resolutions: &[SkillUpdateResolutionInput],
    ) -> Result<ChannelApplyUpdateOutcome, String>;
    /// 安装频道技能：`install_channel_skill`。
    fn install_channel_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
    ) -> Result<ChannelUpdateSnapshot, String>;
    /// 解除 skill 锁定并恢复跟随：`resume_following_skill`。
    fn resume_following_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
    ) -> Result<ChannelUpdateSnapshot, String>;
    /// 卸载已移除 skill：`uninstall_removed_skill`。
    fn uninstall_removed_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
        revoked: bool,
    ) -> Result<(), String>;
    /// 已移除/已撤权 skill 转为本地：`convert_removed_skill_to_local`。
    fn convert_removed_skill_to_local(
        &self,
        repository_id: u64,
        skill_id: &str,
        local_name: &str,
        revoked: bool,
    ) -> Result<Option<String>, String>;
    /// 成员与邀请快照：`ChannelMembershipFacade::list_membership`。
    fn list_membership(&self, repository_id: u64) -> Result<ChannelMembershipSnapshot, String>;
    /// 邀请成员：`ChannelMembershipFacade::invite`。
    fn invite_member(
        &self,
        repository_id: u64,
        username: &str,
        role: &str,
    ) -> Result<InvitationOutcome, String>;
    /// 取消待处理邀请。
    fn cancel_invitation(&self, repository_id: u64, invitation_id: u64) -> Result<(), String>;
    /// 重发待处理邀请。
    fn resend_invitation(
        &self,
        repository_id: u64,
        invitation_id: u64,
    ) -> Result<InvitationOutcome, String>;
    /// 撤销成员 direct collaborator。
    fn revoke_member(&self, repository_id: u64, username: &str) -> Result<Revocation, String>;
    /// 组织列表：`SharedChannelFacade::list_organizations`。
    fn list_organizations(&self) -> Result<Vec<GitHubOrgSummary>, String>;
    /// 创建频道。
    fn create_channel(
        &self,
        organization: &str,
        repository_name: &str,
        description: &str,
    ) -> Result<SharedChannelDescriptor, String>;
    /// 待完成的频道检查 App 安装并继续：`resume_channel`。
    fn resume_channel(&self, repository_id: u64) -> Result<SharedChannelDescriptor, String>;
    /// 已接受但待导入的频道重试：`resume_accepted_channel`。
    fn resume_accepted_channel(
        &self,
        repository_id: u64,
    ) -> Result<SharedChannelDescriptor, String>;
    /// 注册候选仓库列表。
    fn list_registration_candidates(
        &self,
        organization_id: u64,
    ) -> Result<Vec<RegistrationCandidateRepo>, String>;
    /// 扫描已有仓库。
    fn scan_existing_repo(
        &self,
        organization_id: u64,
        repository_id: u64,
        session_id: &str,
    ) -> Result<RegistrationScanPreview, String>;
    /// 确认注册。
    fn confirm_registration(&self, session_id: &str) -> Result<SharedChannelDescriptor, String>;
    /// 取消注册 session。
    fn cancel_registration(&self, session_id: &str) -> bool;

    /// 未接线能力的兜底：测试假桥只需覆写自己用到的方法。
    fn not_wired(&self) -> Result<(), String> {
        Err("channels bridge: this action is not wired yet".to_string())
    }
}

macro_rules! enum_text {
    ($value:expr) => {
        serde_json::to_value($value)
            .ok()
            .and_then(|value| value.as_str().map(str::to_string))
            .unwrap_or_default()
    };
}

fn page_target(target: &channels_api::ChannelReleaseTarget) -> ChannelReleaseTarget {
    ChannelReleaseTarget {
        revision: target.revision,
        tag_name: target.tag_name.clone(),
        commit_sha: target.commit_sha.clone(),
    }
}

fn domain_target(target: &ChannelReleaseTarget) -> channels_api::ChannelReleaseTarget {
    channels_api::ChannelReleaseTarget {
        revision: target.revision,
        tag_name: target.tag_name.clone(),
        commit_sha: target.commit_sha.clone(),
    }
}

fn page_descriptor(descriptor: &channels_api::SharedChannelDescriptor) -> SharedChannelDescriptor {
    SharedChannelDescriptor {
        descriptor_version: descriptor.descriptor_version as u64,
        repository_id: descriptor.repository_id,
        organization_id: descriptor.organization_id,
        owner: descriptor.owner.clone(),
        name: descriptor.name.clone(),
        html_url: descriptor.html_url.clone(),
        clone_url: descriptor.clone_url.clone(),
        role: enum_text!(&descriptor.role),
        status: enum_text!(&descriptor.status),
        created_at: descriptor.created_at.clone(),
        updated_at: descriptor.updated_at.clone(),
    }
}

fn page_auto_update_state(state: &channels_api::ChannelAutoUpdateState) -> ChannelAutoUpdateState {
    let last_run = state.last_run.as_ref();
    ChannelAutoUpdateState {
        enabled: state.enabled,
        last_run_at: last_run.and_then(|run| {
            run.completed_at
                .clone()
                .or_else(|| Some(run.started_at.clone()))
        }),
        last_error: last_run.and_then(|run| run.error.clone()),
    }
}

fn page_remote_state(
    state: &channels_api::ChannelSubscriptionRemoteState,
) -> ChannelSubscriptionRemoteState {
    ChannelSubscriptionRemoteState {
        status: enum_text!(&state.status),
        checked_at: state.checked_at.clone(),
        message: state.message.clone(),
    }
}

fn page_update_item(item: &channels_api::ChannelUpdateItem) -> ChannelUpdateItem {
    ChannelUpdateItem {
        id: item.id.clone(),
        change: enum_text!(&item.change),
        state: enum_text!(&item.state),
        selected: item.selected,
        from_content_hash: item.from_content_hash.clone(),
        to_content_hash: item.to_content_hash.clone(),
        block_reason: item.block_reason.as_ref().map(|reason| enum_text!(reason)),
        suggested_local_name: item.suggested_local_name.clone(),
        error: item.error.clone(),
        pinned_target: item.pinned_target.as_ref().map(page_target),
    }
}

fn page_update_snapshot(snapshot: &channels_api::ChannelUpdateSnapshot) -> ChannelUpdateSnapshot {
    ChannelUpdateSnapshot {
        target: page_target(&snapshot.target),
        title: snapshot.title.clone(),
        notes: snapshot.notes.clone(),
        publisher: GithubUserRef {
            id: snapshot.publisher.id,
            login: snapshot.publisher.login.clone(),
        },
        published_at: snapshot.published_at.clone(),
        checked_at: snapshot.checked_at.clone(),
        status: enum_text!(&snapshot.status),
        acknowledgement_required: snapshot.acknowledgement_required,
        items: snapshot.items.iter().map(page_update_item).collect(),
        check_error: snapshot.check_error.clone(),
    }
}

fn page_subscription_view(view: &channels_api::ChannelSubscriptionView) -> ChannelSubscriptionView {
    ChannelSubscriptionView {
        schema_version: view.schema_version as u64,
        descriptor_version: view.descriptor_version as u64,
        repository_id: view.repository_id,
        organization_id: view.organization_id,
        target: view.target.as_ref().map(page_target),
        selected_skill_ids: view.selected_skill_ids.clone(),
        auto_update: page_auto_update_state(&view.auto_update),
        remote_state: page_remote_state(&view.remote_state),
        read_only: view.read_only,
    }
}

fn page_pin(pin: &channels_api::ChannelSkillPin) -> ChannelSkillPin {
    ChannelSkillPin {
        skill_id: pin.skill_id.clone(),
        target: page_target(&pin.target),
    }
}

fn page_local_subscription(
    record: &channels_api::LocalSubscriptionRecord,
) -> LocalSubscriptionRecord {
    LocalSubscriptionRecord {
        view: page_subscription_view(&record.view),
        update_snapshot: record.update_snapshot.as_ref().map(page_update_snapshot),
        pins: record.pins.iter().map(page_pin).collect(),
    }
}

fn page_local_snapshot(snapshot: &channels_api::LocalChannelsSnapshot) -> LocalChannelsSnapshot {
    LocalChannelsSnapshot {
        channels: snapshot.channels.iter().map(page_descriptor).collect(),
        subscriptions: snapshot
            .subscriptions
            .iter()
            .map(page_local_subscription)
            .collect(),
    }
}

fn page_org(org: &channels_api::GitHubOrganization) -> GitHubOrgSummary {
    GitHubOrgSummary {
        id: org.id,
        login: org.login.clone(),
        viewer_is_admin: org.viewer_is_admin,
    }
}

fn page_candidate(
    candidate: &channels_api::ExistingChannelRepositoryCandidate,
) -> RegistrationCandidateRepo {
    RegistrationCandidateRepo {
        repository_id: candidate.repository_id,
        owner: candidate.owner.clone(),
        name: candidate.name.clone(),
        role: enum_text!(&candidate.role),
        already_registered: candidate.already_registered,
    }
}

fn page_scan_preview(
    preview: &channels_api::ExistingChannelScanPreview,
) -> RegistrationScanPreview {
    RegistrationScanPreview {
        session_id: preview.session_id.clone(),
        repository: RegistrationScanRepository {
            repository_id: preview.repository.repository_id,
            organization_id: preview.repository.organization_id,
            owner: preview.repository.owner.clone(),
            name: preview.repository.name.clone(),
        },
        total_files: preview.total_files,
        unclassified_files: preview.non_skill_files.clone(),
        skills: preview
            .skills
            .iter()
            .map(|skill| RegistrationScanSkill {
                id: skill.id.clone(),
                relative_dir: skill.folder_path.clone(),
                name: Some(skill.description.clone()),
            })
            .collect(),
    }
}

fn page_publish_preview(preview: &channels_api::ChannelPublishPreview) -> PublishPreview {
    PublishPreview {
        session_id: preview.session_id.clone(),
        repository_id: preview.repository_id,
        tag_name: preview.tag_name.clone(),
        commit_sha: preview.commit_sha.clone(),
        skills: preview
            .changes
            .iter()
            .map(|skill| PublishPreviewSkill {
                id: skill.id.clone(),
                status: enum_text!(&skill.status),
            })
            .collect(),
    }
}

fn page_user_from_identity(user: &channels_api::ChannelMemberIdentity) -> GithubUserRef {
    GithubUserRef {
        id: user.id,
        login: user.login.clone(),
    }
}

fn page_membership(
    snapshot: &channels_api::ChannelMembershipSnapshot,
) -> ChannelMembershipSnapshot {
    ChannelMembershipSnapshot {
        members: snapshot
            .members
            .iter()
            .map(|member| ChannelMemberRecord {
                user: page_user_from_identity(&member.user),
                role: enum_text!(&member.role),
                github_role_name: member.github_role_name.clone(),
            })
            .collect(),
        invitations: snapshot
            .invitations
            .iter()
            .map(|invitation| ChannelInvitationRecord {
                id: invitation.id,
                invitee: invitation.invitee.as_ref().map(page_user_from_identity),
                role: enum_text!(&invitation.role),
                status: enum_text!(&invitation.status),
            })
            .collect(),
    }
}

fn page_inbox_invitation(invitation: &channels_api::ChannelInvitation) -> InboxInvitation {
    InboxInvitation {
        id: invitation.id,
        repository_id: invitation.repository_id,
        owner: invitation.owner.clone(),
        repository_name: invitation.repository_name.clone(),
        inviter: invitation.inviter.as_ref().map(page_user_from_identity),
        effective_role: enum_text!(&invitation.effective_role),
    }
}

fn page_review(review: &channels_api::ChannelSubscriptionReview) -> ChannelReview {
    ChannelReview {
        repository_id: review.channel.repository_id,
        target: page_target(&review.target),
        title: review.title.clone(),
        notes: review.notes.clone(),
        publisher: GithubUserRef {
            id: review.publisher.id,
            login: review.publisher.login.clone(),
        },
        skills: review
            .skills
            .iter()
            .map(|skill| ChannelReviewSkill {
                id: skill.id.clone(),
                status: "active".to_string(),
                relative_dir: Some(skill.content_root.clone()),
                content_hash: Some(skill.content_hash.clone()),
            })
            .collect(),
    }
}

fn page_rollback_target(target: &channels_api::ChannelSkillRollbackTarget) -> RollbackTargetItem {
    RollbackTargetItem {
        target: page_target(&target.target),
        title: target.title.clone(),
        published_at: target.published_at.clone(),
    }
}

fn page_export(result: channels_api::ChannelMarketplaceExport) -> ChannelMarketplaceExportResult {
    ChannelMarketplaceExportResult {
        root: result.root.to_string_lossy().into_owned(),
        repository_id: result.repository_id,
        revision: result.revision,
        plugin_names: result.plugin_names,
        files: result.files,
    }
}

fn domain_resolution(choice: &DivergenceChoice) -> channels_api::LocalDivergenceResolution {
    match choice {
        DivergenceChoice::Preserve { local_name } => {
            channels_api::LocalDivergenceResolution::Preserve {
                local_name: local_name.clone(),
            }
        }
        DivergenceChoice::Discard => channels_api::LocalDivergenceResolution::Discard,
    }
}

fn format_error(error: channels_api::SharedChannelError) -> String {
    if error.code == channels_api::SharedChannelErrorCode::NotAuthenticated {
        format!("AUTH_REQUIRED: {}", error.message)
    } else {
        error.message
    }
}

// Calls are made inside the application's Tokio blocking pool.
fn block_on_tokio<F: std::future::Future>(future: F) -> F::Output {
    futures::executor::block_on(future)
}

pub struct InvitationOutcome {
    pub username: String,
    pub status: String,
}

impl From<channels_api::ChannelInvitationAction> for InvitationOutcome {
    fn from(action: channels_api::ChannelInvitationAction) -> Self {
        Self {
            username: action.username,
            status: enum_text!(action.status),
        }
    }
}

#[derive(Default)]
pub struct Revocation {
    pub username: String,
    pub status: String,
    pub role: Option<String>,
    pub source: Option<String>,
}

/// `ss_app::channel_ops` 的生产实现（ss-channels facade 的 production 入口）。
pub struct RealChannelsBridge;

impl ChannelsBridge for RealChannelsBridge {
    fn worker(&self) -> Option<Box<dyn ChannelsBridge + Send>> {
        Some(Box::new(Self))
    }
    fn snapshot(&self) -> Result<LocalChannelsSnapshot, String> {
        let snapshot = channels_api::local_channels_snapshot().map_err(format_error)?;
        Ok(page_local_snapshot(&snapshot))
    }

    fn list_inbox(&self) -> Result<Vec<InboxInvitation>, String> {
        let facade = channels_api::membership_facade().map_err(format_error)?;
        let invitations = block_on_tokio(facade.list_inbox()).map_err(format_error)?;
        Ok(invitations.iter().map(page_inbox_invitation).collect())
    }

    fn set_auto_update(
        &self,
        repository_id: u64,
        enabled: bool,
    ) -> Result<ChannelAutoUpdateState, String> {
        let state = block_on_tokio(channels_api::set_channel_auto_update_enabled(
            repository_id,
            enabled,
        ))
        .map_err(format_error)?;
        Ok(page_auto_update_state(&state))
    }

    fn check_update(&self, repository_id: u64) -> Result<ChannelUpdateSnapshot, String> {
        let facade = channels_api::subscription_facade().map_err(format_error)?;
        let snapshot = block_on_tokio(facade.check_update(repository_id)).map_err(format_error)?;
        Ok(page_update_snapshot(&snapshot))
    }

    fn review_channel(&self, repository_id: u64) -> Result<ChannelReview, String> {
        let facade = channels_api::subscription_facade().map_err(format_error)?;
        let review = block_on_tokio(facade.review(repository_id)).map_err(format_error)?;
        Ok(page_review(&review))
    }

    fn subscribe_channel(
        &self,
        repository_id: u64,
        target: &ChannelReleaseTarget,
        selected_skill_ids: &[String],
    ) -> Result<ChannelReleaseTarget, String> {
        let facade = channels_api::subscription_facade().map_err(format_error)?;
        let request = channels_api::SubscribeChannelRequest {
            repository_id,
            target: domain_target(target),
            selected_skill_ids: selected_skill_ids.to_vec(),
        };
        let subscription = block_on_tokio(facade.subscribe(request)).map_err(format_error)?;
        Ok(page_target(&subscription.target))
    }

    fn accept_invitation(&self, invitation_id: u64) -> Result<SharedChannelDescriptor, String> {
        let facade = channels_api::membership_facade().map_err(format_error)?;
        let descriptor = block_on_tokio(facade.accept(invitation_id)).map_err(format_error)?;
        Ok(page_descriptor(&descriptor))
    }

    fn decline_invitation(&self, invitation_id: u64) -> Result<(), String> {
        let facade = channels_api::membership_facade().map_err(format_error)?;
        block_on_tokio(facade.decline(invitation_id)).map_err(format_error)?;
        Ok(())
    }

    fn list_rollback_targets(
        &self,
        repository_id: u64,
        skill_id: &str,
    ) -> Result<Vec<RollbackTargetItem>, String> {
        let facade = channels_api::subscription_facade().map_err(format_error)?;
        let targets = block_on_tokio(facade.list_skill_rollback_targets(repository_id, skill_id))
            .map_err(format_error)?;
        Ok(targets.iter().map(page_rollback_target).collect())
    }

    fn rollback_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
        target: &ChannelReleaseTarget,
        resolution: Option<DivergenceChoice>,
    ) -> Result<ChannelSkillRollbackOutcome, String> {
        let facade = channels_api::subscription_facade().map_err(format_error)?;
        let request = channels_api::RollbackChannelSkillRequest {
            repository_id,
            skill_id: skill_id.to_string(),
            target: domain_target(target),
            resolution: resolution.as_ref().map(domain_resolution),
        };
        let result = block_on_tokio(facade.rollback_skill(request)).map_err(format_error)?;
        Ok(ChannelSkillRollbackOutcome {
            snapshot: page_update_snapshot(&result.snapshot),
            pin: page_pin(&result.pin),
        })
    }

    fn publish_preview(
        &self,
        repository_id: u64,
        session_id: &str,
    ) -> Result<PublishPreview, String> {
        let facade = channels_api::publication_facade().map_err(format_error)?;
        let preview = block_on_tokio(facade.preview(repository_id, session_id.to_string()))
            .map_err(format_error)?;
        Ok(page_publish_preview(&preview))
    }

    fn publish_release(
        &self,
        session_id: &str,
        title: &str,
        notes: &str,
    ) -> Result<String, String> {
        let facade = channels_api::publication_facade().map_err(format_error)?;
        let result =
            block_on_tokio(facade.publish(session_id, title.to_string(), notes.to_string()))
                .map_err(format_error)?;
        Ok(result.manifest.tag_name)
    }

    fn cancel_publish(&self, session_id: &str) -> bool {
        channels_api::cancel_publish_preview(session_id)
    }

    fn export_marketplace(
        &self,
        repository_id: u64,
        out_dir: &str,
    ) -> Result<ChannelMarketplaceExportResult, String> {
        let result =
            channels_api::export_channel_marketplace(repository_id, std::path::Path::new(out_dir))
                .map_err(format_error)?;
        Ok(page_export(result))
    }

    fn apply_update(
        &self,
        repository_id: u64,
        target: &ChannelReleaseTarget,
        resolutions: &[SkillUpdateResolutionInput],
    ) -> Result<ChannelApplyUpdateOutcome, String> {
        let facade = channels_api::subscription_facade().map_err(format_error)?;
        let request = channels_api::ApplyChannelUpdateRequest {
            repository_id,
            target: domain_target(target),
            resolutions: resolutions
                .iter()
                .map(|input| channels_api::ChannelSkillUpdateResolution {
                    skill_id: input.skill_id.clone(),
                    resolution: domain_resolution(&input.resolution),
                })
                .collect(),
        };
        let result = block_on_tokio(facade.apply_update(request)).map_err(format_error)?;
        Ok(ChannelApplyUpdateOutcome {
            snapshot: page_update_snapshot(&result.snapshot),
            applied_skill_ids: result.applied_skill_ids,
        })
    }

    fn install_channel_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
    ) -> Result<ChannelUpdateSnapshot, String> {
        let facade = channels_api::subscription_facade().map_err(format_error)?;
        let result = block_on_tokio(facade.install_channel_skill(repository_id, skill_id))
            .map_err(format_error)?;
        Ok(page_update_snapshot(&result.snapshot))
    }

    fn resume_following_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
    ) -> Result<ChannelUpdateSnapshot, String> {
        let facade = channels_api::subscription_facade().map_err(format_error)?;
        let snapshot = block_on_tokio(facade.resume_following_skill(repository_id, skill_id))
            .map_err(format_error)?;
        Ok(page_update_snapshot(&snapshot))
    }

    fn uninstall_removed_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
        revoked: bool,
    ) -> Result<(), String> {
        let facade = channels_api::subscription_facade().map_err(format_error)?;
        if revoked {
            block_on_tokio(facade.uninstall_revoked_skill(repository_id, skill_id))
                .map_err(format_error)?;
        } else {
            block_on_tokio(facade.uninstall_removed_skill(repository_id, skill_id))
                .map_err(format_error)?;
        }
        Ok(())
    }

    fn convert_removed_skill_to_local(
        &self,
        repository_id: u64,
        skill_id: &str,
        local_name: &str,
        revoked: bool,
    ) -> Result<Option<String>, String> {
        let facade = channels_api::subscription_facade().map_err(format_error)?;
        let request = channels_api::ConvertRemovedChannelSkillRequest {
            repository_id,
            skill_id: skill_id.to_string(),
            local_name: local_name.to_string(),
        };
        let local_name = if revoked {
            block_on_tokio(facade.convert_revoked_skill_to_local(request))
                .map_err(format_error)?
                .local_name
        } else {
            block_on_tokio(facade.convert_removed_skill_to_local(request))
                .map_err(format_error)?
                .local_name
        };
        Ok(local_name)
    }

    fn list_membership(&self, repository_id: u64) -> Result<ChannelMembershipSnapshot, String> {
        let facade = channels_api::membership_facade().map_err(format_error)?;
        let snapshot =
            block_on_tokio(facade.list_membership(repository_id)).map_err(format_error)?;
        Ok(page_membership(&snapshot))
    }

    fn invite_member(
        &self,
        repository_id: u64,
        username: &str,
        role: &str,
    ) -> Result<InvitationOutcome, String> {
        let facade = channels_api::membership_facade().map_err(format_error)?;
        let role = match role.trim().to_ascii_lowercase().as_str() {
            "publisher" => channels_api::ChannelInviteRole::Publisher,
            _ => channels_api::ChannelInviteRole::Subscriber,
        };
        let request = channels_api::CreateChannelInvitationRequest {
            repository_id,
            username: username.to_string(),
            role,
        };
        block_on_tokio(facade.invite(request))
            .map(InvitationOutcome::from)
            .map_err(format_error)
    }

    fn cancel_invitation(&self, repository_id: u64, invitation_id: u64) -> Result<(), String> {
        let facade = channels_api::membership_facade().map_err(format_error)?;
        block_on_tokio(facade.cancel(repository_id, invitation_id)).map_err(format_error)?;
        Ok(())
    }

    fn resend_invitation(
        &self,
        repository_id: u64,
        invitation_id: u64,
    ) -> Result<InvitationOutcome, String> {
        let facade = channels_api::membership_facade().map_err(format_error)?;
        block_on_tokio(facade.resend(repository_id, invitation_id))
            .map(InvitationOutcome::from)
            .map_err(format_error)
    }

    fn revoke_member(&self, repository_id: u64, username: &str) -> Result<Revocation, String> {
        let facade = channels_api::membership_facade().map_err(format_error)?;
        let result =
            block_on_tokio(facade.revoke_member(repository_id, username)).map_err(format_error)?;
        Ok(Revocation {
            username: result.username,
            status: enum_text!(result.status),
            role: result.effective_role.map(|role| enum_text!(role)),
            source: result.access_source.map(|source| enum_text!(source)),
        })
    }

    fn list_organizations(&self) -> Result<Vec<GitHubOrgSummary>, String> {
        let facade = channels_api::shared_channel_facade().map_err(format_error)?;
        let organizations = block_on_tokio(facade.list_organizations()).map_err(format_error)?;
        Ok(organizations.iter().map(page_org).collect())
    }

    fn create_channel(
        &self,
        organization: &str,
        repository_name: &str,
        description: &str,
    ) -> Result<SharedChannelDescriptor, String> {
        let facade = channels_api::shared_channel_facade().map_err(format_error)?;
        let request = channels_api::CreateSharedChannelRequest {
            organization: organization.to_string(),
            repository_name: repository_name.to_string(),
            description: description.to_string(),
        };
        let descriptor = block_on_tokio(facade.create_channel(request)).map_err(format_error)?;
        Ok(page_descriptor(&descriptor))
    }

    fn resume_channel(&self, repository_id: u64) -> Result<SharedChannelDescriptor, String> {
        let facade = channels_api::shared_channel_facade().map_err(format_error)?;
        let descriptor =
            block_on_tokio(facade.resume_channel(repository_id)).map_err(format_error)?;
        Ok(page_descriptor(&descriptor))
    }

    fn resume_accepted_channel(
        &self,
        repository_id: u64,
    ) -> Result<SharedChannelDescriptor, String> {
        let facade = channels_api::membership_facade().map_err(format_error)?;
        let descriptor =
            block_on_tokio(facade.resume_accepted_channel(repository_id)).map_err(format_error)?;
        Ok(page_descriptor(&descriptor))
    }

    fn list_registration_candidates(
        &self,
        organization_id: u64,
    ) -> Result<Vec<RegistrationCandidateRepo>, String> {
        let facade = channels_api::registration_facade().map_err(format_error)?;
        let candidates =
            block_on_tokio(facade.list_candidates(organization_id)).map_err(format_error)?;
        Ok(candidates.iter().map(page_candidate).collect())
    }

    fn scan_existing_repo(
        &self,
        organization_id: u64,
        repository_id: u64,
        session_id: &str,
    ) -> Result<RegistrationScanPreview, String> {
        let facade = channels_api::registration_facade().map_err(format_error)?;
        let request = channels_api::ExistingChannelScanRequest {
            organization_id,
            repository_id,
        };
        let preview =
            block_on_tokio(facade.scan(request, session_id.to_string())).map_err(format_error)?;
        Ok(page_scan_preview(&preview))
    }

    fn confirm_registration(&self, session_id: &str) -> Result<SharedChannelDescriptor, String> {
        let facade = channels_api::registration_facade().map_err(format_error)?;
        let descriptor = block_on_tokio(facade.confirm(session_id)).map_err(format_error)?;
        Ok(page_descriptor(&descriptor))
    }

    fn cancel_registration(&self, session_id: &str) -> bool {
        channels_api::cancel_registration_scan(session_id)
    }
}

/// `actions::wire_real_actions` 的 channels 接线：装真桥、对齐 GitHub 登录态并读一次本地快照。
pub fn wire_channels(page: &mut MySkillsPage) {
    let bridge: Rc<dyn ChannelsBridge> = Rc::new(RealChannelsBridge);
    page.set_channels_bridge(bridge.clone());
    let summary = crate::sidebar_github::RealSidebarGitHubBridge.summary();
    page.channels_connected = summary.state == "connected" && !summary.polling;
    page.channels_auth_expired = summary.state == "expired";
    match bridge.snapshot() {
        Ok(snapshot) => page.channels.apply_local_snapshot(snapshot, page.locale),
        Err(error) => page.channels.error_message = Some(error),
    }
}
