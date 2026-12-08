//! Channel conversion: `convert_to_local_and_commit` must remove the
//! installation safety copy when the metadata commit rolls back.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

struct RemovalSandbox {
    previous: Vec<(&'static str, Option<OsString>)>,
    _temp: tempfile::TempDir,
}

impl RemovalSandbox {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let overrides = [
            ("SKILLSTAR_HUB_DIR", temp.path().join("hub")),
            ("SKILLSTAR_DATA_DIR", temp.path().join("data")),
            ("SKILLSTAR_TOOL_SYNC_HOME", temp.path().join("tool-home")),
            ("HOME", temp.path().join("home")),
            ("USERPROFILE", temp.path().join("home")),
        ];
        let previous = overrides
            .iter()
            .map(|(key, _)| (*key, std::env::var_os(key)))
            .collect();
        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            for (key, value) in overrides {
                std::env::set_var(key, value);
            }
        }
        Self {
            previous,
            _temp: temp,
        }
    }

    fn hub(&self) -> PathBuf {
        ss_core::infra::paths::hub_skills_dir()
    }
}

impl Drop for RemovalSandbox {
    fn drop(&mut self) {
        // SAFETY: test code; the test env lock is held, so environment writes are serialised.
        unsafe {
            for (key, previous) in self.previous.drain(..).rev() {
                match previous {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
        }
    }
}

fn write_installed_skill(root: &Path) -> String {
    std::fs::create_dir_all(root).unwrap();
    std::fs::write(
        root.join("SKILL.md"),
        "---\nname: writer\ndescription: Writer\n---\n# Writer\n",
    )
    .unwrap();
    let hash = ss_skills::content::snapshot_path("writer", root)
        .unwrap()
        .content_hash;
    let mut lock = ss_skills::skill_lock::SkillLock::default();
    lock.upsert(
        "writer",
        ss_skills::skill_lock::SkillLockEntry {
            source: "acme/channel".into(),
            source_type: ss_skills::skill_lock::SourceType::Github,
            source_url: "https://github.com/acme/channel.git".into(),
            git_ref: Some("a".repeat(40)),
            skill_path: Some("skills/writer".into()),
            skill_folder_hash: None,
            installed_at: chrono::Utc::now().to_rfc3339(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            extra: Default::default(),
        },
    );
    lock.save(&ss_skills::skill_lock::lock_path()).unwrap();
    hash
}

#[tokio::test]
async fn channel_conversion_removes_its_safety_copy_when_metadata_commit_rolls_back() {
    use crate::{
        ChannelRemovedSkillHandler, ChannelSkillProvenance, ChannelSubscribedSkill,
        GitChannelSubscriptionInstaller, SharedChannelError, SharedChannelErrorCode,
    };

    let _guard = ss_skills::lock_test_env_async();
    let sandbox = RemovalSandbox::new();
    let skill = sandbox.hub().join("writer");
    let hash = write_installed_skill(&skill);
    let installer =
        GitChannelSubscriptionInstaller::new(ss_skills::git_skill::GitSkillFacade::from_file_store());
    let subscribed = ChannelSubscribedSkill {
        id: "writer".into(),
        content_root: "skills/writer".into(),
        release_content_hash: hash.clone(),
        release_content_hash_version: ss_skills::content::SNAPSHOT_HASH_VERSION,
        baseline_hash: hash,
        baseline_hash_version: ss_skills::content::SNAPSHOT_HASH_VERSION,
        provenance: ChannelSkillProvenance {
            repository_id: 42,
            repository_url: "https://github.com/acme/channel.git".into(),
            git_ref: "a".repeat(40),
            source_folder: "skills/writer".into(),
        },
    };

    let error = installer
        .convert_to_local_and_commit(
            &subscribed,
            "writer.local",
            Box::new(|| {
                Err(SharedChannelError::new(
                    SharedChannelErrorCode::Storage,
                    "subscription save failed",
                ))
            }),
        )
        .await
        .unwrap_err();

    assert_eq!(error.code, SharedChannelErrorCode::Storage);
    assert!(skill.join("SKILL.md").is_file());
    assert!(
        !ss_core::infra::paths::local_skills_dir()
            .join("writer.local")
            .exists()
    );
}
