//! `skillstar channel`: local status, GitHub organization channel admin,
//! publication, membership, subscription lifecycle and marketplace export.

mod admin;
mod subscription;

use std::future::Future;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

use clap::Subcommand;
use serde::Serialize;

use crate::channel_ops::{
    SharedChannelError, SharedChannelErrorCode, channel_auto_update_state,
    export_channel_marketplace, list_local_channels, list_local_subscriptions,
    set_channel_auto_update_enabled,
};

/// Subcommands of `skillstar channel`.
#[derive(Subcommand)]
pub enum ChannelCommand {
    /// List local channels and subscriptions (works offline / without GitHub sign-in)
    List {
        #[arg(long)]
        json: bool,
    },
    #[command(flatten)]
    Admin(admin::ChannelAdminCommand),
    #[command(flatten)]
    Subscription(subscription::ChannelSubscriptionCommand),
    /// Inspect or toggle per-channel protected automatic updates (local-only)
    AutoUpdate {
        repository_id: u64,
        #[arg(long, conflicts_with = "disable")]
        enable: bool,
        #[arg(long)]
        disable: bool,
        #[arg(long)]
        json: bool,
    },
    /// Export the channel's installed Skills as a Claude Code plugin
    /// marketplace directory (local-only: no GitHub sign-in, no network)
    ExportMarketplace {
        repository_id: u64,
        /// Directory to create; must not exist or be empty
        #[arg(long = "out")]
        out: PathBuf,
        #[arg(long)]
        json: bool,
    },
}

pub fn cmd_channel(command: ChannelCommand) {
    match command {
        ChannelCommand::List { json } => {
            if let Err(error) = run_local_list(json) {
                fail_channel(&error);
            }
        }
        ChannelCommand::AutoUpdate {
            repository_id,
            enable,
            disable,
            json,
        } => {
            if let Err(error) = run_local_auto_update(repository_id, enable, disable, json) {
                fail_channel(&error);
            }
        }
        ChannelCommand::ExportMarketplace {
            repository_id,
            out,
            json,
        } => export_marketplace(repository_id, &out, json),
        ChannelCommand::Admin(admin_command) => run_remote(admin::run(admin_command)),
        ChannelCommand::Subscription(sub_command) => run_remote(subscription::run(sub_command)),
    }
}

fn run_remote<F>(fut: F)
where
    F: Future<Output = Result<(), SharedChannelError>>,
{
    let runtime = build_runtime();
    if let Err(error) = runtime.block_on(fut) {
        fail_channel(&error);
    }
}

fn build_runtime() -> tokio::runtime::Runtime {
    match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(2)
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => fail(&format!("Failed to start async runtime: {error}")),
    }
}

#[derive(Serialize)]
struct LocalListOutput {
    channels: Vec<crate::channel_ops::SharedChannelDescriptor>,
    subscriptions: Vec<crate::channel_ops::ChannelSubscriptionView>,
}

fn run_local_list(json: bool) -> Result<(), SharedChannelError> {
    let channels = list_local_channels()?;
    let subscriptions = list_local_subscriptions()?;
    if json {
        print_json(&LocalListOutput {
            channels,
            subscriptions,
        });
        return Ok(());
    }
    if subscriptions.is_empty() && channels.is_empty() {
        println!("No shared channels or subscriptions.");
        return Ok(());
    }
    if !subscriptions.is_empty() {
        println!("Subscriptions:");
        for sub in &subscriptions {
            let revision = sub
                .target
                .as_ref()
                .map(|target| target.tag_name.as_str())
                .unwrap_or("-");
            let skills = if sub.selected_skill_ids.is_empty() {
                "-".to_string()
            } else {
                sub.selected_skill_ids.join(", ")
            };
            println!(
                "  {}  {}  [{:?} | auto-update={}]  {}",
                sub.repository_id,
                revision,
                sub.remote_state.status,
                if sub.auto_update.enabled { "on" } else { "off" },
                skills
            );
        }
    }
    if !channels.is_empty() {
        println!("Registered channels:");
        for ch in &channels {
            println!(
                "  {}  {}/{}  [{:?} | {:?}]",
                ch.repository_id, ch.owner, ch.name, ch.role, ch.status
            );
        }
    }
    Ok(())
}

fn run_local_auto_update(
    repository_id: u64,
    enable: bool,
    disable: bool,
    json: bool,
) -> Result<(), SharedChannelError> {
    let state = if enable || disable {
        build_runtime().block_on(set_channel_auto_update_enabled(repository_id, enable))?
    } else {
        channel_auto_update_state(repository_id)?
    };
    if json {
        print_json(&state);
    } else {
        println!(
            "Channel {repository_id} auto-update: {}",
            if state.enabled { "enabled" } else { "disabled" }
        );
        if let Some(next) = &state.next_check_at {
            println!("  Next check: {next}");
        }
        if let Some(last) = &state.last_run {
            println!("  Last run: {:?} ({})", last.status, last.started_at);
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct ExportMarketplaceOutput<'a> {
    repository_id: u64,
    revision: u64,
    path: &'a str,
    plugins: &'a [String],
    files: u64,
}

fn export_marketplace(repository_id: u64, out: &Path, json: bool) {
    match export_channel_marketplace(repository_id, out) {
        Ok(exported) => {
            if json {
                let output = ExportMarketplaceOutput {
                    repository_id: exported.repository_id,
                    revision: exported.revision,
                    path: &exported.root.display().to_string(),
                    plugins: &exported.plugin_names,
                    files: exported.files,
                };
                print_json(&output);
                return;
            }
            println!(
                "✓ Exported {} plugin(s) ({}) at revision {} to {} — {} files",
                exported.plugin_names.len(),
                exported.plugin_names.join(", "),
                exported.revision,
                exported.root.display(),
                exported.files
            );
            println!(
                "Push the directory to a git repository, then install it with: claude plugin marketplace add <owner>/<repo>"
            );
        }
        Err(error) => fail(&format!(
            "Export failed ({:?}): {}",
            error.code, error.message
        )),
    }
}

pub(super) fn confirm_or_yes(prompt: &str, yes: bool) {
    if yes {
        return;
    }
    if !io::stdin().is_terminal() {
        fail("Refusing to proceed without --yes in non-interactive mode.");
    }
    print!("{prompt} [y/N]: ");
    let _ = io::stdout().flush();
    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_err() {
        fail("Failed to read confirmation.");
    }
    if !matches!(input.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        fail("Cancelled.");
    }
}

pub(super) fn print_json<T: Serialize>(value: &T) {
    match serde_json::to_string_pretty(value) {
        Ok(text) => println!("{text}"),
        Err(error) => fail(&format!("Failed to serialize JSON output: {error}")),
    }
}

pub(super) fn fail_channel(error: &SharedChannelError) -> ! {
    if error.code == SharedChannelErrorCode::NotAuthenticated {
        fail(&format!(
            "Shared channels require a GitHub sign-in (open SkillStar desktop app → My Skills → Channels, or sign in from the sidebar): {}",
            error.message
        ));
    }
    fail(&error.message)
}

pub(super) fn fail(message: &str) -> ! {
    eprintln!("✗ {message}");
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::ChannelCommand;
    use crate::cli::{Cli, Commands};

    #[test]
    fn parses_all_channel_subcommands() {
        let cases: &[&[&str]] = &[
            &["skillstar", "channel", "list", "--json"],
            &["skillstar", "channel", "orgs", "--json"],
            &["skillstar", "channel", "create", "acme", "team-skills", "--description", "desc", "--json"],
            &["skillstar", "channel", "resume-create", "42", "--json"],
            &["skillstar", "channel", "register-scan", "10", "42", "--json"],
            &["skillstar", "channel", "register-confirm", "10", "42", "--yes", "--json"],
            &["skillstar", "channel", "publish-preview", "42", "--json"],
            &["skillstar", "channel", "publish", "42", "--title", "v1", "--notes", "n", "--yes", "--json"],
            &["skillstar", "channel", "members", "42", "--json"],
            &["skillstar", "channel", "invite", "42", "octocat", "--role", "publisher", "--json"],
            &["skillstar", "channel", "cancel-invite", "42", "101", "--json"],
            &["skillstar", "channel", "reinvite", "42", "101", "--json"],
            &["skillstar", "channel", "revoke", "42", "octocat", "--json"],
            &["skillstar", "channel", "inbox", "--json"],
            &["skillstar", "channel", "accept-invite", "101", "--json"],
            &["skillstar", "channel", "accept-invite", "--resume-repo", "42", "--json"],
            &["skillstar", "channel", "decline-invite", "101", "--json"],
            &["skillstar", "channel", "review", "42", "--json"],
            &["skillstar", "channel", "subscribe", "42", "--skill", "s1", "--json"],
            &["skillstar", "channel", "subscribe", "42", "--empty", "--json"],
            &["skillstar", "channel", "auto-update", "42", "--disable", "--json"],
            &["skillstar", "channel", "check", "42", "--json"],
            &["skillstar", "channel", "apply", "42", "--keep-local", "s1", "--json"],
            &["skillstar", "channel", "rollback", "42", "s1", "--revision", "3", "--discard-local", "--json"],
            &["skillstar", "channel", "resume-follow", "42", "s1", "--json"],
            &["skillstar", "channel", "removed-uninstall", "42", "s1", "--revoked", "--json"],
            &["skillstar", "channel", "removed-to-local", "42", "s1", "--local-name", "s1-copy", "--json"],
            &["skillstar", "channel", "export-marketplace", "42", "--out", "/tmp/mkt", "--json"],
        ];

        assert_eq!(cases.len(), 28);
        for argv in cases {
            let cli = Cli::try_parse_from(*argv)
                .unwrap_or_else(|err| panic!("failed to parse {:?}: {err}", argv));
            assert!(matches!(cli.command, Commands::Channel { .. }));
        }

        let cli = Cli::try_parse_from([
            "skillstar",
            "channel",
            "auto-update",
            "42",
            "--disable",
        ])
        .unwrap();
        match cli.command {
            Commands::Channel {
                command:
                    ChannelCommand::AutoUpdate {
                        repository_id,
                        enable,
                        disable,
                        json,
                    },
            } => {
                assert_eq!(repository_id, 42);
                assert!(!enable);
                assert!(disable);
                assert!(!json);
            }
            _ => panic!("expected channel auto-update"),
        }
    }
}
