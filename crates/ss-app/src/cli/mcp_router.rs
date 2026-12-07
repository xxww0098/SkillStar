//! `skillstar mcp route` and `skillstar mcp calls`.
//!
//! The router itself is `ss_mcp_hub::router`; this file is the terminal face:
//! run it in the foreground, and read the call log it writes. The GUI process
//! runs the same router from `ss_app::mcp_router`.

use anyhow::{Result, bail};
use chrono::{Local, TimeZone};
use ss_mcp_hub::calls::{self, McpActivity};

/// Serve the loopback MCP router until Ctrl-C.
pub fn cmd_mcp_route(port: Option<u16>, enable: bool) -> Result<()> {
    let mut config = ss_core::config::mcp_router::load();
    if let Some(port) = port {
        config.port = ss_core::config::mcp_router::resolve_port(port);
    }
    if enable && !config.enabled {
        config.enabled = true;
        ss_core::config::mcp_router::save(&config)?;
        let snapshot = ss_mcp_hub::sync_all()?;
        for warning in &snapshot.warnings {
            eprintln!("Warning [{}]: {}", warning.agent_id, warning.message);
        }
        println!(
            "MCP router enabled: routed servers are written to agents as the router's endpoint."
        );
    }

    let url = ss_mcp_hub::router::base_url(config.port);
    println!("SkillStar MCP router · {url}");
    println!("  per agent: {url}/mcp/<agent>");
    println!("  status:    skillstar mcp calls");
    if !config.enabled {
        eprintln!(
            "note: the router is still off in config/mcp_router.json, so no agent config points here yet; add --enable to turn it on and sync."
        );
    }
    if ss_mcp_hub::router::status().running {
        println!("It is already serving; nothing more to do.");
        return Ok(());
    }
    eprintln!("Ctrl-C stops it.");

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(ss_mcp_hub::router::serve(
        ss_mcp_hub::router::RouterConfig::new(config.port),
    ))
}

/// Print the call log's activity for a period, or clear the log.
pub fn cmd_mcp_calls(
    period: Option<&str>,
    server: Option<&str>,
    json: bool,
    clear: bool,
) -> Result<()> {
    if clear {
        calls::clear_calls()?;
        if json {
            println!("{{}}");
        } else {
            println!("MCP call log cleared.");
        }
        return Ok(());
    }

    let period = period.unwrap_or(calls::DEFAULT_PERIOD);
    let mut activity = calls::activity_now(period);
    if let Some(server) = server {
        activity.servers.retain(|entry| entry.name == server);
        if activity.servers.is_empty() {
            bail!("no call in the {period} window went to an MCP server called '{server}'");
        }
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&activity)?);
        return Ok(());
    }
    let router = ss_mcp_hub::router::status();
    println!(
        "Router · {} · {} · {}",
        router.url,
        if router.enabled { "enabled" } else { "off" },
        if router.running {
            "serving"
        } else {
            "not serving"
        }
    );
    print_activity(&activity);
    Ok(())
}

fn print_activity(activity: &McpActivity) {
    let bucket = if activity.bucket == "hour" {
        "hour"
    } else {
        "day"
    };
    println!(
        "MCP calls · {} · per {} · until {}",
        activity.period,
        bucket,
        format_ms(activity.until_ms)
    );
    println!(
        "  {} calls · {} failed · p50 {} ms · p95 {} ms · previous period {} calls / {} failed",
        activity.calls,
        activity.failed,
        activity.p50_ms,
        activity.p95_ms,
        activity.prev_calls,
        activity.prev_failed
    );
    if activity.servers.is_empty() {
        println!();
        println!("No call passed through the router in this window.");
        println!(
            "Turn it on with `skillstar mcp route --enable`, and mark a server routed (`skillstar mcp` in the GUI, or \"route\": true in data/mcp/library.json)."
        );
        return;
    }

    println!();
    println!(
        "  {:<28} {:>7} {:>7} {:>7} {:>7}  {}",
        "server", "calls", "failed", "p50", "p95", "last"
    );
    for server in &activity.servers {
        println!(
            "  {:<28} {:>7} {:>7} {:>7} {:>7}  {}",
            server.name,
            server.calls,
            server.failed,
            format!("{}ms", server.p50_ms),
            format!("{}ms", server.p95_ms),
            format_ms(server.last_ms)
        );
        for tool in &server.tools {
            println!(
                "      {:<24} {:>7} {:>7} {:>7}  {}",
                tool.name,
                tool.calls,
                tool.failed,
                format!("{}ms", tool.p95_ms),
                tool.last_error.clone().unwrap_or_default()
            );
        }
    }

    if !activity.failures.is_empty() {
        println!();
        println!("Failures:");
        for failure in &activity.failures {
            println!(
                "  {}/{}  x{}  {}",
                failure.server,
                failure.tool,
                failure.count,
                one_line(&failure.error)
            );
        }
    }
}

fn format_ms(ms: i64) -> String {
    if ms <= 0 {
        return "-".to_string();
    }
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|at| at.format("%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "-".to_string())
}

fn one_line(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= 120 {
        return line;
    }
    format!("{}...", line.chars().take(120).collect::<String>())
}
