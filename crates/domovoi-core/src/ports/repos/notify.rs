//! Notification state per incident.

use async_trait::async_trait;
use jiff::Timestamp;

use super::StoreError;
use crate::id::IncidentId;
use crate::notify::NotifyState;

/// What the notification policy remembers about each incident: card and thread references,
/// reminders, folded replies and held alerts.
#[async_trait]
pub trait NotifyStateRepo: Send + Sync {
    /// The state of `incident`, or `None` if nothing was said about it yet.
    async fn get(&self, incident: IncidentId) -> Result<Option<NotifyState>, StoreError>;

    /// Stores the state of `incident`, replacing any earlier one.
    async fn put(
        &self,
        incident: IncidentId,
        state: &NotifyState,
        at: Timestamp,
    ) -> Result<(), StoreError>;

    /// Every incident with an alert held for the end of quiet hours, most recently
    /// updated first.
    async fn list_held(&self) -> Result<Vec<(IncidentId, NotifyState)>, StoreError>;

    /// Forgets the state of `incident`. Forgetting an unknown incident succeeds.
    async fn delete(&self, incident: IncidentId) -> Result<(), StoreError>;
}

/// How far one notifier has been told about one incident.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotifierMarker {
    /// The last `incident_events.seq` handled: sent, skipped or dropped.
    pub last_seq: u64,
    /// What happened at `last_seq`: an event name, `skipped` (below `min_severity`) or
    /// `dropped` (held by quiet hours, summarized, superseded or given up).
    pub last_kind: String,
    /// Whether the notifier has really been sent an event for this incident.
    pub announced: bool,
    /// When the marker last moved.
    pub sent_at: Timestamp,
}

/// One incident timeline row an incident event is derived from.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredIncidentEvent {
    /// Its `incident_events.seq`.
    pub seq: u64,
    /// When it was recorded.
    pub at: Timestamp,
    /// The timeline kind (`status.changed` or `severity.changed`).
    pub kind: String,
    /// The timeline detail.
    pub detail: serde_json::Value,
}

/// Which incident events each notifier has been told about, so a restart neither repeats nor
/// skips one.
#[async_trait]
pub trait NotifierEventRepo: Send + Sync {
    /// Records that `notifier` takes events only after the newest one now stored, unless it
    /// already has a baseline. Incidents older than the notifier are not announced to it.
    async fn ensure_baseline(&self, notifier: &str, at: Timestamp) -> Result<(), StoreError>;

    /// The marker of `notifier` for `incident`; without one, the notifier's baseline.
    async fn marker(
        &self,
        notifier: &str,
        incident: IncidentId,
    ) -> Result<NotifierMarker, StoreError>;

    /// Moves the marker of `notifier` for `incident`.
    async fn put_marker(
        &self,
        notifier: &str,
        incident: IncidentId,
        marker: &NotifierMarker,
    ) -> Result<(), StoreError>;

    /// Incidents with a status or severity change `notifier` has not handled yet.
    async fn pending(&self, notifier: &str) -> Result<Vec<IncidentId>, StoreError>;

    /// The status and severity changes of `incident` with a `seq` above `after`, in order.
    async fn events_after(
        &self,
        incident: IncidentId,
        after: u64,
    ) -> Result<Vec<StoredIncidentEvent>, StoreError>;
}
