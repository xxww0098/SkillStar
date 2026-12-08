//! Rolling skill archive under `data/skills/backups/` (max 25 snapshots, D-113).
//!
//! Snapshots are taken before destructive or conflict-resolving mutations:
//! uninstalling a skill, manually overwriting a locally modified skill during
//! update, or overwriting a diverged `copy`-deployed skill in an Agent dir.
//! Runtime artifacts (`node_modules`, `.venv`, etc.) and `.git` are excluded so
//! backups stay fast and compact.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use ss_core::infra::{fs_ops, paths};

use crate::library::{self, SkillOrigin};
use crate::materialize::{self, StagedReplace};
use crate::skill_lock::{self, SkillLockEntry, SourceType};
use crate::{install_baseline, installed_skill, local_identity, runtime_ignore, skill_mutation};

pub const MAX_BACKUPS: usize = 25;
const BACKUP_METADATA_FILE: &str = "metadata.json";
const BACKUP_CONTENT_DIR: &str = "content";

static BACKUP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackupReason {
    Uninstall,
    UpdateOverwrite,
    CopyConflict,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub id: String,
    pub skill_name: String,
    pub reason: BackupReason,
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub called: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<SkillOrigin>,
    pub size_bytes: u64,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupMetadata {
    id: String,
    skill_name: String,
    reason: BackupReason,
    created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    git_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    skill_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    skill_folder_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    called: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    origin: Option<SkillOrigin>,
    size_bytes: u64,
}

fn sanitize_id_segment(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    if safe.is_empty() {
        "skill".to_string()
    } else {
        safe
    }
}

fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = p.symlink_metadata() else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            total = total.saturating_add(dir_size(&p));
        } else {
            total = total.saturating_add(meta.len());
        }
    }
    total
}

/// Snapshot `source_dir` into `data/skills/backups/<id>/content` and prune older
/// backups beyond [`MAX_BACKUPS`].
pub fn archive_skill(
    name: &str,
    source_dir: &Path,
    reason: BackupReason,
) -> Result<Option<BackupEntry>> {
    let _transaction = crate::skill_update::acquire_update_transaction_lock()?;
    let effective = match std::fs::canonicalize(source_dir) {
        Ok(path) if path.is_dir() => path,
        _ if source_dir.is_dir() => source_dir.to_path_buf(),
        _ => return Ok(None),
    };

    let backups_root = paths::skills_backups_dir();
    std::fs::create_dir_all(&backups_root).with_context(|| {
        format!(
            "Failed to create backups directory {}",
            backups_root.display()
        )
    })?;

    let now = chrono::Utc::now();
    let millis = u64::try_from(now.timestamp_millis().max(0)).unwrap_or(0);
    let seq = BACKUP_SEQ.fetch_add(1, Ordering::Relaxed) % 10_000;
    let id = format!("{millis:016}-{seq:04}-{}", sanitize_id_segment(name));
    let backup_dir = backups_root.join(&id);
    let content_dir = backup_dir.join(BACKUP_CONTENT_DIR);

    if let Err(error) = runtime_ignore::copy_dir_excluding_runtime(
        &effective,
        &content_dir,
        &[".skillstar-deploy.json"],
    ) {
        // The half-made backup is taken back; one that stays is worth a trace.
        if let Err(cleanup) = fs_ops::remove_dir_all_retry(&backup_dir) {
            tracing::warn!(
                target: "skills",
                path = %backup_dir.display(),
                error = %cleanup,
                "a failed backup left its directory behind"
            );
        }
        return Err(error.context(format!("Failed to archive backup for '{name}'")));
    }

    let size_bytes = dir_size(&content_dir);
    let lib = library::load();
    let lock = skill_lock::load();
    let lib_entry = lib.skills.get(name);
    let lock_entry = lock.entry_for_folder(name).map(|(_, entry)| entry);
    let (git_ref, skill_path, skill_folder_hash) = if let Some(entry) = lock_entry {
        (
            entry.git_ref.clone(),
            entry.skill_path.clone(),
            entry.skill_folder_hash.clone(),
        )
    } else if let Some(entry) = lib_entry {
        (
            entry.git_ref.clone(),
            entry.subpath.clone(),
            entry.folder_hash.clone(),
        )
    } else {
        (None, None, None)
    };

    let metadata = BackupMetadata {
        id: id.clone(),
        skill_name: name.to_string(),
        reason,
        created_at: now.to_rfc3339(),
        source: lib_entry
            .and_then(|e| e.source.clone())
            .or_else(|| lock_entry.map(|e| e.source.clone())),
        source_url: lib_entry
            .and_then(|e| e.source_url.clone())
            .or_else(|| lock_entry.map(|e| e.source_url.clone())),
        git_ref,
        skill_path,
        skill_folder_hash,
        called: lib_entry
            .and_then(|e| e.called.clone())
            .or_else(|| lock_entry?.extra.get("called")?.as_str().map(str::to_owned)),
        origin: lib_entry
            .map(|e| e.origin)
            .or_else(|| lock_entry.map(|e| SkillOrigin::from(e.source_type)))
            .or_else(|| {
                matches!(local_identity::read_local_identity(&effective), Ok(Some(_)))
                    .then_some(SkillOrigin::Local)
            }),
        size_bytes,
    };

    let meta_json =
        serde_json::to_string_pretty(&metadata).context("Failed to serialize backup metadata")?;
    let meta_path = backup_dir.join(BACKUP_METADATA_FILE);
    if let Err(error) = fs_ops::atomic_write(&meta_path, meta_json.as_bytes()) {
        // The half-made backup is taken back; one that stays is worth a trace.
        if let Err(cleanup) = fs_ops::remove_dir_all_retry(&backup_dir) {
            tracing::warn!(
                target: "skills",
                path = %backup_dir.display(),
                error = %cleanup,
                "a failed backup left its directory behind"
            );
        }
        return Err(error).with_context(|| format!("Failed to write {}", meta_path.display()));
    }

    prune_old_backups(&backups_root, MAX_BACKUPS);

    Ok(Some(BackupEntry {
        id: metadata.id,
        skill_name: metadata.skill_name,
        reason: metadata.reason,
        created_at: metadata.created_at,
        source: metadata.source,
        source_url: metadata.source_url,
        called: metadata.called,
        origin: metadata.origin,
        size_bytes: metadata.size_bytes,
        path: backup_dir,
    }))
}

fn prune_old_backups(backups_root: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(backups_root) else {
        return;
    };
    let mut dirs: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_dir() {
                return None;
            }
            let name = e.file_name().to_str()?.to_string();
            Some((name, p))
        })
        .collect();
    // IDs start with `{millis:016}-{seq:04}-...`, so reverse lexical sort puts newest first.
    dirs.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in dirs.into_iter().skip(keep) {
        if let Err(error) = fs_ops::remove_dir_all_retry(&path) {
            tracing::warn!(
                target: "skills",
                path = %path.display(),
                error = %error,
                "an old backup could not be removed; it is tried again on the next backup"
            );
        }
    }
}

/// List recorded backups newest-first.
pub fn list_backups() -> Result<Vec<BackupEntry>> {
    let backups_root = paths::skills_backups_dir();
    if !backups_root.is_dir() {
        return Ok(Vec::new());
    }
    let mut result = Vec::new();
    for entry in std::fs::read_dir(&backups_root)? {
        let entry = entry?;
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let meta_path = dir.join(BACKUP_METADATA_FILE);
        let Ok(raw) = std::fs::read_to_string(&meta_path) else {
            continue;
        };
        let Ok(meta) = serde_json::from_str::<BackupMetadata>(&raw) else {
            continue;
        };
        result.push(BackupEntry {
            id: meta.id,
            skill_name: meta.skill_name,
            reason: meta.reason,
            created_at: meta.created_at,
            source: meta.source,
            source_url: meta.source_url,
            called: meta.called,
            origin: meta.origin,
            size_bytes: meta.size_bytes,
            path: dir,
        });
    }
    result.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(result)
}

/// Summary `(count, total_bytes)` of backups currently stored on disk.
pub fn backups_summary() -> (usize, u64) {
    let Ok(items) = list_backups() else {
        return (0, 0);
    };
    let bytes = items.iter().map(|i| i.size_bytes).sum();
    (items.len(), bytes)
}

fn allocate_restore_name(desired: &str) -> Result<String> {
    let available = |name: &str| -> Result<bool> {
        Ok(crate::content::validate_skill_name(name).is_ok()
            && !materialize::is_live_entry(&paths::agents_skill_dir(name))
            && !skill_mutation::skill_is_channel_managed(name)?)
    };
    if available(desired)? {
        return Ok(desired.to_string());
    }
    let base = sanitize_id_segment(desired);
    for n in 1..=999 {
        let candidate = materialize::suffixed_skill_name(&base, "restored", n);
        if available(&candidate)? {
            return Ok(candidate);
        }
    }
    bail!("Could not allocate a free skill name to restore '{desired}'")
}

/// Restore a backup into `data/skills/installed/<name>` (using `<name>-restored`
/// if `<name>` is currently occupied or channel-managed). Returns the restored
/// canonical skill name.
pub fn restore_backup(id: &str) -> Result<String> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        bail!("Invalid backup id '{id}'");
    }
    let _transaction = crate::skill_update::acquire_update_transaction_lock()?;
    let backup_dir = paths::skills_backups_dir().join(id);
    let content_dir = backup_dir.join(BACKUP_CONTENT_DIR);
    let meta_path = backup_dir.join(BACKUP_METADATA_FILE);
    if !content_dir.is_dir() {
        bail!("Backup '{id}' content was not found");
    }
    let raw = std::fs::read_to_string(&meta_path)
        .with_context(|| format!("Failed to read backup metadata {}", meta_path.display()))?;
    let meta: BackupMetadata =
        serde_json::from_str(&raw).with_context(|| format!("Invalid backup metadata '{id}'"))?;

    let target_name = allocate_restore_name(&meta.skill_name)?;
    let dest = paths::agents_skill_dir(&target_name);
    let renamed = target_name != meta.skill_name;
    let local = local_identity::read_local_identity(&content_dir)?.is_some()
        || meta.origin == Some(SkillOrigin::Local);
    let mut staged = StagedReplace::stage(&dest, |staging| {
        runtime_ignore::copy_dir_all(&content_dir, staging)?;
        if renamed {
            materialize::rewrite_frontmatter_skill_name(staging, &target_name)?;
        }
        if local {
            if renamed {
                local_identity::replace_untrusted_sidecar(staging)?;
            } else {
                local_identity::ensure_local_identity(staging)?;
            }
        }
        Ok(())
    })
    .with_context(|| format!("Failed to restore backup '{id}' into '{}'", dest.display()))?;
    staged.swap()?;

    if let Some(source_url) = meta.source_url.filter(|s| !s.is_empty() && !local) {
        let now = chrono::Utc::now().to_rfc3339();
        let source_type = match meta.origin {
            Some(SkillOrigin::Github) => SourceType::Github,
            Some(SkillOrigin::Git) => SourceType::Git,
            Some(SkillOrigin::Bundle) => SourceType::Bundle,
            Some(SkillOrigin::WellKnown) => SourceType::WellKnown,
            _ => SourceType::Unknown,
        };
        let called = meta.called.or_else(|| renamed.then_some(meta.skill_name));
        let mut lock_entry = SkillLockEntry {
            source: meta.source.unwrap_or_default(),
            source_type,
            source_url,
            git_ref: meta.git_ref,
            skill_path: meta.skill_path,
            skill_folder_hash: meta.skill_folder_hash,
            installed_at: now.clone(),
            updated_at: now,
            extra: BTreeMap::new(),
        };
        if let Some(called) = &called {
            lock_entry
                .extra
                .insert("called".to_owned(), called.as_str().into());
        }
        record_restored_remote(&target_name, &lock_entry, called)?;
    } else {
        library::record_local_skill(&target_name)?;
    }

    staged.commit();
    install_baseline::record(std::slice::from_ref(&target_name));
    installed_skill::invalidate_cache();
    Ok(target_name)
}

fn record_restored_remote(
    name: &str,
    entry: &SkillLockEntry,
    called: Option<String>,
) -> Result<()> {
    let _guard = skill_lock::lock_for_write()?;
    let path = skill_lock::lock_path();
    let original = match std::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(error).with_context(|| format!("Failed to read {}", path.display()));
        }
    };
    skill_lock::mutate(|lock| lock.upsert(name, entry.clone()))?;
    if let Err(error) = library::record_remote_install(name, entry, called, None, false) {
        // Other writers may use raw keys and fields that an upsert would fold.
        match original {
            Some(bytes) => fs_ops::atomic_write(&path, &bytes),
            None => std::fs::remove_file(&path),
        }
        .with_context(|| format!("Failed to roll back {} after {error:#}", path.display()))?;
        return Err(error);
    }
    Ok(())
}

/// Remove every backup directory under `data/skills/backups/`, returning
/// `(removed_count, freed_bytes)`.
pub fn clear_all_backups() -> Result<(usize, u64)> {
    let _transaction = crate::skill_update::acquire_update_transaction_lock()?;
    let root = paths::skills_backups_dir();
    if !root.is_dir() {
        return Ok((0, 0));
    }
    let mut count = 0usize;
    let mut freed = 0u64;
    for entry in std::fs::read_dir(&root)? {
        let entry = entry?;
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        freed = freed.saturating_add(dir_size(&p));
        fs_ops::remove_dir_all_retry(&p)
            .with_context(|| format!("Failed to delete backup directory {}", p.display()))?;
        count += 1;
    }
    Ok((count, freed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_remote_restore_preserves_files_and_both_ledgers_for_retry() {
        let _sandbox = crate::test_sandbox::Sandbox::new();
        let backup = paths::skills_backups_dir().join("old-remote");
        std::fs::create_dir_all(backup.join("content")).unwrap();
        std::fs::write(backup.join("content/SKILL.md"), "original body").unwrap();
        std::fs::write(
            backup.join(BACKUP_METADATA_FILE),
            r#"{"id":"old-remote","skillName":"demo","createdAt":"old","sizeBytes":13,"reason":"uninstall","origin":"git","sourceUrl":"https://example.invalid/repo"}"#,
        )
        .unwrap();
        let lock = skill_lock::lock_path();
        let ledger = paths::skills_library_path();
        let dest = paths::agents_skill_dir("demo");
        std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
        let newer = r#"{"version":999,"skills":{}}"#;
        std::fs::write(&lock, newer).unwrap();
        assert!(restore_backup("old-remote").is_err());
        assert!(!dest.exists());
        assert_eq!(std::fs::read_to_string(&lock).unwrap(), newer);
        assert!(!ledger.exists());

        let original = r#"{"version":3,"skills":{}, "externalField": true}"#;
        std::fs::create_dir_all(&ledger).unwrap();
        #[cfg(unix)]
        {
            std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
            std::os::unix::fs::symlink("missing", &dest).unwrap();
        }
        std::fs::write(&lock, original).unwrap();
        assert!(restore_backup("old-remote").is_err());
        assert!(!dest.exists());
        assert_eq!(std::fs::read_to_string(&lock).unwrap(), original);
        std::fs::remove_file(&lock).unwrap();
        assert!(restore_backup("old-remote").is_err());
        assert!(!lock.exists());
        assert!(!dest.exists());
        #[cfg(unix)]
        assert_eq!(std::fs::read_link(&dest).unwrap(), Path::new("missing"));

        std::fs::remove_dir(&ledger).unwrap();
        assert_eq!(restore_backup("old-remote").unwrap(), "demo");
        assert_eq!(
            std::fs::read_to_string(dest.join("SKILL.md")).unwrap(),
            "original body"
        );
        assert!(skill_lock::load().skills.contains_key("demo"));
        assert!(library::load().skills.contains_key("demo"));
    }

    #[test]
    fn concurrent_local_restores_allocate_distinct_names_and_identities() {
        let _sandbox = crate::test_sandbox::Sandbox::production();
        let dir = paths::agents_skill_dir("demo");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("SKILL.md"),
            "---\nname: demo\ndescription: ok\n---\n",
        )
        .unwrap();
        let original = local_identity::ensure_local_identity(&dir).unwrap();
        let id = archive_skill("demo", &dir, BackupReason::Uninstall)
            .unwrap()
            .unwrap()
            .id;
        let barrier = std::sync::Barrier::new(3);
        let mut names = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..3)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        restore_backup(&id).unwrap()
                    })
                })
                .collect();
            workers
                .into_iter()
                .map(|worker| worker.join().unwrap())
                .collect::<Vec<_>>()
        });
        names.sort();
        assert_eq!(
            names,
            ["demo-restored", "demo-restored-2", "demo-restored-3"]
        );
        assert_eq!(
            local_identity::read_local_identity(&dir).unwrap(),
            Some(original)
        );
        let mut ids = std::collections::HashSet::from([original]);
        for name in &names {
            let restored = paths::agents_skill_dir(name);
            assert!(
                ids.insert(
                    local_identity::read_local_identity(&restored)
                        .unwrap()
                        .unwrap()
                )
            );
            assert_eq!(
                crate::validation::inspect_skill_frontmatter(&restored)
                    .name
                    .as_ref(),
                Some(name)
            );
        }
    }

    #[test]
    fn archive_skips_runtime_dirs_prunes_beyond_25_restores_and_clears() {
        let _sandbox = crate::test_sandbox::Sandbox::new();
        let skill_dir = paths::agents_skill_dir("demo");
        std::fs::create_dir_all(skill_dir.join("node_modules/pkg")).unwrap();
        std::fs::create_dir_all(skill_dir.join(".venv")).unwrap();
        std::fs::write(skill_dir.join("node_modules/pkg/a.js"), "big").unwrap();
        std::fs::write(skill_dir.join(".venv/pyvenv.cfg"), "venv").unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: demo\ndescription: demo skill\n---\nhello backup\n",
        )
        .unwrap();

        let first = archive_skill("demo", &skill_dir, BackupReason::Uninstall)
            .unwrap()
            .unwrap();
        assert!(!first.path.join("content/node_modules").exists());
        assert!(!first.path.join("content/.venv").exists());
        assert!(first.path.join("content/SKILL.md").is_file());

        // Trigger pruning (>25 backups).
        for _ in 0..27 {
            archive_skill("demo", &skill_dir, BackupReason::UpdateOverwrite).unwrap();
        }
        let items = list_backups().unwrap();
        assert_eq!(items.len(), MAX_BACKUPS);

        // Restore oldest surviving when `demo` is occupied -> `demo-restored`.
        let restored_name = restore_backup(&items.last().unwrap().id).unwrap();
        assert_eq!(restored_name, "demo-restored");
        let restored = paths::agents_skill_dir(&restored_name);
        assert_eq!(
            crate::validation::inspect_skill_frontmatter(&restored)
                .name
                .as_deref(),
            Some("demo-restored")
        );
        assert_eq!(
            crate::validation::inspect_skill_frontmatter(&skill_dir)
                .name
                .as_deref(),
            Some("demo")
        );

        let (cleared, _) = clear_all_backups().unwrap();
        assert_eq!(cleared, MAX_BACKUPS);
        assert!(list_backups().unwrap().is_empty());
    }
}
