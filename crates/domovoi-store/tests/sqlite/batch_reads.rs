//! Batch reads return exactly what the one-at-a-time reads return.

use domovoi_core::OperationId;
use domovoi_core::ports::OperationRepo;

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
    assert!(one_by_one.iter().any(|s| !s.edges.is_empty() && s.steps.len() > 1));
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
