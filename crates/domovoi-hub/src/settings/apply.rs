//! Loading the effective settings, applying a change, and going back after a failed
//! apply. The `hub run` supervisor drives these; the hub never restarts itself.

use std::path::PathBuf;
use std::sync::Arc;

use domovoi_config::hub::HubConfig;
use domovoi_config::{ConfigIssue, EnvSource, Layered, LayeredError, load_hub_layered};
use domovoi_core::Actor;
use domovoi_core::ports::{
    AdminWrite, AdvisoryRepo, AuditDraft, Clock, SettingsRepo, StateWrite, StoreError, Transaction,
    UnitOfWork,
};
use domovoi_core::{Advisory, AdvisoryKind};
use domovoi_engine::advisories::advisory_id;
use domovoi_store::Store;
use serde_json::json;
use tokio::sync::oneshot;

use super::crypto::{CryptoError, SecretKey};
use super::stored::{CONFIG, LAST_APPLY, PREVIOUS, StoredDoc, StoredState};

/// Where the file and environment layers come from.
#[derive(Clone)]
pub struct ConfigSources {
    /// `hub.toml`, when there is one.
    pub file: Option<PathBuf>,
    /// The environment, for `DOMOVOI_*` overrides and `{ env = .. }` secrets.
    pub env: Arc<dyn EnvSource + Send + Sync>,
}

impl std::fmt::Debug for ConfigSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfigSources")
            .field("file", &self.file)
            .finish_non_exhaustive()
    }
}

/// A saved change for the supervisor to apply. It answers on `reply` before restarting
/// the runtime: `Ok` once the new settings passed preflight, or why they did not (by
/// then the previous settings are stored again).
pub struct ApplyRequest {
    /// The new effective configuration.
    pub config: HubConfig,
    /// The answer for the waiting request.
    pub reply: oneshot::Sender<Result<(), String>>,
}

impl std::fmt::Debug for ApplyRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApplyRequest(..)")
    }
}

/// Why the effective settings could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The layers do not make a valid configuration.
    #[error("the settings are not valid:\n  {}", lines(.0))]
    Invalid(Vec<ConfigIssue>),
    /// The secret key could not be used.
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    /// The store could not be read.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The stored document is not usable.
    #[error("the saved settings are damaged: {0}")]
    Damaged(String),
}

fn lines(issues: &[ConfigIssue]) -> String {
    issues
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n  ")
}

/// The stored layer and the merged configuration, from an open store.
pub(crate) async fn load_layers(
    store: &Store,
    key: &SecretKey,
    sources: &ConfigSources,
    clock: &dyn Clock,
) -> Result<(Layered, StoredState), LoadError> {
    let stored = StoredState::load(store, key).await?;
    sync_unreadable(store, clock, &stored.unreadable).await;
    let table = stored.doc.table().map_err(LoadError::Damaged)?;
    match load_hub_layered(sources.file.as_deref(), &table, &stored, &*sources.env) {
        Ok(layered) => Ok((layered, stored)),
        Err(LayeredError { issues, .. }) => Err(LoadError::Invalid(issues)),
    }
}

/// The effective configuration for a command that runs next to (or instead of) the hub:
/// the file and environment layers, plus the UI layer when the hub's database exists.
pub async fn load_effective(
    sources: &ConfigSources,
    clock: &dyn Clock,
) -> Result<(HubConfig, Vec<ConfigIssue>), LoadError> {
    let data_dir = domovoi_config::bootstrap_data_dir(sources.file.as_deref(), &*sources.env)
        .map_err(LoadError::Invalid)?;
    if !data_dir.join("hub.db").exists() {
        let layered = load_hub_layered(
            sources.file.as_deref(),
            &toml::Table::new(),
            &domovoi_config::NoStoredSecrets,
            &*sources.env,
        )
        .map_err(|err| LoadError::Invalid(err.issues))?;
        return Ok((layered.config, layered.issues));
    }
    let key = SecretKey::load_or_create(&data_dir)?;
    let options = effective_options(&data_dir, sources, clock.now());
    let store = open_store(&data_dir, options).await?;
    let loaded = load_layers(&store, &key, sources, clock).await;
    store.close().await;
    let (layered, _) = loaded?;
    Ok((layered.config, layered.issues))
}

/// The options for opening the database to read the effective settings. Only `hub.toml`
/// and the environment can set `backup.keep_pre_migrate` here: the UI layer lives in this
/// database and is read after the pre-migration backup. Everything else keeps the
/// documented defaults.
fn effective_options(
    data_dir: &std::path::Path,
    sources: &ConfigSources,
    now: jiff::Timestamp,
) -> domovoi_store::StoreOptions {
    let keep_pre_migrate =
        domovoi_config::bootstrap_keep_pre_migrate(sources.file.as_deref(), &*sources.env)
            .map_or(domovoi_config::FALLBACK_KEEP_PRE_MIGRATE as usize, |days| {
                days as usize
            });
    domovoi_store::StoreOptions {
        backup_dir: data_dir.join("backups"),
        keep_backups: 7,
        keep_pre_migrate,
        now,
    }
}

/// The rollback path has no effective configuration to read, so it keeps the documented
/// defaults for both backup counts.
fn rollback_options(
    data_dir: &std::path::Path,
    now: jiff::Timestamp,
) -> domovoi_store::StoreOptions {
    domovoi_store::StoreOptions {
        backup_dir: data_dir.join("backups"),
        keep_backups: 7,
        keep_pre_migrate: domovoi_config::FALLBACK_KEEP_PRE_MIGRATE as usize,
        now,
    }
}

async fn open_store(
    data_dir: &std::path::Path,
    options: domovoi_store::StoreOptions,
) -> Result<Store, LoadError> {
    Store::open(&data_dir.join("hub.db"), options)
        .await
        .map_err(|err| LoadError::Damaged(err.to_string()))
}

/// Restores the settings saved before the last change, records why, and raises the
/// `SettingsApplyFailed` advisory. Called by the supervisor with the runtime stopped.
pub async fn rollback(
    data_dir: &std::path::Path,
    clock: &dyn Clock,
    why: &str,
) -> Result<(), LoadError> {
    let options = rollback_options(data_dir, clock.now());
    let store = open_store(data_dir, options).await?;
    let result = restore_previous(&store, clock, why).await;
    store.close().await;
    result
}

pub(crate) async fn restore_previous(
    store: &Store,
    clock: &dyn Clock,
    why: &str,
) -> Result<(), LoadError> {
    let current = StoredDoc::from_value(SettingsRepo::get(store, CONFIG).await?);
    let previous = StoredDoc::from_value(SettingsRepo::get(store, PREVIOUS).await?);
    let restored = StoredDoc {
        revision: current.revision + 1,
        document: previous.document,
    };
    // The restored settings and the audit row that says why commit together.
    let tx = Transaction::new()
        .write(StateWrite::Admin(AdminWrite::Setting {
            key: CONFIG.to_owned(),
            value: Some(restored.to_value()),
        }))
        .write(StateWrite::Admin(AdminWrite::Setting {
            key: LAST_APPLY.to_owned(),
            value: Some(json!({
                "state": "rolled_back",
                "ok": false,
                "at": clock.now().to_string(),
                "revision": restored.revision,
                "undone_revision": current.revision,
                "message": why,
            })),
        }))
        .audit(AuditDraft::new(
            Actor::System("settings".to_owned()),
            clock.now(),
            "settings.rolled_back".to_owned(),
            "settings".to_owned(),
            json!({
                "revision": restored.revision,
                "undone_revision": current.revision,
                "why": why,
            }),
        ));
    store
        .commit(tx)
        .await
        .map_err(|err| StoreError::Backend(err.to_string()))?;
    raise(
        store,
        clock,
        AdvisoryKind::SettingsApplyFailed,
        "Saved settings could not be applied",
        &format!("The hub went back to the previous settings. {why}"),
    )
    .await;
    Ok(())
}

/// Records that revision `revision` passed preflight and the hub is restarting with it.
/// The outcome replaces this record once the runtime is back ([`applied`]) or the change
/// is rolled back ([`restore_previous`]).
pub(crate) async fn restarting(store: &dyn SettingsRepo, clock: &dyn Clock, revision: u64) {
    let record = json!({
        "state": "restarting",
        "at": clock.now().to_string(),
        "revision": revision,
    });
    if let Err(err) = store.set(LAST_APPLY, &record).await {
        tracing::warn!(%err, "could not record the pending apply");
    }
}

/// Records that the runtime is running revision `revision` and clears a previous failure.
pub(crate) async fn applied(
    store: &dyn SettingsRepo,
    advisories: &dyn AdvisoryRepo,
    clock: &dyn Clock,
    revision: Option<u64>,
) {
    let record = json!({
        "state": "applied",
        "ok": true,
        "at": clock.now().to_string(),
        "revision": revision,
    });
    if let Err(err) = store.set(LAST_APPLY, &record).await {
        tracing::warn!(%err, "could not record the apply");
    }
    let id = advisory_id(AdvisoryKind::SettingsApplyFailed, None, "settings");
    if let Err(err) = advisories.resolve(id, clock.now()).await
        && !matches!(err, StoreError::NotFound)
    {
        tracing::warn!(%err, "could not clear the apply advisory");
    }
}

async fn sync_unreadable(store: &dyn AdvisoryRepo, clock: &dyn Clock, unreadable: &[String]) {
    if unreadable.is_empty() {
        let id = advisory_id(AdvisoryKind::StoredSecretUnreadable, None, "settings");
        if let Err(err) = store.resolve(id, clock.now()).await
            && !matches!(err, StoreError::NotFound)
        {
            tracing::warn!(%err, "could not clear the secret advisory");
        }
        return;
    }
    tracing::warn!(paths = ?unreadable, "saved secrets cannot be decrypted");
    raise(
        store,
        clock,
        AdvisoryKind::StoredSecretUnreadable,
        "Saved secrets cannot be decrypted",
        &format!(
            "The secret key in the data directory does not match. Enter these again in Settings: {}.",
            unreadable.join(", ")
        ),
    )
    .await;
}

async fn raise(
    store: &dyn AdvisoryRepo,
    clock: &dyn Clock,
    kind: AdvisoryKind,
    title: &str,
    detail: &str,
) {
    let id = advisory_id(kind, None, "settings");
    let created_at = store
        .list_open()
        .await
        .ok()
        .and_then(|open| open.into_iter().find(|a| a.id == id).map(|a| a.created_at))
        .unwrap_or_else(|| clock.now());
    let advisory = Advisory {
        id,
        kind,
        host: None,
        title: title.to_owned(),
        detail: detail.to_owned(),
        created_at,
        resolved_at: None,
    };
    if let Err(err) = store.upsert(&advisory).await {
        tracing::warn!(%err, "could not record a settings advisory");
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use domovoi_config::MapEnv;

    use super::{effective_options, rollback_options};
    use crate::settings::ConfigSources;

    fn sources(file: Option<&Path>, env: MapEnv) -> ConfigSources {
        ConfigSources {
            file: file.map(Path::to_path_buf),
            env: Arc::new(env),
        }
    }

    fn file_with(contents: &str) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().expect("a temp file");
        std::fs::write(file.path(), contents).expect("write the file");
        file
    }

    #[test]
    fn effective_open_uses_the_file_keep_pre_migrate() {
        let file = file_with("[backup]\nkeep_pre_migrate = 5\n");
        let options = effective_options(
            Path::new("/srv/domovoi"),
            &sources(Some(file.path()), MapEnv::new()),
            jiff::Timestamp::UNIX_EPOCH,
        );
        assert_eq!(options.keep_pre_migrate, 5);
        assert_eq!(options.keep_backups, 7);
        assert_eq!(
            options.backup_dir,
            Path::new("/srv/domovoi").join("backups")
        );
    }

    #[test]
    fn effective_open_environment_overrides_the_file() {
        let file = file_with("[backup]\nkeep_pre_migrate = 5\n");
        let env = MapEnv::new().with("DOMOVOI_BACKUP__KEEP_PRE_MIGRATE", "8");
        let options = effective_options(
            Path::new("/srv/domovoi"),
            &sources(Some(file.path()), env),
            jiff::Timestamp::UNIX_EPOCH,
        );
        assert_eq!(options.keep_pre_migrate, 8);
    }

    #[test]
    fn effective_open_falls_back_to_three() {
        let options = effective_options(
            Path::new("/srv/domovoi"),
            &sources(None, MapEnv::new()),
            jiff::Timestamp::UNIX_EPOCH,
        );
        assert_eq!(
            options.keep_pre_migrate, 3,
            "a UI-only value lives in the database being opened"
        );
    }

    #[test]
    fn rollback_keeps_the_documented_backup_defaults() {
        let options = rollback_options(Path::new("/srv/domovoi"), jiff::Timestamp::UNIX_EPOCH);
        assert_eq!(
            options.backup_dir,
            Path::new("/srv/domovoi").join("backups")
        );
        assert_eq!(options.keep_backups, 7);
        assert_eq!(
            options.keep_pre_migrate, 3,
            "a rollback has no effective configuration to read"
        );
    }

    #[tokio::test]
    async fn a_rollback_is_audited_with_its_reason() {
        use domovoi_core::ports::{AuditFilter, AuditLog, Page};
        let (logs, _guard) = domovoi_testkit::log_capture::LogCapture::start();
        let dir = tempfile::tempdir().unwrap();
        let clock = domovoi_testkit::FakeClock::new("2026-11-01T12:00:00Z".parse().unwrap());
        super::rollback(dir.path(), &clock, "the hub could not start")
            .await
            .unwrap();
        let store = domovoi_store::Store::open(
            &dir.path().join("hub.db"),
            super::rollback_options(dir.path(), clock_now(&clock)),
        )
        .await
        .unwrap();
        let filter = AuditFilter {
            kind: Some("settings.rolled_back".to_owned()),
            ..AuditFilter::default()
        };
        let rows = AuditLog::list(&store, &filter, &Page::first(5))
            .await
            .unwrap()
            .items;
        assert_eq!(rows.len(), 1);
        assert!(rows[0].detail.to_string().contains("could not start"));
        assert_eq!(rows[0].actor, "system:settings");
        assert_eq!(rows[0].detail["revision"], 1, "the restored revision");
        assert_eq!(rows[0].detail["undone_revision"], 0);
        let pointer = logs.lines_with("kind=settings.rolled_back");
        assert_eq!(pointer.len(), 1, "{}", logs.text());
        assert!(pointer[0].contains("seq="), "{}", pointer[0]);
        assert!(
            pointer[0].contains("actor=system:settings"),
            "{}",
            pointer[0]
        );
        store.close().await;
    }

    fn clock_now(clock: &domovoi_testkit::FakeClock) -> jiff::Timestamp {
        use domovoi_core::ports::Clock;
        clock.now()
    }
}
