//! Persistence ports, implemented by `domovoi-store` and by the in-memory fake in
//! `domovoi-testkit`.
//!
//! Rules shared by every repository:
//!
//! - `get*` methods return `Ok(None)` for a missing record; mutations of a missing record
//!   return [`StoreError::NotFound`].
//! - Inserting a record whose id already exists returns [`StoreError::Conflict`].
//! - Paged listings are newest first, ties broken by id descending. Cursors are opaque and
//!   stay valid when newer records are inserted: a page never repeats or skips a record
//!   that existed when the first page was read.
//! - [`StoreError::Backend`] means the store itself failed; nothing was written.

mod accounts;
mod admission;
mod audit;
mod containment;
mod conversations;
mod hosts;
mod incidents;
mod install;
mod knowledge;
mod notify;
mod operations;
mod permit;
mod policy;
mod triage;

pub use accounts::{SessionRepo, SettingsRepo, UserRepo};
pub use admission::{AdmissionOutcome, AdmissionPurpose, AdmissionRepo};
pub use audit::{AuditEvent, AuditFilter, AuditLog};
pub use containment::{
    BlockPhase, BlockRow, ContainmentRepo, PhaseGuard, PhaseUpdate, phase_journal,
};
pub use conversations::{ConversationFilter, ConversationRepo, ConversationRow};
pub use hosts::{EnrollmentToken, EnrollmentTokenProblem, HostRepo};
pub use incidents::{IncidentFilter, IncidentRepo, IncidentTimelineEntry, SignalRepo};
pub use install::{InstallJobFilter, InstallRepo};
pub use knowledge::{
    AckRepo, AdvisoryRepo, BaselineRepo, MetricSampleRepo, NoteHit, NoteRepo, retire_via,
    retired_via,
};
pub use notify::{NotifierEventRepo, NotifierMarker, NotifyStateRepo, StoredIncidentEvent};
pub use operations::{OperationFilter, OperationRepo};
pub use permit::{AutonomyRow, PermitRepo, RuleFailures, UnresolvedUnknown};
pub use policy::PolicyRepo;
pub use triage::{
    CallOutcome, ModelUsage, TriageCacheRepo, UsageBreakdown, UsageEntry, UsageRepo, UsageSlice,
    UsageTotal,
};

/// Why a repository call failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// The record to change does not exist.
    #[error("not found")]
    NotFound,
    /// The write would break a uniqueness rule; the message names it.
    #[error("conflict: {0}")]
    Conflict(String),
    /// The store failed.
    #[error("store error: {0}")]
    Backend(String),
    /// The database cannot take a write because the disk is full or the file is read-only.
    /// Reads still work and the cause is the host's, not a bug, so callers say so plainly.
    #[error("the database cannot be written: {0}")]
    Unwritable(String),
}

/// Which page of a listing to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// `None` for the first page, otherwise a [`Paged::next_cursor`] from the previous page.
    pub cursor: Option<String>,
    /// Maximum items; 0 is read as 1 and values above [`Page::MAX_LIMIT`] are capped.
    pub limit: u16,
}

impl Page {
    /// The largest page size a store returns.
    pub const MAX_LIMIT: u16 = 500;

    /// The first page with `limit` items.
    #[must_use]
    pub const fn first(limit: u16) -> Self {
        Self {
            cursor: None,
            limit,
        }
    }

    /// The limit after applying the 1..=[`MAX_LIMIT`](Self::MAX_LIMIT) bounds.
    #[must_use]
    pub fn effective_limit(&self) -> usize {
        usize::from(self.limit.clamp(1, Self::MAX_LIMIT))
    }
}

/// One page of a listing.
#[derive(Debug, Clone, PartialEq)]
pub struct Paged<T> {
    /// The items, newest first.
    pub items: Vec<T>,
    /// Cursor for the next page; `None` when this is the last page.
    pub next_cursor: Option<String>,
}
