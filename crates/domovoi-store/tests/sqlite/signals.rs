//! Storing signals: a repeated id is refused and leaves the stored signal alone.

use domovoi_core::HostId;
use domovoi_core::ports::{SignalRepo, StoreError};
use domovoi_testkit::build::signal;

use crate::common::Fresh;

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
