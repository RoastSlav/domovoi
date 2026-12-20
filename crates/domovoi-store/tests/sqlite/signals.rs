//! Storing signals: a repeated id is refused and leaves the stored signal alone, while a
//! repeat of the same condition within the window folds into one row.

use domovoi_core::ports::{IncidentRepo, SignalRepo, StoreError};
use domovoi_core::{CheckKey, HostId, Severity, Signal, SourceKind, TargetKey};
use domovoi_testkit::build::{at, signal};

use crate::common::Fresh;

fn firing(host: HostId, target: Option<&str>, secs: i64) -> Signal {
    Signal::firing(
        SourceKind::Agent,
        host,
        CheckKey::parse("disk.free").unwrap(),
        target.map(TargetKey::parse).transpose().unwrap(),
        Severity::Warning,
        "disk.free firing",
        at(secs),
    )
}

#[tokio::test]
async fn repeated_signal_id_is_a_conflict_and_stores_nothing() {
    let fresh = Fresh::new().await;
    let first = signal(HostId::new(), "disk.free", Some("/")).unwrap();
    SignalRepo::insert(&fresh.store, &first, None)
        .await
        .unwrap();
    let again = SignalRepo::insert(&fresh.store, &first, None).await;
    assert_eq!(
        again,
        Err(StoreError::Conflict("signal id exists".to_owned()))
    );
    let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM signals")
        .fetch_one(fresh.store.pool_for_tests())
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn a_repeat_within_the_window_updates_one_row_and_counts() {
    let fresh = Fresh::new().await;
    let host = HostId::new();
    SignalRepo::insert(&fresh.store, &firing(host, Some("/"), 0), None)
        .await
        .unwrap();
    SignalRepo::insert(&fresh.store, &firing(host, Some("/"), 60), None)
        .await
        .unwrap();
    let (count, repeats, observed): (i64, i64, i64) =
        sqlx::query_as("SELECT count(*), max(repeats), max(observed_at) FROM signals")
            .fetch_one(fresh.store.pool_for_tests())
            .await
            .unwrap();
    assert_eq!(count, 1);
    assert_eq!(repeats, 2);
    assert_eq!(observed, at(60).as_millisecond());
}

#[tokio::test]
async fn a_repeat_after_the_window_is_a_new_row() {
    let fresh = Fresh::new().await;
    let host = HostId::new();
    SignalRepo::insert(&fresh.store, &firing(host, Some("/"), 0), None)
        .await
        .unwrap();
    SignalRepo::insert(&fresh.store, &firing(host, Some("/"), 24 * 3600 + 60), None)
        .await
        .unwrap();
    let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM signals")
        .fetch_one(fresh.store.pool_for_tests())
        .await
        .unwrap();
    assert_eq!(count, 2);
}

#[tokio::test]
async fn a_different_target_is_a_separate_row() {
    let fresh = Fresh::new().await;
    let host = HostId::new();
    SignalRepo::insert(&fresh.store, &firing(host, Some("/"), 0), None)
        .await
        .unwrap();
    SignalRepo::insert(&fresh.store, &firing(host, Some("/var"), 0), None)
        .await
        .unwrap();
    let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM signals")
        .fetch_one(fresh.store.pool_for_tests())
        .await
        .unwrap();
    assert_eq!(count, 2);
}

#[tokio::test]
async fn a_repeat_links_the_incident_once() {
    let fresh = Fresh::new().await;
    let host = HostId::new();
    let incident = domovoi_testkit::build::incident(host, "disk.free", Some("/")).unwrap();
    IncidentRepo::insert(&fresh.store, &incident).await.unwrap();
    SignalRepo::insert(
        &fresh.store,
        &firing(host, Some("/"), 0),
        Some(incident.id()),
    )
    .await
    .unwrap();
    SignalRepo::insert(
        &fresh.store,
        &firing(host, Some("/"), 60),
        Some(incident.id()),
    )
    .await
    .unwrap();
    let (signals, links): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM signals), (SELECT count(*) FROM incident_signals)",
    )
    .fetch_one(fresh.store.pool_for_tests())
    .await
    .unwrap();
    assert_eq!((signals, links), (1, 1));
}
