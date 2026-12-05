//! One-way incident events: what a notifier is sent, when, and how a restart resumes.

use std::sync::Arc;

use axum::http::StatusCode;
use domovoi_core::ports::{HostRepo, MessageKind, NotifierEventRepo, OutboundMessage};
use domovoi_core::{IncidentId, NotifyState, OutboundMessageId, Severity};
use domovoi_testkit::RecordingNotifier;
use jiff::SignedDuration;

use super::harness::{Harness, guard, until};
use super::{at, firing, post_count, resolving};

const NAME: &str = "webhook:events";
const QUIET: &str = "[notify]\nquiet_hours = { start = \"22:00\", end = \"07:00\" }\n[notify.digest]\nenabled = false";
const PLAIN: &str = "[notify.digest]\nenabled = false";

fn critical(host: &str, check: &str) -> String {
    format!(
        r#"{{"host":"{host}","check":"{check}","severity":"critical","summary":"{check} failed"}}"#
    )
}

/// A hub whose only notifier takes incident events. Its baseline is recorded first, as a
/// hub that has run before would have it.
async fn hub(extra: &str, start: &str, min: Option<Severity>) -> (Harness, Arc<RecordingNotifier>) {
    let events = Arc::new(RecordingNotifier::new(NAME).with_incident_events(min));
    let harness = Harness::without_notifier(extra, at(start))
        .await
        .with_extra_notifiers(vec![events.clone()])
        .await;
    let store = harness.runtime.as_ref().unwrap().store.clone();
    store.ensure_baseline(NAME, at(start)).await.unwrap();
    (harness, events)
}

fn incident_messages(notifier: &RecordingNotifier) -> Vec<OutboundMessage> {
    notifier
        .sent()
        .into_iter()
        .filter(|message| message.kind.is_incident_event())
        .collect()
}

fn kinds(notifier: &RecordingNotifier) -> Vec<MessageKind> {
    incident_messages(notifier)
        .iter()
        .map(|message| message.kind)
        .collect()
}

async fn minute(harness: &Harness) {
    harness.runtime.as_ref().unwrap().schedulers.minute().await;
}

async fn later(harness: &Harness, seconds: i64) {
    harness.clock.advance(SignedDuration::from_secs(seconds));
    minute(harness).await;
}

async fn ingest(harness: &Harness, body: &str) {
    assert_eq!(harness.webhook(body).await, StatusCode::ACCEPTED);
}

/// Waits until the marker of the harness's first incident says a send was recorded.
async fn announced(harness: &Harness) {
    let store = harness.runtime.as_ref().unwrap().store.clone();
    let incident = harness.incidents().await[0].id();
    guard(async {
        while !store.marker(NAME, incident).await.unwrap().announced {
            tokio::task::yield_now().await;
        }
    })
    .await;
}

async fn settle() {
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn notifier_receives_incident_opened_event() {
    let (mut harness, events) = hub(PLAIN, "2026-10-31T12:00:00Z", None).await;
    harness.start_dispatcher();
    ingest(&harness, &firing("web-1", "disk.full")).await;
    until(|| !incident_messages(&events).is_empty()).await;

    let sent = incident_messages(&events);
    assert_eq!(sent.len(), 1);
    let notice = sent[0].incident.as_ref().unwrap();
    assert_eq!(sent[0].kind, MessageKind::IncidentOpened);
    assert_eq!(sent[0].severity, Some(Severity::Warning));
    assert_eq!(notice.host, "web-1");
    assert_eq!(notice.status, "open");
    assert_eq!(notice.previous_severity, None);
    assert_eq!(
        sent[0].id,
        OutboundMessageId::for_incident_event(NAME, notice.sequence),
        "the id is derived from the notifier and the event number"
    );
    assert!(sent[0].markdown.starts_with("[warning] "));
    assert!(sent[0].markdown.ends_with(" on web-1"));
    harness.stop().await;
}

#[tokio::test]
async fn notifier_receives_incident_resolved_event() {
    let (mut harness, events) = hub(PLAIN, "2026-10-31T12:00:00Z", None).await;
    harness.start_dispatcher();
    ingest(&harness, &firing("web-1", "disk.full")).await;
    until(|| kinds(&events).len() == 1).await;
    ingest(&harness, &resolving("web-1", "disk.full")).await;
    until(|| kinds(&events).len() == 2).await;

    assert_eq!(
        kinds(&events),
        [MessageKind::IncidentOpened, MessageKind::IncidentResolved]
    );
    let sent = incident_messages(&events);
    assert_eq!(sent[1].incident.as_ref().unwrap().status, "resolved");
    assert!(
        sent[0].incident.as_ref().unwrap().sequence < sent[1].incident.as_ref().unwrap().sequence
    );
    harness.stop().await;
}

#[tokio::test]
async fn notifier_receives_escalation_event() {
    let (mut harness, events) = hub(PLAIN, "2026-10-31T12:00:00Z", None).await;
    harness.start_dispatcher();
    ingest(&harness, &firing("web-1", "disk.full")).await;
    until(|| kinds(&events).len() == 1).await;
    ingest(&harness, &critical("web-1", "disk.full")).await;
    until(|| kinds(&events).len() == 2).await;

    let sent = incident_messages(&events);
    assert_eq!(sent[1].kind, MessageKind::IncidentEscalated);
    assert_eq!(sent[1].severity, Some(Severity::Critical));
    assert_eq!(
        sent[1].incident.as_ref().unwrap().previous_severity,
        Some(Severity::Warning)
    );
    harness.stop().await;
}

#[tokio::test]
async fn restart_does_not_repeat_sent_event() {
    let (mut harness, events) = hub(PLAIN, "2026-10-31T12:00:00Z", None).await;
    harness.start_dispatcher();
    ingest(&harness, &firing("web-1", "disk.full")).await;
    until(|| kinds(&events).len() == 1).await;
    announced(&harness).await;

    let mut harness = harness.restart().await;
    harness.start_dispatcher();
    settle().await;
    later(&harness, 60).await;
    settle().await;
    assert_eq!(kinds(&events).len(), 1, "the marker says it was sent");
    harness.stop().await;
}

#[tokio::test]
async fn restart_sends_event_missed_while_down() {
    let (harness, events) = hub(PLAIN, "2026-10-31T12:00:00Z", None).await;
    // No dispatcher runs, as when the hub is down: the incident is stored, nobody is told.
    ingest(&harness, &firing("web-1", "disk.full")).await;
    guard(async {
        while harness.incidents().await.is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await;
    assert!(kinds(&events).is_empty());

    let mut harness = harness.restart().await;
    harness.start_dispatcher();
    until(|| !kinds(&events).is_empty()).await;
    settle().await;
    later(&harness, 60).await;
    settle().await;
    assert_eq!(kinds(&events), [MessageKind::IncidentOpened], "sent once");
    harness.stop().await;
}

#[tokio::test]
async fn crash_before_the_marker_moves_repeats_the_same_message_id() {
    let (mut harness, events) = hub(PLAIN, "2026-10-31T12:00:00Z", None).await;
    harness.start_dispatcher();
    ingest(&harness, &firing("web-1", "disk.full")).await;
    until(|| kinds(&events).len() == 1).await;
    announced(&harness).await;
    // The send went through, but the hub died before it wrote the marker.
    let store = harness.runtime.as_ref().unwrap().store.clone();
    let incident = harness.incidents().await[0].id();
    let mut marker = store.marker(NAME, incident).await.unwrap();
    assert!(marker.announced);
    marker.last_seq = 0;
    marker.last_kind = "baseline".to_owned();
    marker.announced = false;
    store.put_marker(NAME, incident, &marker).await.unwrap();

    let mut harness = harness.restart().await;
    harness.start_dispatcher();
    until(|| kinds(&events).len() == 2).await;
    let sent = incident_messages(&events);
    assert_eq!(sent[0].id, sent[1].id, "the receiver can drop the repeat");
    harness.stop().await;
}

#[tokio::test]
async fn held_incident_events_follow_quiet_hours_rule() {
    let (mut harness, events) = hub(QUIET, "2026-10-31T22:30:00Z", None).await;
    harness.start_dispatcher();
    harness.start_schedulers();
    ingest(&harness, &firing("web-1", "disk.full")).await;
    ingest(&harness, &firing("web-1", "swap.used")).await;
    let store = harness.runtime.as_ref().unwrap().store.clone();
    guard(async {
        while domovoi_core::ports::NotifyStateRepo::list_held(&*store)
            .await
            .unwrap()
            .len()
            < 2
        {
            tokio::task::yield_now().await;
        }
    })
    .await;
    // One of them clears while held.
    ingest(&harness, &resolving("web-1", "disk.full")).await;
    guard(async {
        loop {
            let held = domovoi_core::ports::NotifyStateRepo::list_held(&*store)
                .await
                .unwrap();
            if held.iter().any(|(_, state): &(IncidentId, NotifyState)| {
                state.held.as_ref().is_some_and(|item| item.resolved)
            }) {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    settle().await;
    assert!(
        kinds(&events).is_empty(),
        "nothing leaves during quiet hours"
    );

    harness.clock.set(at("2026-11-01T07:01:00Z"));
    minute(&harness).await;
    until(|| !kinds(&events).is_empty()).await;
    settle().await;
    later(&harness, 60).await;
    settle().await;
    let sent = incident_messages(&events);
    assert_eq!(
        sent.iter().map(|m| m.kind).collect::<Vec<_>>(),
        [MessageKind::IncidentOpened],
        "the incident still open is announced, the one the summary covers never is: {sent:?}"
    );
    assert_eq!(sent[0].incident.as_ref().unwrap().host, "web-1");
    harness.stop().await;
}

#[tokio::test]
async fn min_severity_filters_incident_events() {
    let (mut harness, events) = hub(PLAIN, "2026-10-31T12:00:00Z", Some(Severity::Critical)).await;
    harness.start_dispatcher();
    // Below the floor throughout: no event of it ever goes out.
    ingest(&harness, &firing("web-1", "disk.full")).await;
    ingest(&harness, &resolving("web-1", "disk.full")).await;
    // Crosses the floor: the escalation is the first send, and the resolution follows.
    ingest(&harness, &firing("web-2", "disk.full")).await;
    ingest(&harness, &critical("web-2", "disk.full")).await;
    until(|| kinds(&events).len() == 1).await;
    ingest(&harness, &resolving("web-2", "disk.full")).await;
    until(|| kinds(&events).len() == 2).await;
    settle().await;

    let sent = incident_messages(&events);
    assert_eq!(
        sent.iter().map(|m| m.kind).collect::<Vec<_>>(),
        [
            MessageKind::IncidentEscalated,
            MessageKind::IncidentResolved
        ]
    );
    let first = sent[0].incident.as_ref().unwrap();
    assert_eq!(first.host, "web-2");
    assert_eq!(first.previous_severity, Some(Severity::Warning));
    harness.stop().await;
}

#[tokio::test]
async fn incident_event_burst_is_rate_controlled() {
    let (mut harness, events) = hub(PLAIN, "2026-10-31T12:00:00Z", None).await;
    harness.start_dispatcher();
    for n in 0..31 {
        ingest(&harness, &firing(&format!("host-{n}"), "disk.full")).await;
    }
    until(|| kinds(&events).len() == 30).await;
    guard(async {
        while harness.incidents().await.len() < 31 {
            tokio::task::yield_now().await;
        }
    })
    .await;
    settle().await;
    assert_eq!(
        kinds(&events).len(),
        30,
        "the 31st waits for the next minute"
    );

    later(&harness, 61).await;
    until(|| kinds(&events).len() == 31).await;
    let mut hosts: Vec<_> = incident_messages(&events)
        .iter()
        .map(|m| m.incident.as_ref().unwrap().host.clone())
        .collect();
    hosts.sort();
    hosts.dedup();
    assert_eq!(hosts.len(), 31, "none lost, none repeated");
    harness.stop().await;
}

#[tokio::test]
async fn superseded_escalation_is_skipped_while_rate_limited() {
    let (mut harness, events) = hub(PLAIN, "2026-10-31T12:00:00Z", None).await;
    harness.start_dispatcher();
    // Info -> warning -> critical on one incident, with the minute's allowance used up.
    let info = |severity: &str| {
        format!(
            r#"{{"host":"busy","check":"disk.full","severity":"{severity}","summary":"disk.full failed"}}"#
        )
    };
    ingest(&harness, &info("info")).await;
    for n in 0..29 {
        ingest(&harness, &firing(&format!("host-{n}"), "disk.full")).await;
    }
    until(|| kinds(&events).len() == 30).await;
    ingest(&harness, &info("warning")).await;
    ingest(&harness, &info("critical")).await;
    guard(async {
        loop {
            let incidents = harness.incidents().await;
            if incidents.iter().any(|i| i.severity() == Severity::Critical) {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    // The first step is dropped as soon as the second is stored; the second waits.
    let store = harness.runtime.as_ref().unwrap().store.clone();
    let busy = harness
        .incidents()
        .await
        .into_iter()
        .find(|i| i.severity() == Severity::Critical)
        .unwrap()
        .id();
    guard(async {
        while store.marker(NAME, busy).await.unwrap().last_kind != "dropped" {
            tokio::task::yield_now().await;
        }
    })
    .await;
    assert_eq!(kinds(&events).len(), 30);

    later(&harness, 61).await;
    until(|| kinds(&events).len() == 31).await;
    settle().await;
    let escalations: Vec<_> = incident_messages(&events)
        .into_iter()
        .filter(|m| m.kind == MessageKind::IncidentEscalated)
        .collect();
    assert_eq!(escalations.len(), 1, "the warning step was superseded");
    assert_eq!(escalations[0].severity, Some(Severity::Critical));
    harness.stop().await;
}

#[tokio::test]
async fn join_summary_accepted_only_by_a_webhook_leaves_the_cards_to_the_gateway() {
    let (mut harness, events) = hub(PLAIN, "2026-10-31T12:00:00Z", None).await;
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
    for check in ["disk.full", "swap.used"] {
        ingest(&harness, &firing("web-1", check)).await;
    }
    guard(async {
        while domovoi_core::ports::NotifyStateRepo::list_held(&*store)
            .await
            .unwrap()
            .len()
            < 2
        {
            tokio::task::yield_now().await;
        }
    })
    .await;

    harness.clock.set(at("2026-10-31T12:10:30Z"));
    minute(&harness).await;
    until(|| post_count(&harness.gateway) == 2).await;
    let summaries = events
        .sent()
        .into_iter()
        .filter(|message| message.kind == MessageKind::JoinSummary)
        .count();
    assert_eq!(summaries, 1, "the webhook still gets its extra copy");
    harness.stop().await;
}
