//! Hub side of a host's join summary: when an incident belongs to a host that has just
//! enrolled, and how its summary is sent.

use domovoi_core::ports::{HostRepo, OutboundMessage};
use domovoi_engine::events::{DomainEvent, EventKind};
use std::collections::BTreeSet;
use std::sync::{LazyLock, Mutex};

use domovoi_engine::notify::{JoinedSummary, Joining, NotifyAction};

use super::Delivery;

/// The windows already announced, by host and end time, so each is logged once.
static ANNOUNCED: LazyLock<Mutex<BTreeSet<String>>> = LazyLock::new(|| Mutex::new(BTreeSet::new()));

impl Delivery {
    /// Logs, once per host and window, that a host's first findings are being held.
    pub(in crate::runtime) fn announce_holds(&self, actions: &[NotifyAction]) {
        for action in actions {
            let NotifyAction::Hold { item, .. } = action else {
                continue;
            };
            let (Some(host), Some(until)) = (item.group.as_deref(), item.release_at) else {
                continue;
            };
            let key = format!("{host}@{until}");
            let fresh = ANNOUNCED
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(key);
            if fresh {
                tracing::info!(
                    host,
                    release_at = %until,
                    first = %item.line,
                    "holding the first findings of {host} for 10 minutes: they go out as one summary, critical ones are sent at once"
                );
            }
        }
    }

    /// The join window of the incident's host, when this event opens or reopens an incident
    /// of a host whose agent enrolled within it and someone is there to read a summary.
    pub(in crate::runtime) async fn joining(&self, event: &DomainEvent) -> Option<Joining> {
        if !event.notify
            || self.notifiers.is_empty()
            || !matches!(
                event.kind,
                EventKind::IncidentOpened | EventKind::IncidentReopened
            )
        {
            return None;
        }
        let id = event.incident.host();
        let host = self.store.get_host(id).await.ok()??;
        let agent = self.store.live_agent(id).await.ok()??;
        Some(Joining::since(host.name.to_string(), agent.enrolled_at))
    }

    /// Sends one host's summary through every notifier; how many accepted it.
    pub(in crate::runtime) async fn send_join_summary(&self, summary: &JoinedSummary) -> usize {
        let web = self.config.web.public_url.as_ref().map(ToString::to_string);
        self.send_all(OutboundMessage {
            title: summary.title(),
            markdown: summary.render(web.as_deref()),
            severity: Some(summary.severity()),
        })
        .await
    }
}
