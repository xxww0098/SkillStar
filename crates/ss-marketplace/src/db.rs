use anyhow::{Context, Result};
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use std::path::Path;

pub type DbPool = Pool<SqliteConnectionManager>;
pub type DbConnection = r2d2::PooledConnection<SqliteConnectionManager>;

pub fn create_pool(db_path: &Path, max_size: u32) -> Result<DbPool> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).context("Failed to create DB directory")?;
    }

    let manager = SqliteConnectionManager::file(db_path).with_init(|conn| {
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=NORMAL;
             PRAGMA temp_store=MEMORY;
             PRAGMA cache_size=-16000;
             PRAGMA mmap_size=67108864;
             PRAGMA busy_timeout=5000;
             PRAGMA foreign_keys=ON;",
        )
    });

    Pool::builder()
        // Serialize the first WAL transition on a cold database. Subsequent
        // checkouts can grow the pool up to max_size as usual.
        .min_idle(Some(1))
        .max_size(max_size)
        .build(manager)
        .context("Failed to build r2d2 connection pool")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cold_pool_initializes_wal_before_expanding() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let pool = create_pool(&dir.path().join("marketplace.db"), 4)?;
        assert_eq!(pool.state().connections, 1);
        let connections = (0..4).map(|_| pool.get()).collect::<Result<Vec<_>, _>>()?;
        for conn in &connections {
            let mode: String = conn.query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
            let foreign_keys: bool = conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
            assert_eq!(mode, "wal");
            assert!(foreign_keys);
        }
        Ok(())
    }
}
