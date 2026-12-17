//! Channel setup, registration, publication and membership.
use super::*;
use crate::pages::my_skills::channels_wiring::InvitationOutcome;

impl MySkillsPage {
    fn channel_ready(&mut self, desc: SharedChannelDescriptor, key: &str) {
        self.channels.selected_repo_id = Some(desc.repository_id);
        self.reload_channels_snapshot();
        self.channel_success(key, &[("name", &format!("{}/{}", desc.owner, desc.name))]);
    }

    pub fn run_channels_accept_invitation(&mut self, id: u64, cx: &mut Context<Self>) {
        self.channel_job(
            cx,
            Action("accept"),
            move |b| b.accept_invitation(id),
            move |page, desc, cx| {
                page.channels.inbox.retain(|inv| inv.id != id);
                page.channel_ready(desc, "ch.toastAccepted");
                page.channel_job(
                    cx,
                    Inbox,
                    |b| b.list_inbox(),
                    |p, list, _| p.channels.inbox = list,
                );
            },
        );
    }

    pub fn run_channels_decline_invitation(&mut self, id: u64, cx: &mut Context<Self>) {
        self.channel_job(
            cx,
            Action("decline"),
            move |b| b.decline_invitation(id),
            move |page, (), cx| {
                page.channels.inbox.retain(|inv| inv.id != id);
                toast(
                    ctf(page.locale, "ch.toastDeclined", &[("id", &id.to_string())]),
                    ToastTone::Info,
                );
                page.channel_job(
                    cx,
                    Inbox,
                    |b| b.list_inbox(),
                    |p, list, _| p.channels.inbox = list,
                );
            },
        );
    }

    pub fn run_channels_resume_pending(&mut self, id: u64, cx: &mut Context<Self>) {
        self.channel_job(
            cx,
            Action("resume"),
            move |b| b.resume_channel(id),
            |page, desc, _| page.channel_ready(desc, "ch.toastResumed"),
        );
    }
    pub fn run_channels_resume_accepted(&mut self, id: u64, cx: &mut Context<Self>) {
        self.channel_job(
            cx,
            Action("resume"),
            move |b| b.resume_accepted_channel(id),
            |page, desc, _| page.channel_ready(desc, "ch.toastResumed"),
        );
    }

    pub fn run_channels_open_create_modal(&mut self, cx: &mut Context<Self>) {
        self.channels.modal = Some(ActiveModal::Create);
        self.channels.orgs.clear();
        self.channels.create_org.clear();
        self.channels.create_name.clear();
        self.channels.create_desc.clear();
        self.channel_job(
            cx,
            Preview,
            |b| b.list_organizations(),
            |page, orgs, _| {
                page.channels.create_org = orgs
                    .first()
                    .map(|org| org.login.clone())
                    .unwrap_or_default();
                page.channels.orgs = orgs;
            },
        );
    }

    pub fn run_channels_submit_create(&mut self, cx: &mut Context<Self>) {
        let state = &self.channels;
        if state.modal != Some(ActiveModal::Create)
            || !can_submit_create(&state.create_org, &state.create_name)
        {
            return;
        }
        let org = state.create_org.trim().to_owned();
        let name = state.create_name.trim().to_owned();
        let desc = state.create_desc.trim().to_owned();
        self.channel_job(
            cx,
            Commit,
            move |b| b.create_channel(&org, &name, &desc),
            |page, descriptor, _| {
                page.channels.close_modal();
                page.channel_ready(descriptor, "ch.toastCreated");
            },
        );
    }

    pub fn run_channels_open_register_modal(&mut self, cx: &mut Context<Self>) {
        self.channels.modal = Some(ActiveModal::Register);
        self.channels.orgs.clear();
        self.channels.register_org_id = None;
        self.channels.register_candidates.clear();
        self.channels.register_preview = None;
        self.channel_job(
            cx,
            Preview,
            |b| b.list_organizations(),
            |page, list, cx| {
                page.channels.orgs = list;
                if let Some(org) = page.channels.orgs.first() {
                    page.run_channels_select_org(org.id, cx);
                }
            },
        );
    }

    pub fn run_channels_select_org(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.channels.modal_busy || self.channels.modal != Some(ActiveModal::Register) {
            return;
        }
        self.cancel_channel_preview();
        self.channels.register_org_id = Some(id);
        self.channels.register_candidates.clear();
        self.channel_job(
            cx,
            Preview,
            move |b| b.list_registration_candidates(id),
            |page, list, _| page.channels.register_candidates = list,
        );
    }

    pub fn run_channels_scan_candidate(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(org) = self.channels.register_org_id else {
            return;
        };
        if self.channels.modal_busy
            || self.channels.modal != Some(ActiveModal::Register)
            || !self
                .channels
                .register_candidates
                .iter()
                .any(|r| r.repository_id == id && !r.already_registered)
        {
            return;
        }
        self.cancel_channel_preview();
        let session = new_channel_session_id();
        self.channels.preview_session = Some(session.clone());
        self.channel_job(
            cx,
            Preview,
            move |b| b.scan_existing_repo(org, id, &session),
            |page, preview, _| {
                page.channels.register_preview = Some(preview);
            },
        );
    }

    pub fn run_channels_confirm_registration(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.channels.register_preview.as_ref() else {
            return;
        };
        if self.channels.modal != Some(ActiveModal::Register)
            || self.channels.register_org_id != Some(preview.repository.organization_id)
        {
            return;
        }
        let session = preview.session_id.clone();
        self.channel_job(
            cx,
            Commit,
            move |b| b.confirm_registration(&session),
            |page, descriptor, _| {
                page.channels.close_modal();
                page.channel_ready(descriptor, "ch.toastRegistered");
            },
        );
    }

    pub fn run_channels_open_publish_modal(&mut self, repository_id: u64, cx: &mut Context<Self>) {
        self.channels.modal = Some(ActiveModal::Publish { repository_id });
        self.channels.publish_preview_data = None;
        self.channels.publish_title.clear();
        self.channels.publish_notes.clear();
        let session = new_channel_session_id();
        self.channels.preview_session = Some(session.clone());
        self.channel_job(
            cx,
            Preview,
            move |b| b.publish_preview(repository_id, &session),
            |page, preview, _| {
                page.channels.publish_title = preview.tag_name.clone();
                page.channels.publish_preview_data = Some(preview);
            },
        );
    }

    pub fn run_channels_confirm_publish(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = &self.channels.publish_preview_data else {
            return;
        };
        if !matches!(self.channels.modal, Some(ActiveModal::Publish { .. })) {
            return;
        }
        let session = preview.session_id.clone();
        let title = confirm_publish_title(preview, &self.channels.publish_title);
        let notes = self.channels.publish_notes.trim().to_owned();
        self.channel_job(
            cx,
            Commit,
            move |b| b.publish_release(&session, &title, &notes),
            |page, tag, _| {
                page.channels.close_modal();
                page.reload_channels_snapshot();
                page.channel_success("ch.toastPublished", &[("tag", &tag)]);
            },
        );
    }

    fn reload_members(
        &mut self,
        id: u64,
        cx: &mut Context<Self>,
        after_refresh: impl FnOnce(&mut Self) + 'static,
    ) {
        self.channel_job(
            cx,
            Preview,
            move |b| b.list_membership(id),
            move |page, data, _| {
                page.channels.membership_data = Some(data);
                after_refresh(page);
            },
        );
    }

    pub fn run_channels_open_members_modal(&mut self, repository_id: u64, cx: &mut Context<Self>) {
        self.channels.modal = Some(ActiveModal::Members { repository_id });
        self.channels.invite_username.clear();
        self.channels.invite_role = "subscriber".into();
        self.channels.membership_data = None;
        self.reload_members(repository_id, cx, |_| {});
    }

    fn invitation_notice(&self, result: InvitationOutcome, tone: ToastTone) {
        toast(
            ctf(
                self.locale,
                "ch.toastInvited",
                &[("user", &result.username), ("status", &result.status)],
            ),
            tone,
        );
    }

    pub fn run_channels_submit_invite(&mut self, cx: &mut Context<Self>) {
        let Some(ActiveModal::Members { repository_id: id }) = self.channels.modal else {
            return;
        };
        let user = self.channels.invite_username.trim().to_owned();
        if user.is_empty() {
            return;
        }
        let role = self.channels.invite_role.clone();
        self.channel_job(
            cx,
            Commit,
            move |b| b.invite_member(id, &user, &role),
            move |page, result, cx| {
                page.channels.invite_username.clear();
                page.reload_members(id, cx, move |page| {
                    page.invitation_notice(result, ToastTone::Success)
                });
            },
        );
    }

    pub fn run_channels_change_invitation(
        &mut self,
        invitation_id: u64,
        resend: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(ActiveModal::Members { repository_id: id }) = self.channels.modal else {
            return;
        };
        self.channel_job(
            cx,
            Commit,
            move |b| {
                if resend {
                    b.resend_invitation(id, invitation_id).map(Some)
                } else {
                    b.cancel_invitation(id, invitation_id).map(|()| None)
                }
            },
            move |page, result, cx| {
                page.reload_members(id, cx, move |page| {
                    if let Some(outcome) = result {
                        page.invitation_notice(outcome, ToastTone::Info);
                    }
                })
            },
        );
    }

    pub fn run_channels_revoke_member(&mut self, user: &str, cx: &mut Context<Self>) {
        let Some(ActiveModal::Members { repository_id: id }) = self.channels.modal else {
            return;
        };
        if !self.channels.membership_data.as_ref().is_some_and(|data| {
            data.members
                .iter()
                .any(|m| m.role != "owner" && m.user.login == user)
        }) {
            return;
        }
        let user = user.to_owned();
        self.channel_job(
            cx,
            Commit,
            move |b| b.revoke_member(id, &user),
            move |page, result, cx| {
                page.reload_members(id, cx, move |page| {
                    toast(
                        ctf(
                            page.locale,
                            "ch.toastRevoked",
                            &[("user", &result.username), ("status", &result.status)],
                        ),
                        ToastTone::Info,
                    );
                    if let Some(role) = result.role {
                        toast(
                            ctf(
                                page.locale,
                                "ch.toastRevokeInheritedNote",
                                &[
                                    ("role", &role),
                                    ("source", result.source.as_deref().unwrap_or("github")),
                                ],
                            ),
                            ToastTone::Warning,
                        );
                    }
                })
            },
        );
    }
}
