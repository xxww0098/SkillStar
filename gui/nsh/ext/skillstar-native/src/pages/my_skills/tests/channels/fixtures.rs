//! 共享频道用例的夹具：记桥调用的假桥、快照帮手、开窗与桥装配、toast 订阅。
//! （从 Kit 的 channels_wiring 夹具搬来，四个流程文件共用。）

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use nsh_testing::Headless;

use crate::{
    events::{ToastRequest, ToastTone, subscribe_notify, unsubscribe_notify},
    pages::my_skills::{
        channels_state::ChannelsState,
        channels_types::{
            ChannelAutoUpdateState, ChannelInvitationRecord, ChannelMarketplaceExportResult,
            ChannelMemberRecord, ChannelMembershipSnapshot, ChannelReleaseTarget, ChannelReview,
            ChannelSubscriptionView, ChannelUpdateSnapshot,
            DivergenceChoice, GithubUserRef, GitHubOrgSummary, InboxInvitation, LocalChannelsSnapshot,
            LocalSubscriptionRecord, PublishPreview, RegistrationCandidateRepo,
            RegistrationScanPreview, RegistrationScanRepository, RollbackTargetItem,
            SharedChannelDescriptor, SkillUpdateResolutionInput,
        },
        channels_wiring::{
            ChannelApplyUpdateOutcome, ChannelSkillRollbackOutcome, ChannelsBridge, InvitationOutcome,
            Revocation,
        },
        filters::MySkillsScope,
        state::MySkillsState,
        view::MySkillsPage,
    },
    test_support::Steps,
};

use super::super::open_with_state;

/// 记桥调用的假桥：日志和两处可变的错误槽是 `Arc<Mutex<..>>`（过 `Steps` 的
/// Send 边界），假桥本身在引擎线程的那一步里造（页面字段持 `Rc`）。
#[derive(Default)]
pub(super) struct RecordingBridge {
    pub(super) log: Arc<Mutex<Vec<String>>>,
    pub(super) snapshot: LocalChannelsSnapshot,
    pub(super) review: ChannelReview,
    pub(super) update_snapshot: ChannelUpdateSnapshot,
    pub(super) preview: PublishPreview,
    pub(super) publish_error: Arc<Mutex<Option<String>>>,
    pub(super) check_error: Option<String>,
    pub(super) membership_error: Arc<Mutex<Option<String>>>,
    pub(super) rollback_targets: Vec<RollbackTargetItem>,
    pub(super) accept_descriptor: Option<SharedChannelDescriptor>,
}

impl RecordingBridge {
    fn log_line(&self, line: impl Into<String>) {
        self.log.lock().unwrap().push(line.into());
    }
}

impl ChannelsBridge for RecordingBridge {
    fn snapshot(&self) -> Result<LocalChannelsSnapshot, String> {
        self.log_line("snapshot");
        Ok(self.snapshot.clone())
    }

    fn list_inbox(&self) -> Result<Vec<InboxInvitation>, String> {
        self.log_line("list_inbox");
        Ok(Vec::new())
    }

    fn set_auto_update(
        &self,
        repository_id: u64,
        enabled: bool,
    ) -> Result<ChannelAutoUpdateState, String> {
        self.log_line(format!("set_auto_update:{repository_id}:{enabled}"));
        Ok(ChannelAutoUpdateState {
            enabled,
            ..Default::default()
        })
    }

    fn check_update(&self, repository_id: u64) -> Result<ChannelUpdateSnapshot, String> {
        self.log_line(format!("check_update:{repository_id}"));
        if let Some(message) = &self.check_error {
            return Err(message.clone());
        }
        Ok(self.update_snapshot.clone())
    }

    fn review_channel(&self, repository_id: u64) -> Result<ChannelReview, String> {
        self.log_line(format!("review_channel:{repository_id}"));
        Ok(self.review.clone())
    }

    fn subscribe_channel(
        &self,
        repository_id: u64,
        target: &ChannelReleaseTarget,
        selected_skill_ids: &[String],
    ) -> Result<ChannelReleaseTarget, String> {
        self.log_line(format!(
            "subscribe_channel:{repository_id}:{}:{}",
            target.revision,
            selected_skill_ids.join(",")
        ));
        Ok(target.clone())
    }

    fn accept_invitation(&self, invitation_id: u64) -> Result<SharedChannelDescriptor, String> {
        self.log_line(format!("accept_invitation:{invitation_id}"));
        Ok(self.accept_descriptor.clone().unwrap_or_default())
    }

    fn decline_invitation(&self, invitation_id: u64) -> Result<(), String> {
        self.log_line(format!("decline_invitation:{invitation_id}"));
        Ok(())
    }

    fn list_rollback_targets(
        &self,
        repository_id: u64,
        skill_id: &str,
    ) -> Result<Vec<RollbackTargetItem>, String> {
        self.log_line(format!("list_rollback_targets:{repository_id}:{skill_id}"));
        Ok(self.rollback_targets.clone())
    }

    fn rollback_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
        target: &ChannelReleaseTarget,
        _resolution: Option<DivergenceChoice>,
    ) -> Result<ChannelSkillRollbackOutcome, String> {
        self.log_line(format!(
            "rollback_skill:{repository_id}:{skill_id}:{}",
            target.revision
        ));
        Ok(ChannelSkillRollbackOutcome::default())
    }

    fn publish_preview(
        &self,
        repository_id: u64,
        session_id: &str,
    ) -> Result<PublishPreview, String> {
        self.log_line(format!("publish_preview:{repository_id}:{session_id}"));
        let mut preview = self.preview.clone();
        preview.session_id = session_id.to_string();
        Ok(preview)
    }

    fn publish_release(
        &self,
        session_id: &str,
        title: &str,
        notes: &str,
    ) -> Result<String, String> {
        self.log_line(format!("publish_release:{session_id}:{title}:{notes}"));
        if let Some(error) = self.publish_error.lock().unwrap().take() {
            return Err(error);
        }
        Ok("channel-v000002".to_string())
    }

    fn cancel_publish(&self, session_id: &str) -> bool {
        self.log_line(format!("cancel_publish:{session_id}"));
        true
    }

    fn export_marketplace(
        &self,
        repository_id: u64,
        out_dir: &str,
    ) -> Result<ChannelMarketplaceExportResult, String> {
        self.log_line(format!("export_marketplace:{repository_id}:{out_dir}"));
        Ok(ChannelMarketplaceExportResult::default())
    }

    fn apply_update(
        &self,
        repository_id: u64,
        _target: &ChannelReleaseTarget,
        resolutions: &[SkillUpdateResolutionInput],
    ) -> Result<ChannelApplyUpdateOutcome, String> {
        self.log_line(format!(
            "apply_update:{repository_id}:{}",
            resolutions.len()
        ));
        for input in resolutions {
            self.log_line(format!("{}:{:?}", input.skill_id, input.resolution));
        }
        Ok(ChannelApplyUpdateOutcome::default())
    }

    fn install_channel_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
    ) -> Result<ChannelUpdateSnapshot, String> {
        self.log_line(format!("install_channel_skill:{repository_id}:{skill_id}"));
        Ok(ChannelUpdateSnapshot::default())
    }

    fn resume_following_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
    ) -> Result<ChannelUpdateSnapshot, String> {
        self.log_line(format!("resume_following_skill:{repository_id}:{skill_id}"));
        Ok(self.update_snapshot.clone())
    }

    fn uninstall_removed_skill(
        &self,
        repository_id: u64,
        skill_id: &str,
        revoked: bool,
    ) -> Result<(), String> {
        self.log_line(format!(
            "uninstall_removed_skill:{repository_id}:{skill_id}:{revoked}"
        ));
        Ok(())
    }

    fn convert_removed_skill_to_local(
        &self,
        repository_id: u64,
        skill_id: &str,
        local_name: &str,
        revoked: bool,
    ) -> Result<Option<String>, String> {
        self.log_line(format!(
            "convert_removed_skill_to_local:{repository_id}:{skill_id}:{local_name}:{revoked}"
        ));
        Ok(Some(local_name.to_string()))
    }

    fn list_membership(&self, repository_id: u64) -> Result<ChannelMembershipSnapshot, String> {
        self.log_line(format!("list_membership:{repository_id}"));
        if let Some(error) = self.membership_error.lock().unwrap().take() {
            return Err(error);
        }
        Ok(ChannelMembershipSnapshot {
            members: ["owner", "subscriber"]
                .into_iter()
                .map(|role| ChannelMemberRecord {
                    role: role.into(),
                    user: GithubUserRef {
                        login: role.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .collect(),
            invitations: vec![ChannelInvitationRecord {
                id: 9,
                ..Default::default()
            }],
        })
    }

    fn invite_member(
        &self,
        repository_id: u64,
        username: &str,
        role: &str,
    ) -> Result<InvitationOutcome, String> {
        self.log_line(format!("invite_member:{repository_id}:{username}:{role}"));
        Ok(InvitationOutcome {
            username: "Example".into(),
            status: "pending".into(),
        })
    }

    fn cancel_invitation(&self, repository_id: u64, invitation_id: u64) -> Result<(), String> {
        self.log_line(format!("cancel_invitation:{repository_id}:{invitation_id}"));
        Ok(())
    }

    fn resend_invitation(
        &self,
        repository_id: u64,
        invitation_id: u64,
    ) -> Result<InvitationOutcome, String> {
        self.log_line(format!("resend_invitation:{repository_id}:{invitation_id}"));
        Ok(InvitationOutcome {
            username: "demo".into(),
            status: "already_member".into(),
        })
    }

    fn revoke_member(&self, repository_id: u64, username: &str) -> Result<Revocation, String> {
        self.log_line(format!("revoke_member:{repository_id}:{username}"));
        Ok(Revocation {
            username: username.into(),
            role: Some("subscriber".into()),
            status: "revoked".into(),
            source: None,
        })
    }

    fn list_organizations(&self) -> Result<Vec<GitHubOrgSummary>, String> {
        self.log_line("list_organizations");
        Ok([1, 2]
            .into_iter()
            .map(|id| GitHubOrgSummary {
                id,
                login: format!("org{id}"),
                viewer_is_admin: true,
            })
            .collect())
    }

    fn create_channel(
        &self,
        organization: &str,
        repository_name: &str,
        _description: &str,
    ) -> Result<SharedChannelDescriptor, String> {
        self.log_line(format!("create_channel:{organization}:{repository_name}"));
        Ok(SharedChannelDescriptor::default())
    }

    fn resume_channel(&self, repository_id: u64) -> Result<SharedChannelDescriptor, String> {
        self.log_line(format!("resume_channel:{repository_id}"));
        Ok(SharedChannelDescriptor::default())
    }

    fn resume_accepted_channel(
        &self,
        repository_id: u64,
    ) -> Result<SharedChannelDescriptor, String> {
        self.log_line(format!("resume_accepted_channel:{repository_id}"));
        Ok(SharedChannelDescriptor::default())
    }

    fn list_registration_candidates(
        &self,
        organization_id: u64,
    ) -> Result<Vec<RegistrationCandidateRepo>, String> {
        self.log_line(format!("list_registration_candidates:{organization_id}"));
        Ok([41, 42]
            .into_iter()
            .map(|repository_id| RegistrationCandidateRepo {
                repository_id,
                already_registered: repository_id == 41,
                ..Default::default()
            })
            .collect())
    }

    fn scan_existing_repo(
        &self,
        organization_id: u64,
        repository_id: u64,
        session_id: &str,
    ) -> Result<RegistrationScanPreview, String> {
        self.log_line(format!(
            "scan_existing_repo:{organization_id}:{repository_id}:{session_id}"
        ));
        Ok(RegistrationScanPreview {
            session_id: session_id.into(),
            repository: RegistrationScanRepository {
                repository_id,
                organization_id,
                ..Default::default()
            },
            ..Default::default()
        })
    }

    fn confirm_registration(&self, session_id: &str) -> Result<SharedChannelDescriptor, String> {
        self.log_line(format!("confirm_registration:{session_id}"));
        Ok(SharedChannelDescriptor::default())
    }

    fn cancel_registration(&self, session_id: &str) -> bool {
        self.log_line(format!("cancel_registration:{session_id}"));
        true
    }
}

pub(super) fn descriptor(repository_id: u64) -> SharedChannelDescriptor {
    SharedChannelDescriptor {
        repository_id,
        owner: "org".into(),
        role: "owner".into(),
        status: "active".into(),
        name: "team".into(),
        ..Default::default()
    }
}

pub(super) fn subscription(repository_id: u64) -> LocalSubscriptionRecord {
    LocalSubscriptionRecord {
        view: ChannelSubscriptionView {
            repository_id,
            target: Some(ChannelReleaseTarget {
                revision: 1,
                tag_name: "channel-v000001".into(),
                commit_sha: "abc".into(),
            }),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn channels_snapshot() -> ChannelsState {
    ChannelsState {
        snapshot: LocalChannelsSnapshot {
            channels: vec![descriptor(42)],
            subscriptions: vec![subscription(42)],
        },
        ..Default::default()
    }
}

pub(super) fn channels_scope() -> MySkillsState {
    MySkillsState {
        loading: false,
        scope: MySkillsScope::Channels,
        ..Default::default()
    }
}

pub(super) fn open_channels(
    steps: &Arc<Steps<MySkillsPage>>,
    channels: ChannelsState,
    connected: bool,
) -> Headless {
    let mut app = open_with_state(steps, channels_scope());
    steps.step(&mut app, move |page, cx| {
        page.channels = channels;
        page.channels_connected = connected;
        cx.notify();
    });
    app
}

pub(super) fn wire(
    steps: &Arc<Steps<MySkillsPage>>,
    app: &mut Headless,
    log: Arc<Mutex<Vec<String>>>,
    build: impl FnOnce(Arc<Mutex<Vec<String>>>) -> RecordingBridge + Send + 'static,
) {
    steps.step(app, move |page, cx| {
        let bridge = Rc::new(build(log));
        page.set_channels_bridge(bridge as Rc<dyn ChannelsBridge>);
        cx.notify();
    });
}

/// toast 订阅的一对句柄：收到的 toast 和摘除时用的 id 槽。
pub(super) type ToastWatch = (
    Arc<Mutex<Vec<(ToastTone, String)>>>,
    Arc<Mutex<Option<usize>>>,
);

/// 引擎线程上的 toast 订阅（channel 是线程局部的）：借一步装上，末尾再借一步摘掉。
pub(super) fn watch_toasts(steps: &Arc<Steps<MySkillsPage>>, app: &mut Headless) -> ToastWatch {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    let handle = Arc::new(Mutex::new(None));
    let slot = handle.clone();
    steps.step(app, move |_, cx| {
        *slot.lock().unwrap() = Some(subscribe_notify(Rc::new(
            move |request: &ToastRequest| {
                sink.lock()
                    .unwrap()
                    .push((request.tone, request.message.clone()));
            },
        )));
        cx.notify();
    });
    (seen, handle)
}

pub(super) fn stop_watching_toasts(
    steps: &Arc<Steps<MySkillsPage>>,
    app: &mut Headless,
    handle: &Arc<Mutex<Option<usize>>>,
) {
    let handle = handle.clone();
    steps.step(app, move |_, _| {
        if let Some(id) = handle.lock().unwrap().take() {
            unsubscribe_notify(id);
        }
    });
}

pub(super) fn log_lines(log: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    log.lock().unwrap().clone()
}
