//! The one-time finding about an unset web address.

use axum::http::StatusCode;
use domovoi_core::AdvisoryKind;

use super::harness::{Harness, guard};
use super::{at, firing, wait_for_incidents};

async fn unset_findings(harness: &Harness) -> usize {
    harness
        .advisories()
        .await
        .iter()
        .filter(|a| a.kind == AdvisoryKind::PublicUrlUnset)
        .count()
}

#[tokio::test]
async fn an_unset_public_url_raises_one_finding_once_a_notifier_has_something_to_say() {
    let mut harness = Harness::new("", at("2026-11-28T12:00:00Z"))
        .await
        .without_public_url()
        .await;
    harness.start_dispatcher();
    assert_eq!(
        unset_findings(&harness).await,
        0,
        "nothing before the first delivery"
    );
    for check in ["disk.full", "swap.used"] {
        assert_eq!(
            harness.webhook(&firing("web-1", check)).await,
            StatusCode::ACCEPTED
        );
    }
    wait_for_incidents(&harness, 2).await;
    let finding = guard(async {
        loop {
            if let Some(found) = harness
                .advisories()
                .await
                .into_iter()
                .find(|a| a.kind == AdvisoryKind::PublicUrlUnset)
            {
                return found;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    assert_eq!(
        finding.title,
        "public_url is not set: links in cards point at 127.0.0.1"
    );
    assert_eq!(
        unset_findings(&harness).await,
        1,
        "one finding, not one per event"
    );
    harness.stop().await;
}

#[tokio::test]
async fn a_set_public_url_raises_nothing() {
    let mut harness = Harness::new("", at("2026-11-28T12:00:00Z")).await;
    harness.start_dispatcher();
    assert_eq!(
        harness.webhook(&firing("web-1", "disk.full")).await,
        StatusCode::ACCEPTED
    );
    wait_for_incidents(&harness, 1).await;
    assert_eq!(unset_findings(&harness).await, 0);
    harness.stop().await;
}
