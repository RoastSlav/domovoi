//! A host's first ten minutes: its findings go out as one summary, a critical one at once.

use axum::http::StatusCode;
use domovoi_core::ports::HostRepo;
use domovoi_core::{AgentId, AgentIdentity};

use super::harness::{Harness, guard, until};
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
    assert_eq!(sent[0].title, "web-1 joined: 3 findings");
    assert_eq!(
        post_count(&harness.gateway),
        1,
        "only the critical finding has a card"
    );
    harness.stop().await;
}
