//! Batch reads return exactly what the one-at-a-time reads return.

use domovoi_core::ports::{IncidentRepo, IncidentTimelineEntry, OperationRepo};
use domovoi_core::{HostId, IncidentId, OperationId};
use domovoi_testkit::build::{at, open_incident, resolved_incident};

use crate::common::Fresh;
use crate::uow::SqliteSubject;

/// Every operation id in the database, oldest first.
async fn operation_ids(fresh: &Fresh) -> Vec<OperationId> {
    let rows: Vec<(String,)> = sqlx::query_as("SELECT id FROM operations ORDER BY created_at, id")
        .fetch_all(fresh.store.pool_for_tests())
        .await
        .unwrap();
    rows.iter().map(|(id,)| id.parse().unwrap()).collect()
}

#[tokio::test]
async fn load_many_returns_what_load_returns_in_the_order_asked() {
    let fresh = Fresh::new().await;
    let subject = SqliteSubject(fresh.store.clone());
    // Operations with steps, edges, executions, permits and incident links.
    domovoi_testkit::contracts::snapshot_load_returns_steps_in_ordinal_order_with_edges_and_executions(&subject)
        .await
        .unwrap();
    domovoi_testkit::contracts::permit_row_is_written_with_the_authorization_atomically(&subject)
        .await
        .unwrap();
    domovoi_testkit::contracts::incident_link_is_idempotent(&subject)
        .await
        .unwrap();
    let mut ids = operation_ids(&fresh).await;
    assert!(ids.len() >= 3, "the suites left operations behind");
    ids.reverse();

    let mut one_by_one = Vec::new();
    for id in &ids {
        one_by_one.push(fresh.store.load(*id).await.unwrap().unwrap());
    }
    assert!(
        one_by_one
            .iter()
            .any(|s| !s.edges.is_empty() && s.steps.len() > 1)
    );
    assert!(one_by_one.iter().any(|s| !s.executions.is_empty()));
    assert!(one_by_one.iter().any(|s| !s.incidents.is_empty()));
    let mut asked = ids.clone();
    asked.insert(1, OperationId::new());
    asked.push(ids[0]);
    let batch = fresh.store.load_many(&asked).await.unwrap();
    assert_eq!(
        batch, one_by_one,
        "missing ids are skipped, repeats returned once"
    );
    assert!(fresh.store.load_many(&[]).await.unwrap().is_empty());
}

#[tokio::test]
async fn timelines_return_what_timeline_returns_for_each_id() {
    let fresh = Fresh::new().await;
    let host = HostId::new();
    let first = open_incident(host, "disk.free", Some("/")).unwrap();
    let second = open_incident(host, "unit.failed", Some("nginx")).unwrap();
    for incident in [&first, &second] {
        IncidentRepo::insert(&fresh.store, incident).await.unwrap();
    }
    for (n, incident) in [&first, &second, &first, &first].into_iter().enumerate() {
        let entry = IncidentTimelineEntry {
            incident: incident.id(),
            at: at(i64::try_from(n).unwrap()),
            kind: format!("kind.{n}"),
            summary: format!("entry {n}"),
            detail: serde_json::json!({ "n": n }),
        };
        fresh.store.append_event(&entry).await.unwrap();
    }
    let unknown = IncidentId::new();
    let ids = [second.id(), unknown, first.id(), second.id()];
    let batch = fresh.store.timelines(&ids).await.unwrap();
    assert_eq!(batch.len(), 3, "one entry per distinct id");
    for id in ids {
        assert_eq!(batch[&id], fresh.store.timeline(id).await.unwrap());
    }
    assert_eq!(batch[&first.id()].len(), 3);
    assert!(batch[&unknown].is_empty());
}

#[tokio::test]
async fn fingerprint_batches_return_what_the_single_lookups_return() {
    let fresh = Fresh::new().await;
    let host = HostId::new();
    let active = open_incident(host, "disk.free", Some("/")).unwrap();
    let older = resolved_incident(host, "unit.failed", Some("nginx"), at(100)).unwrap();
    let newer = resolved_incident(host, "unit.failed", Some("nginx"), at(200)).unwrap();
    let stale = resolved_incident(host, "unit.failed", Some("cron"), at(10)).unwrap();
    for incident in [&active, &older, &newer, &stale] {
        IncidentRepo::insert(&fresh.store, incident).await.unwrap();
    }
    let unknown = open_incident(host, "load.high", None)
        .unwrap()
        .fingerprint();
    let asked = [
        active.fingerprint(),
        newer.fingerprint(),
        stale.fingerprint(),
        unknown,
        active.fingerprint(),
    ];
    let since = at(50);

    let actives = fresh
        .store
        .find_active_by_fingerprints(&asked)
        .await
        .unwrap();
    let resolved = fresh
        .store
        .find_recent_resolved_by_fingerprints(&asked, since)
        .await
        .unwrap();
    for fingerprint in asked {
        let one = fresh
            .store
            .find_active_by_fingerprint(&fingerprint)
            .await
            .unwrap();
        assert_eq!(actives.get(&fingerprint), one.as_ref());
        let one = fresh
            .store
            .find_recent_resolved_by_fingerprint(&fingerprint, since)
            .await
            .unwrap();
        assert_eq!(resolved.get(&fingerprint), one.as_ref());
    }
    assert_eq!(actives.len(), 1);
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[&newer.fingerprint()].id(), newer.id());
    assert!(
        fresh
            .store
            .find_active_by_fingerprints(&[])
            .await
            .unwrap()
            .is_empty()
    );
}
