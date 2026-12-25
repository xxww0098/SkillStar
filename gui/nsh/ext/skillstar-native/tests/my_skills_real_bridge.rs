//! 技能页导入链、冲突接管、卡组导出 / 导入的真桥回环（Kit `tests/import_preview.rs` 的
//! `import_from_preview`，原样搬来）。
//!
//! 跑在单独的子进程里：HOME、数据目录、技能库全指到临时目录，不碰真实的 `$HOME`；进程级
//! 的目录解析缓存也不留给同一个测试进程里的别的用例。导入源是本地夹具仓库，不出网。
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    reason = "integration test crate: clippy's test exemptions do not reach it; the floor protects production code"
)]

use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use skillstar_native::{
    i18n::Locale,
    testing::{
        my_skills::{
            ImportJob, RecoveryAction, installable_picked, preset_selection, real_actions,
            real_residual_actions,
        },
        skill_cards::{
            DeckImportBridge, DeckShareBridge, RealDeckImportBridge, RealDeckShareBridge, ShareDeck,
        },
    },
};

#[test]
fn import_from_preview() {
    const CHILD: &str = "SKILLSTAR_IMPORT_FIXTURE";
    let Some(root) = std::env::var_os(CHILD) else {
        let root = std::env::temp_dir().join(format!(
            "skillstar-nsh-import-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "import_from_preview", "--nocapture"])
            .env(CHILD, &root)
            .env("HOME", &root)
            .env("USERPROFILE", &root)
            .env("SKILLSTAR_TOOL_SYNC_HOME", &root)
            .env("SKILLSTAR_DATA_DIR", root.join("data"))
            .env("SKILLSTAR_HUB_DIR", root.join("hub"))
            .output()
            .unwrap();
        fs::remove_dir_all(&root).unwrap();
        assert!(
            child.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&child.stdout),
            String::from_utf8_lossy(&child.stderr)
        );
        return;
    };
    let root = std::path::PathBuf::from(root);
    let repo = root.join("multi-repo");
    for (folder, name) in [("path-alpha", "alpha"), ("path-beta", "beta")] {
        let path = repo.join("skills").join(folder);
        fs::create_dir_all(&path).unwrap();
        fs::write(
            path.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: Test skill for import\n---\n# {name}\n"),
        )
        .unwrap();
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let _entered = runtime.enter();
    let command = format!("npx skills add \"{}\" --skill BETA", repo.display());
    let actions = real_residual_actions();
    let cancelled = ImportJob::default();
    cancelled.cancel();
    assert!(
        actions
            .import_scan(&cancelled, &command, false, false)
            .is_err()
    );
    let direct = ImportJob::default();
    let scan = actions
        .import_scan(&direct, &command, false, false)
        .unwrap();
    assert_eq!(scan.preselected_skills, ["beta"]);
    assert_eq!(actions.import_history(), ["local/multi-repo"]);
    assert!(
        actions
            .import_install(&direct, "stale", &["alpha".into()])
            .is_err()
    );
    assert!(
        actions
            .import_install(&direct, &scan.repo_url, &["alpha".into()])
            .is_err()
    );
    let job = ImportJob::default();
    let preview = actions.import_scan(&job, &command, true, false).unwrap();
    let selected = preset_selection(&preview);
    let targets = installable_picked(&preview, &selected)
        .into_iter()
        .map(|skill| skill.id.clone())
        .collect::<Vec<_>>();
    assert_eq!(targets, ["beta"]);
    let installed = actions
        .import_install(&job, &preview.repo_url, &targets)
        .unwrap();
    assert_eq!(installed, ["beta"]);
    assert!(
        actions
            .import_install(&job, &preview.repo_url, &targets)
            .is_err()
    );
    assert!(
        ss_skills::content::read_raw("beta")
            .unwrap()
            .contains("# beta")
    );
    assert!(ss_skills::content::read_raw("alpha").is_err());

    verify_conflict_recovery(&root);
    verify_local_deck(&root);
}

fn verify_conflict_recovery(root: &std::path::Path) {
    let profile = ss_skills::agents::list_profiles()
        .into_iter()
        .find(|a| a.id == "antigravity")
        .unwrap();
    assert!(profile.global_skills_dir.starts_with(root));
    if !profile.enabled {
        ss_skills::agents::toggle_profile(&profile.id).unwrap();
    }
    ss_skills::deployment::invalidate_profile_cache();
    let target = profile.global_skills_dir.join("beta");
    assert!(!target.exists());
    fs::create_dir_all(&target).unwrap();
    fs::write(
        target.join("SKILL.md"),
        "---\nname: beta\ndescription: external\n---\n# unrelated\n",
    )
    .unwrap();
    let actions = real_actions();
    let extras = actions.inspect_drawer("beta");
    let conflict = extras
        .unmanaged_entries
        .iter()
        .find(|item| item.agent_id == profile.id)
        .unwrap();
    assert!(conflict.can_adopt_to_hub && !conflict.is_symlink);
    let backup_id = actions
        .recover_deployment("beta", &profile.id, RecoveryAction::TakeOver)
        .unwrap()
        .unwrap();
    assert!(!backup_id.is_empty());
    assert!(
        fs::read_to_string(target.join("SKILL.md"))
            .unwrap()
            .contains("# beta")
    );
    assert!(actions.inspect_drawer("beta").unmanaged_entries.is_empty());
}

fn verify_local_deck(root: &std::path::Path) {
    let name = "local-member";
    let body = "---\nname: local-member\ndescription: sample\n---\n# Round trip\n";
    ss_skills::local_skill::create(name, Some(body)).unwrap();
    let deck = ShareDeck {
        name: "Preview".into(),
        skills: vec![name.into()],
        ..Default::default()
    };
    let exporter = RealDeckShareBridge.worker().unwrap();
    let code = exporter.build_deck_share_code(&deck).unwrap();
    assert_eq!((code.remote_count, code.local_count), (0, 1));
    let file = exporter
        .export_deck_bundle(&deck, Some(root.to_str().unwrap()))
        .unwrap();
    assert!(file.ends_with(".agd"));
    ss_skills::local_skill::delete(name).unwrap();
    assert!(ss_skills::content::read_raw(name).is_err());
    let importer = RealDeckImportBridge::new(Locale::ZhCn)
        .worker(Locale::En)
        .unwrap();
    let done = importer.install_bundle(&file).unwrap();
    assert!(!done.name_taken);
    assert_eq!(done.installed, [name]);
    assert!(
        ss_skills::content::read_raw(name)
            .unwrap()
            .contains("# Round trip")
    );
    let groups = ss_skills::skill_group::list_groups();
    let imported = groups.iter().find(|d| d.name == "Preview").unwrap();
    assert_eq!(imported.skills, [name]);
}
