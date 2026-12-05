//! Administration without a running hub: the command line's `token`, `agent`,
//! `set-password`, `digest now` and `notify test`.
//!
//! These open the store directly while holding the data directory's [`HubLock`], so
//! they refuse to run next to a hub, which owns the database while it runs. With a hub
//! running, the same actions are in the web UI.

mod notify;
mod package;

use std::sync::Arc;

use async_trait::async_trait;
use domovoi_config::hub::HubConfig;
use domovoi_core::audit_chain::{Hash, VerifyReport, VerifyScope};
use domovoi_core::ports::{
    AuditEvent, AuditLog, Clock, HostRepo, IngestError, MessageKind, OutboundMessage, SessionRepo,
    SignalSink, StoreError, UserRepo,
};
use domovoi_core::{HostKind, HostName, OutboundMessageId, Signal, User, UserId};
use domovoi_store::Store;
use jiff::{SignedDuration, Timestamp};

pub use domovoi_store::{
    BackupReport, Depth, RestoreError, RestoreReport, verify_backup, verify_backup_audit,
};
pub(crate) use notify::test_card;
pub use notify::{NotifyOutcome, notify_test};

use crate::agent_server::{
    AgentServer, AgentServerDeps, AgentServerError, EnrollmentInvite, RealNetProbes, ServerSettings,
};
use crate::auth::password;
use crate::digest::{DigestDeps, DigestError};
use crate::runtime::{AdapterOverrides, FanOut, HubLock, LockError, RuntimeError, adapters};

/// What `set-password` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordSet {
    /// The account whose password was set.
    pub username: String,
    /// How many web sessions of that account were ended by the change.
    pub sessions_ended: u64,
}

/// Why an admin command failed.
#[derive(Debug, thiserror::Error)]
pub enum AdminError {
    /// A hub is running on this data directory; use the web UI instead.
    #[error("{0}; stop it or use the web UI instead")]
    HubRunning(LockError),
    /// The data directory could not be locked.
    #[error(transparent)]
    Lock(LockError),
    /// The store or adapters could not be opened.
    #[error(transparent)]
    Runtime(#[from] RuntimeError),
    /// A store read or write failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The agent server's TLS identity or token handling failed.
    #[error(transparent)]
    Agent(#[from] AgentServerError),
    /// The input was not acceptable.
    #[error("{0}")]
    Invalid(String),
    /// Nothing to send through, or sending failed.
    #[error("{0}")]
    Delivery(String),
    /// The backup's audit history does not hold together, so it may have been edited.
    #[error(
        "the backup's audit chain is broken at seq {seq}: {reason}; the backup may have been          tampered with. Restore it anyway only if you accept that, with --allow-broken-audit"
    )]
    AuditBroken {
        /// The sequence number of the first row that does not hold the chain together.
        seq: u64,
        /// What was wrong with that row.
        reason: domovoi_core::audit_chain::BreakReason,
    },
    /// The backup could not be installed; the previous database is where it was.
    #[error(transparent)]
    Restore(#[from] RestoreError),
    /// A package import was refused; its code is [`ImportError::code`](crate::packages::ImportError::code).
    #[error(transparent)]
    Package(#[from] crate::packages::ImportError),
}

impl From<LockError> for AdminError {
    fn from(err: LockError) -> Self {
        match err {
            held @ LockError::Held(_) => Self::HubRunning(held),
            other => Self::Lock(other),
        }
    }
}

/// What the audit chain of a backup file is like, as a sentence for the operator.
/// `Err` when the chain is broken, so a caller cannot read the result without noticing.
pub async fn check_backup_audit(
    backup: &std::path::Path,
) -> Result<domovoi_core::audit_chain::ChainStatus, AdminError> {
    use domovoi_core::audit_chain::ChainStatus;
    match verify_backup_audit(backup)
        .await
        .map_err(RestoreError::from)?
    {
        ChainStatus::Broken {
            first_broken_seq,
            reason,
            ..
        } => Err(AdminError::AuditBroken {
            seq: first_broken_seq,
            reason,
        }),
        other => Ok(other),
    }
}

/// Installs `backup` as `data_dir`'s database, refusing while a hub holds the directory.
///
/// This is the offline operator's restore; it is never reachable from the running hub or
/// the web UI. The backup is verified in full first, including its audit chain: a chain
/// that does not hold together refuses the restore unless `allow_broken_audit`, which the
/// audit row then records. The database it replaces is kept beside it.
pub async fn restore(
    data_dir: &std::path::Path,
    backup: &std::path::Path,
    now: Timestamp,
    allow_broken_audit: bool,
) -> Result<RestoreReport, AdminError> {
    let _lock = HubLock::acquire(data_dir)?;
    let audit_broken = match check_backup_audit(backup).await {
        Ok(_) => false,
        Err(AdminError::AuditBroken { .. }) if allow_broken_audit => true,
        Err(err) => return Err(err),
    };
    let report = domovoi_store::restore_from_backup(&data_dir.join("hub.db"), backup, now).await?;
    // The restore replaced the database, so the row goes into the restored history. A hub
    // owner reads it in the audit log: who cannot be known offline, so the actor is the
    // command line.
    let database = data_dir.join("hub.db");
    let store = Store::open(
        &database,
        domovoi_store::StoreOptions::beside(&database, now),
    )
    .await
    .map_err(|err| AdminError::Invalid(format!("the restored database did not open: {err}")))?;
    let event = AuditEvent {
        at: now,
        actor: "system:cli".to_owned(),
        kind: "backup.restored".to_owned(),
        subject: "hub.db".to_owned(),
        detail: serde_json::json!({
            "backup": backup.display().to_string(),
            "previous_database": report.previous.as_ref().map(|p| p.display().to_string()),
            "audit_chain_broken_accepted": audit_broken,
        }),
    };
    let appended = AuditLog::append(&store, &event).await;
    store.close().await;
    appended?;
    Ok(report)
}

/// One row of `domovoi hub agent list`. Without a running hub nothing is connected, so
/// this is enrollment state, not live presence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRow {
    /// Host name.
    pub host: String,
    /// `local`, `remote` or `external`.
    pub kind: &'static str,
    /// The live agent's version, when one is enrolled.
    pub version: Option<String>,
    /// When the live agent enrolled.
    pub enrolled_at: Option<Timestamp>,
}

/// The data directory, opened for one admin command.
pub struct OfflineAdmin {
    _lock: HubLock,
    config: Arc<HubConfig>,
    clock: Arc<dyn Clock>,
    store: Arc<Store>,
    server: AgentServer,
}

/// Agent signals have nowhere to go while no hub runs; the server here never serves.
struct Discard;

#[async_trait]
impl SignalSink for Discard {
    async fn submit(&self, _: Vec<Signal>) -> Result<(), IngestError> {
        Ok(())
    }
}

impl OfflineAdmin {
    /// Locks the data directory and opens the store and the agent server's identity.
    /// [`AdminError::HubRunning`] when a hub holds the directory.
    pub async fn open(config: HubConfig, clock: Arc<dyn Clock>) -> Result<Self, AdminError> {
        let lock = HubLock::acquire(&config.hub.data_dir)?;
        let store = Arc::new(adapters::open_store(&config, &*clock).await?);
        adapters::ensure_hub_host(&store, &config, clock.now()).await?;
        let hub_host = adapters::hub_host(&store).await?;
        let server = AgentServer::new(
            ServerSettings::from_config(&config)?,
            AgentServerDeps {
                clock: clock.clone(),
                hosts: store.clone(),
                facts: store.clone(),
                sink: Arc::new(Discard),
                audit: store.clone(),
                probes: Arc::new(RealNetProbes::new(clock.clone())),
                hub_host,
            },
        )?;
        Ok(Self {
            _lock: lock,
            config: Arc::new(config),
            clock,
            store,
            server,
        })
    }

    /// A single-use enrollment invite for `host`, valid for `ttl`.
    pub async fn create_token(
        &self,
        host: &str,
        ttl: SignedDuration,
    ) -> Result<EnrollmentInvite, AdminError> {
        if ttl <= SignedDuration::ZERO {
            return Err(AdminError::Invalid("the TTL must be positive".to_owned()));
        }
        let name = host_name(host)?;
        let invite = self.server.create_token_valid_for(&name, ttl).await?;
        // The same row the web UI writes; the token itself is never recorded.
        self.audit_cli(
            "host.invite_created",
            format!("host:{name}"),
            serde_json::json!({ "expires_at": invite.expires_at.to_string() }),
        )
        .await?;
        Ok(invite)
    }

    /// Appends an audit row whose actor is the command line: who cannot be known offline.
    async fn audit_cli(
        &self,
        kind: &str,
        subject: String,
        detail: serde_json::Value,
    ) -> Result<(), AdminError> {
        let event = AuditEvent {
            at: self.clock.now(),
            actor: "system:cli".to_owned(),
            kind: kind.to_owned(),
            subject,
            detail,
        };
        AuditLog::append(&*self.store, &event).await?;
        Ok(())
    }

    /// Every host and its enrolled agent, sorted by name.
    pub async fn agents(&self) -> Result<Vec<AgentRow>, AdminError> {
        let mut rows = Vec::new();
        for host in self.store.list_hosts().await? {
            let agent = self.store.live_agent(host.id).await?;
            rows.push(AgentRow {
                host: host.name.to_string(),
                kind: match host.kind {
                    HostKind::Local => "local",
                    HostKind::Remote => "remote",
                    HostKind::External => "external",
                },
                version: agent.as_ref().map(|a| a.version.clone()),
                enrolled_at: agent.map(|a| a.enrolled_at),
            });
        }
        Ok(rows)
    }

    /// Revokes the agent of `host`. False when it had none.
    pub async fn revoke(&self, host: &str) -> Result<bool, AdminError> {
        let name = host_name(host)?;
        let Some(host) = self.store.get_host_by_name(&name).await? else {
            return Err(AdminError::Invalid(format!("no host named {name}")));
        };
        let revoked = self.server.revoke_agent(host.id).await?;
        if revoked {
            self.audit_cli(
                "host.agent_revoked",
                format!("host:{}", host.name),
                serde_json::json!({}),
            )
            .await?;
        }
        Ok(revoked)
    }

    /// Sets the admin password and returns the username and how many web sessions it ended.
    /// With no account yet, creates the admin account as `username` (default `admin`);
    /// otherwise updates the account named `username`, or the first account when `username`
    /// is `None` and signs that account out everywhere: a reset is how a lost or exposed
    /// password or session gets cut off, so no old session may outlive it.
    pub async fn set_password(
        &self,
        username: Option<&str>,
        password: &str,
    ) -> Result<PasswordSet, AdminError> {
        if password.chars().count() < password::MIN_PASSWORD_CHARS {
            return Err(AdminError::Invalid(format!(
                "the password must be at least {} characters",
                password::MIN_PASSWORD_CHARS
            )));
        }
        let hash = password::hash(password)
            .map_err(|err| AdminError::Invalid(format!("could not hash the password: {err}")))?;
        let existing = match username {
            Some(name) => self.store.get_by_username(name).await?,
            None => self.store.first_user().await?,
        };
        if let Some(user) = existing {
            self.store.set_password_hash(user.id, &hash).await?;
            let sessions_ended = SessionRepo::delete_for_user(&*self.store, user.id).await?;
            self.audit_password(&user.username, false, sessions_ended)
                .await?;
            return Ok(PasswordSet {
                username: user.username,
                sessions_ended,
            });
        }
        if self.store.count().await? > 0 {
            return Err(AdminError::Invalid(format!(
                "no account named {}",
                username.unwrap_or_default()
            )));
        }
        let user = User {
            id: UserId::new(),
            username: username.unwrap_or("admin").to_owned(),
            password_hash: hash,
            created_at: self.clock.now(),
        };
        UserRepo::create(&*self.store, &user).await?;
        self.audit_password(&user.username, true, 0).await?;
        Ok(PasswordSet {
            username: user.username,
            sessions_ended: 0,
        })
    }

    /// Records that the password of `username` was set from the command line. Never the
    /// password itself.
    async fn audit_password(
        &self,
        username: &str,
        created: bool,
        sessions_ended: u64,
    ) -> Result<(), AdminError> {
        let event = AuditEvent {
            at: self.clock.now(),
            actor: "system:cli".to_owned(),
            kind: "hub.password_set".to_owned(),
            subject: format!("user:{username}"),
            detail: serde_json::json!({
                "account_created": created,
                "sessions_ended": sessions_ended,
            }),
        };
        AuditLog::append(&*self.store, &event).await?;
        Ok(())
    }

    /// Builds today's digest and sends it to every notifier. Returns the date it covers.
    pub async fn send_digest(&self) -> Result<String, AdminError> {
        let public_url = crate::runtime::support_public_url(&self.config)?;
        let (_, notifiers) = adapters::build_chat(
            &self.config,
            &self.clock,
            &public_url,
            &AdapterOverrides::default(),
        )?;
        let notifier = FanOut::over(&notifiers).ok_or_else(|| {
            AdminError::Delivery(
                "no notifier is configured (enable [discord] or [telegram], set discord.webhook_url, or add a [notifiers.<name>] table)"
                    .to_owned(),
            )
        })?;
        let digest = crate::digest::build(&DigestDeps {
            config: self.config.clone(),
            clock: self.clock.clone(),
            hosts: self.store.clone(),
            facts: self.store.clone(),
            incidents: self.store.clone(),
            advisories: self.store.clone(),
        })
        .await
        .map_err(|err| match err {
            DigestError::Store(err) => AdminError::Store(err),
            DigestError::DayStart(err) => AdminError::Invalid(err),
        })?;
        notifier
            .send(&OutboundMessage::new(
                MessageKind::Digest,
                OutboundMessageId::new(),
                format!("Daily digest for {}", digest.date),
                digest.markdown,
                None,
            ))
            .await
            .map_err(|err| AdminError::Delivery(format!("sending failed: {err}")))?;
        Ok(digest.date)
    }

    /// Verifies the audit history with the hub stopped.
    pub async fn verify_audit(&self, scope: VerifyScope) -> Result<VerifyReport, AdminError> {
        Ok(self.store.verify_audit(scope).await?)
    }

    /// The newest chained audit row's sequence number and hash, or `None`.
    pub async fn audit_head(&self) -> Result<Option<(u64, Hash)>, AdminError> {
        Ok(self.store.audit_head().await?)
    }

    /// Closes the store cleanly, then releases the lock.
    pub async fn close(self) {
        self.store.close().await;
    }
}

fn host_name(input: &str) -> Result<HostName, AdminError> {
    HostName::parse(input).map_err(|err| AdminError::Invalid(format!("invalid host name: {err}")))
}

#[cfg(test)]
mod tests;
