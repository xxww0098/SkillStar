#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "performance benchmark harness"
)]

use std::time::Instant;

use skillstar_native::nshm_api::runtime::BrandAssets;

#[test]
#[ignore = "performance benchmark"]
fn bench_brand_assets_and_icons() {
    let icon_names = [
        "search", "settings", "refresh", "trash", "plus", "check", "x", "chevron-down",
        "chevron-right", "external-link",
    ];
    let agent_ids = [
        "claude-code", "codex", "cursor", "gemini-cli", "opencode", "antigravity", "kiro",
        "grok", "deepseek", "workbuddy", "qoder-cn", "zcode", "devin", "goose", "hermes",
        "cline", "amp", "droid", "continue", "aider-desk",
    ];

    let t0 = Instant::now();
    let mut ui_bytes = 0usize;
    for _ in 0..100 {
        for name in icon_names {
            let p = BrandAssets::ui_icon_uri(name.to_string(), "#e2e8f0".to_string());
            ui_bytes += p.len();
        }
    }
    let ui_elapsed = t0.elapsed();

    let t1 = Instant::now();
    let mut agent_bytes = 0usize;
    for _ in 0..50 {
        for id in agent_ids {
            let p = BrandAssets::agent_icon_uri(id.to_string(), false);
            agent_bytes += p.len();
        }
    }
    let agent_elapsed = t1.elapsed();

    let hermes_raw = BrandAssets::agent_icon_uri("hermes".to_string(), false);
    println!(
        "BENCH ss-gui-nshm::brand_ui_icons_1000x = {:.3} ms (total_bytes={ui_bytes})",
        ui_elapsed.as_secs_f64() * 1000.0
    );
    println!(
        "BENCH ss-gui-nshm::brand_agent_icons_1000x = {:.3} ms (total_bytes={agent_bytes}, hermes_uri_len={})",
        agent_elapsed.as_secs_f64() * 1000.0,
        hermes_raw.len()
    );
}
