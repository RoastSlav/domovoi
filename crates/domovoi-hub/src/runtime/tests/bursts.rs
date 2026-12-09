//! Problems that start together on one host reach the chat as one card, with a line for each
//! new one under it.

use axum::http::StatusCode;
use domovoi_testkit::GatewayCall;

use super::harness::{Harness, until};
use super::{at, firing, post_count};

fn replies(calls: &[GatewayCall]) -> Vec<String> {
    calls
        .iter()
        .filter_map(|call| match call {
            GatewayCall::Reply(_, text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The "Together with:" line of the last card edit, if any.
fn together(calls: &[GatewayCall]) -> Option<String> {
    calls.iter().rev().find_map(|call| match call {
        GatewayCall::UpdateCard(_, card) => card
            .bullets
            .iter()
            .find(|b| b.starts_with("Together with:"))
            .cloned(),
        _ => None,
    })
}

const BOTH: &str = "Together with: plex.unit failed; plex.exporter failed";

#[tokio::test]
async fn problems_that_start_together_post_one_card_and_a_line_for_each() {
    let mut harness = Harness::new(
        "#group_bursts\n[notify.digest]\nenabled = false",
        at("2026-12-05T06:30:00Z"),
    )
    .await;
    harness.start_dispatcher();
    for check in ["nvidia.cdi", "plex.unit", "plex.exporter"] {
        assert_eq!(
            harness.webhook(&firing("tyron", check)).await,
            StatusCode::ACCEPTED
        );
    }
    // The card is edited after each reply is sent, so wait for the edit too.
    until(|| {
        let calls = harness.gateway.calls();
        replies(&calls).len() == 2 && together(&calls).as_deref() == Some(BOTH)
    })
    .await;

    assert_eq!(harness.incidents().await.len(), 1);
    assert_eq!(post_count(&harness.gateway), 1);
    let calls = harness.gateway.calls();
    assert_eq!(
        replies(&calls),
        [
            "Also part of this: plex.unit failed",
            "Also part of this: plex.exporter failed"
        ]
    );
    // The card, edited after each, names what joined.
    assert_eq!(together(&calls).as_deref(), Some(BOTH));
    harness.stop().await;
}
