//! 域类型（`ss_app::channel_ops`，即 ss-channels 的 production facade）到页面
//! 类型（`channels_types`）的映射，与反向的一条（`domain_resolution`）、错误文案
//! 与阻塞执行器。只做转换，不含动作。（Kit 同名文件原样搬来后按职责拆出。）

use super::*;

pub(super) fn page_target(target: &channels_api::ChannelReleaseTarget) -> ChannelReleaseTarget {
    ChannelReleaseTarget {
        revision: target.revision,
        tag_name: target.tag_name.clone(),
        commit_sha: target.commit_sha.clone(),
    }
}

pub(super) fn domain_target(target: &ChannelReleaseTarget) -> channels_api::ChannelReleaseTarget {
    channels_api::ChannelReleaseTarget {
        revision: target.revision,
        tag_name: target.tag_name.clone(),
        commit_sha: target.commit_sha.clone(),
    }
}

pub(super) fn page_descriptor(descriptor: &channels_api::SharedChannelDescriptor) -> SharedChannelDescriptor {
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

pub(super) fn page_auto_update_state(state: &channels_api::ChannelAutoUpdateState) -> ChannelAutoUpdateState {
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

pub(super) fn page_remote_state(
    state: &channels_api::ChannelSubscriptionRemoteState,
) -> ChannelSubscriptionRemoteState {
    ChannelSubscriptionRemoteState {
        status: enum_text!(&state.status),
        checked_at: state.checked_at.clone(),
        message: state.message.clone(),
    }
}

pub(super) fn page_update_item(item: &channels_api::ChannelUpdateItem) -> ChannelUpdateItem {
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

pub(super) fn page_update_snapshot(snapshot: &channels_api::ChannelUpdateSnapshot) -> ChannelUpdateSnapshot {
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

pub(super) fn page_subscription_view(view: &channels_api::ChannelSubscriptionView) -> ChannelSubscriptionView {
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

pub(super) fn page_pin(pin: &channels_api::ChannelSkillPin) -> ChannelSkillPin {
    ChannelSkillPin {
        skill_id: pin.skill_id.clone(),
        target: page_target(&pin.target),
    }
}

pub(super) fn page_local_subscription(
    record: &channels_api::LocalSubscriptionRecord,
) -> LocalSubscriptionRecord {
    LocalSubscriptionRecord {
        view: page_subscription_view(&record.view),
        update_snapshot: record.update_snapshot.as_ref().map(page_update_snapshot),
        pins: record.pins.iter().map(page_pin).collect(),
    }
}

pub(super) fn page_local_snapshot(snapshot: &channels_api::LocalChannelsSnapshot) -> LocalChannelsSnapshot {
    LocalChannelsSnapshot {
        channels: snapshot.channels.iter().map(page_descriptor).collect(),
        subscriptions: snapshot
            .subscriptions
            .iter()
            .map(page_local_subscription)
            .collect(),
    }
}

pub(super) fn page_org(org: &channels_api::GitHubOrganization) -> GitHubOrgSummary {
    GitHubOrgSummary {
        id: org.id,
        login: org.login.clone(),
        viewer_is_admin: org.viewer_is_admin,
    }
}

pub(super) fn page_candidate(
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

pub(super) fn page_scan_preview(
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

pub(super) fn page_publish_preview(preview: &channels_api::ChannelPublishPreview) -> PublishPreview {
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

pub(super) fn page_user_from_identity(user: &channels_api::ChannelMemberIdentity) -> GithubUserRef {
    GithubUserRef {
        id: user.id,
        login: user.login.clone(),
    }
}

pub(super) fn page_membership(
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

pub(super) fn page_inbox_invitation(invitation: &channels_api::ChannelInvitation) -> InboxInvitation {
    InboxInvitation {
        id: invitation.id,
        repository_id: invitation.repository_id,
        owner: invitation.owner.clone(),
        repository_name: invitation.repository_name.clone(),
        inviter: invitation.inviter.as_ref().map(page_user_from_identity),
        effective_role: enum_text!(&invitation.effective_role),
    }
}

pub(super) fn page_review(review: &channels_api::ChannelSubscriptionReview) -> ChannelReview {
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

pub(super) fn page_rollback_target(target: &channels_api::ChannelSkillRollbackTarget) -> RollbackTargetItem {
    RollbackTargetItem {
        target: page_target(&target.target),
        title: target.title.clone(),
        published_at: target.published_at.clone(),
    }
}

pub(super) fn page_export(result: channels_api::ChannelMarketplaceExport) -> ChannelMarketplaceExportResult {
    ChannelMarketplaceExportResult {
        root: result.root.to_string_lossy().into_owned(),
        repository_id: result.repository_id,
        revision: result.revision,
        plugin_names: result.plugin_names,
        files: result.files,
    }
}

pub(super) fn domain_resolution(choice: &DivergenceChoice) -> channels_api::LocalDivergenceResolution {
    match choice {
        DivergenceChoice::Preserve { local_name } => {
            channels_api::LocalDivergenceResolution::Preserve {
                local_name: local_name.clone(),
            }
        }
        DivergenceChoice::Discard => channels_api::LocalDivergenceResolution::Discard,
    }
}

pub(super) fn format_error(error: channels_api::SharedChannelError) -> String {
    if error.code == channels_api::SharedChannelErrorCode::NotAuthenticated {
        format!("AUTH_REQUIRED: {}", error.message)
    } else {
        error.message
    }
}

// Calls are made inside the application's Tokio blocking pool.
pub(super) fn block_on_tokio<F: std::future::Future>(future: F) -> F::Output {
    futures::executor::block_on(future)
}
