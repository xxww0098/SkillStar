//! Keep `gen/bundle.js` — the compiled TSX bundle embedded by `host/platform.rs` —
//! present and fresh for `cargo check` / `cargo build` / `cargo test`.
//!
//! When `gen/bundle.js` is missing, empty, or older than any input under
//! `App.tsx`, `nsh.json`, `../theme.json`, `src/`, or `ext/skillstar-native/`,
//! this script invokes `nsh build -o gen .` using an isolated target directory
//! under `OUT_DIR` so Cargo never deadlocks on the outer workspace lock.
//!
//! If `nsh` is not installed on the machine, only an initial missing bundle
//! writes an empty stub (with a `cargo:warning`); runtime explicitly refuses an
//! empty bundle instead of launching a blank window.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

#[expect(
    clippy::expect_used,
    reason = "cargo always supplies build-script environment variables and the workspace layout is fixed"
)]
fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let gen_dir = manifest_dir.join("gen");
    let bundle = gen_dir.join("bundle.js");
    let theme_json = manifest_dir
        .parent()
        .expect("gui/nsh sits inside gui/")
        .join("theme.json");

    let inputs = [
        manifest_dir.join("App.tsx"),
        manifest_dir.join("nsh.json"),
        theme_json,
        manifest_dir.join("src"),
        manifest_dir.join("ext/skillstar-native/Cargo.toml"),
        manifest_dir.join("ext/skillstar-native/src"),
    ];
    for input in &inputs {
        if input.exists() {
            println!("cargo:rerun-if-changed={}", input.display());
        }
    }
    println!("cargo:rerun-if-changed={}", bundle.display());
    println!("cargo:rerun-if-changed=build.rs");

    let fresh = fs::metadata(&bundle)
        .ok()
        .filter(|meta| meta.len() > 0)
        .and_then(|meta| meta.modified().ok())
        .is_some_and(|bundle_mtime| {
            let newest_input = inputs
                .iter()
                .filter_map(|p| newest_mtime(p))
                .max()
                .unwrap_or(SystemTime::UNIX_EPOCH);
            bundle_mtime >= newest_input
        });
    if fresh {
        return;
    }

    if !manifest_dir.join("App.tsx").is_file() {
        write_stub(&gen_dir, &bundle);
        println!("cargo:warning=gui/nsh/App.tsx is missing; wrote empty TSX bundle stub");
        return;
    }

    let Some(nsh) = find_nsh() else {
        if !bundle.is_file() {
            write_stub(&gen_dir, &bundle);
        }
        println!(
            "cargo:warning=nsh CLI not found on PATH; cannot rebuild gui/nsh/gen/bundle.js \
             (install nsh from https://nsh.dev)"
        );
        return;
    };

    let nsh_target = out_dir.join("nsh-target");
    let status = Command::new(&nsh)
        .current_dir(&manifest_dir)
        .env("CARGO_TARGET_DIR", &nsh_target)
        .args(["build", "-o", "gen", "."])
        .status();

    match status {
        Ok(s) if s.success() && fs::metadata(&bundle).is_ok_and(|m| m.len() > 0) => {}
        Ok(s) => {
            if !bundle.is_file() {
                write_stub(&gen_dir, &bundle);
            }
            eprintln!(
                "nsh build -o gen . failed (status: {s}); fix TSX/nshm errors before building ss-gui-nsh"
            );
            std::process::exit(1);
        }
        Err(err) => {
            if !bundle.is_file() {
                write_stub(&gen_dir, &bundle);
            }
            println!(
                "cargo:warning=failed to execute {}: {err}",
                nsh.display()
            );
        }
    }
}

fn write_stub(gen_dir: &Path, bundle: &Path) {
    if let Err(err) = fs::create_dir_all(gen_dir) {
        println!("cargo:warning=failed to create {}: {err}", gen_dir.display());
        return;
    }
    if let Err(err) = fs::write(bundle, "") {
        println!("cargo:warning=failed to write stub {}: {err}", bundle.display());
    }
}

fn find_nsh() -> Option<PathBuf> {
    if let Some(paths) = env::var_os("PATH") {
        let exe = if cfg!(windows) { "nsh.exe" } else { "nsh" };
        for dir in env::split_paths(&paths) {
            let candidate = dir.join(exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let home = env::var_os("HOME").map(PathBuf::from);
    if let Some(home) = home {
        for rel in [".local/bin/nsh", ".nsh/bin/nsh"] {
            let candidate = home.join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Some(local) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        for rel in ["nsh/nsh.exe", "nsh/bin/nsh.exe"] {
            let candidate = local.join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn newest_mtime(path: &Path) -> Option<SystemTime> {
    let meta = fs::metadata(path).ok()?;
    if meta.is_file() {
        return meta.modified().ok();
    }
    if !meta.is_dir() {
        return None;
    }
    let mut newest: Option<SystemTime> = None;
    let entries = fs::read_dir(path).ok()?;
    for entry in entries.flatten() {
        let child = entry.path();
        let name = child.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if matches!(name, ".nsh" | "gen" | "target" | "node_modules") {
            continue;
        }
        if let Some(ts) = newest_mtime(&child) {
            newest = Some(newest.map_or(ts, |cur| cur.max(ts)));
        }
    }
    newest
}
