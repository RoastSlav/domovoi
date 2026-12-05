//! Per-notifier incident event markers: baseline, order, pending work and retention.

use domovoi_core::HostId;
use domovoi_core::ports::{IncidentRepo, IncidentTimelineEntry, NotifierEventRepo, NotifierMarker};
use domovoi_store::RetentionPolicy;
use domovoi_testkit::build::{T0, incident, resolved_incident};
use jiff::SignedDuration;

use crate::common::Fresh;

async fn change(store: &domovoi_store::Store, id: domovoi_core::IncidentId, kind: &str) -> u64 {
    store
        .append_event(&IncidentTimelineEntry {
            incident: id,
            at: T0,
            kind: kind.to_owned(),
            summary: kind.to_owned(),
            detail: serde_json::json!({ "from": "pending", "to": "open" }),
        })
        .await
        .unwrap();
    store.events_after(id, 0).await.unwrap().last().unwrap().seq
}

#[tokio::test]
async fn a_notifier_starts_after_the_events_stored_before_it() {
    let fresh = Fresh::new().await;
    let store = &fresh.store;
    let old = incident(HostId::new(), "disk.free", None).unwrap();
    store.insert(&old).await.unwrap();
    let old_seq = change(store, old.id(), "status.changed").await;
    assert_eq!(store.pending("hook").await.unwrap(), [old.id()]);

    store.ensure_baseline("hook", T0).await.unwrap();
    assert!(store.pending("hook").await.unwrap().is_empty());
    assert_eq!(
        store.marker("hook", old.id()).await.unwrap().last_seq,
        old_seq
    );
    // A later call keeps the first baseline.
    let newer = incident(HostId::new(), "net.link", None).unwrap();
    store.insert(&newer).await.unwrap();
    let new_seq = change(store, newer.id(), "status.changed").await;
    store.ensure_baseline("hook", T0).await.unwrap();
    assert_eq!(store.pending("hook").await.unwrap(), [newer.id()]);

    let marker = NotifierMarker {
        last_seq: new_seq,
        last_kind: "incident.opened".to_owned(),
        announced: true,
        sent_at: T0,
    };
    store.put_marker("hook", newer.id(), &marker).await.unwrap();
    assert_eq!(store.marker("hook", newer.id()).await.unwrap(), marker);
    assert!(store.pending("hook").await.unwrap().is_empty());
    assert_eq!(
        store.pending("other").await.unwrap().len(),
        2,
        "each notifier on its own"
    );
}

#[tokio::test]
async fn markers_of_resolved_incidents_are_purged_with_the_notification_state() {
    let fresh = Fresh::new().await;
    let store = &fresh.store;
    let done = resolved_incident(HostId::new(), "disk.free", None, T0).unwrap();
    store.insert(&done).await.unwrap();
    let live = incident(HostId::new(), "net.link", None).unwrap();
    store.insert(&live).await.unwrap();
    store.ensure_baseline("hook", T0).await.unwrap();
    let marker = NotifierMarker {
        last_seq: 7,
        last_kind: "incident.resolved".to_owned(),
        announced: true,
        sent_at: T0,
    };
    store.put_marker("hook", done.id(), &marker).await.unwrap();
    store.put_marker("hook", live.id(), &marker).await.unwrap();

    let later = T0 + SignedDuration::from_hours(24 * 100);
    store
        .purge(later, &RetentionPolicy::default())
        .await
        .unwrap();
    assert_eq!(
        store.marker("hook", done.id()).await.unwrap().last_kind,
        "baseline"
    );
    assert_eq!(store.marker("hook", live.id()).await.unwrap(), marker);
}
