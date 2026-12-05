//! Tests for when a report is superseded.

use jiff::Timestamp;
use serde_json::{Value, json};

use super::changed_since_report;
use crate::id::IncidentId;
use crate::ports::IncidentTimelineEntry;
use crate::signal::CheckKey;

fn entry(seconds: i64, kind: &str, detail: Value) -> IncidentTimelineEntry {
    IncidentTimelineEntry {
        incident: IncidentId::new(),
        at: Timestamp::from_second(seconds).expect("in range"),
        kind: kind.to_owned(),
        summary: kind.to_owned(),
        detail,
    }
}

fn changed(check: &str, entries: &[IncidentTimelineEntry]) -> bool {
    changed_since_report(&CheckKey::parse(check).expect("a key"), entries)
}

fn report() -> IncidentTimelineEntry {
    entry(10, "triage.report", Value::Null)
}

#[test]
fn nothing_after_the_report_is_not_a_change() {
    assert!(!changed("disk.free", &[report()]));
    // Re-observing the same condition writes nothing the page counts.
    let entries = [
        report(),
        entry(4000, "triage.tools", Value::Null),
        entry(7000, "human.action", Value::Null),
        entry(
            8000,
            "status.changed",
            json!({"from": {"type": "open"}, "to": {"type": "acked"}}),
        ),
    ];
    assert!(!changed("disk.free", &entries));
}

#[test]
fn without_a_report_there_is_nothing_to_supersede() {
    assert!(!changed(
        "disk.free",
        &[entry(5, "severity.changed", Value::Null)]
    ));
}

#[test]
fn a_severity_verdict_or_joined_problem_after_the_report_is_a_change() {
    for kind in ["severity.changed", "verdict", "verdict.recapped"] {
        assert!(
            changed("disk.free", &[report(), entry(20, kind, Value::Null)]),
            "{kind}"
        );
    }
    let joined = entry(20, "incident.grouped", json!({"summary": "also: inodes"}));
    assert!(changed("disk.free", &[report(), joined]));
    let twin = entry(20, "incident.grouped", json!({"incident": "x"}));
    assert!(!changed("disk.free", &[report(), twin]));
}

#[test]
fn a_change_before_the_report_is_already_covered_by_it() {
    let entries = [entry(5, "severity.changed", Value::Null), report()];
    assert!(!changed("disk.free", &entries));
}

#[test]
fn a_reopen_after_the_report_is_a_change() {
    let reopened = entry(
        20,
        "status.changed",
        json!({"from": {"type": "resolved"}, "to": {"type": "open"}}),
    );
    assert!(changed("disk.free", &[report(), reopened]));
}

#[test]
fn a_security_event_the_report_did_not_see_is_a_change() {
    let check = "security.sudo_failure";
    let seen = entry(
        10,
        "triage.report",
        json!({"seen_until": "1970-01-01T00:00:10Z"}),
    );
    assert!(!changed(check, std::slice::from_ref(&seen)));
    assert!(changed(
        check,
        &[seen, entry(30, "security.event", Value::Null)]
    ));
}
