//! Opening the database: directory, connection settings, FTS5, backup, migrations.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use domovoi_core::ports::JournalRead;
use jiff::Timestamp;
use sqlx::migrate::{Migration, Migrator};
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous,
};
use sqlx::{ConnectOptions, Connection};

use crate::backup::{pre_migrate_name, prune_pre_migrate, restrict_backup, vacuum_into};
use crate::codec::ms;
use crate::compat;
use crate::error::StoreOpenError;
use crate::integrity;
/// The embedded migrations, in order.
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// How long a connection waits for another writer before giving up.
pub const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a task waits for a free pooled connection before the read or write fails.
pub(crate) const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(15);
/// Connections in the read pool.
pub const READ_CONNECTIONS: u32 = 4;

/// How to open the store.
#[derive(Debug, Clone)]
pub struct StoreOptions {
    /// Where backups go, including the one taken before migrations.
    pub backup_dir: PathBuf,
    /// How many nightly backups [`Store::backup_to`] keeps.
    pub keep_backups: usize,
    /// How many pre-migration backups are kept.
    pub keep_pre_migrate: usize,
    /// When the store is opened, which names the pre-migration backup.
    pub now: Timestamp,
}

impl StoreOptions {
    /// Options with backups next to the database in `backups/`, keeping 7 nightly and 3
    /// pre-migration backups.
    #[must_use]
    pub fn beside(database: &Path, now: Timestamp) -> Self {
        let dir = database.parent().unwrap_or(Path::new("."));
        Self {
            backup_dir: dir.join("backups"),
            keep_backups: 7,
            keep_pre_migrate: 3,
            now,
        }
    }
}

/// The SQLite store. Cheap to clone; every clone shares the pools.
#[derive(Debug, Clone)]
pub struct Store {
    pub(crate) read: SqlitePool,
    pub(crate) write: SqlitePool,
    pub(crate) options: StoreOptions,
    /// The highest committed journal `seq`; stream waiters subscribe to it.
    pub(crate) head: Arc<tokio::sync::watch::Sender<u64>>,
}

/// Whether a migration in `available` has not been applied yet.
#[must_use]
pub fn needs_backup(applied: &[i64], available: &[i64]) -> bool {
    available.iter().any(|v| !applied.contains(v))
}

fn io(path: &Path, err: impl std::fmt::Display) -> StoreOpenError {
    StoreOpenError::Io {
        path: path.to_owned(),
        reason: err.to_string(),
    }
}

fn database(err: impl std::fmt::Display) -> StoreOpenError {
    StoreOpenError::Database(err.to_string())
}

/// Creates `dir` and any missing parents, readable by the owner only.
pub(crate) fn create_private_dir(dir: &Path) -> Result<(), StoreOpenError> {
    if dir.as_os_str().is_empty() || dir.exists() {
        return Ok(());
    }
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir).map_err(|e| io(dir, e))
}

/// Makes the database file readable by its owner only. A missing file is created empty first:
/// SQLite gives the `-wal` and `-shm` files the mode of the main file, so all three follow.
fn restrict_to_owner(path: &Path) -> Result<(), StoreOpenError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| io(path, e))?;
        let wide = path
            .metadata()
            .map_err(|e| io(path, e))?
            .permissions()
            .mode()
            & 0o077
            != 0;
        if wide {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
                .map_err(|e| io(path, e))?;
        }
        // A data directory that anyone can enter (a volume made by an older image, mode 0755)
        // loses the "other" bits; the group bits stay, so a 0750 directory is left as it is.
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            // Best effort: a directory this account does not own cannot be changed, and that
            // is not a reason to refuse to open the database.
            if let Ok(meta) = dir.metadata() {
                let mode = meta.permissions().mode();
                if mode & 0o007 != 0
                    && let Err(err) = std::fs::set_permissions(
                        dir,
                        std::fs::Permissions::from_mode(mode & !0o007),
                    )
                {
                    tracing::warn!(%err, dir = %dir.display(), "the data directory is open to others and could not be tightened");
                }
            }
        }
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn connect_options(path: &Path) -> SqliteConnectOptions {
    SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Full)
        .foreign_keys(true)
        .busy_timeout(BUSY_TIMEOUT)
}

/// The migration versions already applied to the database at `path`.
async fn applied_versions(path: &Path) -> Result<Vec<i64>, StoreOpenError> {
    let mut conn = connect_options(path).connect().await.map_err(database)?;
    let has_table: Option<(String,)> = sqlx::query_as(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_optional(&mut conn)
    .await
    .map_err(database)?;
    let versions = if has_table.is_some() {
        sqlx::query_as::<_, (i64,)>("SELECT version FROM _sqlx_migrations WHERE success = 1")
            .fetch_all(&mut conn)
            .await
            .map_err(database)?
            .into_iter()
            .map(|(v,)| v)
            .collect()
    } else {
        Vec::new()
    };
    conn.close().await.map_err(database)?;
    Ok(versions)
}

impl Store {
    /// Opens (or creates) the database at `path` and brings its schema up to date.
    ///
    /// An existing database with pending migrations is first copied to
    /// `<backup_dir>/pre-migrate-<time>.db`.
    pub async fn open(path: &Path, options: StoreOptions) -> Result<Self, StoreOpenError> {
        Self::open_with(path, options, Vec::new()).await
    }

    /// Opens like [`Store::open`], with `extra` migrations after the embedded ones, so a test
    /// can stage a schema change that is still pending when the database is opened.
    #[doc(hidden)]
    pub async fn open_with_extra_migrations(
        path: &Path,
        options: StoreOptions,
        extra: Vec<Migration>,
    ) -> Result<Self, StoreOpenError> {
        Self::open_with(path, options, extra).await
    }

    async fn open_with(
        path: &Path,
        options: StoreOptions,
        extra: Vec<Migration>,
    ) -> Result<Self, StoreOpenError> {
        if let Some(dir) = path.parent() {
            create_private_dir(dir)?;
        }
        let existed = path.metadata().is_ok_and(|m| m.len() > 0);
        restrict_to_owner(path)?;
        let available: Vec<i64> = MIGRATOR
            .iter()
            .chain(extra.iter())
            .map(|m| m.version)
            .collect();
        let applied = if existed {
            applied_versions(path).await?
        } else {
            Vec::new()
        };
        let pending = needs_backup(&applied, &available);
        if existed {
            compat::check(path).await?;
        }
        if existed && pending {
            create_private_dir(&options.backup_dir)?;
            let target = options.backup_dir.join(pre_migrate_name(options.now));
            let mut conn = connect_options(path).connect().await.map_err(database)?;
            vacuum_into(&mut conn, &target)
                .await
                .map_err(|e| io(&target, e))?;
            restrict_backup(&target)?;
            conn.close().await.map_err(database)?;
            tracing::info!(backup = %target.display(), "backed up the database before migrating");
            // The copy just taken is the newest, so it survives while older ones go.
            prune_pre_migrate(&options.backup_dir, options.keep_pre_migrate)?;
        }
        let write = SqlitePoolOptions::new()
            .max_connections(1)
            .acquire_timeout(ACQUIRE_TIMEOUT)
            .connect_with(connect_options(path))
            .await
            .map_err(database)?;
        sqlx::query("CREATE VIRTUAL TABLE IF NOT EXISTS temp.fts_probe USING fts5(x)")
            .execute(&write)
            .await
            .map_err(|_| StoreOpenError::NoFts5)?;
        let mut migrator =
            Migrator::with_migrations(MIGRATOR.iter().chain(extra.iter()).cloned().collect());
        migrator.set_ignore_missing(true);
        migrator
            .run(&write)
            .await
            .map_err(|e| StoreOpenError::Migrate(e.to_string()))?;
        compat::record(&write, !existed || pending, ms(options.now)).await?;
        crate::audit_chain::ensure_anchor(&write, options.now).await?;
        integrity::quick_check(&write).await?;
        let read = SqlitePoolOptions::new()
            .max_connections(READ_CONNECTIONS)
            // One reader stays open, so the first read after a quiet spell does not pay for a
            // new connection and its pragmas.
            .min_connections(1)
            .acquire_timeout(ACQUIRE_TIMEOUT)
            .connect_with(connect_options(path))
            .await
            .map_err(database)?;
        let store = Self {
            read,
            write,
            options,
            head: Arc::new(tokio::sync::watch::channel(0).0),
        };
        let head = JournalRead::head_seq(&store)
            .await
            .map_err(|e| StoreOpenError::Database(e.to_string()))?;
        store.head.send_replace(head);
        Ok(store)
    }

    /// Runs `PRAGMA quick_check` on the database.
    ///
    /// A backup verification uses this too: an `Ok` means the file is sound.
    pub async fn quick_check(&self) -> Result<(), StoreOpenError> {
        integrity::quick_check(&self.write).await
    }

    /// Closes both pools, waiting for open connections.
    pub async fn close(&self) {
        self.write.close().await;
        self.read.close().await;
    }

    /// The writer pool, for tests that need raw SQL.
    #[doc(hidden)]
    #[must_use]
    pub fn pool_for_tests(&self) -> &SqlitePool {
        &self.write
    }
}
