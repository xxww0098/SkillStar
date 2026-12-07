//! SkillStar CLI types and dispatcher.

use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand};

mod backups;
mod channel;
mod commands;
mod doctor;
mod install;
mod install_json;
mod install_preview;
mod list_json;
mod manage;
mod mcp_approve;
mod mcp_args;
mod mcp_hub;
mod package_skills;
mod team;
mod update;
mod use_skill;

pub use channel::{ChannelCommand, cmd_channel};
pub use commands::*;
pub use install::cmd_install;
pub use manage::{cmd_publish, cmd_remove};
pub use mcp_args::{McpBackupsCommand, McpCliCommand};
mod mcp_router;
pub use update::{UpdateOpts, cmd_update};

mod helpers;
pub use helpers::*;

/// CLI root type — owned by this crate.
#[derive(Parser)]
#[command(
    name = "skillstar",
    about = "SkillStar — Skill management for AI agents"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

/// All top-level CLI commands.
#[derive(Subcommand)]
pub enum Commands {
    /// List installed skills (hub + local authored)
    List {
        /// Only show local-authored skills
        #[arg(long)]
        local: bool,
        /// Only show hub (repo-backed) skills
        #[arg(long)]
        hub: bool,
        /// Output as JSON. Field names match the skills CLI list output.
        #[arg(long)]
        json: bool,
    },
    /// Search skills in the marketplace
    #[command(alias = "search")]
    Find(FindArgs),
    /// Install a skill from a Git URL, owner/repo, or local path
    #[command(alias = "add")]
    Install(InstallArgs),
    /// Print a prompt for one skill without installing it
    Use(UseArgs),
    /// Update installed skills
    ///
    /// Without a name: check upstream first and update only the Skills that
    /// changed. With a name: update that Skill from upstream now.
    Update(UpdateArgs),
    /// Report skill storage health. `--fix` repairs only what SkillStar can prove it owns.
    /// `--adopt` previews taking Agent-installed skills under management; `--apply` does it.
    Doctor(DoctorArgs),
    /// Shared channels: check, apply and roll back channel releases
    Channel {
        #[command(subcommand)]
        command: ChannelCommand,
    },
    /// Remove one or more installed skills
    #[command(alias = "rm", alias = "uninstall")]
    Remove(RemoveArgs),
    /// Create a new skill template in the current directory
    #[command(alias = "create")]
    Init {
        /// Folder name to create (defaults to `my-new-skill`)
        name: Option<String>,
    },
    /// Publish current directory as a skill to GitHub
    Publish,
    /// Preview the project package.json skills field. Writes nothing.
    #[command(alias = "skills-field")]
    PackageSkills {
        /// Project directory. Defaults to the current directory.
        #[arg(long)]
        project: Option<String>,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Force launch GUI mode
    Gui,
    /// Terminal commands for the project-skill MCP. `serve` is handled before Clap.
    Mcp {
        #[command(subcommand)]
        command: McpCliCommand,
    },
    /// Team intelligence: recall, health, friction notes, digest
    Team {
        #[command(subcommand)]
        command: TeamCommand,
    },
    /// Inspect, restore, or clear skill backups in data/skills/backups/
    Backups {
        #[command(subcommand)]
        command: backups::BackupsCommand,
    },
}

/// Arguments for `skillstar find` / `search`.
#[derive(Args)]
pub struct FindArgs {
    /// Search query — fuzzy matches name, description, author
    pub query: Option<String>,
    /// Max number of results
    #[arg(long, short = 'n', default_value_t = 20)]
    pub limit: u32,
    /// Output as JSON (non-interactive)
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar install` / `add`.
#[derive(Args)]
pub struct InstallArgs {
    /// Install to selected Agent user directories instead of a project
    #[arg(long, short = 'g')]
    pub global: bool,
    /// Target project path for project-level install (defaults to current dir)
    #[arg(long, conflicts_with = "global")]
    pub project: Option<String>,
    /// Target agent id(s), repeatable or comma-separated, e.g. --agent codex,opencode
    #[arg(long = "agent", short = 'a', value_delimiter = ',')]
    pub agent: Vec<String>,
    /// Explicit skill name (useful when one repo contains multiple skills)
    #[arg(long)]
    pub name: Option<String>,
    /// Skill name filter(s) for selective install from multi-skill repos (repeatable or comma-separated)
    #[arg(long = "skill", short = 's', value_delimiter = ',')]
    pub skill: Vec<String>,
    /// List skills in the source without installing
    #[arg(long, short = 'l', conflicts_with_all = ["all", "preview"])]
    pub list: bool,
    /// Install every discovered skill to every supported Agent without prompts
    #[arg(long, conflicts_with_all = ["skill", "name"])]
    pub all: bool,
    /// Skip prompts (all skills; Settings-enabled Agents; Project scope)
    #[arg(long, short = 'y')]
    pub yes: bool,
    /// Copy files instead of linking for project or global Agent targets
    #[arg(long)]
    pub copy: bool,
    /// Preview/dry-run: show what would be installed without mutating hub, lockfile, or project links
    #[arg(long)]
    pub preview: bool,
    /// Refresh the source cache from upstream before scanning
    #[arg(long)]
    pub refresh: bool,
    /// Print one JSON result per skill. Requires --yes or --all and never prompts.
    #[arg(long)]
    pub json: bool,
    /// Git URL of the skill repository
    pub url: String,
}

/// Arguments for `skillstar use`.
#[derive(Args)]
pub struct UseArgs {
    /// Git URL, owner/repo, well-known host, or local skill directory
    pub source: String,
    /// Skill name when the source contains more than one
    #[arg(long)]
    pub skill: Option<String>,
    /// Launch one local agent with the prompt instead of printing it
    #[arg(long)]
    pub agent: Option<String>,
    /// Search nested skill directories instead of stopping at the first container
    #[arg(long)]
    pub full_depth: bool,
}

/// Arguments for `skillstar update`.
#[derive(Args)]
pub struct UpdateArgs {
    /// Name of a specific skill to update (updates all changed ones if omitted)
    pub name: Option<String>,
    /// Only check upstream and report; change nothing
    #[arg(long, conflicts_with = "dry_run")]
    pub check: bool,
    /// Show what would be updated; change nothing
    #[arg(long)]
    pub dry_run: bool,
}

/// Arguments for `skillstar doctor`.
#[derive(Args)]
pub struct DoctorArgs {
    /// Print the report, and the repair outcome when `--fix` or `--adopt` is set, as JSON
    #[arg(long)]
    pub json: bool,
    /// Apply the ownership repair plan. Does not adopt Agent directories.
    #[arg(long)]
    pub fix: bool,
    /// With `--fix`, show what would change and write nothing
    #[arg(long, requires = "fix")]
    pub dry_run: bool,
    /// Preview Agent-skill intake. Writes nothing unless `--apply` is also set.
    #[arg(long)]
    pub adopt: bool,
    /// With `--adopt`, carry out the previewed intake.
    #[arg(long, requires = "adopt")]
    pub apply: bool,
}

/// Arguments for `skillstar remove` / `rm` / `uninstall`.
#[derive(Args)]
pub struct RemoveArgs {
    /// Skill name(s) or source(s) to remove — space- or comma-separated (e.g. `rm a b` or `rm a,b`); a name that is not an installed skill matches a lock source and removes every skill from it
    #[arg(required_unless_present = "all", value_delimiter = ',')]
    pub names: Vec<String>,
    /// Remove every installed skill
    #[arg(long)]
    pub all: bool,
    /// Skip confirmation prompt
    #[arg(long, short = 'y')]
    pub yes: bool,
}

/// Subcommands of `skillstar team`.
#[derive(Subcommand)]
pub enum TeamCommand {
    /// Search installed skills and local notes (BM25 + neighbor boost)
    Recall {
        /// Keywords describing the current task
        query: String,
        /// Max number of hits
        #[arg(long, short = 'n', default_value_t = 12)]
        limit: u32,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show skill health (usage × freshness × recall)
    Health {
        #[arg(long)]
        json: bool,
    },
    /// Summarize coverage, silent skills, friction, and recent notes
    Digest {
        #[arg(long)]
        json: bool,
    },
    /// Save a friction-triggered note (local; not a tutorial)
    Share(TeamShareArgs),
    /// List saved team notes
    Notes {
        #[arg(long)]
        json: bool,
    },
    /// Record session friction (interrupts, rejects, retries, corrections)
    Friction(TeamFrictionArgs),
    /// Record that an installed skill was used
    Used {
        /// Installed skill name
        name: String,
    },
}

/// Arguments for `skillstar team share`.
#[derive(Args)]
pub struct TeamShareArgs {
    #[arg(long)]
    pub title: String,
    #[arg(long)]
    pub body: String,
    /// Optional related installed skill
    #[arg(long)]
    pub skill: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub tags: Vec<String>,
    #[arg(long, default_value_t = 0.7)]
    pub confidence: f32,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar team friction`.
#[derive(Args)]
pub struct TeamFrictionArgs {
    #[arg(long, default_value_t = 0)]
    pub interrupts: u32,
    #[arg(long, default_value_t = 0)]
    pub rejects: u32,
    #[arg(long, default_value_t = 0)]
    pub retries: u32,
    #[arg(long, default_value_t = 0)]
    pub corrections: u32,
    #[arg(long)]
    pub task: Option<String>,
    #[arg(long)]
    pub json: bool,
}

/// Options passed to the install handler.
pub struct InstallOpts<'a> {
    pub url: &'a str,
    pub name: Option<&'a str>,
    pub skill: &'a [String],
    pub global: bool,
    pub project: Option<&'a str>,
    pub agent: &'a [String],
    pub list: bool,
    pub all: bool,
    pub yes: bool,
    pub copy: bool,
    pub preview: bool,
    pub refresh: bool,
    pub json: bool,
}

/// Options passed to the remove handler.
pub struct RemoveOpts<'a> {
    pub names: &'a [String],
    pub all: bool,
    pub yes: bool,
}

fn parse_args(args: Vec<String>, product_version: &'static str) -> clap::error::Result<Cli> {
    let mut command = Cli::command().version(product_version);
    let mut matches = command.try_get_matches_from_mut(args)?;
    Cli::from_arg_matches_mut(&mut matches).map_err(|error| error.format(&mut command))
}

/// Dispatch after the same ordered migrations used by the GUI host.
pub fn run(args: Vec<String>, product_version: &'static str) {
    crate::bootstrap::prepare_process();
    let cli = parse_args(args, product_version).unwrap_or_else(|error| error.exit());

    match cli.command {
        Commands::List { local, hub, json } => cmd_list(cmd_list_filter(local, hub), json),
        Commands::Find(FindArgs { query, limit, json }) => {
            cmd_find(query.as_deref(), limit, json)
        }
        Commands::Install(InstallArgs {
            url,
            global,
            project,
            agent,
            name,
            skill,
            list,
            all,
            yes,
            copy,
            preview,
            refresh,
            json,
        }) => cmd_install(InstallOpts {
            url: &url,
            name: name.as_deref(),
            skill: &skill,
            global,
            project: project.as_deref(),
            agent: &agent,
            list,
            all,
            yes,
            copy,
            preview,
            refresh,
            json,
        }),
        Commands::Use(UseArgs {
            source,
            skill,
            agent,
            full_depth,
        }) => use_skill::cmd_use(&source, skill.as_deref(), agent.as_deref(), full_depth),
        Commands::Update(UpdateArgs {
            name,
            check,
            dry_run,
        }) => cmd_update(UpdateOpts {
            name: name.as_deref(),
            check,
            dry_run,
        }),
        Commands::Doctor(DoctorArgs {
            json,
            fix,
            dry_run,
            adopt,
            apply,
        }) => doctor::cmd_doctor(json, fix, dry_run, adopt, apply),
        Commands::Channel { command } => cmd_channel(command),
        Commands::Remove(RemoveArgs { names, all, yes }) => cmd_remove(RemoveOpts {
            names: &names,
            all,
            yes,
        }),
        Commands::Init { name } => cmd_init(name.as_deref()),
        Commands::Publish => cmd_publish(),
        Commands::PackageSkills { project, json } => {
            package_skills::cmd_package_skills(project.as_deref(), json)
        }
        Commands::Gui => println!("Launching SkillStar GUI..."),
        Commands::Mcp { command } => match command {
            McpCliCommand::Approve { plan_id } => mcp_approve::cmd_approve(&plan_id),
            other => mcp_hub::cmd_mcp_hub(other),
        },
        Commands::Team { command } => match command {
            TeamCommand::Recall { query, limit, json } => team::cmd_recall(&query, limit, json),
            TeamCommand::Health { json } => team::cmd_health(json),
            TeamCommand::Digest { json } => team::cmd_digest(json),
            TeamCommand::Share(TeamShareArgs {
                title,
                body,
                skill,
                tags,
                confidence,
                json,
            }) => team::cmd_share(&title, &body, skill.as_deref(), &tags, confidence, json),
            TeamCommand::Notes { json } => team::cmd_notes(json),
            TeamCommand::Friction(TeamFrictionArgs {
                interrupts,
                rejects,
                retries,
                corrections,
                task,
                json,
            }) => team::cmd_friction(
                interrupts,
                rejects,
                retries,
                corrections,
                task.as_deref(),
                json,
            ),
            TeamCommand::Used { name } => team::cmd_used(&name),
        },
        Commands::Backups { command } => backups::cmd_backups(command),
    }
}

/// Route declared commands and aliases to Clap, leaving the GUI command to the host.
pub fn is_cli_subcommand(first_arg: &str) -> bool {
    matches!(first_arg, "help" | "-h" | "--help" | "-V" | "--version")
        || Cli::command()
            .find_subcommand(first_arg)
            .is_some_and(|command| command.get_name() != "gui")
}

// ── Input classification (install/add routing) ───────────────────────

/// Classify a raw `install`/`add` argument to route to the right installer.
pub enum AddKind {
    Repo,
    Bundle(std::path::PathBuf),
    LocalDir(std::path::PathBuf),
}

pub fn classify_add_input(input: &str) -> AddKind {
    let trimmed = input.trim();
    let lower = trimmed.to_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("git@")
        || lower.starts_with("ssh://")
    {
        return AddKind::Repo;
    }
    let looks_like_path = trimmed.starts_with('.')
        || trimmed.starts_with('/')
        || trimmed.starts_with('~')
        || trimmed.starts_with('\\')
        || (trimmed.len() >= 2 && trimmed.chars().nth(1) == Some(':'));
    if looks_like_path {
        let expanded = expand_tilde(trimmed);
        let path = std::path::PathBuf::from(&expanded);
        if is_bundle_file(&path) {
            return AddKind::Bundle(path);
        }
        if path.is_dir() {
            return AddKind::LocalDir(path);
        }
    }
    AddKind::Repo
}

fn expand_tilde(input: &str) -> String {
    if let Some(rest) = input.strip_prefix("~/")
        && let Some(home) = dirs::home_dir()
    {
        return home.join(rest).to_string_lossy().to_string();
    }
    if input == "~"
        && let Some(home) = dirs::home_dir()
    {
        return home.to_string_lossy().to_string();
    }
    input.to_string()
}

fn is_bundle_file(path: &std::path::Path) -> bool {
    if !path.is_file() {
        return false;
    }
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("ags") | Some("agd")
    )
}

#[cfg(test)]
mod mode_tests {
    use super::{Cli, CommandFactory, is_cli_subcommand};

    #[test]
    fn version_flag_reports_the_binary_version() {
        let result = super::parse_args(vec!["skillstar".into(), "--version".into()], "12.34.56");
        let error = result.err().expect("Clap prints the version and exits");
        assert_eq!(error.kind(), clap::error::ErrorKind::DisplayVersion);
        assert_eq!(error.to_string().trim(), "skillstar 12.34.56");
    }

    #[test]
    fn dispatch_follows_the_clap_command_tree() {
        for command in Cli::command().get_subcommands() {
            for name in std::iter::once(command.get_name()).chain(command.get_all_aliases()) {
                assert_eq!(
                    is_cli_subcommand(name),
                    command.get_name() != "gui",
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn established_commands_aliases_and_entry_flags_still_reach_cli() {
        for arg in [
            "list", "find", "search", "install", "add", "use", "update", "doctor", "remove", "rm",
            "uninstall", "init", "create", "publish", "package-skills", "skills-field", "channel",
            "mcp", "team", "backups", "help", "-h", "--help", "-V", "--version",
        ] {
            assert!(is_cli_subcommand(arg), "{arg} should be CLI");
        }
    }

    #[test]
    fn gui_and_unknown_launcher_args_open_the_window() {
        for arg in ["gui", "totally-unknown", "--some-os-flag", ""] {
            assert!(!is_cli_subcommand(arg), "{arg} should reach the host");
        }
    }

    #[test]
    fn cli_command_tree_fits_within_windows_1mib_stack() {
        const WINDOWS_DEFAULT_STACK: usize = 1024 * 1024;
        std::thread::Builder::new()
            .name("cli-1mib-stack".into())
            .stack_size(WINDOWS_DEFAULT_STACK)
            .spawn(|| {
                assert!(is_cli_subcommand("channel"));
                assert!(is_cli_subcommand("mcp"));
                assert!(!is_cli_subcommand("gui"));

                Cli::command().debug_assert();

                let help_err =
                    super::parse_args(vec!["skillstar".into(), "--help".into()], "0.0.2")
                        .err()
                        .expect("--help triggers DisplayHelp");
                assert_eq!(help_err.kind(), clap::error::ErrorKind::DisplayHelp);

                let version_err =
                    super::parse_args(vec!["skillstar".into(), "--version".into()], "0.0.2")
                        .err()
                        .expect("--version triggers DisplayVersion");
                assert_eq!(version_err.kind(), clap::error::ErrorKind::DisplayVersion);

                for argv in [
                    &["skillstar", "install", "--all", "--yes", "https://example.com/repo"][..],
                    &["skillstar", "channel", "publish", "42", "--title", "v1", "--yes"][..],
                    &["skillstar", "channel", "subscribe", "42", "--skill", "a,b"][..],
                    &["skillstar", "mcp", "add", "srv", "--command", "npx", "--json"][..],
                    &["skillstar", "team", "share", "--title", "t", "--body", "b"][..],
                ] {
                    super::parse_args(argv.iter().map(|s| (*s).to_string()).collect(), "0.0.2")
                        .unwrap_or_else(|err| panic!("failed to parse {:?}: {err}", argv));
                }
            })
            .expect("spawn 1 MiB stack check thread")
            .join()
            .expect("CLI command construction/parsing overflowed a 1 MiB stack");
    }
}
