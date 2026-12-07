//! Clap CLI type definitions for `skillstar mcp`.

use std::path::PathBuf;

use clap::{Args, Subcommand};

/// Subcommands of `skillstar mcp` that a person runs in a terminal.
/// `mcp serve` is dispatched before Clap.
#[derive(Subcommand)]
pub enum McpCliCommand {
    /// Show a plan diff and record a SkillStar approval
    Approve {
        /// Plan id from `recommend_project_skills`
        plan_id: String,
    },
    /// List managed external MCP servers and discovered unmanaged entries
    List {
        #[arg(long)]
        json: bool,
    },
    /// List supported external MCP clients and detection status
    Agents {
        #[arg(long)]
        installed: bool,
        #[arg(long)]
        json: bool,
    },
    /// Search the built-in MCP store (featured, offline snapshot, and optional online Registry)
    Store(McpStoreArgs),
    /// Add or update an external MCP server in the library and sync selected agents
    Add(McpAddArgs),
    /// Losslessly adopt discovered unmanaged MCP server(s) into SkillStar management
    Import(McpImportArgs),
    /// Remove a managed MCP server and withdraw ledger-owned entries from agents
    Remove {
        name: String,
        #[arg(long)]
        json: bool,
    },
    /// Reconcile all managed external MCP servers across configured agent files
    Sync {
        #[arg(long)]
        json: bool,
    },
    /// Probe live connectivity and list tools exposed by a managed MCP server
    Check {
        name: String,
        #[arg(long)]
        json: bool,
    },
    /// Search and install an MCP server from the built-in store
    StoreInstall(McpStoreInstallArgs),
    /// Pause a managed MCP server without removing it from the library
    Pause {
        name: String,
        #[arg(long)]
        json: bool,
    },
    /// Resume a paused MCP server and re-sync configured agents
    Resume {
        name: String,
        #[arg(long)]
        json: bool,
    },
    /// Remove an unmanaged discovered MCP server directly from an agent config
    RemoveFound {
        agent: String,
        name: String,
        #[arg(long)]
        json: bool,
    },
    /// Import MCP servers from pasted JSON/TOML/YAML/CLI text (`-` reads stdin)
    Paste(McpPasteArgs),
    /// Generate project-level MCP configuration snippets for active servers
    Snippets(McpSnippetsArgs),
    /// View or update disabled tools on a managed MCP server
    Tools(McpToolsArgs),
    /// Rename a managed MCP server and re-sync configured agents
    Rename(McpRenameArgs),
    /// Inspect or restore rolling MCP config backups
    Backups {
        #[command(subcommand)]
        command: McpBackupsCommand,
    },
    /// Serve the loopback MCP router in the foreground (agents reach routed servers here)
    Route(McpRouteArgs),
    /// Read (or clear) the MCP router's call log
    Calls(McpCallsArgs),
}

/// Arguments for `skillstar mcp route`.
#[derive(Args)]
pub struct McpRouteArgs {
    /// Loopback port to serve on (defaults to the one in `config/mcp_router.json`)
    #[arg(long)]
    pub port: Option<u16>,
    /// Turn the router on in config and sync agent configs to its endpoint
    #[arg(long)]
    pub enable: bool,
}

/// Arguments for `skillstar mcp calls`.
#[derive(Args)]
pub struct McpCallsArgs {
    /// Window to summarise: 24h, 7d or 30d (default 7d)
    #[arg(long)]
    pub period: Option<String>,
    /// Only this server's calls
    #[arg(long)]
    pub server: Option<String>,
    /// Delete the call log instead of reading it
    #[arg(long)]
    pub clear: bool,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar mcp store`.
#[derive(Args)]
pub struct McpStoreArgs {
    pub query: Option<String>,
    #[arg(long)]
    pub online: bool,
    #[arg(long, default_value_t = 30)]
    pub limit: usize,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar mcp add`.
#[derive(Args)]
pub struct McpAddArgs {
    pub name: String,
    #[arg(long, default_value = "stdio")]
    pub transport: String,
    #[arg(long)]
    pub command: Option<String>,
    #[arg(long = "arg")]
    pub args: Vec<String>,
    #[arg(long)]
    pub url: Option<String>,
    #[arg(long = "env")]
    pub envs: Vec<String>,
    #[arg(long = "header")]
    pub headers: Vec<String>,
    #[arg(long, value_delimiter = ',')]
    pub agent: Vec<String>,
    #[arg(long)]
    pub replace: bool,
    /// Reach agents through the loopback MCP router instead of writing this server's command/URL
    #[arg(long)]
    pub route: bool,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar mcp import`.
#[derive(Args)]
pub struct McpImportArgs {
    pub agent: Option<String>,
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long)]
    pub all: bool,
    #[arg(long)]
    pub replace: bool,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar mcp store-install`.
#[derive(Args)]
pub struct McpStoreInstallArgs {
    /// Store item id or search query
    pub item: String,
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long = "input")]
    pub inputs: Vec<String>,
    #[arg(long, value_delimiter = ',')]
    pub agent: Vec<String>,
    #[arg(long)]
    pub online: bool,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar mcp paste`.
#[derive(Args)]
pub struct McpPasteArgs {
    pub raw: String,
    #[arg(long, value_delimiter = ',')]
    pub agent: Vec<String>,
    #[arg(long)]
    pub replace: bool,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar mcp snippets`.
#[derive(Args)]
pub struct McpSnippetsArgs {
    #[arg(long = "project")]
    pub project_root: Option<PathBuf>,
    #[arg(long, value_delimiter = ',')]
    pub agent: Vec<String>,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar mcp tools`.
#[derive(Args)]
pub struct McpToolsArgs {
    pub name: String,
    #[arg(long, value_delimiter = ',')]
    pub disable: Vec<String>,
    #[arg(long, value_delimiter = ',')]
    pub enable: Vec<String>,
    #[arg(long)]
    pub enable_all: bool,
    #[arg(long)]
    pub json: bool,
}

/// Arguments for `skillstar mcp rename`.
#[derive(Args)]
pub struct McpRenameArgs {
    pub old_name: String,
    pub new_name: String,
    #[arg(long)]
    pub replace: bool,
    #[arg(long)]
    pub json: bool,
}

/// Subcommands of `skillstar mcp backups`.
#[derive(Subcommand)]
pub enum McpBackupsCommand {
    /// List rolling MCP config backups newest first
    List {
        #[arg(long)]
        limit: Option<usize>,
        #[arg(long)]
        json: bool,
    },
    /// Restore a rolling MCP config backup by id
    Restore {
        backup_id: String,
        #[arg(long = "target")]
        target_path: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
}
