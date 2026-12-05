//! A host's first minutes: its non-critical findings become one summary.

use domovoi_core::{NotifyState, Severity};
use domovoi_engine::EventKind;
use domovoi_engine::notify::{JOIN_WINDOW, Joining, NotifyAction, NotifySettings, plan_with, tick};
use jiff::tz::TimeZone;

use crate::harness::{event, open_from, signal, ts};

fn settings() -> NotifySettings {
    NotifySettings::new(TimeZone::UTC)
}

fn joining_until(at: &str) -> Joining {
    Joining::since("qa-root".to_owned(), ts(at))
}

#[test]
fn a_finding_in_the_first_ten_minutes_is_held_not_posted() {
    let enrolled = ts("2026-10-31T12:00:00Z");
    let now = ts("2026-10-31T12:02:00Z");
    let join = Joining::since("qa-root".to_owned(), enrolled);
    let incident = open_from(&signal("disk.free", Some("/"), Severity::Warning, now), 1);
    let out = plan_with(
        &event(EventKind::IncidentOpened, &incident),
        &NotifyState::default(),
        &settings(),
        now,
        Some(&join),
    );
    assert!(
        matches!(out.actions.as_slice(), [NotifyAction::Hold { .. }]),
        "{:?}",
        out.actions
    );
    let held = out.state.held.expect("held for the summary");
    assert_eq!(held.release_at, Some(enrolled + JOIN_WINDOW));
    assert_eq!(held.group.as_deref(), Some("qa-root"));
}

#[test]
fn a_critical_finding_is_posted_at_once_even_while_the_host_joins() {
    let now = ts("2026-10-31T12:02:00Z");
    let join = joining_until("2026-10-31T12:00:00Z");
    let incident = open_from(&signal("disk.free", Some("/"), Severity::Critical, now), 1);
    let out = plan_with(
        &event(EventKind::IncidentOpened, &incident),
        &NotifyState::default(),
        &settings(),
        now,
        Some(&join),
    );
    assert!(
        matches!(out.actions.as_slice(), [NotifyAction::PostCard { .. }]),
        "{:?}",
        out.actions
    );
}

#[test]
fn a_finding_after_the_window_behaves_as_before() {
    let now = ts("2026-10-31T12:11:00Z");
    let join = joining_until("2026-10-31T12:00:00Z");
    let incident = open_from(&signal("disk.free", Some("/"), Severity::Warning, now), 1);
    let out = plan_with(
        &event(EventKind::IncidentOpened, &incident),
        &NotifyState::default(),
        &settings(),
        now,
        Some(&join),
    );
    assert!(matches!(
        out.actions.as_slice(),
        [NotifyAction::PostCard { .. }]
    ));
}

#[test]
fn a_finding_first_seen_in_the_window_but_confirmed_after_it_is_still_held() {
    // The check ran twice before the incident opened: first seen 12:06, confirmed 12:11.
    let first_seen = ts("2026-10-31T12:06:00Z");
    let now = ts("2026-10-31T12:11:00Z");
    let join = joining_until("2026-10-31T12:00:00Z");
    let incident = open_from(
        &signal("disk.free", Some("/"), Severity::Warning, first_seen),
        1,
    );
    let out = plan_with(
        &event(EventKind::IncidentOpened, &incident),
        &NotifyState::default(),
        &settings(),
        now,
        Some(&join),
    );
    assert!(
        matches!(out.actions.as_slice(), [NotifyAction::Hold { .. }]),
        "{:?}",
        out.actions
    );
    let held = out.state.held.expect("held");
    assert_eq!(
        held.release_at,
        Some(ts("2026-10-31T12:12:00Z")),
        "a minute for others"
    );
}

#[test]
fn a_due_summary_takes_every_finding_held_for_the_host() {
    let join = joining_until("2026-10-31T12:00:00Z");
    let early = ts("2026-10-31T12:02:00Z");
    let late = ts("2026-10-31T12:10:20Z");
    let mut items = Vec::new();
    for (check, seen, confirmed) in [("disk.free", early, early), ("swap.used", early, late)] {
        let incident = open_from(&signal(check, None, Severity::Warning, seen), 1);
        let out = plan_with(
            &event(EventKind::IncidentOpened, &incident),
            &NotifyState::default(),
            &settings(),
            confirmed,
            Some(&join),
        );
        items.push((incident, out.state));
    }
    // 12:10:30: the window has ended; the second finding's own time (12:11:20) has not come.
    let plan = tick(&items, &settings(), ts("2026-10-31T12:10:30Z"));
    assert_eq!(plan.joined.len(), 1);
    assert_eq!(
        plan.joined[0].summary.findings.len(),
        2,
        "one summary for both"
    );
}

#[test]
fn a_finding_confirmed_after_the_first_minutes_is_listed_as_found_later() {
    let join = joining_until("2026-10-31T12:00:00Z");
    let early = ts("2026-10-31T12:02:00Z");
    let late = ts("2026-10-31T12:10:20Z");
    let mut items = Vec::new();
    for (n, (check, seen, confirmed)) in [("disk.free", early, early), ("swap.used", early, late)]
        .into_iter()
        .enumerate()
    {
        let incident = open_from(&signal(check, None, Severity::Warning, seen), 1 + n as u128);
        let out = plan_with(
            &event(EventKind::IncidentOpened, &incident),
            &NotifyState::default(),
            &settings(),
            confirmed,
            Some(&join),
        );
        items.push((incident, out.state));
    }
    let plan = tick(&items, &settings(), ts("2026-10-31T12:12:00Z"));
    let text = plan.joined[0].summary.render(None);
    insta::assert_snapshot!("summary_with_a_late_finding", text);

    // When every finding is late, the summary does not claim they were found early.
    let only_late = tick(&items[1..], &settings(), ts("2026-10-31T12:12:00Z"));
    let text = only_late.joined[0].summary.render(None);
    assert!(!text.contains("in its first minutes"), "{text}");
    assert!(text.contains("after its first minutes"), "{text}");
}

#[test]
fn the_summary_lists_the_worst_first_and_marks_the_incidents_summarized() {
    let enrolled = ts("2026-10-31T12:00:00Z");
    let join = Joining::since("qa-root".to_owned(), enrolled);
    let mut items = Vec::new();
    for (n, (check, target, severity)) in [
        ("system.swap", None, Severity::Info),
        ("disk.free", Some("/"), Severity::Warning),
        ("service.down", Some("nginx"), Severity::Warning),
    ]
    .into_iter()
    .enumerate()
    {
        let at = ts("2026-10-31T12:01:00Z");
        let incident = open_from(&signal(check, target, severity, at), 1 + n as u128);
        let out = plan_with(
            &event(EventKind::IncidentOpened, &incident),
            &NotifyState::default(),
            &settings(),
            at,
            Some(&join),
        );
        items.push((incident, out.state));
    }
    let early = tick(&items, &settings(), ts("2026-10-31T12:05:00Z"));
    assert!(early.joined.is_empty(), "nothing before the window ends");

    let out = tick(&items, &settings(), ts("2026-10-31T12:10:00Z"));
    assert_eq!(out.joined.len(), 1, "one summary for the host");
    let batch = &out.joined[0];
    assert_eq!(
        batch.summary.title(),
        "qa-root joined: 3 findings to review"
    );
    assert_eq!(batch.summary.severity(), Severity::Warning);
    assert!(
        batch
            .states
            .iter()
            .all(|(_, s)| s.summarized && s.held.is_none())
    );
    let text = batch.summary.render(Some("https://hub.example"));
    let last = text.lines().last().unwrap();
    assert!(last.contains("[info]"), "worst first:\n{text}");
    assert!(text.contains("https://hub.example/incidents/"), "{text}");
    assert!(
        text.contains("https://hub.example/hosts/qa-root/review"),
        "the card links to the review page:\n{text}"
    );
    assert!(out.release.is_none(), "not a quiet-hours release");
}

#[test]
fn a_summarized_incident_gets_no_card_from_a_triage_result_but_a_critical_escalation_posts_one() {
    let at = ts("2026-10-31T12:01:00Z");
    let incident = open_from(&signal("disk.free", Some("/"), Severity::Warning, at), 1);
    let state = NotifyState {
        summarized: true,
        ..NotifyState::default()
    };
    let out = plan_with(
        &event(
            EventKind::TriageCompleted {
                outcome: Box::new(domovoi_core::TriageOutcome::Skipped {
                    reason: "test".to_owned(),
                }),
                tokens: std::collections::BTreeMap::new(),
            },
            &incident,
        ),
        &state,
        &settings(),
        at,
        None,
    );
    assert!(out.actions.is_empty(), "{:?}", out.actions);

    let escalated = event(
        EventKind::IncidentEscalated {
            from: Severity::Warning,
            to: Severity::Critical,
            by: None,
        },
        &incident,
    );
    let out = plan_with(&escalated, &state, &settings(), at, None);
    assert!(matches!(
        out.actions.as_slice(),
        [NotifyAction::PostCard { .. }]
    ));
    assert!(!out.state.summarized);
}
