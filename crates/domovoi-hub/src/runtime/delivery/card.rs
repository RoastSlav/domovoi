//! The card a delivery posts or edits: the incident with its report, the steps waiting for a
//! person and the hub's links, named in the hub's time zone.

use std::collections::BTreeMap;

use domovoi_core::ports::{HostRepo, IncidentRepo, IncidentTimelineEntry, SignalRepo};
use domovoi_core::triage::{current_episode, uncovered_events};
use domovoi_core::{Card, Incident, TriageOutcome};
use domovoi_engine::cards::{
    CardLinks, MAX_PLANS, Uncovered, build_card, card_signal, grouped, report_time,
    signals_for_card,
};
use domovoi_engine::operations::waiting_steps;

use super::Delivery;

impl Delivery {
    /// The card of `incident`, or `None` when its host cannot be read.
    pub(super) async fn card(
        &self,
        incident: &Incident,
        tokens: BTreeMap<domovoi_core::ExecutionId, String>,
    ) -> Option<Card> {
        let host = match self.store.get_host(incident.host()).await {
            Ok(Some(host)) => host,
            Ok(None) => {
                tracing::warn!(incident = %incident.id(), "not delivering a card without its host");
                return None;
            }
            Err(err) => {
                tracing::warn!(%err, incident = %incident.id(), "could not load the card host");
                return None;
            }
        };
        let signals = self
            .store
            .list_for_incident(incident.id(), signals_for_card(incident))
            .await
            .unwrap_or_default();
        let entries = self.store.timeline(incident.id()).await.unwrap_or_default();
        let report = latest_report(incident, &entries);
        let uncovered = Uncovered::of(&uncovered_events(incident.check(), &entries));
        let steps = waiting_steps(&*self.store, incident, &host.name, MAX_PLANS)
            .await
            .unwrap_or_else(|err| {
                tracing::warn!(%err, "could not list the steps waiting for approval");
                Vec::new()
            });
        Some(build_card(
            incident,
            report.as_ref(),
            &host.name,
            &CardLinks {
                web_url: self.config.web.public_url.as_ref().map(ToString::to_string),
                tokens,
                steps,
                uncovered,
                report_at: report_time(current_episode(incident.check(), &entries)),
                zone: self.config.hub.timezone.zone().clone(),
                grouped: grouped(current_episode(incident.check(), &entries)),
            },
            card_signal(incident, &signals),
        ))
    }
}

/// The newest report of the incident as it stands, which a card shows.
fn latest_report(
    incident: &Incident,
    entries: &[IncidentTimelineEntry],
) -> Option<domovoi_core::TriageReport> {
    let current = current_episode(incident.check(), entries);
    current.iter().rev().cloned().find_map(|entry| {
        if !matches!(entry.kind.as_str(), "triage.report" | "triage.cached") {
            return None;
        }
        match serde_json::from_value::<TriageOutcome>(entry.detail).ok()? {
            TriageOutcome::Report(report) | TriageOutcome::Cached { report, .. } => Some(report),
            _ => None,
        }
    })
}
