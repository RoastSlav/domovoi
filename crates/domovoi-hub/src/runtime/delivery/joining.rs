//! Hub side of a host's join summary: when an incident belongs to a host that has just
//! enrolled, and how its summary is sent.

use domovoi_core::ports::{HostRepo, OutboundMessage};
use domovoi_engine::events::{DomainEvent, EventKind};
use domovoi_engine::notify::{JoinedSummary, Joining};

use super::Delivery;

impl Delivery {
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
