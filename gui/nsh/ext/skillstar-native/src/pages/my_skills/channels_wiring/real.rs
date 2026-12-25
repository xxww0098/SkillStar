//! `RealChannelsBridge`：`ChannelsBridge` 的生产实现，每个方法阻塞调
//! `ss_app::channel_ops` 的对应入口，回包经 [`super::conversions`] 映射成页面类型。
//! （Kit 同名文件原样搬来后按职责拆出。）

use super::conversions::*;
use super::*;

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
