//! A host's first ten minutes: its findings go out as one summary, a critical one at once.

use axum::http::StatusCode;
use domovoi_core::ports::{HostRepo, NotifyStateRepo};
use domovoi_core::{AgentId, AgentIdentity};
use std::sync::Arc;

use domovoi_testkit::ScriptedLlm;
use jiff::SignedDuration;

use super::harness::{Harness, REPORT, guard, until};
use super::{at, firing, post_count, wait_for_incidents};

fn critical(host: &str, check: &str) -> String {
    format!(
        r#"{{"host":"{host}","check":"{check}","severity":"critical","summary":"{check} failed"}}"#
    )
}

#[tokio::test]
async fn findings_in_a_new_hosts_first_minutes_become_one_summary_and_critical_goes_at_once() {
    let mut harness = Harness::new(
        "[notify.digest]
enabled = false",
        at("2026-10-31T12:00:00Z"),
    )
    .await;
    // The host's agent enrolled just now.
    let store = harness.runtime.as_ref().unwrap().store.clone();
    let host = domovoi_testkit::build::host("web-1").unwrap();
    store.upsert_host(&host).await.unwrap();
    store
        .put_agent(&AgentIdentity {
            agent: AgentId::new(),
            host: host.id,
            public_key: [3; 32],
            version: "0.1.0".to_owned(),
            enrolled_at: at("2026-10-31T12:00:00Z"),
            revoked_at: None,
        })
        .await
        .unwrap();
    harness.start_dispatcher();
    harness.start_schedulers();

    for check in ["disk.full", "swap.used", "service.down"] {
        assert_eq!(
            harness.webhook(&firing("web-1", check)).await,
            StatusCode::ACCEPTED
        );
    }
    wait_for_incidents(&harness, 3).await;
    // Every finding is held before the clock moves on; otherwise a finding the dispatcher has not
    // held yet misses the summary.
    guard(async {
        while NotifyStateRepo::list_held(&*store).await.unwrap().len() < 3 {
            tokio::task::yield_now().await;
        }
    })
    .await;
    assert_eq!(
        harness.webhook(&critical("web-1", "disk.dead")).await,
        StatusCode::ACCEPTED
    );
    guard(until(|| post_count(&harness.gateway) == 1)).await;
    assert!(
        harness.notifier.sent().is_empty(),
        "no summary before the window ends"
    );

    // Ten minutes after enrolment the three warnings go out together.
    harness.clock.set(at("2026-10-31T12:10:30Z"));
    harness.runtime.as_ref().unwrap().schedulers.minute().await;
    guard(until(|| !harness.notifier.sent().is_empty())).await;
    let sent = harness.notifier.sent();
    assert_eq!(sent.len(), 1, "one summary for the host: {sent:?}");
    assert_eq!(sent[0].title, "web-1 joined: 3 findings to review");
    assert!(
        sent[0].markdown.contains("/hosts/web-1/review"),
        "the card links to the review page: {}",
        sent[0].markdown
    );
    assert_eq!(
        post_count(&harness.gateway),
        1,
        "only the critical finding has a card"
    );
    harness.stop().await;
}

/// The live path: triage is on and reports on every finding while the window is open, and
/// the host enrolled a minute before the findings arrived. Triage must not post a card.
#[tokio::test]
async fn triage_reports_on_a_new_hosts_findings_do_not_post_cards_before_the_summary() {
    let llm = Arc::new(ScriptedLlm::new());
    for _ in 0..3 {
        llm.push_text(REPORT);
    }
    let mut harness = Harness::with_adapters(
        "[triage]
enabled = true
concurrency = 1
[notify.digest]
enabled = false",
        at("2026-10-31T12:00:00Z"),
        llm,
        Vec::new(),
        4096,
    )
    .await;
    let store = harness.runtime.as_ref().unwrap().store.clone();
    let host = domovoi_testkit::build::host("web-1").unwrap();
    store.upsert_host(&host).await.unwrap();
    store
        .put_agent(&AgentIdentity {
            agent: AgentId::new(),
            host: host.id,
            public_key: [3; 32],
            version: "0.1.0".to_owned(),
            enrolled_at: at("2026-10-31T12:00:00Z"),
            revoked_at: None,
        })
        .await
        .unwrap();
    harness.start_dispatcher();
    harness.start_schedulers();
    harness.clock.set(at("2026-10-31T12:01:00Z"));
    for check in ["disk.full", "swap.used", "service.down"] {
        assert_eq!(
            harness.webhook(&firing("web-1", check)).await,
            StatusCode::ACCEPTED
        );
    }
    wait_for_incidents(&harness, 3).await;
    // Every finding is held before the clock moves on; otherwise a finding the dispatcher has not
    // held yet misses the summary and is announced on its own later.
    guard(async {
        while NotifyStateRepo::list_held(&*store).await.unwrap().len() < 3 {
            tokio::task::yield_now().await;
        }
    })
    .await;
    // Triage runs on the fake clock: give every investigation time to finish.
    for _ in 0..120 {
        harness.clock.advance(SignedDuration::from_secs(1));
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
    }
    assert_eq!(
        post_count(&harness.gateway),
        0,
        "a card was posted inside the window: {:?}",
        harness.gateway.calls()
    );
    assert!(harness.notifier.sent().is_empty());

    harness.clock.set(at("2026-10-31T12:10:30Z"));
    harness.runtime.as_ref().unwrap().schedulers.minute().await;
    guard(until(|| !harness.notifier.sent().is_empty())).await;
    let sent = harness.notifier.sent();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].title, "web-1 joined: 3 findings to review");
    assert_eq!(
        post_count(&harness.gateway),
        0,
        "the summary replaces the cards"
    );
    harness.stop().await;
}

/// A finding that is first seen in the window but confirmed by the check's second run after
/// it (the check runs every five minutes) still belongs to the summary.
#[tokio::test]
async fn findings_confirmed_after_the_window_but_first_seen_in_it_still_become_one_summary() {
    let mut harness = Harness::new(
        "#confirm_runs=2
[notify.digest]
enabled = false",
        at("2026-10-31T12:00:00Z"),
    )
    .await;
    let store = harness.runtime.as_ref().unwrap().store.clone();
    let host = domovoi_testkit::build::host("web-1").unwrap();
    store.upsert_host(&host).await.unwrap();
    store
        .put_agent(&AgentIdentity {
            agent: AgentId::new(),
            host: host.id,
            public_key: [3; 32],
            version: "0.1.0".to_owned(),
            enrolled_at: at("2026-10-31T12:00:00Z"),
            revoked_at: None,
        })
        .await
        .unwrap();
    harness.start_dispatcher();
    harness.start_schedulers();
    let checks = ["disk.full", "swap.used", "service.down"];
    // First run, a minute after enrolment: pending, nothing is announced.
    harness.clock.set(at("2026-10-31T12:01:00Z"));
    for check in checks {
        assert_eq!(
            harness.webhook(&firing("web-1", check)).await,
            StatusCode::ACCEPTED
        );
    }
    // Second run, after the window: the incidents open now.
    harness.clock.set(at("2026-10-31T12:10:40Z"));
    for check in checks {
        assert_eq!(
            harness.webhook(&firing("web-1", check)).await,
            StatusCode::ACCEPTED
        );
    }
    wait_for_incidents(&harness, 3).await;
    // Every finding is held before the clock moves on.
    guard(async {
        while NotifyStateRepo::list_held(&*store).await.unwrap().len() < 3 {
            tokio::task::yield_now().await;
        }
    })
    .await;
    assert_eq!(
        post_count(&harness.gateway),
        0,
        "a card for a host's first findings: {:?}",
        harness.gateway.calls()
    );
    harness.clock.set(at("2026-10-31T12:12:00Z"));
    harness.runtime.as_ref().unwrap().schedulers.minute().await;
    guard(until(|| !harness.notifier.sent().is_empty())).await;
    let sent = harness.notifier.sent();
    assert_eq!(sent.len(), 1, "one summary: {sent:?}");
    assert_eq!(sent[0].title, "web-1 joined: 3 findings to review");
    assert_eq!(post_count(&harness.gateway), 0);
    harness.stop().await;
}
