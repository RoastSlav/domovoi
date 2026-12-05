//! How a failed chat call is retried: permanent refusals are not, and a platform's
//! `retry_after` sets the wait, within a bound.

use std::sync::Arc;

use axum::http::StatusCode;
use domovoi_core::AdvisoryKind;
use domovoi_core::ports::ChatError;
use domovoi_testkit::{GatewayCall, RecordingGateway, ScriptedLlm};
use jiff::SignedDuration;

use super::harness::{Harness, guard};
use super::{at, firing, wait_for_incidents};

fn post_attempts(gateway: &RecordingGateway) -> usize {
    gateway
        .calls()
        .iter()
        .filter(|call| matches!(call, GatewayCall::PostCard(_)))
        .count()
}

/// A harness whose only gateway fails its first card post with `error`, with an incident
/// already firing so the first post attempt has happened.
async fn harness_failing_once(error: ChatError) -> (Harness, Arc<RecordingGateway>) {
    let gateway = Arc::new(RecordingGateway::new("flaky"));
    gateway.fail_next(error);
    let mut harness = Harness::with_adapters(
        "",
        at("2026-10-31T12:00:00Z"),
        Arc::new(ScriptedLlm::new()),
        vec![gateway.clone()],
        4096,
    )
    .await;
    harness.start_dispatcher();
    assert_eq!(
        harness.webhook(&firing("web-1", "disk.full")).await,
        StatusCode::ACCEPTED
    );
    wait_for_incidents(&harness, 1).await;
    wait_for_attempts(&gateway, 1).await;
    (harness, gateway)
}

async fn wait_for_attempts(gateway: &RecordingGateway, count: usize) {
    guard(async {
        while post_attempts(gateway) < count {
            tokio::task::yield_now().await;
        }
    })
    .await;
}

/// Moves the fake clock forward and lets the retry loop run.
async fn advance(harness: &Harness, by: SignedDuration) {
    harness.clock.advance(by);
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn rejected_delivery_is_not_retried() {
    let (harness, gateway) = harness_failing_once(ChatError::Rejected("403".to_owned())).await;

    guard(async {
        loop {
            let raised = harness
                .advisories()
                .await
                .iter()
                .any(|a| a.kind == AdvisoryKind::DeliveryFailed);
            if raised {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    // Longer than the whole backoff chain: a retry would have happened by now.
    advance(&harness, SignedDuration::from_secs(60)).await;

    assert_eq!(post_attempts(&gateway), 1);
    harness.stop().await;
}

#[tokio::test]
async fn transport_error_is_retried_with_backoff() {
    let (harness, gateway) = harness_failing_once(ChatError::Transport("offline".to_owned())).await;

    advance(&harness, SignedDuration::from_millis(500)).await;
    assert_eq!(
        post_attempts(&gateway),
        1,
        "the first backoff step is a second"
    );
    advance(&harness, SignedDuration::from_millis(500)).await;
    wait_for_attempts(&gateway, 2).await;
    harness.stop().await;
}

#[tokio::test]
async fn rate_limited_delivery_waits_retry_after() {
    let (harness, gateway) = harness_failing_once(ChatError::RateLimited {
        retry_after: Some(SignedDuration::from_secs(30)),
    })
    .await;

    advance(&harness, SignedDuration::from_secs(29)).await;
    assert_eq!(post_attempts(&gateway), 1, "no call before retry_after");
    advance(&harness, SignedDuration::from_secs(1)).await;
    wait_for_attempts(&gateway, 2).await;
    harness.stop().await;
}

#[tokio::test]
async fn rate_limited_retry_after_is_capped() {
    let (harness, gateway) = harness_failing_once(ChatError::RateLimited {
        retry_after: Some(SignedDuration::from_hours(1)),
    })
    .await;

    advance(&harness, SignedDuration::from_secs(59)).await;
    assert_eq!(post_attempts(&gateway), 1);
    advance(&harness, SignedDuration::from_secs(1)).await;
    wait_for_attempts(&gateway, 2).await;
    harness.stop().await;
}

#[tokio::test]
async fn rate_limited_fractional_retry_after_is_rounded_up() {
    let (harness, gateway) = harness_failing_once(ChatError::RateLimited {
        retry_after: Some(SignedDuration::from_millis(1500)),
    })
    .await;

    advance(&harness, SignedDuration::from_secs(1)).await;
    assert_eq!(post_attempts(&gateway), 1, "1.5 s is not over at +1 s");
    advance(&harness, SignedDuration::from_secs(1)).await;
    wait_for_attempts(&gateway, 2).await;
    harness.stop().await;
}

#[tokio::test]
async fn rate_limited_without_retry_after_uses_the_backoff() {
    let (harness, gateway) =
        harness_failing_once(ChatError::RateLimited { retry_after: None }).await;

    advance(&harness, SignedDuration::from_secs(1)).await;
    wait_for_attempts(&gateway, 2).await;
    harness.stop().await;
}

#[tokio::test]
async fn outbound_message_id_is_stable_across_retries() {
    let mut harness = Harness::new(
        "[notify.digest]\nenabled = true\ntime = \"09:00\"",
        at("2026-10-31T08:59:00Z"),
    )
    .await;
    harness
        .notifier
        .fail_next(ChatError::Transport("down".to_owned()));
    harness
        .notifier
        .fail_next(ChatError::Transport("down".to_owned()));
    harness.start_schedulers();
    harness.clock.set(at("2026-10-31T09:00:00Z"));
    guard(async {
        while harness.notifier.attempts().len() < 3 {
            advance(&harness, SignedDuration::from_secs(5)).await;
        }
    })
    .await;
    let attempts = harness.notifier.attempts();
    assert_eq!(attempts.len(), 3);
    assert_eq!(harness.notifier.sent().len(), 1);
    assert!(attempts.iter().all(|m| m.id == attempts[0].id));
    harness.stop().await;
}

#[tokio::test]
async fn each_digest_gets_a_new_message_id() {
    let mut harness = Harness::new(
        "[notify.digest]\nenabled = true\ntime = \"09:00\"",
        at("2026-10-31T08:59:00Z"),
    )
    .await;
    harness.start_schedulers();
    harness.clock.set(at("2026-10-31T09:00:00Z"));
    guard(async {
        while harness.notifier.sent().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await;
    harness.clock.set(at("2026-11-01T09:00:00Z"));
    guard(async {
        while harness.notifier.sent().len() < 2 {
            tokio::task::yield_now().await;
        }
    })
    .await;
    let sent = harness.notifier.sent();
    assert_ne!(sent[0].id, sent[1].id);
    harness.stop().await;
}
