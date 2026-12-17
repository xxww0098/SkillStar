#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "a test stops at its first failed step; the floor protects production code"
)]

use std::process::Command;

/// The desktop shell is built as a Rust library in the product's own Cargo
/// graph. The workspace includes both the package and its library target.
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
    assert_eq!(gui_crates, ["ss-gui-kit"].into());
    assert!(graph.contains(r#""name":"ss_gui_kit""#));
}

#[test]
fn desktop_packages_and_executable_use_the_migrated_brand_assets() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let ico = "gui/kit/assets/brand/skillstar.ico";
    let png = "gui/kit/assets/brand/skillstar.png";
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
