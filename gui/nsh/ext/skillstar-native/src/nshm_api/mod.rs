//! Public NSH module (`nshm`) surface exported to the TSX shell as `"skillstar-native"`.
//!
//! Splits responsibilities cleanly:
//! - [`runtime`]: lifecycle (`Runtime`), macOS Dock/AppKit (`Platform`), embedded
//!   brand/agent/icon `data:` URIs (`BrandAssets`), and drag-reorder geometry (`DragOrder`).
//! - [`shell_bridge`]: bridge between the TSX shell/windows and the mounted Rust
//!   page hosts (`NativeHostRoot` and host surfaces for pages not yet in TSX).
//! - [`components`]: reusable native heavy-compute/visual components (`SkyBackdrop`,
//!   `UsageMeter`, `MarkdownView`, `GallerySurface`).
//! - [`projects`]: asynchronous `ProjectsDomain` bridge for the TSX Projects page.
//! - [`settings`]: `SettingsDomain` runtime metadata for the TSX Settings overlay.

use nsh_core::prelude::*;

pub mod components;
pub mod projects;
pub mod runtime;
pub mod settings;
pub mod shell_bridge;

/// Register every module and component exposed by `"skillstar-native"`.
pub fn register(registry: &mut Registry) {
    runtime::register(registry);
    components::register(registry);
    shell_bridge::register(registry);
    projects::register(registry);
    settings::register(registry);
}
