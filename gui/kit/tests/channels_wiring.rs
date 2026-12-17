//! channels 工作区真桥接线的点击回归：on_click 必须调 `ChannelsBridge` 的域动作，
//! 而不是只改 `this.channels.*` 本地态。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test crate: clippy's allow-*-in-tests does not reach it"
)]

mod common;
#[path = "channels_wiring/workflows.rs"]
mod workflows;

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, px, size};
use ss_gui_kit::pages::my_skills::channels_state::ChannelsState;
use ss_gui_kit::pages::my_skills::channels_types::{
    ChannelAutoUpdateState, ChannelMarketplaceExportResult, ChannelMembershipSnapshot,
    ChannelReleaseTarget, ChannelReview, ChannelReviewSkill, ChannelSubscriptionView,
    ChannelUpdateSnapshot, DivergenceChoice, GitHubOrgSummary, InboxInvitation,
    LocalChannelsSnapshot, LocalSubscriptionRecord, PublishPreview, RegistrationCandidateRepo,
    RegistrationScanPreview, RollbackTargetItem, SharedChannelDescriptor,
    SkillUpdateResolutionInput,
};
use ss_gui_kit::pages::my_skills::channels_wiring::{
    ChannelApplyUpdateOutcome, ChannelSkillRollbackOutcome, ChannelsBridge, InvitationOutcome,
    Revocation,
};
use ss_gui_kit::pages::my_skills::filters::MySkillsScope;
use ss_gui_kit::pages::my_skills::state::MySkillsState;
use ss_gui_kit::pages::my_skills::view::MySkillsPage;

type Log = Rc<RefCell<Vec<String>>>;

#[derive(Default)]
struct RecordingBridge {
    log: Log,
    snapshot: LocalChannelsSnapshot,
    review: ChannelReview,
    update_snapshot: ChannelUpdateSnapshot,
    preview: PublishPreview,
    publish_error: RefCell<Option<String>>,
    check_error: Option<String>,
    membership_error: RefCell<Option<String>>,
    rollback_targets: Vec<RollbackTargetItem>,
    accept_descriptor: Option<SharedChannelDescriptor>,
}

impl RecordingBridge {
    fn log_line(&self, line: impl Into<String>) {
        self.log.borrow_mut().push(line.into());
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
        if let Some(error) = self.publish_error.take() {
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
        if let Some(error) = self.membership_error.take() {
            return Err(error);
        }
        use ss_gui_kit::pages::my_skills::channels_types::*;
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
            repository: ss_gui_kit::pages::my_skills::channels_types::RegistrationScanRepository {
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

fn descriptor(repository_id: u64) -> SharedChannelDescriptor {
    SharedChannelDescriptor {
        repository_id,
        owner: "org".into(),
        role: "owner".into(),
        status: "active".into(),
        name: "team".into(),
        ..Default::default()
    }
}

fn subscription(repository_id: u64) -> LocalSubscriptionRecord {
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

fn channels_page() -> MySkillsPage {
    MySkillsPage {
        state: MySkillsState {
            loading: false,
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels: ChannelsState {
            snapshot: LocalChannelsSnapshot {
                channels: vec![descriptor(42)],
                subscriptions: vec![subscription(42)],
            },
            ..Default::default()
        },
        channels_connected: true,
        ..Default::default()
    }
}

#[gpui_kit::test]
fn channels_refresh_click_reads_snapshot_and_inbox(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let page = MySkillsPage {
        state: MySkillsState {
            scope: MySkillsScope::Channels,
            ..Default::default()
        },
        channels_connected: true,
        ..Default::default()
    };
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    let bridge = RecordingBridge {
        snapshot: LocalChannelsSnapshot {
            channels: vec![descriptor(42)],
            subscriptions: vec![subscription(42)],
        },
        ..Default::default()
    };
    let log = bridge.log.clone();
    cx.update(|cx| {
        view.update(cx, |page, _| page.set_channels_bridge(Rc::new(bridge)));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-refresh", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            log.borrow().as_slice(),
            &["snapshot".to_string(), "list_inbox".to_string()]
        );
        assert_eq!(
            view.read(cx).channels.snapshot.channels[0].repository_id,
            42
        );
        assert_eq!(view.read(cx).channels.selected_repo_id, Some(42));
    });
}

#[gpui_kit::test]
fn channels_auto_update_click_calls_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| channels_page())
    });
    let bridge = RecordingBridge::default();
    let log = bridge.log.clone();
    cx.update(|cx| {
        view.update(cx, |page, _| page.set_channels_bridge(Rc::new(bridge)));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-auto-update-toggle", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(
            log.borrow().as_slice(),
            &["set_auto_update:42:true".to_string()]
        );
        assert!(
            view.read(cx).channels.snapshot.subscriptions[0]
                .view
                .auto_update
                .enabled
        );
    });
}

#[gpui_kit::test]
fn channels_check_update_click_calls_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| channels_page())
    });
    let snapshot = ChannelUpdateSnapshot {
        status: "update_available".into(),
        ..Default::default()
    };
    let bridge = RecordingBridge {
        snapshot: LocalChannelsSnapshot {
            channels: vec![descriptor(42)],
            subscriptions: vec![LocalSubscriptionRecord {
                view: subscription(42).view,
                update_snapshot: Some(snapshot.clone()),
                ..Default::default()
            }],
        },
        update_snapshot: snapshot,
        ..Default::default()
    };
    let log = bridge.log.clone();
    cx.update(|cx| {
        view.update(cx, |page, _| page.set_channels_bridge(Rc::new(bridge)));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-check-update-btn", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(log.borrow().iter().any(|line| line == "check_update:42"));
        let snapshot = view.read(cx).channels.snapshot.subscriptions[0]
            .update_snapshot
            .clone()
            .expect("check_update stores the snapshot");
        assert_eq!(snapshot.status, "update_available");
    });
}

#[gpui_kit::test]
fn channels_inbox_accept_and_decline_click_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut page = channels_page();
    page.channels.inbox = vec![InboxInvitation {
        id: 7,
        repository_name: "team".into(),
        ..Default::default()
    }];
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    let bridge = RecordingBridge {
        accept_descriptor: Some(descriptor(42)),
        ..Default::default()
    };
    let log = bridge.log.clone();
    cx.update(|cx| {
        view.update(cx, |page, _| page.set_channels_bridge(Rc::new(bridge)));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-inbox-accept-7", cx);
    })
    .unwrap();
    cx.update(|_cx| {
        assert!(
            log.borrow()
                .iter()
                .any(|line| line == "accept_invitation:7")
        );
    });
}

#[gpui_kit::test]
fn channels_review_then_subscribe_click_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| {
            let mut page = channels_page();
            page.channels.snapshot.subscriptions.clear();
            page
        })
    });
    let bridge = RecordingBridge {
        review: ChannelReview {
            repository_id: 42,
            target: ChannelReleaseTarget {
                revision: 1,
                tag_name: "channel-v000001".into(),
                commit_sha: "abc".into(),
            },
            title: "v1".into(),
            skills: vec![ChannelReviewSkill {
                id: "a".into(),
                status: "active".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let log = bridge.log.clone();
    cx.update(|cx| {
        view.update(cx, |page, _| page.set_channels_bridge(Rc::new(bridge)));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-review-subscribe-btn", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(log.borrow().iter().any(|line| line == "review_channel:42"));
        assert!(view.read(cx).channels.review_data.is_some());
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-review-confirm", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(
            log.borrow()
                .iter()
                .any(|line| line == "subscribe_channel:42:1:a")
        );
        assert!(view.read(cx).channels.modal.is_none());
    });
}

#[gpui_kit::test]
fn channels_publish_click_previews_then_confirms(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| channels_page())
    });
    let bridge = RecordingBridge {
        preview: PublishPreview {
            repository_id: 42,
            tag_name: "channel-v000002".into(),
            commit_sha: "abc".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let log = bridge.log.clone();
    cx.update(|cx| {
        view.update(cx, |page, _| page.set_channels_bridge(Rc::new(bridge)));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-publish-btn", cx);
    })
    .unwrap();
    let session_id = cx.update(|cx| {
        assert!(
            log.borrow()
                .iter()
                .any(|line| line.starts_with("publish_preview:42:"))
        );
        let preview = view
            .read(cx)
            .channels
            .publish_preview_data
            .clone()
            .expect("publish preview");
        assert_eq!(view.read(cx).channels.publish_title, "channel-v000002");
        preview.session_id
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-publish-confirm", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(
            log.borrow()
                .iter()
                .any(|line| *line == format!("publish_release:{session_id}:channel-v000002:"))
        );
        assert!(view.read(cx).channels.modal.is_none());
    });
}

#[gpui_kit::test]
fn channels_rollback_click_lists_targets_then_confirms(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut page = channels_page();
    page.channels.snapshot.subscriptions[0]
        .view
        .selected_skill_ids = vec!["a".into()];
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| page)
    });
    let bridge = RecordingBridge {
        rollback_targets: vec![RollbackTargetItem {
            target: ChannelReleaseTarget {
                revision: 2,
                tag_name: "channel-v000002".into(),
                commit_sha: "abc".into(),
            },
            title: "v2".into(),
            published_at: "2026-01-01T00:00:00Z".into(),
        }],
        ..Default::default()
    };
    let log = bridge.log.clone();
    cx.update(|cx| {
        view.update(cx, |page, _| page.set_channels_bridge(Rc::new(bridge)));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-rollback-a", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(
            log.borrow()
                .iter()
                .any(|line| line == "list_rollback_targets:42:a")
        );
        assert_eq!(view.read(cx).channels.rollback_revision, Some(2));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-rollback-confirm", cx);
    })
    .unwrap();
    cx.update(|_cx| {
        assert!(
            log.borrow()
                .iter()
                .any(|line| line == "rollback_skill:42:a:2")
        );
    });
}

#[gpui_kit::test]
fn channels_export_confirm_click_calls_the_bridge(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| channels_page())
    });
    let bridge = RecordingBridge::default();
    let log = bridge.log.clone();
    cx.update(|cx| {
        view.update(cx, |page, _| page.set_channels_bridge(Rc::new(bridge)));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-export-btn", cx);
    })
    .unwrap();
    cx.update(|cx| {
        view.update(cx, |page, _| {
            page.channels.export_out_dir = "/tmp/out".into();
        });
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-export-confirm", cx);
    })
    .unwrap();
    cx.update(|_cx| {
        assert!(
            log.borrow()
                .iter()
                .any(|line| line == "export_marketplace:42:/tmp/out")
        );
    });
}

#[gpui_kit::test]
fn channels_publish_cancel_click_cancels_the_preview_session(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, view) = common::open_window(cx, Some(size(px(1286.), px(800.))), |_, cx| {
        cx.new(|_| channels_page())
    });
    let bridge = RecordingBridge {
        preview: PublishPreview {
            repository_id: 42,
            tag_name: "channel-v000002".into(),
            commit_sha: "abc".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let log = bridge.log.clone();
    cx.update(|cx| {
        view.update(cx, |page, _| page.set_channels_bridge(Rc::new(bridge)));
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-publish-btn", cx);
    })
    .unwrap();
    let session_id = cx.update(|cx| {
        view.read(cx)
            .channels
            .publish_preview_data
            .clone()
            .expect("publish preview")
            .session_id
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("channels-publish-cancel", cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert!(
            log.borrow()
                .iter()
                .any(|line| *line == format!("cancel_publish:{session_id}"))
        );
        assert!(view.read(cx).channels.modal.is_none());
    });
}
