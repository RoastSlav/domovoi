//! The knowledge sweeper: marks facts and relations stale once their freshness has run out.

use std::sync::Arc;

use domovoi_core::ports::{Clock, HelperTrustRead};
use domovoi_engine::knowledge::{AttestedCoverage, KnowledgeDeps, KnowledgeService};
use domovoi_engine::{DomainEvent, EventKind};
use domovoi_store::Store;
use jiff::SignedDuration;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::runtime::every::every;

/// The knowledge service over the store. A management path can be confirmed only when the
/// helper's verified attestation, read through `trust`, shows it covered.
pub(crate) fn build(
    store: &Arc<Store>,
    clock: &Arc<dyn Clock>,
    trust: Arc<dyn HelperTrustRead>,
) -> Arc<KnowledgeService> {
    Arc::new(KnowledgeService::new(KnowledgeDeps {
        uow: store.clone(),
        read: store.clone(),
        coverage: Arc::new(AttestedCoverage::new(trust, clock.clone())),
        clock: clock.clone(),
    }))
}

/// How often the sweep runs.
const PERIOD: SignedDuration = SignedDuration::from_secs(3600);

/// Starts the knowledge tasks, the sweeper and the keeper of the relations behind links,
/// until `shutdown`.
pub fn spawn(
    service: Arc<KnowledgeService>,
    clock: &Arc<dyn Clock>,
    bus: &broadcast::Sender<DomainEvent>,
    shutdown: &CancellationToken,
) -> JoinHandle<()> {
    let sweeper = spawn_sweeper(service.clone(), clock.clone(), shutdown.clone());
    let links = spawn_link_relations(service, bus.subscribe(), shutdown.clone());
    tokio::spawn(async move {
        let _ = tokio::join!(sweeper, links);
    })
}

/// Starts the sweeper: one sweep at once, then one an hour, until `shutdown`. A failed sweep
/// is logged and the next run continues; it never stops the hub.
pub fn spawn_sweeper(
    service: Arc<KnowledgeService>,
    clock: Arc<dyn Clock>,
    shutdown: CancellationToken,
) -> JoinHandle<()> {
    tokio::spawn(every(clock, PERIOD, shutdown, move || {
        let service = service.clone();
        async move {
            match service.sweep().await {
                Ok(report) => tracing::debug!(
                    facts = report.marked_stale,
                    relations = report.relations_marked_stale,
                    "knowledge sweep finished"
                ),
                Err(err) => tracing::warn!(%err, "knowledge sweep failed"),
            }
        }
    }))
}

/// Keeps the relations behind links between incidents: a relation triage proposed is recorded
/// as inferred, for the owner to decide on the knowledge page, and an owner's relation that
/// links two incidents is fresh again. Runs until `shutdown`; a failed write is logged.
pub fn spawn_link_relations(
    service: Arc<KnowledgeService>,
    mut events: broadcast::Receiver<DomainEvent>,
    shutdown: CancellationToken,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            let event = tokio::select! {
                () = shutdown.cancelled() => return,
                event = events.recv() => event,
            };
            let event = match event {
                Ok(event) => event,
                Err(broadcast::error::RecvError::Lagged(missed)) => {
                    tracing::warn!(missed, "link relations fell behind the incident events");
                    continue;
                }
                Err(broadcast::error::RecvError::Closed) => return,
            };
            keep_relation(&service, &event).await;
        }
    })
}

async fn keep_relation(service: &KnowledgeService, event: &DomainEvent) {
    match &event.kind {
        EventKind::LinkProposed { .. } => {
            let Some(edge) = event.incident.proposal().and_then(|p| p.relation.as_ref()) else {
                return;
            };
            if let Err(err) = service.propose_relation(edge).await {
                tracing::warn!(%err, incident = %event.incident.id(), "could not record a proposed relation");
            }
        }
        EventKind::IncidentLinked {
            relation: Some(relation),
            ..
        } => {
            if let Err(err) = service.touch_relation(*relation).await {
                tracing::warn!(%err, %relation, "could not refresh a relation");
            }
        }
        _ => {}
    }
}
