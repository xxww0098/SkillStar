#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "a test stops at its first failed step; the floor protects production code"
)]

use std::process::Command;

/// The desktop shell is built as a thin host (`ss-gui-nsh`) embedding the
/// compiled TSX bundle and registering the Rust `nshm` extension crate
/// (`ss-gui-nshm` / `skillstar_native`, D-145).
#[test]
fn desktop_build_has_a_single_rust_gui() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = Command::new(env!("CARGO"))
        .current_dir(manifest)
        .args([
            "metadata",
            "--locked",
            "--offline",
            "--no-deps",
            "--format-version",
            "1",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let graph = String::from_utf8(output.stdout).unwrap();
    let gui_crates: std::collections::BTreeSet<_> = graph
        .split('"')
        .filter(|name| name.starts_with("ss-gui-"))
        .collect();
    assert_eq!(gui_crates, ["ss-gui-nsh", "ss-gui-nshm"].into());
    assert!(graph.contains(r#""name":"ss_gui_nsh""#));
    assert!(graph.contains(r#""name":"skillstar_native""#));
    assert!(!graph.contains(r#""name":"ss_gui_kit""#));
}

#[test]
fn tsx_app_uses_bundle_and_nshm_extension() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let nsh_json = std::fs::read_to_string(root.join("gui/nsh/nsh.json")).expect("nsh.json");
    assert!(nsh_json.contains(r#""ss-gui-nshm""#));
    assert!(!nsh_json.contains(r#""root""#));
    assert!(!nsh_json.contains(r#""rust""#));
    assert!(root.join("gui/nsh/App.tsx").is_file());
    let host_platform =
        std::fs::read_to_string(root.join("gui/nsh/host/platform.rs")).expect("host/platform.rs");
    assert!(host_platform.contains("AppSource::Bundle"));
    assert!(!host_platform.contains("AppSource::Rust"));
}

#[test]
fn desktop_packages_and_executable_use_the_migrated_brand_assets() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let ico = "gui/nsh/assets/brand/skillstar.ico";
    let png = "gui/nsh/assets/brand/skillstar.png";
    let windows = include_str!("../scripts/release/windows-installer.ps1").replace('\\', "/");
    let macos = include_str!("../scripts/release/macos-dmg.sh");
    assert!(windows.contains(&format!("Join-Path $RepoRoot '{ico}'")));
    assert!(include_str!("../build.rs").contains(&format!("\"{ico}\"")));
    assert!(macos.contains(&format!("ICON=\"$REPO_ROOT/{png}\"")));
    let icon = std::fs::read(root.join(ico)).expect("Windows app icon");
    assert!(icon.starts_with(&[0, 0, 1, 0]));
    assert!(icon[4] > 1, "multi-resolution ICO required");
    let logo = std::fs::read(root.join(png)).expect("macOS app icon");
    assert!(logo.starts_with(b"\x89PNG\r\n\x1a\n"));
    let width = u32::from_be_bytes(logo[16..20].try_into().unwrap());
    assert!(width >= 512);
    assert_eq!(logo[16..20], logo[20..24]);
}
