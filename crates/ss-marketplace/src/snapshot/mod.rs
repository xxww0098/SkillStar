use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Duration, Utc};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex};
use tracing::{debug, error, warn};

use crate::db;
use crate::remote::{
    self, FetchMeta, MarketplaceSkillDetails, PublisherRepo, SecurityAudit,
};
use crate::{OfficialPublisher, Skill, SkillType, extract_github_source_from_url};

const SNAPSHOT_SCHEMA_VERSION: i64 = 16;
const LEADERBOARD_TTL_HOURS: i64 = 6;
const PUBLISHER_TTL_HOURS: i64 = 24;
const DETAIL_TTL_HOURS: i64 = 48;
const SEARCH_SEED_LIMIT: u32 = 50;
const STALE_SKILL_RETENTION_DAYS: i64 = 30;
/// How long a recorded `search_seed:<query>` answer counts as "we already
/// asked the remote about this query".
///
/// This is what makes the AI-search seed decision *per keyword* instead of a
/// guess derived from the size of the whole snapshot. The previous criterion
/// ("seed when the table holds fewer than 500 rows") could never fire: the
/// leaderboard SSR page yields ~600 rows and the API top-up adds at most 200
/// more, so after the very first sync the row count sits at 600–800 forever
/// and the whole remote-seed branch was dead code.
const SEARCH_SEED_TTL_HOURS: i64 = 24;

/// Envelope every local-first read returns: the payload plus the provenance
/// the UI needs to decide whether to show a staleness banner.
///
/// `error` is part of this struct. A missing field used to collapse every
/// degraded path into a generic failure message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalFirstResult<T> {
    pub data: T,
    pub snapshot_status: SnapshotStatus,
    pub snapshot_updated_at: Option<String>,
    /// Why the request degraded, for the `error_fallback` / `remote_error`
    /// statuses; `None` on the healthy paths.
    ///
    /// Always serialized (never skipped): the UI reads the field to decide
    /// between the real cause and its own generic copy, so an absent key would
    /// send it straight back to "Marketplace request failed".
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotStatus {
    Fresh,
    Stale,
    Seeding,
    Miss,
    ErrorFallback,
    RemoteError,
}

/// Per-scope sync bookkeeping surfaced to the settings UI.
///
/// Fields have grown in place (`source_host`, `payload_sha256`, `etag`,
/// `degraded_reason`). Do not keep a second copy of this shape.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncStateEntry {
    pub scope: String,
    pub last_success_at: Option<String>,
    pub last_attempt_at: Option<String>,
    pub last_error: Option<String>,
    pub next_refresh_at: Option<String>,
    pub schema_version: i64,
    /// Host that actually served the last successful fetch (primary or mirror).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_host: Option<String>,
    /// SHA-256 of the last successfully fetched payload (empty when the scope
    /// is fresh from a 304 or was seeded locally).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload_sha256: Option<String>,
    /// ETag from the last successful fetch, when the server sent one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    /// Set while the stored rows come from a knowingly lossy payload. The scope
    /// still has a `last_success_at` (there *is* data), but it never reports
    /// fresh and the next equal-or-better payload is allowed to replace it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub degraded_reason: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct InstalledSkillState {
    /// The installed folder. Not always the name a marketplace row shows: a
    /// coexist rename puts the Skill in `<name>-<owner>`.
    folder: String,
    installed: bool,
    update_available: bool,
    skill_type: SkillType,
    tree_hash: Option<String>,
    agent_links: Option<Vec<String>>,
    called: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScopeSeedState {
    Synced,
    NeverSynced,
}

pub(crate) enum ScopeSpec {
    Leaderboard { category: String },
    OfficialPublishers,
    PublisherRepos { publisher_name: String },
    RepoSkills { source: String },
    SkillDetail { source: String, name: String },
    SearchSeed { query: String },
}

pub type InstalledSkillsFuture = Pin<Box<dyn Future<Output = Result<Vec<Skill>>> + Send>>;
type InstalledMarkersLoader = Arc<dyn Fn() -> HashSet<String> + Send + Sync>;
type InstalledSkillsLoader = Arc<dyn Fn() -> InstalledSkillsFuture + Send + Sync>;

#[derive(Clone)]
pub struct SnapshotRuntimeConfig {
    pub db_path: PathBuf,
    pub data_root: PathBuf,
    installed_markers: InstalledMarkersLoader,
    installed_skills: InstalledSkillsLoader,
}

impl std::fmt::Debug for SnapshotRuntimeConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SnapshotRuntimeConfig")
            .field("db_path", &self.db_path)
            .field("data_root", &self.data_root)
            .finish_non_exhaustive()
    }
}

impl SnapshotRuntimeConfig {
    pub fn new<FM, FS>(
        db_path: PathBuf,
        data_root: PathBuf,
        installed_markers: FM,
        installed_skills: FS,
    ) -> Self
    where
        FM: Fn() -> HashSet<String> + Send + Sync + 'static,
        FS: Fn() -> InstalledSkillsFuture + Send + Sync + 'static,
    {
        Self {
            db_path,
            data_root,
            installed_markers: Arc::new(installed_markers),
            installed_skills: Arc::new(installed_skills),
        }
    }
}

impl Default for SnapshotRuntimeConfig {
    fn default() -> Self {
        let data_root = std::env::temp_dir().join("ss-marketplace");
        Self::new(
            data_root.join("marketplace.db"),
            data_root,
            HashSet::new,
            || -> InstalledSkillsFuture { Box::pin(async { Ok(Vec::new()) }) },
        )
    }
}

struct SnapshotRuntime {
    config: SnapshotRuntimeConfig,
    pool: Option<db::DbPool>,
}

impl SnapshotRuntime {
    fn configure(&mut self, config: SnapshotRuntimeConfig) {
        if self.config.db_path != config.db_path {
            self.pool = None;
        }
        self.config = config;
    }

    fn pool(&mut self) -> Result<db::DbPool> {
        if let Some(pool) = &self.pool {
            return Ok(pool.clone());
        }

        let pool = db::create_pool(&self.config.db_path, 4)?;
        let conn = pool
            .get()
            .context("Failed to get marketplace pool connection")?;
        migrate_schema(&conn)?;
        let legacy = legacy_cache_path(&self.config.data_root);
        if let Err(error) = std::fs::remove_file(&legacy)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::debug!(
                target: "marketplace_snapshot",
                error = %error,
                "the pre-snapshot cache file is still in place"
            );
        }
        self.pool = Some(pool.clone());
        Ok(pool)
    }
}

static SNAPSHOT_RUNTIME: LazyLock<Mutex<SnapshotRuntime>> = LazyLock::new(|| {
    Mutex::new(SnapshotRuntime {
        config: SnapshotRuntimeConfig::default(),
        pool: None,
    })
});

pub fn configure_runtime(config: SnapshotRuntimeConfig) {
    SNAPSHOT_RUNTIME
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .configure(config);
}

/// Install the caller's data sources and initialize their database in the same critical section.
pub fn initialize_runtime(config: SnapshotRuntimeConfig) -> Result<()> {
    let mut runtime = SNAPSHOT_RUNTIME
        .lock()
        .map_err(|_| anyhow!("Failed to lock marketplace snapshot pool state"))?;
    runtime.configure(config);
    runtime.pool()?;
    Ok(())
}

fn snapshot_runtime() -> SnapshotRuntimeConfig {
    SNAPSHOT_RUNTIME
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .config
        .clone()
}

fn legacy_cache_path(runtime_root: &Path) -> PathBuf {
    let default_root = ss_core::infra::paths::data_root();
    if runtime_root == default_root {
        ss_core::infra::paths::marketplace_description_cache_path()
    } else {
        runtime_root
            .join("cache")
            .join("marketplace")
            .join("description_cache.json")
    }
}

fn installed_markers() -> HashSet<String> {
    let runtime = snapshot_runtime();
    (runtime.installed_markers)()
}

async fn load_installed_skills() -> Result<Vec<Skill>> {
    let runtime = snapshot_runtime();
    (runtime.installed_skills)().await
}

fn create_connection() -> Result<db::DbConnection> {
    let pool = SNAPSHOT_RUNTIME
        .lock()
        .map_err(|_| anyhow!("Failed to lock marketplace snapshot pool state"))?
        .pool()?;
    pool.get()
        .context("Failed to get marketplace pool connection")
}

pub(crate) fn with_conn<F, T>(f: F) -> Result<T>
where
    F: FnOnce(&Connection) -> Result<T>,
{
    let conn = create_connection()?;
    f(&conn)
}

pub fn initialize() -> Result<()> {
    with_conn(|_| Ok(()))
}

pub async fn schedule_startup_refreshes() {
    let mut scopes = Vec::new();
    if let Ok(true) = is_scope_stale("leaderboard_all") {
        scopes.push("leaderboard_all".to_string());
    }
    if let Ok(true) = is_scope_stale("official_publishers") {
        scopes.push("official_publishers".to_string());
    }

    for scope in scopes {
        if let Err(err) = sync_marketplace_scope(&scope).await {
            error!(target: "marketplace_snapshot", scope = %scope, error = %err, "startup refresh failed");
        }
    }
}

/// Purge marketplace skill entries that haven't been seen by any remote
/// sync within `STALE_SKILL_RETENTION_DAYS`. Skills in active leaderboard
/// listings are kept regardless of age.
pub fn purge_stale_skills() -> Result<usize> {
    with_conn(|conn| {
        let cutoff = (Utc::now() - Duration::days(STALE_SKILL_RETENTION_DAYS)).to_rfc3339();
        let tx = conn
            .unchecked_transaction()
            .context("Failed to begin stale marketplace purge transaction")?;

        let stale: Vec<(i64, String)> = {
            let mut stmt = tx
                .prepare_cached(
                    "SELECT s.rowid, s.skill_key
                     FROM marketplace_skill s
                     WHERE s.last_seen_remote_at < ?1
                       AND NOT EXISTS (SELECT 1 FROM marketplace_listing l WHERE l.skill_key = s.skill_key)
                       AND NOT EXISTS (SELECT 1 FROM marketplace_repo_skill r WHERE r.skill_key = s.skill_key)",
                )
                .context("Failed to prepare stale marketplace purge query")?;
            let rows = stmt
                .query_map(params![cutoff], |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
                })
                .context("Failed to read stale marketplace skills")?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .context("Failed to collect stale marketplace skills")?
        };

        let deleted = stale.len();
        if deleted > 0 {
            let mut del_fts = tx
                .prepare_cached("DELETE FROM marketplace_skill_fts WHERE rowid = ?1")
                .context("Failed to prepare stale FTS purge")?;
            let mut del_skill = tx
                .prepare_cached("DELETE FROM marketplace_skill WHERE skill_key = ?1")
                .context("Failed to prepare stale skill purge")?;
            for (rowid, skill_key) in &stale {
                del_fts
                    .execute(params![rowid])
                    .context("Failed to delete stale marketplace FTS row")?;
                del_skill
                    .execute(params![skill_key])
                    .context("Failed to delete stale marketplace skill row")?;
            }
            tracing::info!(
                target: "marketplace_snapshot",
                purged = deleted,
                cutoff_days = STALE_SKILL_RETENTION_DAYS,
                "purged stale marketplace skills"
            );
        }

        tx.commit()
            .context("Failed to commit stale marketplace purge transaction")?;
        Ok(deleted)
    })
}

pub async fn refresh_startup_scopes_if_needed() -> Result<()> {
    // Purge stale entries before refreshing — keeps the DB lean.
    if let Err(err) = purge_stale_skills() {
        warn!(target: "marketplace_snapshot", error = %err, "stale skill purge failed");
    }

    schedule_startup_refreshes().await;
    Ok(())
}

mod enrich;
mod helpers;
mod loaders;
mod local_first;
pub(crate) mod migrations;
mod skills;
mod sync;
mod sync_state;

#[cfg(test)]
mod tests;

// Modules that only contain crate-internal helpers: re-export at `pub(crate)`
// so siblings reach them via the flat `snapshot::` namespace (`super::*`).
pub(crate) use enrich::*;
pub(crate) use helpers::*;
pub(crate) use loaders::*;
pub(crate) use migrations::*;

// Modules that expose part of the public API: `pub use` re-exports the `pub`
// items externally and also brings every `pub(crate)` item into this module's
// namespace for sibling access via `super::*`.
pub use local_first::*;
pub(crate) use skills::*;
pub use sync::*;
pub use sync_state::*;
