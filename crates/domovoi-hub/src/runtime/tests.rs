mod bursts;
mod delivery_retry;
mod delivery_state;
mod gateway_login;
mod harness;
mod incident_events;
mod joining;
mod json_notifiers;
mod logging;
mod orchestration;
mod packages;
mod public_url;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::http::StatusCode;
use domovoi_config::hub::{LlmKind, LlmProvider};
use domovoi_core::ports::{ChatError, Clock, MessageRef, NotifyStateRepo};
use domovoi_core::{AdvisoryKind, ChatRefs, Incident, NotifyState};
use domovoi_testkit::{GatewayCall, RecordingGateway, ScriptedLlm};
use jiff::{SignedDuration, Timestamp};
use metrics::{
    Counter, CounterFn, Gauge, Histogram, Key, KeyName, Metadata, Recorder, SharedString, Unit,
};
use tokio_util::sync::CancellationToken;
use url::Url;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

use self::harness::{BlockingLlm, Harness, REPORT, guard, until};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn firing(host: &str, check: &str) -> String {
    format!(
        r#"{{"host":"{host}","check":"{check}","severity":"warning","summary":"{check} failed"}}"#
    )
}

fn resolving(host: &str, check: &str) -> String {
    format!(
        r#"{{"host":"{host}","check":"{check}","status":"resolved","summary":"{check} recovered"}}"#
    )
}

fn post_count(gateway: &RecordingGateway) -> usize {
    gateway
        .calls()
        .iter()
        .filter(|call| matches!(call, GatewayCall::PostCard(_)))
        .count()
}

async fn wait_for_incidents(harness: &Harness, count: usize) -> Vec<Incident> {
    guard(async {
        loop {
            let incidents = harness.incidents().await;
            if incidents.len() >= count {
                return incidents;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
}

#[tokio::test]
async fn end_to_end_signal_to_card_to_triage_update() {
    let llm = Arc::new(ScriptedLlm::new());
    llm.push_text(REPORT);
    let mut harness = Harness::with_adapters(
        "[triage]\nenabled = true\nconcurrency = 1",
        at("2026-10-31T12:00:00Z"),
        llm,
        Vec::new(),
        4096,
    )
    .await;
    harness.start_dispatcher();

    assert_eq!(
        harness.webhook(&firing("web-1", "backup.nightly")).await,
        StatusCode::ACCEPTED
    );
    guard(async {
        let mut advanced = 0;
        loop {
            let updated = harness.gateway.calls().iter().any(|call| {
                matches!(call, GatewayCall::UpdateCard(_, card) if card.headline == "Backup needs attention")
            });
            if updated {
                break;
            }
            // The investigation's effects run against the fake clock. It moves at most nine
            // minutes: a slow machine would otherwise push it past the run's ten-minute
            // deadline while the run waits on the store, and the run would fail.
            if advanced < 540 {
                harness.clock.advance(SignedDuration::from_secs(1));
                advanced += 1;
            }
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
        }
    })
    .await;
    let incidents = harness.incidents().await;
    assert_eq!(incidents.len(), 1);
    assert_eq!(harness.signals(incidents[0].id()).await, 1);
    assert_eq!(post_count(&harness.gateway), 1);
    harness.stop().await;
}

#[tokio::test]
async fn delivery_retries_then_records_failure_without_blocking_others() {
    let bad = Arc::new(RecordingGateway::new("bad"));
    let good = Arc::new(RecordingGateway::new("good"));
    for _ in 0..12 {
        bad.fail_next(ChatError::Transport("offline".to_owned()));
    }
    let mut harness = Harness::with_adapters(
        "",
        at("2026-10-31T12:00:00Z"),
        Arc::new(ScriptedLlm::new()),
        vec![bad.clone(), good.clone()],
        4096,
    )
    .await;
    harness.start_dispatcher();
    assert_eq!(
        harness.webhook(&firing("web-1", "disk.full")).await,
        StatusCode::ACCEPTED
    );
    until(|| post_count(&good) == 1).await;
    assert_eq!(
        harness.webhook(&firing("web-2", "backup.failed")).await,
        StatusCode::ACCEPTED
    );
    until(|| post_count(&good) == 2).await;
    assert_eq!(harness.clock.now(), at("2026-10-31T12:00:00Z"));

    for _ in 0..31 {
        harness.clock.advance(SignedDuration::from_secs(1));
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
    }
    let advisories = guard(async {
        loop {
            let advisories = harness.advisories().await;
            if advisories
                .iter()
                .any(|advisory| advisory.kind == AdvisoryKind::DeliveryFailed)
            {
                return advisories;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    let failures: Vec<_> = advisories
        .iter()
        .filter(|advisory| advisory.kind == AdvisoryKind::DeliveryFailed)
        .collect();
    assert_eq!(failures.len(), 1);
    assert!(failures[0].detail.contains("deliveries exhausted"));
    assert_eq!(post_count(&good), 2);
    harness.stop().await;
}

#[tokio::test]
async fn message_references_survive_restart() {
    let mut harness = Harness::new("", at("2026-10-31T12:00:00Z")).await;
    harness.start_dispatcher();
    assert_eq!(
        harness.webhook(&firing("web-1", "disk.full")).await,
        StatusCode::ACCEPTED
    );
    until(|| post_count(&harness.gateway) == 1).await;
    let incident = harness.incidents().await[0].id();

    let mut harness = harness.restart().await;
    harness.start_dispatcher();
    assert_eq!(
        harness.webhook(&resolving("web-1", "disk.full")).await,
        StatusCode::ACCEPTED
    );
    guard(async {
        loop {
            let updated = harness.gateway.calls().iter().any(|call| {
                matches!(call, GatewayCall::UpdateCard(message, card) if message.id == "msg-1" && card.incident == incident && card.resolved)
            });
            if updated {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    assert_eq!(post_count(&harness.gateway), 1);
    harness.stop().await;
}

#[tokio::test]
async fn digest_sent_once_per_day_at_local_time() {
    let mut harness = Harness::new(
        "[notify.digest]\nenabled = true\ntime = \"09:00\"",
        at("2026-10-31T08:59:00Z"),
    )
    .await;
    harness.start_schedulers();
    for _ in 0..5 {
        tokio::task::yield_now().await;
    }
    assert!(harness.notifier.sent().is_empty());
    harness.clock.set(at("2026-10-31T09:00:00Z"));
    until(|| harness.notifier.sent().len() == 1).await;

    let mut harness = harness.restart().await;
    harness.start_schedulers();
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    assert_eq!(harness.notifier.sent().len(), 1);
    harness.clock.set(at("2026-11-01T09:00:00Z"));
    until(|| harness.notifier.sent().len() == 2).await;
    harness.stop().await;
}

#[tokio::test]
async fn quiet_hours_release_happens_at_end_time() {
    let mut harness = Harness::new(
        "[notify]\nquiet_hours = { start = \"22:00\", end = \"07:00\" }\n[notify.digest]\nenabled = false",
        at("2026-10-31T22:30:00Z"),
    )
    .await;
    harness.start_dispatcher();
    assert_eq!(
        harness.webhook(&firing("web-1", "disk.full")).await,
        StatusCode::ACCEPTED
    );
    guard(async {
        loop {
            let held = NotifyStateRepo::list_held(&*harness.runtime.as_ref().unwrap().store)
                .await
                .unwrap();
            if !held.is_empty() {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    assert!(harness.notifier.sent().is_empty());
    assert_eq!(post_count(&harness.gateway), 0);

    harness.clock.set(at("2026-11-01T06:59:00Z"));
    harness.runtime.as_ref().unwrap().schedulers.minute().await;
    assert!(harness.notifier.sent().is_empty());
    harness.clock.set(at("2026-11-01T07:00:00Z"));
    harness.runtime.as_ref().unwrap().schedulers.minute().await;
    until(|| harness.notifier.sent().len() == 1).await;
    assert!(harness.notifier.sent()[0].markdown.contains("disk.full"));
    harness.stop().await;
}

#[tokio::test]
async fn heartbeat_failure_raises_advisory_and_success_clears_it() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    let extra = "[heartbeat]\nurl = { env = \"HEARTBEAT_URL\" }\ninterval = \"1m\"\n[notify.digest]\nenabled = false";
    let mut harness =
        Harness::with_heartbeat(extra, at("2026-10-31T12:00:00Z"), &server.uri()).await;
    harness.start_schedulers();
    guard(async {
        loop {
            if !server.received_requests().await.unwrap().is_empty() {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;

    server.reset().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500).set_delay(Duration::from_secs(60)))
        .mount(&server)
        .await;
    harness.clock.advance(SignedDuration::from_secs(670));
    // The ping now hangs, so only the fake clock can time it out. Keep moving the clock:
    // if the scheduler set its ping deadline after the advance above, a single advance
    // would never reach it.
    guard(async {
        loop {
            if harness
                .advisories()
                .await
                .iter()
                .any(|advisory| advisory.kind == AdvisoryKind::HeartbeatMissing)
            {
                break;
            }
            harness.clock.advance(SignedDuration::from_secs(5));
            tokio::task::yield_now().await;
        }
    })
    .await;

    server.reset().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    harness.clock.advance(SignedDuration::from_mins(1));
    // As above: keep the clock moving until the next ping has gone out and succeeded.
    guard(async {
        loop {
            if !harness
                .advisories()
                .await
                .iter()
                .any(|advisory| advisory.kind == AdvisoryKind::HeartbeatMissing)
            {
                break;
            }
            harness.clock.advance(SignedDuration::from_secs(5));
            tokio::task::yield_now().await;
        }
    })
    .await;
    harness.stop().await;
}

#[derive(Default)]
struct LagRecorder {
    missed: Arc<AtomicU64>,
}

struct LagCounter(Arc<AtomicU64>);

impl CounterFn for LagCounter {
    fn increment(&self, value: u64) {
        self.0.fetch_add(value, Ordering::SeqCst);
    }

    fn absolute(&self, value: u64) {
        self.0.store(value, Ordering::SeqCst);
    }
}

impl Recorder for LagRecorder {
    fn describe_counter(&self, _: KeyName, _: Option<Unit>, _: SharedString) {}
    fn describe_gauge(&self, _: KeyName, _: Option<Unit>, _: SharedString) {}
    fn describe_histogram(&self, _: KeyName, _: Option<Unit>, _: SharedString) {}

    fn register_counter(&self, key: &Key, _: &Metadata<'_>) -> Counter {
        if key.name() == "domovoi_event_bus_lagged_total" {
            Counter::from_arc(Arc::new(LagCounter(self.missed.clone())))
        } else {
            Counter::noop()
        }
    }

    fn register_gauge(&self, _: &Key, _: &Metadata<'_>) -> Gauge {
        Gauge::noop()
    }

    fn register_histogram(&self, _: &Key, _: &Metadata<'_>) -> Histogram {
        Histogram::noop()
    }
}

/// Counts `domovoi_webhook_rejections_total` with `status = 401`.
#[derive(Default)]
struct RejectRecorder {
    unauthorized: Arc<AtomicU64>,
}

impl Recorder for RejectRecorder {
    fn describe_counter(&self, _: KeyName, _: Option<Unit>, _: SharedString) {}
    fn describe_gauge(&self, _: KeyName, _: Option<Unit>, _: SharedString) {}
    fn describe_histogram(&self, _: KeyName, _: Option<Unit>, _: SharedString) {}

    fn register_counter(&self, key: &Key, _: &Metadata<'_>) -> Counter {
        let unauthorized = key.name() == "domovoi_webhook_rejections_total"
            && key
                .labels()
                .any(|l| l.key() == "status" && l.value() == "401");
        if unauthorized {
            Counter::from_arc(Arc::new(LagCounter(self.unauthorized.clone())))
        } else {
            Counter::noop()
        }
    }

    fn register_gauge(&self, _: &Key, _: &Metadata<'_>) -> Gauge {
        Gauge::noop()
    }

    fn register_histogram(&self, _: &Key, _: &Metadata<'_>) -> Histogram {
        Histogram::noop()
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_webhook_with_a_bad_signature_is_counted_by_status() {
    let harness = Harness::new("", at("2026-10-31T12:00:00Z")).await;
    let recorder = RejectRecorder::default();
    let _metrics = metrics::set_default_local_recorder(&recorder);

    let status = harness
        .webhook_signed(&firing("web-1", "disk.full"), "sha256=00")
        .await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(recorder.unauthorized.load(Ordering::SeqCst), 1);
    harness.stop().await;
}

#[tokio::test(flavor = "current_thread")]
async fn bus_lag_triggers_reload_not_crash() {
    let mut harness = Harness::with_adapters(
        "",
        at("2026-10-31T12:00:00Z"),
        Arc::new(ScriptedLlm::new()),
        Vec::new(),
        1,
    )
    .await;
    assert_eq!(
        harness.webhook(&firing("web-1", "disk.full")).await,
        StatusCode::ACCEPTED
    );
    assert_eq!(
        harness.webhook(&firing("web-2", "backup.failed")).await,
        StatusCode::ACCEPTED
    );
    let incidents = wait_for_incidents(&harness, 2).await;
    // An incident that opened and resolved before delivery caught up: history, not news.
    assert_eq!(
        harness.webhook(&firing("old-1", "disk.full")).await,
        StatusCode::ACCEPTED
    );
    assert_eq!(
        harness.webhook(&resolving("old-1", "disk.full")).await,
        StatusCode::ACCEPTED
    );
    guard(async {
        loop {
            if harness
                .incidents()
                .await
                .iter()
                .any(|i| i.resolved_at().is_some())
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    harness
        .put_notify_state(
            incidents[0].id(),
            &NotifyState {
                messages: BTreeMap::from([(
                    "discord".to_owned(),
                    ChatRefs {
                        message: MessageRef {
                            platform: "discord".to_owned(),
                            id: "existing".to_owned(),
                        },
                        thread: None,
                    },
                )]),
                ..NotifyState::default()
            },
        )
        .await;

    let recorder = LagRecorder::default();
    let _metrics = metrics::set_default_local_recorder(&recorder);
    harness.start_dispatcher();
    until(|| {
        recorder.missed.load(Ordering::SeqCst) > 0
            && harness
                .gateway
                .calls()
                .iter()
                .any(|call| matches!(call, GatewayCall::UpdateCard(message, _) if message.id == "existing"))
    })
    .await;
    assert_eq!(
        harness.webhook(&firing("web-3", "network.down")).await,
        StatusCode::ACCEPTED
    );
    until(|| post_count(&harness.gateway) >= 1).await;
    assert_eq!(wait_for_incidents(&harness, 4).await.len(), 4);
    assert!(
        !harness.gateway.calls().iter().any(|call| matches!(
            call,
            GatewayCall::PostCard(card) | GatewayCall::UpdateCard(_, card)
                if card.host.as_str() == "old-1"
        )),
        "recovery never posts or updates resolved incidents"
    );
    harness.stop().await;
}

#[tokio::test]
async fn quiet_hours_release_without_a_notifier_posts_held_cards() {
    let mut harness = Harness::without_notifier(
        "[notify]
quiet_hours = { start = \"22:00\", end = \"07:00\" }
[notify.digest]
enabled = false",
        at("2026-10-31T22:30:00Z"),
    )
    .await;
    harness.start_dispatcher();
    harness.start_schedulers();
    assert_eq!(
        harness.webhook(&firing("web-1", "disk.full")).await,
        StatusCode::ACCEPTED
    );
    guard(async {
        loop {
            let held = NotifyStateRepo::list_held(&*harness.runtime.as_ref().unwrap().store)
                .await
                .unwrap();
            if !held.is_empty() {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    assert_eq!(post_count(&harness.gateway), 0, "held during quiet hours");

    harness.clock.set(at("2026-11-01T07:00:00Z"));
    until(|| post_count(&harness.gateway) == 1).await;
    assert!(harness.gateway.calls().iter().any(|call| matches!(
        call,
        GatewayCall::PostCard(card) if card.host.as_str() == "web-1"
    )));
    harness.stop().await;
}

#[tokio::test]
async fn quiet_hours_release_through_the_bot_still_posts_held_cards() {
    let mut harness = Harness::with_bot_notifier(
        "[notify]
quiet_hours = { start = \"22:00\", end = \"07:00\" }
[notify.digest]
enabled = false",
        at("2026-10-31T22:30:00Z"),
    )
    .await;
    harness.start_dispatcher();
    harness.start_schedulers();
    assert_eq!(
        harness.webhook(&firing("web-1", "disk.full")).await,
        StatusCode::ACCEPTED
    );
    guard(async {
        loop {
            let held = NotifyStateRepo::list_held(&*harness.runtime.as_ref().unwrap().store)
                .await
                .unwrap();
            if !held.is_empty() {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;

    harness.clock.set(at("2026-11-01T07:00:00Z"));
    until(|| post_count(&harness.gateway) == 1).await;
    assert!(
        harness.notifier.sent().is_empty(),
        "a card, not a summary: the incident keeps its buttons and reminders"
    );
    harness.stop().await;
}

/// Starts a harness in quiet hours with two held alerts: `web-1` still open and `web-2`
/// resolved while held.
async fn harness_with_held_open_and_resolved() -> Harness {
    let mut harness = Harness::new(
        "[notify]
quiet_hours = { start = \"22:00\", end = \"07:00\" }
[notify.digest]
enabled = false",
        at("2026-10-31T22:30:00Z"),
    )
    .await;
    harness.start_dispatcher();
    harness.start_schedulers();
    for body in [
        firing("web-1", "disk.full"),
        firing("web-2", "backup.failed"),
        resolving("web-2", "backup.failed"),
    ] {
        assert_eq!(harness.webhook(&body).await, StatusCode::ACCEPTED);
    }
    guard(async {
        loop {
            let held = NotifyStateRepo::list_held(&*harness.runtime.as_ref().unwrap().store)
                .await
                .unwrap();
            let resolved = held
                .iter()
                .filter(|(_, state)| state.held.as_ref().is_some_and(|item| item.resolved))
                .count();
            if held.len() == 2 && resolved == 1 {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    harness
}

fn card_hosts(gateway: &RecordingGateway) -> Vec<String> {
    let mut hosts: Vec<String> = gateway
        .calls()
        .iter()
        .filter_map(|call| match call {
            GatewayCall::PostCard(card) => Some(card.host.as_str().to_owned()),
            _ => None,
        })
        .collect();
    hosts.sort();
    hosts
}

#[tokio::test]
async fn quiet_hours_release_posts_cards_for_open_incidents_alongside_the_summary() {
    let harness = harness_with_held_open_and_resolved().await;

    harness.clock.set(at("2026-11-01T07:00:00Z"));
    until(|| harness.notifier.sent().len() == 1).await;
    until(|| post_count(&harness.gateway) >= 1).await;

    let summary = &harness.notifier.sent()[0].markdown;
    assert!(summary.contains("2 alerts"), "{summary}");
    assert!(summary.contains("(resolved)"), "{summary}");
    // Stopping first lets a release still in flight finish, so a stray card would show.
    let gateway = harness.gateway.clone();
    harness.stop().await;
    assert_eq!(
        card_hosts(&gateway),
        ["web-1"],
        "the summary covers the resolved incident"
    );
}

#[tokio::test]
async fn open_incident_released_with_a_summary_gets_reminders() {
    let harness = harness_with_held_open_and_resolved().await;
    harness.clock.set(at("2026-11-01T07:00:00Z"));
    until(|| post_count(&harness.gateway) == 1).await;

    harness.clock.set(at("2026-11-02T07:00:00Z"));
    until(|| {
        harness.gateway.calls().iter().any(
            |call| matches!(call, GatewayCall::Reply(_, text) if text.starts_with("Still ongoing")),
        )
    })
    .await;
    harness.stop().await;
}

#[tokio::test]
async fn failed_quiet_hours_summary_falls_back_to_held_cards() {
    let harness = harness_with_held_open_and_resolved().await;
    // The first attempt and every retry.
    for _ in 0..6 {
        harness
            .notifier
            .fail_next(ChatError::Transport("offline".to_owned()));
    }

    harness.clock.set(at("2026-11-01T07:00:00Z"));
    guard(async {
        while post_count(&harness.gateway) < 2 {
            harness.clock.advance(SignedDuration::from_secs(1));
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
        }
    })
    .await;

    assert!(harness.notifier.sent().is_empty());
    assert_eq!(
        card_hosts(&harness.gateway),
        ["web-1", "web-2"],
        "nothing held is lost, resolved or not"
    );
    harness.stop().await;
}

#[tokio::test]
async fn summary_sent_after_a_retry_needs_no_fallback_cards() {
    let harness = harness_with_held_open_and_resolved().await;
    harness
        .notifier
        .fail_next(ChatError::Transport("offline".to_owned()));

    harness.clock.set(at("2026-11-01T07:00:00Z"));
    guard(async {
        while harness.notifier.sent().is_empty() {
            harness.clock.advance(SignedDuration::from_secs(1));
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
        }
    })
    .await;
    until(|| post_count(&harness.gateway) >= 1).await;

    let gateway = harness.gateway.clone();
    harness.stop().await;
    assert_eq!(card_hosts(&gateway), ["web-1"]);
}

#[tokio::test]
async fn daily_digest_goes_out_through_the_bot_notifier() {
    let mut harness = Harness::with_bot_notifier(
        "[notify.digest]\nenabled = true\ntime = \"08:00\"",
        at("2026-11-01T07:59:00Z"),
    )
    .await;
    harness.start_schedulers();
    harness.clock.set(at("2026-11-01T08:00:00Z"));
    until(|| harness.notifier.sent().len() == 1).await;
    assert!(harness.notifier.sent()[0].title.starts_with("Daily digest"));
    harness.stop().await;
}

#[tokio::test]
async fn shutdown_completes_within_15_seconds_with_inflight_triage() {
    let provider = Arc::new(BlockingLlm::new());
    let started = provider.started.clone();
    let release = provider.releaser();
    let mut harness = Harness::with_adapters(
        "[triage]\nenabled = true\nconcurrency = 1",
        at("2026-10-31T12:00:00Z"),
        provider.clone(),
        Vec::new(),
        4096,
    )
    .await;
    let shutdown = CancellationToken::new();
    let runtime = harness.runtime.take().unwrap();
    let workers = runtime.worker_shutdown.clone();
    let mut app = runtime.app.clone();
    let running = tokio::spawn(runtime.run(shutdown.clone()));
    let body = firing("web-1", "disk.full");
    let mut mac =
        <hmac::Hmac<sha2::Sha256> as hmac::KeyInit>::new_from_slice(harness::SECRET.as_bytes())
            .unwrap();
    hmac::Mac::update(&mut mac, body.as_bytes());
    let signature = format!(
        "sha256={}",
        hex::encode(hmac::Mac::finalize(mac).into_bytes())
    );
    let request = axum::http::Request::post("/hooks/alerts")
        .header("x-domovoi-signature", signature)
        .body(axum::body::Body::from(body))
        .unwrap();
    assert_eq!(
        tower::ServiceExt::oneshot(&mut app, request)
            .await
            .unwrap()
            .status(),
        StatusCode::ACCEPTED
    );
    // The investigation's effects run against the fake clock, so it moves while the model
    // call is awaited.
    let begun = started.notified();
    tokio::pin!(begun);
    guard(async {
        loop {
            tokio::select! {
                () = &mut begun => break,
                () = async {
                    harness.clock.advance(SignedDuration::from_secs(1));
                    for _ in 0..20 {
                        tokio::task::yield_now().await;
                    }
                } => {}
            }
        }
    })
    .await;
    let began_at = harness.clock.now();

    shutdown.cancel();
    guard(workers.cancelled_owned()).await;
    for _ in 0..5 {
        harness.clock.advance(SignedDuration::from_secs(1));
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
    }
    release.notify_one();
    let result = guard(running).await.unwrap();
    assert!(result.is_ok(), "shutdown failed: {result:?}");
    assert!(provider.completed());
    assert!(harness.clock.now() < began_at + SignedDuration::from_secs(15));
    harness.stop().await;
}

#[tokio::test]
async fn a_restart_cuts_off_a_stuck_investigation_without_an_unclean_stop() {
    let provider = Arc::new(BlockingLlm::new());
    let started = provider.started.clone();
    let release = provider.releaser();
    let mut harness = Harness::with_adapters(
        "[triage]\nenabled = true\nconcurrency = 1",
        at("2026-10-31T12:00:00Z"),
        provider.clone(),
        Vec::new(),
        4096,
    )
    .await;
    let shutdown = CancellationToken::new();
    let runtime = harness.runtime.take().unwrap();
    let workers = runtime.worker_shutdown.clone();
    let mut app = runtime.app.clone();
    let running = tokio::spawn(runtime.run(shutdown.clone()));
    let body = firing("web-1", "disk.full");
    let mut mac =
        <hmac::Hmac<sha2::Sha256> as hmac::KeyInit>::new_from_slice(harness::SECRET.as_bytes())
            .unwrap();
    hmac::Mac::update(&mut mac, body.as_bytes());
    let signature = format!(
        "sha256={}",
        hex::encode(hmac::Mac::finalize(mac).into_bytes())
    );
    let request = axum::http::Request::post("/hooks/alerts")
        .header("x-domovoi-signature", signature)
        .body(axum::body::Body::from(body))
        .unwrap();
    assert_eq!(
        tower::ServiceExt::oneshot(&mut app, request)
            .await
            .unwrap()
            .status(),
        StatusCode::ACCEPTED
    );
    // The investigation's effects run against the fake clock, so it moves while the model
    // call is awaited.
    let begun = started.notified();
    tokio::pin!(begun);
    guard(async {
        loop {
            tokio::select! {
                () = &mut begun => break,
                () = async {
                    harness.clock.advance(SignedDuration::from_secs(1));
                    for _ in 0..20 {
                        tokio::task::yield_now().await;
                    }
                } => {}
            }
        }
    })
    .await;
    let began_at = harness.clock.now();

    shutdown.cancel();
    guard(workers.cancelled_owned()).await;
    // The model never answers. Past the short grace the run is cut off, and that alone must
    // not make the stop unclean or leave the later phases without time.
    for _ in 0..9 {
        harness.clock.advance(SignedDuration::from_secs(1));
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
    }
    let result = guard(running).await.unwrap();
    assert!(result.is_ok(), "shutdown was unclean: {result:?}");
    assert!(!provider.completed(), "the call was cut off, not finished");
    assert!(harness.clock.now() < began_at + SignedDuration::from_secs(15));
    drop(release);
    harness.stop().await;
}

/// The hub builds one provider per fallback model, in config order, each answering
/// with its own model.
#[test]
fn chain_for_builds_one_provider_per_fallback_model() {
    let _ = domovoi_testkit::ring_provider().install_default();
    let config = LlmProvider {
        kind: LlmKind::OpenaiCompatible,
        model: Some("model-one".to_owned()),
        fallback_models: ["model-two".to_owned(), "model-three".to_owned()].to_vec(),
        base_url: Some(Url::parse("http://127.0.0.1:8001/v1").unwrap()),
        api_key: None,
        cli: None,
        price: None,
        timeout: None,
        call_deadline: None,
    };
    let clock: Arc<dyn Clock> =
        Arc::new(domovoi_testkit::FakeClock::new(at("2026-01-01T00:00:00Z")));
    let chain = super::settings::chain_for(&config, None, &clock, &Default::default()).unwrap();
    assert_eq!(
        chain.len(),
        3,
        "the slot's own provider plus one per fallback model"
    );
    let models: Vec<Option<&str>> = chain.iter().map(|provider| provider.model()).collect();
    assert_eq!(
        models,
        [Some("model-one"), Some("model-two"), Some("model-three")].to_vec(),
        "the chain keeps the slot's model and each fallback model in order",
    );
}

#[tokio::test]
async fn nightly_backup_failure_raises_and_success_clears_the_advisory() {
    use domovoi_core::ports::AdvisoryRepo;
    use domovoi_engine::PatternRedactor;
    use domovoi_engine::advisories::advisory_id;
    use domovoi_store::StoreOpenError;
    use domovoi_testkit::InMemoryStore;

    let store = Arc::new(InMemoryStore::new());
    let now = at("2026-10-31T04:00:00Z");
    let id = advisory_id(AdvisoryKind::BackupFailed, None, "nightly");
    let redactor = PatternRedactor::default();

    super::backup_job::record_backup_result(
        &*store,
        &redactor,
        now,
        Err(StoreOpenError::Io {
            path: "/srv/backups/domovoi-20261031T040000Z.db".into(),
            reason: "no space left on device".to_owned(),
        }),
    )
    .await;
    let open = store.list_open().await.unwrap();
    let advisory = open
        .iter()
        .find(|advisory| advisory.id == id)
        .expect("the failure is recorded");
    assert_eq!(advisory.kind, AdvisoryKind::BackupFailed);
    assert_eq!(advisory.title, "The nightly backup failed");
    assert!(
        advisory.detail.contains("no space left on device"),
        "{}",
        advisory.detail
    );
    assert!(
        advisory
            .detail
            .contains("The newest earlier backup is still in the backups folder."),
        "{}",
        advisory.detail
    );

    let later = at("2026-11-01T04:00:00Z");
    super::backup_job::record_backup_result(
        &*store,
        &redactor,
        later,
        Ok("/srv/backups/domovoi.db".into()),
    )
    .await;
    let open = store.list_open().await.unwrap();
    assert!(
        !open.iter().any(|advisory| advisory.id == id),
        "the next good backup clears it"
    );

    // Clearing again is harmless: there is nothing open to resolve.
    super::backup_job::record_backup_result(
        &*store,
        &redactor,
        later,
        Ok("/srv/backups/domovoi.db".into()),
    )
    .await;
}

#[tokio::test]
async fn a_backup_failure_advisory_never_shows_a_configured_secret() {
    use domovoi_core::ports::AdvisoryRepo;
    use domovoi_engine::PatternRedactor;
    use domovoi_engine::advisories::advisory_id;
    use domovoi_store::StoreOpenError;
    use domovoi_testkit::InMemoryStore;
    use secrecy::SecretString;

    // A secret that a file system or backend error could quote back at us.
    const SECRET: &str = "discord-bot-token-not-for-eyes";
    let store = Arc::new(InMemoryStore::new());
    let redactor = PatternRedactor::new([SecretString::from(SECRET.to_owned())]);
    let now = at("2026-10-31T04:00:00Z");
    let id = advisory_id(AdvisoryKind::BackupFailed, None, "nightly");

    super::backup_job::record_backup_result(
        &*store,
        &redactor,
        now,
        Err(StoreOpenError::Io {
            path: format!("/srv/backups/{SECRET}.db").into(),
            reason: format!("permission denied while writing {SECRET}"),
        }),
    )
    .await;

    let open = store.list_open().await.unwrap();
    let advisory = open
        .iter()
        .find(|advisory| advisory.id == id)
        .expect("the failure is recorded");
    assert!(
        !advisory.detail.contains(SECRET),
        "the secret is not stored: {}",
        advisory.detail
    );
    assert!(
        advisory.detail.contains("permission denied"),
        "the failure category survives: {}",
        advisory.detail
    );
    assert!(
        advisory
            .detail
            .contains("The newest earlier backup is still in the backups folder."),
        "the operator message survives: {}",
        advisory.detail
    );
}
