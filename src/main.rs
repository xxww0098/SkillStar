//! Process entry for the skillstar binary.
//!
//! MCP serve runs before askpass and before any GUI or marketplace init.
//! Unknown arguments fall through to the GUI so OS launchers can still
//! start the app. `gui` opens the product shell (the nsh AppView host).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code"))]

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
unsafe extern "system" {
    fn SetErrorMode(uMode: u32) -> u32;
}

const PRODUCT_VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // MCP serve must run before askpass. Askpass prints to stdout and returns
    // when SKILLSTAR_GIT_ASKPASS_MODE=1, which would swallow the JSON-RPC stream.
    // Other mcp commands, including mcp approve, also skip askpass, then use
    // the normal CLI so their text stays out of the serve stdout.
    if ss_mcp::is_mcp_serve(&args) {
        let code = ss_mcp::serve();
        std::process::exit(code);
    }
    if !ss_mcp::is_mcp_invocation(&args) && ss_git::transport::handle_internal_askpass(&args) {
        return;
    }

    suppress_windows_error_dialogs();

    if args
        .get(1)
        .is_some_and(|arg| ss_app::cli::is_cli_subcommand(arg))
    {
        ss_app::cli::run(args, PRODUCT_VERSION);
        return;
    }
    launch_gui();
}

/// Launches the product GUI: the nsh AppView host over the TSX bundle built
/// from `gui/` (skills, marketplace, decks, projects, settings
/// and the accounts workbench). The GPUI shell this replaced is deleted
/// (D-110), so there is no second GUI path to fall back to.
fn launch_gui() {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        if let Err(err) = ss_gui_host::run(PRODUCT_VERSION) {
            eprintln!("skillstar gui failed: {err}");
            std::process::exit(1);
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        eprintln!(
            "skillstar gui: this build ships the macOS and Windows AppView hosts only; \
             use the CLI, or wire the nsh host for this platform"
        );
        std::process::exit(1);
    }
}

fn suppress_windows_error_dialogs() {
    #[cfg(windows)]
    // SAFETY: `SetErrorMode` takes a documented `SEM_*` bitmask and returns the previous mode;
    // it dereferences no caller memory. No `AllocConsole`: MCP serve inherits the parent's pipes.
    unsafe {
        SetErrorMode(0x0001 | 0x0002 | 0x8000);
    }
}
