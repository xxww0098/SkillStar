#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unreachable, reason = "a test stops at its first failed step; the floor protects production code")]

use std::{fs, path::Path, process::Command};

fn cli_in(home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_skillstar"));
    command
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("SKILLSTAR_TOOL_SYNC_HOME", home)
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("APPDATA", home.join("AppData/Roaming"))
        .env("LOCALAPPDATA", home.join("AppData/Local"))
        .env_remove("SKILLSTAR_DATA_DIR")
        .env_remove("SKILLSTAR_HUB_DIR")
        .env_remove("SKILLSTAR_GIT_ASKPASS_MODE");
    command
}

fn version_in(home: &Path) {
    let output = cli_in(home).arg("--version").output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        concat!("skillstar ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn backups_list_prints_a_restorable_id_for_legacy_snapshots() {
    let home = tempfile::tempdir().unwrap();
    let skills = home.path().join(".skillstar/data/skills");
    let id = "0001700000000000-0001-long-skill-name";
    let backup = skills.join("backups").join(id);
    fs::create_dir_all(backup.join("content")).unwrap();
    fs::write(backup.join("content/SKILL.md"), "legacy skill").unwrap();
    fs::write(
        backup.join("metadata.json"),
        format!(r#"{{"id":"{id}","skillName":"long-skill-name","createdAt":"old","sizeBytes":12,"reason":"uninstall"}}"#),
    )
    .unwrap();
    let list = cli_in(home.path())
        .args(["backups", "list"])
        .output()
        .unwrap();
    assert!(
        list.status.success(),
        "{}",
        String::from_utf8_lossy(&list.stderr)
    );
    let stdout = String::from_utf8(list.stdout).unwrap();
    let printed = stdout
        .lines()
        .find(|line| line.contains("uninstall"))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap();
    assert_eq!(printed, id);
    let restore = cli_in(home.path())
        .args(["backups", "restore", printed])
        .output()
        .unwrap();
    assert!(
        restore.status.success(),
        "{}",
        String::from_utf8_lossy(&restore.stderr)
    );
    assert_eq!(
        fs::read_to_string(skills.join("installed/long-skill-name/SKILL.md")).unwrap(),
        "legacy skill"
    );
}

#[test]
fn cli_converts_legacy_installs_before_finishing_cleanup() {
    for already_marked in [false, true] {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join(".skillstar");
        let legacy = root.join(".agents");
        fs::create_dir_all(legacy.join("skills/example")).unwrap();
        fs::write(
            legacy.join(".skill-lock.json"),
            r#"{"skills":[{"name":"example","git_url":"https://example.invalid/org/skills"}]}"#,
        )
        .unwrap();
        let state = root.join("state");
        if already_marked {
            fs::create_dir_all(&state).unwrap();
            fs::write(state.join("agents-migration-done"), "previous startup").unwrap();
        }

        version_in(home.path());
        let pending = state.join("legacy-reinstall.json");
        let first = fs::read_to_string(&pending).expect("v1 install recorded for repair");
        assert!(first.contains("https://example.invalid/org/skills"));
        assert!(!root.join("hub/lock.json").exists());
        assert!(!root.join("hub/skills/example").exists());
        version_in(home.path());
        assert_eq!(fs::read_to_string(pending).unwrap(), first);
    }
}

#[test]
fn a_malformed_legacy_lock_survives_startup_after_an_old_completion_marker() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join(".skillstar");
    fs::create_dir_all(root.join("state")).unwrap();
    fs::write(root.join("state/agents-migration-done"), "old marker").unwrap();
    fs::create_dir_all(root.join("hub/skills/example")).unwrap();
    let lock = root.join("hub/lock.json");
    fs::write(&lock, "{incomplete").unwrap();

    version_in(home.path());
    assert_eq!(fs::read_to_string(&lock).unwrap(), "{incomplete");
    assert!(root.join("hub/skills/example").is_dir());
}

#[test]
fn interrupted_cleanup_retries_with_an_existing_marker() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join(".skillstar");
    let residue = root.join("state/lockfile.lock");
    fs::create_dir_all(&residue).unwrap();
    fs::write(root.join("state/agents-migration-done"), "old marker").unwrap();
    fs::create_dir_all(root.join("hub")).unwrap();
    let lock = root.join("hub/lock.json");
    fs::write(&lock, r#"{"skills":[]}"#).unwrap();

    version_in(home.path());
    assert!(lock.is_file());
    fs::remove_dir(residue).unwrap();
    version_in(home.path());
    assert!(!lock.exists());
}
