//! The host's other open incidents, so triage can say whether one of them caused this one or
//! this one caused it.

use async_trait::async_trait;
use domovoi_core::context::{
    ContextBatch, ContextLayer, ContextQuery, ContextSelector, ContextSourceId, ItemStatus, Origin,
};
use domovoi_core::ports::{ContextSource, IncidentFilter, Page};
use domovoi_core::{Incident, IncidentStatus};

use super::{Maker, Spec, incident_of};
use crate::triage::TriageDeps;

/// Other open incidents shown.
const OPEN: usize = 10;

/// How many are read to choose them from.
const READ: u16 = 40;

/// The host's other active incidents, newest first.
#[derive(Clone)]
pub(crate) struct OpenIncidentsSource {
    deps: TriageDeps,
    incident: Incident,
}

impl OpenIncidentsSource {
    /// A source over the incident repository, listing what else is open on `incident`'s host.
    pub(crate) fn new(deps: TriageDeps, incident: Incident) -> Self {
        Self { deps, incident }
    }
}

/// How an incident is listed: its short id first, as `link.incident` names it.
fn line(incident: &Incident) -> String {
    // The end of the id: its start is a timestamp, the same for incidents opened together.
    let id = incident.id().to_string();
    let short = id.get(id.len().saturating_sub(8)..).unwrap_or(&id);
    let target = incident.target().map_or("", |t| t.as_str());
    let status = match incident.status() {
        IncidentStatus::Pending => "not confirmed yet",
        IncidentStatus::Acked => "acknowledged",
        IncidentStatus::Muted { .. } => "muted",
        _ => "open",
    };
    let follows = if incident.follows().is_some() {
        ", already follows another incident"
    } else {
        ""
    };
    format!(
        "- [{short}] {} {target}: {} ({}, {status} since {}{follows})",
        incident.check(),
        incident.title(),
        incident.severity(),
        incident.opened_at()
    )
}

#[async_trait]
impl ContextSource for OpenIncidentsSource {
    fn id(&self) -> ContextSourceId {
        super::source_id("other_open_incidents")
    }

    fn layer(&self) -> ContextLayer {
        ContextLayer::Host
    }

    fn supports(&self, selector: &ContextSelector) -> bool {
        matches!(selector, ContextSelector::Overview)
    }

    async fn fetch(&self, query: &ContextQuery) -> ContextBatch {
        let maker = Maker::new(
            "other_open_incidents",
            ContextLayer::Host,
            self.deps.redactor.as_ref(),
            query,
        );
        let Some((_, id)) = incident_of(query) else {
            return maker.gap_batch("this source needs an incident");
        };
        if self.incident.id() != id {
            return maker.gap_batch("this source is bound to another incident");
        }
        if maker.expired(self.deps.clock.now()) {
            return maker.gap_batch("timed out");
        }
        let filter = IncidentFilter {
            host: Some(self.incident.host()),
            active: Some(true),
            ..IncidentFilter::default()
        };
        let page = Page {
            cursor: None,
            limit: READ,
        };
        let Ok(found) = self.deps.incidents.list(&filter, &page).await else {
            return maker.gap_batch("the host's other incidents could not be listed");
        };
        let shown = usize::from(query.limit).min(OPEN);
        let items = found
            .items
            .iter()
            // Defence in depth: a repository that ignores the host filter must not leak
            // another host's incident into this prompt.
            .filter(|i| i.id() != id && i.host() == self.incident.host())
            .filter(|i| i.status() != IncidentStatus::Resolved)
            .take(shown)
            .map(|i| {
                maker.item(Spec {
                    key: &i.id().to_string(),
                    title: &format!("{}: {}", i.check(), i.title()),
                    body: &line(i),
                    status: ItemStatus::Known,
                    origin: Origin::Observed,
                    reference: &format!("incident:{}", i.id()),
                    observed_at: Some(i.opened_at()),
                })
            })
            .collect();
        ContextBatch {
            items,
            gaps: Vec::new(),
        }
    }
}
