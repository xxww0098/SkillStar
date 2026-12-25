//! Process startup for the TSX + `nshm` desktop host (`ss-gui-nsh`).
//!
//! Sequence: acquire single-instance lock -> store startup context into
//! `skillstar_native::runtime_boot` -> init logging -> `prepare_process` ->
//! start domain Tokio runtime & background wakes -> launch platform host with
//! the embedded TSX bundle.

use nsh_core::platform::Appearance;
use skillstar_native::{gui_prefs, runtime_boot, single_instance};

/// Launch the SkillStar desktop shell in TSX + `nshm` mode.
pub fn run(product_version: &'static str) -> anyhow::Result<()> {
    let Some(request) = single_instance::acquire()? else {
        return Ok(());
    };
    let prefs = gui_prefs::load();
    runtime_boot::init_host_context(product_version, prefs.clone(), request);
    ss_core::infra::logging::init();
    ss_app::bootstrap::prepare_process();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("skillstar-domain")
        .enable_all()
        .build()?;
    let _domain = runtime.enter();
    ss_app::bootstrap::spawn_gui_background(runtime.handle(), product_version);
    crate::platform::run(Start {
        appearance: if prefs.is_paper() {
            Appearance::Light
        } else {
            Appearance::Dark
        },
        dock_icon: prefs.dock_icon,
    })
}

/// Startup visual/platform knobs resolved from `gui_prefs.json` before frame 1.
pub(crate) struct Start {
    #[cfg_attr(
        not(any(target_os = "macos", target_os = "windows")),
        allow(dead_code, reason = "desktop GUI hosts exist only on macOS and Windows")
    )]
    pub(crate) appearance: Appearance,
    #[cfg_attr(
        not(target_os = "macos"),
        allow(dead_code, reason = "Dock activation policy applies only on macOS")
    )]
    pub(crate) dock_icon: bool,
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_entry_takes_the_product_version() {
        let _: fn(&'static str) -> anyhow::Result<()> = super::run;
    }
}
