//! Hosts, agents and enrollment tokens.

use async_trait::async_trait;
use jiff::Timestamp;

use super::StoreError;
use crate::host::{AgentIdentity, AgentReport, AuthenticatedReport, Host, HostName, ReportOutcome};
use crate::host_icon::HostIcon;
use crate::id::{AgentId, HostId};

/// A one-time token that lets an agent enroll for a host. Only its hash is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnrollmentToken {
    /// The host the agent will run on.
    pub host: HostId,
    /// SHA-256 of the token.
    pub token_hash: [u8; 32],
    /// The token is valid while `now < expires_at`.
    pub expires_at: Timestamp,
}

/// Why [`HostRepo::consume_enrollment_token`] found no usable token. For the hub's log only:
/// the agent is never told which it was, so a guess learns nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnrollmentTokenProblem {
    /// No token with this hash was ever issued here (a typo, or the hub's data was reset).
    Unknown,
    /// The token was already used to enroll an agent.
    Used,
    /// The token was issued but its time ran out first.
    Expired,
}

/// Hosts, their agents and enrollment tokens.
#[async_trait]
pub trait HostRepo: Send + Sync {
    /// Inserts a host or replaces the one with the same id. [`StoreError::Conflict`] when
    /// another host already has the name.
    async fn upsert_host(&self, host: &Host) -> Result<(), StoreError>;

    /// The host with `id`.
    async fn get_host(&self, id: HostId) -> Result<Option<Host>, StoreError>;

    /// The host named `name`.
    async fn get_host_by_name(&self, name: &HostName) -> Result<Option<Host>, StoreError>;

    /// Every host, sorted by name.
    async fn list_hosts(&self) -> Result<Vec<Host>, StoreError>;

    /// The icon the owner chose for `host`; `None` when it is automatic.
    async fn host_icon(&self, host: HostId) -> Result<Option<HostIcon>, StoreError>;

    /// Sets the owner's icon for `host`, or clears it with `None` so the guess applies again.
    /// [`StoreError::NotFound`] when the host does not exist.
    async fn set_host_icon(&self, host: HostId, icon: Option<HostIcon>) -> Result<(), StoreError>;

    /// Records an enrolled agent, or updates the version of an existing one.
    ///
    /// An `AgentId` names one enrollment for life: only `version` may change on an existing
    /// record. A changed host, public key or enrollment time, or an incoming `revoked_at`,
    /// is [`StoreError::Conflict`]; revocation goes through [`HostRepo::revoke_agent`].
    /// [`StoreError::NotFound`] when the host does not exist. [`StoreError::Conflict`] when
    /// the host already has a different agent that is not revoked, or when `agent` was
    /// revoked: a revoked agent never comes back.
    async fn put_agent(&self, agent: &AgentIdentity) -> Result<(), StoreError>;

    /// The agent with `id`, revoked or not.
    async fn get_agent(&self, id: AgentId) -> Result<Option<AgentIdentity>, StoreError>;

    /// The agent enrolled for `host` that is not revoked, if any. A host has at most one.
    async fn live_agent(&self, host: HostId) -> Result<Option<AgentIdentity>, StoreError>;

    /// Marks an agent revoked at `at`. Revoking twice keeps the first time.
    async fn revoke_agent(&self, id: AgentId, at: Timestamp) -> Result<(), StoreError>;

    /// What `agent` last reported after authenticating; `None` when it never has.
    async fn agent_report(&self, agent: AgentId) -> Result<Option<AgentReport>, StoreError>;

    /// Records `seen` for `agent` at `now`. [`StoreError::NotFound`] when the agent does not
    /// exist. Writes only when something changed, and says whether it did.
    async fn record_agent_report(
        &self,
        agent: AgentId,
        seen: &AuthenticatedReport,
        now: Timestamp,
    ) -> Result<ReportOutcome, StoreError>;

    /// Stores a new enrollment token. [`StoreError::NotFound`] when the host does not exist,
    /// [`StoreError::Conflict`] when the hash is already stored.
    async fn create_enrollment_token(&self, token: &EnrollmentToken) -> Result<(), StoreError>;

    /// Uses up a token and returns its host. Single use: a second call with the same hash
    /// fails. Unknown, used and expired tokens all return [`StoreError::NotFound`], so a
    /// caller cannot tell them apart.
    async fn consume_enrollment_token(
        &self,
        token_hash: &[u8; 32],
        now: Timestamp,
    ) -> Result<HostId, StoreError>;

    /// Why `token_hash` cannot be used at `now`, after
    /// [`consume_enrollment_token`](Self::consume_enrollment_token) failed with
    /// [`StoreError::NotFound`]. A store that
    /// does not keep used tokens may leave this at [`EnrollmentTokenProblem::Unknown`].
    async fn enrollment_token_problem(
        &self,
        token_hash: &[u8; 32],
        now: Timestamp,
    ) -> Result<EnrollmentTokenProblem, StoreError> {
        let _ = (token_hash, now);
        Ok(EnrollmentTokenProblem::Unknown)
    }
}
