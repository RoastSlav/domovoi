//! JSON webhook notifiers receive what Discord notifiers receive, each tracked on its own.

use std::sync::Arc;

use axum::http::StatusCode;
use domovoi_chat::webhook::{JsonWebhookNotifier, WebhookAuth, WebhookSettings};
use domovoi_core::AdvisoryKind;
use domovoi_core::ports::{AdvisoryRepo, HostRepo, Notifier, NotifyStateRepo};
use domovoi_testkit::FakeClock;
use jiff::SignedDuration;
use secrecy::SecretString;
use serde_json::Value;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::harness::{Harness, guard};
use super::{at, firing};

const DIGEST: &str = "[notify.digest]\nenabled = true\ntime = \"09:00\"";

async fn receiver(status: u16) -> MockServer {
    let server = MockServer::start().await;
    mount(&server, status).await;
    server
}

async fn mount(server: &MockServer, status: u16) {
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(status))
        .mount(server)
        .await;
}

fn notifier(name: &str, server: &MockServer, clock: &Arc<FakeClock>) -> Arc<dyn Notifier> {
    let settings = WebhookSettings {
        url: SecretString::from(format!("{}/hook", server.uri())),
        auth: WebhookAuth::None,
        timeout: std::time::Duration::from_secs(5),
        min_severity: None,
        allow_http: false,
        hub_name: "testhub".to_owned(),
        public_url: None,
    };
    Arc::new(JsonWebhookNotifier::new(format!("webhook:{name}"), settings, clock.clone()).unwrap())
}

async fn bodies(server: &MockServer) -> Vec<Value> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect()
}

/// Lets the hub run until `server` has `count` requests.
async fn wait_for(server: &MockServer, count: usize) -> Vec<Value> {
    guard(async {
        loop {
            let received = bodies(server).await;
            if received.len() >= count {
                return received;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
}

/// Lets the hub run until `server` has a request whose `kind` is `kind`, and returns that
/// body. Other kinds may arrive alongside it in any order, so a test that cares about one
/// kind waits for it by kind rather than by position.
async fn wait_for_kind(server: &MockServer, kind: &str) -> Value {
    guard(async {
        loop {
            for body in bodies(server).await {
                if body["kind"] == *kind {
                    return body;
                }
            }
            tokio::task::yield_now().await;
        }
    })
    .await
}

async fn tick(harness: &Harness, seconds: i64) {
    harness.clock.advance(SignedDuration::from_secs(seconds));
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

async fn open_failures(harness: &Harness) -> Vec<String> {
    harness
        .advisories()
        .await
        .into_iter()
        .filter(|advisory| advisory.kind == AdvisoryKind::DeliveryFailed)
        .map(|advisory| advisory.title)
        .collect()
}

#[tokio::test]
async fn digest_reaches_every_notifier() {
    let (a, b) = (receiver(204).await, receiver(200).await);
    let harness = Harness::new(DIGEST, at("2026-10-31T08:59:00Z")).await;
    let clock = harness.clock.clone();
    let mut harness = harness
        .with_extra_notifiers(vec![notifier("a", &a, &clock), notifier("b", &b, &clock)])
        .await;
    harness.start_schedulers();
    harness.clock.set(at("2026-10-31T09:00:00Z"));

    let (from_a, from_b) = (
        wait_for_kind(&a, "digest").await,
        wait_for_kind(&b, "digest").await,
    );
    assert_eq!(from_a["hub"], "testhub");
    assert_eq!(from_a["id"], from_b["id"], "one message, one id");
    guard(async {
        while harness.notifier.sent().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await;
    harness.stop().await;
}

#[tokio::test]
async fn quiet_summary_and_join_summary_reach_json_notifier() {
    let hook = receiver(200).await;
    let harness = Harness::new(
        "[notify]\nquiet_hours = { start = \"22:00\", end = \"07:00\" }\n[notify.digest]\nenabled = false",
        at("2026-10-31T22:30:00Z"),
    )
    .await;
    let clock = harness.clock.clone();
    let mut harness = harness
        .with_extra_notifiers(vec![notifier("hook", &hook, &clock)])
        .await;
    harness.start_dispatcher();
    harness.start_schedulers();
    assert_eq!(
        harness.webhook(&firing("web-1", "disk.full")).await,
        StatusCode::ACCEPTED
    );
    let store = harness.runtime.as_ref().unwrap().store.clone();
    guard(async {
        while NotifyStateRepo::list_held(&*store)
            .await
            .unwrap()
            .is_empty()
        {
            tokio::task::yield_now().await;
        }
    })
    .await;
    harness.clock.set(at("2026-11-01T07:00:00Z"));
    harness.runtime.as_ref().unwrap().schedulers.minute().await;
    let quiet = wait_for_kind(&hook, "quiet_summary").await;
    assert_eq!(quiet["title"], "While you were away");
    harness.stop().await;

    let joins = receiver(200).await;
    let harness = Harness::new(
        "[notify.digest]\nenabled = false",
        at("2026-10-31T12:00:00Z"),
    )
    .await;
    let clock = harness.clock.clone();
    let mut harness = harness
        .with_extra_notifiers(vec![notifier("joins", &joins, &clock)])
        .await;
    let store = harness.runtime.as_ref().unwrap().store.clone();
    let host = domovoi_testkit::build::host("web-1").unwrap();
    store.upsert_host(&host).await.unwrap();
    store
        .put_agent(&domovoi_core::AgentIdentity {
            agent: domovoi_core::AgentId::new(),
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
    for check in ["disk.full", "swap.used"] {
        assert_eq!(
            harness.webhook(&firing("web-1", check)).await,
            StatusCode::ACCEPTED
        );
    }
    guard(async {
        while NotifyStateRepo::list_held(&*store).await.unwrap().len() < 2 {
            tokio::task::yield_now().await;
        }
    })
    .await;
    harness.clock.set(at("2026-10-31T12:10:30Z"));
    harness.runtime.as_ref().unwrap().schedulers.minute().await;
    let joined = wait_for_kind(&joins, "join_summary").await;
    assert_eq!(joined["title"], "web-1 joined: 2 findings to review");
    harness.stop().await;
}

#[tokio::test]
async fn failure_advisory_raised_and_cleared_per_notifier() {
    let (broken, healthy) = (receiver(500).await, receiver(200).await);
    let harness = Harness::new(DIGEST, at("2026-10-31T08:59:00Z")).await;
    let clock = harness.clock.clone();
    let mut harness = harness
        .with_extra_notifiers(vec![
            notifier("broken", &broken, &clock),
            notifier("healthy", &healthy, &clock),
        ])
        .await;
    harness.start_schedulers();
    harness.clock.set(at("2026-10-31T09:00:00Z"));

    guard(async {
        while open_failures(&harness).await.is_empty() {
            tick(&harness, 1).await;
        }
    })
    .await;
    assert_eq!(
        open_failures(&harness).await,
        ["Delivery to webhook:broken is failing"],
        "only the failing notifier is named"
    );
    assert_eq!(wait_for(&healthy, 1).await.len(), 1);

    broken.reset().await;
    mount(&broken, 204).await;
    harness.clock.set(at("2026-11-01T09:00:00Z"));
    guard(async {
        while !open_failures(&harness).await.is_empty() {
            tick(&harness, 1).await;
        }
    })
    .await;
    let resolved = AdvisoryRepo::list_open(&*harness.runtime.as_ref().unwrap().store)
        .await
        .unwrap();
    assert!(
        resolved
            .iter()
            .all(|advisory| advisory.kind != AdvisoryKind::DeliveryFailed)
    );
    harness.stop().await;
}
