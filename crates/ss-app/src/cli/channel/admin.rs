//! Administrative CLI handlers for shared channels: orgs, channel creation,
//! existing-repo registration, immutable publication and membership/inbox.

use clap::{Args, Subcommand};

use super::{confirm_or_yes, fail, print_json};
use crate::channel_ops::{
    ChannelInviteRole, CreateChannelInvitationRequest, CreateSharedChannelRequest,
    ExistingChannelScanRequest, SharedChannelError, membership_facade, publication_facade,
    registration_facade, shared_channel_facade,
};

/// Administrative subcommands of `skillstar channel`.
#[derive(Subcommand)]
pub enum ChannelAdminCommand {
    /// List GitHub organizations for the signed-in identity
    Orgs {
        #[arg(long)]
        json: bool,
    },
    /// Create a new organization-private shared channel repository
    Create(ChannelCreateArgs),
    /// Resume activating a pending created shared channel after App installation
    ResumeCreate {
        repository_id: u64,
        #[arg(long)]
        json: bool,
    },
    /// List candidate org repositories or scan an existing repository before registration
    RegisterScan {
        organization_id: u64,
        repository_id: Option<u64>,
        #[arg(long)]
        json: bool,
    },
    /// Confirm registering an existing organization-private repository as a shared channel
    RegisterConfirm(ChannelRegisterConfirmArgs),
    /// Preview changes on the default branch for the next immutable channel release
    PublishPreview {
        repository_id: u64,
        #[arg(long)]
        json: bool,
    },
    /// Publish an immutable release from the default branch
    Publish(ChannelPublishArgs),
    /// List effective members and pending repository invitations
    Members {
        repository_id: u64,
        #[arg(long)]
        json: bool,
    },
    /// Invite a GitHub user to a shared channel as subscriber or publisher
    Invite(ChannelInviteArgs),
    /// Cancel a pending channel repository invitation
    CancelInvite {
        repository_id: u64,
        invitation_id: u64,
        #[arg(long)]
        json: bool,
    },
    /// Cancel and recreate a pending non-admin channel invitation
    Reinvite {
        repository_id: u64,
        invitation_id: u64,
        #[arg(long)]
        json: bool,
    },
    /// Remove a user's direct collaborator grant and verify remaining GitHub access
    Revoke {
        repository_id: u64,
        username: String,
        #[arg(long)]
        json: bool,
    },
    /// List pending GitHub repository invitations in your inbox
    Inbox {
        #[arg(long)]
        json: bool,
    },
    /// Accept a repository invitation (or resume an accepted import by --resume-repo)
    AcceptInvite(ChannelAcceptInviteArgs),
    /// Decline a pending repository invitation
    DeclineInvite {
        invitation_id: u64,
        #[arg(long)]
        json: bool,
    },
}

/// Arguments for `skillstar channel create`.
#[derive(Args)]
pub struct ChannelCreateArgs {
    pub organization: String,
    pub name: String,
    #[arg(long, default_value = "")]
    pub description: String,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar channel register-confirm`.
#[derive(Args)]
pub struct ChannelRegisterConfirmArgs {
    pub organization_id: u64,
    pub repository_id: u64,
    #[arg(long, short = 'y')]
    pub yes: bool,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar channel publish`.
#[derive(Args)]
pub struct ChannelPublishArgs {
    pub repository_id: u64,
    #[arg(long)]
    pub title: String,
    #[arg(long, default_value = "")]
    pub notes: String,
    /// Optional expected HEAD commit SHA from `publish-preview` to guard against concurrent pushes
    #[arg(long)]
    pub commit: Option<String>,
    #[arg(long, short = 'y')]
    pub yes: bool,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar channel invite`.
#[derive(Args)]
pub struct ChannelInviteArgs {
    pub repository_id: u64,
    pub username: String,
    #[arg(long, default_value = "subscriber", value_parser = ["subscriber", "publisher"])]
    pub role: String,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar channel accept-invite`.
#[derive(Args)]
pub struct ChannelAcceptInviteArgs {
    #[arg(required_unless_present = "resume_repo")]
    pub invitation_id: Option<u64>,
    #[arg(long = "resume-repo", conflicts_with = "invitation_id")]
    pub resume_repo: Option<u64>,
    #[arg(long)]
    pub json: bool,
}

pub(super) async fn run(command: ChannelAdminCommand) -> Result<(), SharedChannelError> {
    match command {
        ChannelAdminCommand::Orgs { json } => {
            let orgs = shared_channel_facade()?.list_organizations().await?;
            if json {
                print_json(&orgs);
            } else if orgs.is_empty() {
                println!("No GitHub organizations available for the signed-in user.");
            } else {
                for org in orgs {
                    println!(
                        "{}  {}  [admin={}]",
                        org.id, org.login, org.viewer_is_admin
                    );
                }
            }
        }
        ChannelAdminCommand::Create(ChannelCreateArgs {
            organization,
            name,
            description,
            json,
        }) => {
            let descriptor = shared_channel_facade()?
                .create_channel(CreateSharedChannelRequest {
                    organization,
                    repository_name: name,
                    description,
                })
                .await?;
            if json {
                print_json(&descriptor);
            } else {
                println!(
                    "✓ Created channel {} ({}/{}) [{:?}]",
                    descriptor.repository_id, descriptor.owner, descriptor.name, descriptor.status
                );
            }
        }
        ChannelAdminCommand::ResumeCreate {
            repository_id,
            json,
        } => {
            let descriptor = shared_channel_facade()?
                .resume_channel(repository_id)
                .await?;
            if json {
                print_json(&descriptor);
            } else {
                println!(
                    "✓ Channel {} ({}/{}) status: {:?}",
                    descriptor.repository_id, descriptor.owner, descriptor.name, descriptor.status
                );
            }
        }
        ChannelAdminCommand::RegisterScan {
            organization_id,
            repository_id,
            json,
        } => {
            let facade = registration_facade()?;
            if let Some(repository_id) = repository_id {
                let session_id = uuid::Uuid::new_v4().to_string();
                let preview = facade
                    .scan(
                        ExistingChannelScanRequest {
                            organization_id,
                            repository_id,
                        },
                        session_id,
                    )
                    .await?;
                if json {
                    print_json(&preview);
                } else {
                    print_register_preview(&preview);
                }
            } else {
                let candidates = facade.list_candidates(organization_id).await?;
                if json {
                    print_json(&candidates);
                } else if candidates.is_empty() {
                    println!("No eligible organization-private repositories found.");
                } else {
                    for repo in candidates {
                        println!(
                            "{}  {}/{}  [{:?} | registered={}]",
                            repo.repository_id,
                            repo.owner,
                            repo.name,
                            repo.role,
                            repo.already_registered
                        );
                    }
                }
            }
        }
        ChannelAdminCommand::RegisterConfirm(ChannelRegisterConfirmArgs {
            organization_id,
            repository_id,
            yes,
            json,
        }) => {
            let facade = registration_facade()?;
            let session_id = uuid::Uuid::new_v4().to_string();
            let preview = facade
                .scan(
                    ExistingChannelScanRequest {
                        organization_id,
                        repository_id,
                    },
                    session_id,
                )
                .await?;
            if !json {
                print_register_preview(&preview);
            }
            confirm_or_yes(
                "Register this repository as a shared channel (members can read the full repository and Git history)?",
                yes,
            );
            let descriptor = facade.confirm(&preview.session_id).await?;
            if json {
                print_json(&descriptor);
            } else {
                println!(
                    "✓ Registered existing channel {} ({}/{})",
                    descriptor.repository_id, descriptor.owner, descriptor.name
                );
            }
        }
        ChannelAdminCommand::PublishPreview {
            repository_id,
            json,
        } => {
            let session_id = uuid::Uuid::new_v4().to_string();
            let preview = publication_facade()?
                .preview(repository_id, session_id)
                .await?;
            if json {
                print_json(&preview);
            } else {
                print_publish_preview(&preview);
            }
        }
        ChannelAdminCommand::Publish(ChannelPublishArgs {
            repository_id,
            title,
            notes,
            commit,
            yes,
            json,
        }) => {
            let facade = publication_facade()?;
            let session_id = uuid::Uuid::new_v4().to_string();
            let preview = facade.preview(repository_id, session_id).await?;
            if let Some(expected) = commit.as_deref()
                && !preview.commit_sha.eq_ignore_ascii_case(expected.trim())
            {
                // `cancel` only reports whether the session was still known;
                // the preview is abandoned either way.
                facade.cancel(&preview.session_id);
                fail(&format!(
                    "Default branch moved from {} to {}; run `skillstar channel publish-preview {}` again.",
                    expected.trim(),
                    preview.commit_sha,
                    repository_id
                ));
            }
            if !json {
                print_publish_preview(&preview);
            }
            confirm_or_yes(
                &format!(
                    "Publish immutable release {} at commit {}?",
                    preview.tag_name, preview.commit_sha
                ),
                yes,
            );
            let published = facade.publish(&preview.session_id, title, notes).await?;
            if json {
                print_json(&published);
            } else {
                println!(
                    "✓ Published {} ({})",
                    published.manifest.tag_name, published.release.html_url
                );
            }
        }
        ChannelAdminCommand::Members {
            repository_id,
            json,
        } => {
            let snap = membership_facade()?.list_membership(repository_id).await?;
            if json {
                print_json(&snap);
            } else {
                println!("Members ({}):", snap.members.len());
                for m in snap.members {
                    println!(
                        "  {}  [{:?} / {}]",
                        m.user.login, m.role, m.github_role_name
                    );
                }
                println!("Pending invitations ({}):", snap.invitations.len());
                for inv in snap.invitations {
                    let invitee = inv
                        .invitee
                        .as_ref()
                        .map(|u| u.login.as_str())
                        .unwrap_or("-");
                    println!(
                        "  {}  @{}  [{:?} / {:?}]",
                        inv.id, invitee, inv.role, inv.status
                    );
                }
            }
        }
        ChannelAdminCommand::Invite(ChannelInviteArgs {
            repository_id,
            username,
            role,
            json,
        }) => {
            let parsed_role = match role.as_str() {
                "publisher" => ChannelInviteRole::Publisher,
                _ => ChannelInviteRole::Subscriber,
            };
            let action = membership_facade()?
                .invite(CreateChannelInvitationRequest {
                    repository_id,
                    username,
                    role: parsed_role,
                })
                .await?;
            if json {
                print_json(&action);
            } else {
                println!(
                    "Invitation for @{} ({:?}): {:?}",
                    action.username, action.role, action.status
                );
            }
        }
        ChannelAdminCommand::CancelInvite {
            repository_id,
            invitation_id,
            json,
        } => {
            let action = membership_facade()?
                .cancel(repository_id, invitation_id)
                .await?;
            if json {
                print_json(&action);
            } else {
                println!(
                    "✓ Cancelled invitation {} for @{}",
                    invitation_id, action.username
                );
            }
        }
        ChannelAdminCommand::Reinvite {
            repository_id,
            invitation_id,
            json,
        } => {
            let action = membership_facade()?
                .resend(repository_id, invitation_id)
                .await?;
            if json {
                print_json(&action);
            } else {
                println!(
                    "✓ Re-sent invitation for @{} ({:?}): {:?}",
                    action.username, action.role, action.status
                );
            }
        }
        ChannelAdminCommand::Revoke {
            repository_id,
            username,
            json,
        } => {
            let result = membership_facade()?
                .revoke_member(repository_id, &username)
                .await?;
            if json {
                print_json(&result);
            } else {
                println!(
                    "Revoke @{} on channel {}: {:?}",
                    result.username, result.repository_id, result.status
                );
                if let Some(role) = result.effective_role {
                    println!(
                        "  Note: inherited GitHub access remains ({:?}, source: {:?}); manage team/org access in GitHub.",
                        role, result.access_source
                    );
                }
            }
        }
        ChannelAdminCommand::Inbox { json } => {
            let invitations = membership_facade()?.list_inbox().await?;
            if json {
                print_json(&invitations);
            } else if invitations.is_empty() {
                println!("No pending channel invitations in inbox.");
            } else {
                for inv in invitations {
                    let inviter = inv
                        .inviter
                        .as_ref()
                        .map(|u| u.login.as_str())
                        .unwrap_or("unknown");
                    println!(
                        "{}  {}/{} (repo {})  from @{}  [{:?}]",
                        inv.id,
                        inv.owner,
                        inv.repository_name,
                        inv.repository_id,
                        inviter,
                        inv.effective_role
                    );
                }
            }
        }
        ChannelAdminCommand::AcceptInvite(ChannelAcceptInviteArgs {
            invitation_id,
            resume_repo,
            json,
        }) => {
            let facade = membership_facade()?;
            let descriptor = if let Some(repo_id) = resume_repo {
                facade.resume_accepted_channel(repo_id).await?
            } else if let Some(id) = invitation_id {
                facade.accept(id).await?
            } else {
                fail("Provide <invitation_id> or --resume-repo <repository_id>");
            };
            if json {
                print_json(&descriptor);
            } else {
                println!(
                    "✓ Accepted channel {} ({}/{}) [{:?}]",
                    descriptor.repository_id, descriptor.owner, descriptor.name, descriptor.status
                );
            }
        }
        ChannelAdminCommand::DeclineInvite {
            invitation_id,
            json,
        } => {
            let action = membership_facade()?.decline(invitation_id).await?;
            if json {
                print_json(&action);
            } else {
                println!("✓ Declined invitation {invitation_id}");
            }
        }
    }
    Ok(())
}

fn print_register_preview(preview: &crate::channel_ops::ExistingChannelScanPreview) {
    println!(
        "Scan preview for {}/{} (repo {}): {} total files",
        preview.repository.owner,
        preview.repository.name,
        preview.repository.repository_id,
        preview.total_files
    );
    println!("  Skills ({}):", preview.skills.len());
    for skill in &preview.skills {
        println!(
            "    - {} ({})",
            skill.id,
            if skill.folder_path.is_empty() {
                "."
            } else {
                &skill.folder_path
            }
        );
    }
    if !preview.non_skill_files.is_empty() {
        println!("  Non-skill tracked files ({}):", preview.non_skill_files.len());
        for path in &preview.non_skill_files {
            println!("    - {path}");
        }
    }
    if preview.exposure.full_repository_contents_readable || preview.exposure.full_history_readable
    {
        println!(
            "  Warning: channel members can read the full repository contents and complete Git history."
        );
    }
}

fn print_publish_preview(preview: &crate::channel_ops::ChannelPublishPreview) {
    println!(
        "Publish preview for channel {}: {} at commit {}",
        preview.repository_id, preview.tag_name, preview.commit_sha
    );
    for item in &preview.changes {
        println!(
            "  {:?}  {}  ({})",
            item.status,
            item.id,
            if item.content_root.is_empty() {
                "."
            } else {
                &item.content_root
            }
        );
    }
}
