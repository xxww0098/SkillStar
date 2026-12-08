#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code")]

use std::{env, fs, path::Path, process::Command};

fn compile(source: &Path, binary: &Path) {
    let rustc = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = Command::new(rustc)
        .arg("--edition=2024")
        .arg(source)
        .arg("-o")
        .arg(binary)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn stale_bundle_rebuild_uses_separate_cargo_directories() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let host = root.join("gui/host");
    fs::create_dir_all(&host).unwrap();
    let driver = root.join(format!("host-build{}", env::consts::EXE_SUFFIX));
    compile(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("gui/host/build.rs"),
        &driver,
    );
    let fake = root.join("nsh.rs");
    fs::write(
        &fake,
        r#"
        use std::{env, fs, path::PathBuf};
        fn main() {
            assert_ne!(env::var_os("CARGO_BUILD_TARGET_DIR"), env::var_os("OUTER_DIR"));
            for key in ["CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR"] {
                let dir = PathBuf::from(env::var_os(key).unwrap());
                assert_ne!(dir, PathBuf::from(env::var_os("OUTER_DIR").unwrap()));
            }
            let output = PathBuf::from(env::args_os().nth(3).unwrap());
            fs::create_dir_all(&output).unwrap();
            fs::write(output.join("bundle.js"), "rebuilt").unwrap();
        }
    "#,
    )
    .unwrap();
    compile(&fake, &root.join(format!("nsh{}", env::consts::EXE_SUFFIX)));
    let outer = root.join("outer");
    let mut path = vec![root.to_path_buf()];
    path.extend(env::split_paths(&env::var_os("PATH").unwrap()));
    let status = Command::new(driver)
        .env("PATH", env::join_paths(path).unwrap())
        .env("CARGO_MANIFEST_DIR", &host)
        .env("OUTER_DIR", &outer)
        .env("CARGO_BUILD_TARGET_DIR", &outer)
        .env("CARGO_TARGET_DIR", &outer)
        .env("CARGO_BUILD_BUILD_DIR", &outer)
        .env("OUT_DIR", outer.join("debug/build/host/out"))
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        fs::read_to_string(host.join("gen/bundle.js")).unwrap(),
        "rebuilt"
    );
}
