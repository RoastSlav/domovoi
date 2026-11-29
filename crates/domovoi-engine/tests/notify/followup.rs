//! A finding told only in a summary or a quiet-hours release still gets follow-ups.

use domovoi_core::{NotifyState, Severity};
use domovoi_engine::EventKind;
use domovoi_engine::notify::{NotifyAction, NotifySettings, plan, tick};
use jiff::SignedDuration;
use jiff::tz::TimeZone;

use crate::harness::{event, open_from, signal, ts};

fn told_in_a_summary(at: jiff::Timestamp) -> NotifyState {
    NotifyState {
        summarized: true,
        first_alert_at: Some(at),
        ..NotifyState::default()
    }
}

#[test]
fn a_summarized_warning_still_open_after_a_day_gets_a_reminder_card() {
    let start = ts("2026-10-31T12:00:00Z");
    let incident = open_from(&signal("disk.free", Some("/"), Severity::Warning, start), 1);
    let settings = NotifySettings::new(TimeZone::UTC);
    let state = told_in_a_summary(start);
    let early = tick(
        &[(incident.clone(), state.clone())],
        &settings,
        start + SignedDuration::from_hours(23),
    );
    assert!(early.actions.is_empty(), "{:?}", early.actions);
    let due = tick(
        &[(incident.clone(), state)],
        &settings,
        start + SignedDuration::from_hours(24),
    );
    assert_eq!(
        due.actions,
        [NotifyAction::PostCard {
            incident: incident.id()
        }]
    );
    let (_, after) = &due.states[0];
    assert!(!after.summarized);
    assert!(after.last_reminder_at.is_some());
}

#[test]
fn a_summarized_incident_that_resolves_gets_a_resolved_card() {
    let start = ts("2026-10-31T12:00:00Z");
    let incident = open_from(&signal("disk.free", Some("/"), Severity::Warning, start), 1);
    let out = plan(
        &event(EventKind::IncidentResolved, &incident),
        &told_in_a_summary(start),
        &NotifySettings::new(TimeZone::UTC),
        start + SignedDuration::from_hours(3),
    );
    assert_eq!(
        out.actions,
        [NotifyAction::PostCard {
            incident: incident.id()
        }]
    );
}

#[test]
fn an_incident_never_told_stays_quiet_when_it_resolves() {
    let start = ts("2026-10-31T12:00:00Z");
    let incident = open_from(&signal("disk.free", Some("/"), Severity::Warning, start), 1);
    let out = plan(
        &event(EventKind::IncidentResolved, &incident),
        &NotifyState::default(),
        &NotifySettings::new(TimeZone::UTC),
        start,
    );
    assert!(out.actions.is_empty());
}
