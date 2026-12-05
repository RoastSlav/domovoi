use serde_json::json;

use super::super::owner::{OWNER_CONFIRMED, OWNER_DENIED};
use super::*;
use crate::id::IncidentId;

const TITLE: &str = "Failed sudo authentication";

fn check(name: &str) -> CheckKey {
    CheckKey::parse(name).expect("a check key")
}

fn report(verdict: &str) -> TriageReport {
    serde_json::from_value(json!({
        "headline": "Expected sudo authentication failure from Domovoi agent operations",
        "summary": "This is expected. No action required.",
        "cause": "The agent account, as in earlier incidents.",
        "verdict": verdict,
        "next_step": "No action required.",
        "evidence": [
            {"label": "before", "value": "same", "source": "incident_history"},
            {"label": "line", "value": "auth failure", "source": "journal"},
        ],
        "details": "reasoning",
    }))
    .expect("a report")
}

fn says_nothing_is_needed(report: &TriageReport) -> bool {
    [
        &report.headline,
        &report.summary,
        &report.cause,
        &report.next_step,
    ]
    .iter()
    .any(|text| text.contains("No action required") || text.starts_with("Expected"))
}

#[test]
fn the_text_agrees_with_a_capped_verdict() {
    let mut r = report("EXPECTED");
    assert!(r.cap_security(&check("security.sudo_failure"), TITLE));
    assert_eq!(r.verdict, Verdict::ActionNeeded);
    assert!(!says_nothing_is_needed(&r), "{r:?}");
    assert_eq!(r.headline, format!("Needs a person: {TITLE}"));
    assert!(r.details.starts_with(NOT_DECIDED));
    assert!(r.details.contains("not accepted"));
    assert_eq!(r.evidence.len(), 1, "a past incident is not evidence");
    r.validate().expect("still a valid report");
    // Applying it again changes nothing.
    assert!(!r.cap_security(&check("security.sudo_failure"), TITLE));
}

#[test]
fn a_report_capped_by_an_older_build_gets_agreeing_text() {
    let mut r = report("ACTION_NEEDED");
    r.details = format!("{NOT_DECIDED}\n\nreasoning");
    assert!(r.cap_security(&check("security.ssh_login"), TITLE));
    assert!(!says_nothing_is_needed(&r), "{r:?}");
    assert_eq!(r.details.matches(NOT_DECIDED).count(), 2 - 1);
}

#[test]
fn other_checks_are_left_alone() {
    let mut r = report("EXPECTED");
    assert!(!r.cap_security(&check("disk.free"), TITLE));
    assert_eq!(r.verdict, Verdict::Expected);
}

#[test]
fn a_reused_report_never_answers_a_security_event() {
    for verdict in ["EXPECTED", "MONITOR", "FIXED", "ACTION_NEEDED"] {
        let mut outcome = TriageOutcome::Cached {
            report: report(verdict),
            from: IncidentId::new(),
        };
        assert!(outcome.cap_security(&check("security.new_port"), TITLE));
        let TriageOutcome::Cached { report, .. } = &outcome else {
            panic!("the kind is kept");
        };
        assert_eq!(report.verdict, Verdict::ActionNeeded);
        assert!(report.evidence.is_empty());
        assert!(!says_nothing_is_needed(report));
    }
}

fn entry(kind: &str, summary: &str, detail: serde_json::Value) -> IncidentTimelineEntry {
    IncidentTimelineEntry {
        incident: IncidentId::new(),
        at: "2026-11-27T13:13:52Z".parse().expect("a time"),
        kind: kind.to_owned(),
        summary: summary.to_owned(),
        detail,
    }
}

#[test]
fn stored_entries_are_shown_capped_and_an_earlier_episode_is_not_current() {
    let stored = TriageOutcome::Cached {
        report: report("EXPECTED"),
        from: IncidentId::new(),
    };
    let mut entries = vec![
        entry(
            "triage.cached",
            "Expected sudo failure",
            serde_json::to_value(&stored).expect("serializes"),
        ),
        entry(
            "status.changed",
            "resolved → open",
            json!({"from": IncidentStatus::Resolved, "to": IncidentStatus::Open}),
        ),
    ];
    let security = check("security.sudo_failure");
    show_timeline(&security, TITLE, &mut entries);
    assert!(entries[0].summary.starts_with("Needs a person: "));
    assert!(!entries[0].detail.to_string().contains("\"EXPECTED\""));
    assert_eq!(current_episode(&security, &entries).len(), 1);
    assert_eq!(current_episode(&check("disk.free"), &entries).len(), 2);
}

fn measured() -> TriageReport {
    let mut r = report("MONITOR");
    r.headline = "Repeated sudo auth failures from Domovoi agent operations".to_owned();
    r.summary = "Likely expected behavior; the agent runs as kuker.".to_owned();
    r.next_step = "Add NOPASSWD to sudoers if appropriate.".to_owned();
    r
}

#[test]
fn a_stored_report_that_waves_the_event_away_is_withheld_when_shown() {
    let security = check("security.sudo_failure");
    for report in [measured(), {
        let mut r = measured();
        r.verdict = Verdict::Fixed;
        r
    }] {
        let mut outcome = TriageOutcome::Report(report);
        assert!(outcome.cap_security(&security, TITLE));
        let TriageOutcome::Report(r) = &outcome else {
            panic!("the kind is kept");
        };
        assert_eq!(r.verdict, Verdict::ActionNeeded);
        assert_eq!(r.cause, "Not established.");
        assert!(r.details.starts_with(NOT_ESTABLISHED));
        assert!(!r.next_step.contains("NOPASSWD") && !r.headline.contains("Domovoi"));
        assert!(
            !outcome.cap_security(&security, TITLE),
            "applying twice changes nothing"
        );
    }
    let mut stored = vec![entry(
        "triage.report",
        "Repeated sudo auth failures from Domovoi agent operations",
        serde_json::to_value(TriageOutcome::Report(measured())).expect("serializes"),
    )];
    show_timeline(&security, TITLE, &mut stored);
    assert!(
        stored[0].summary.starts_with("Not verified: ")
            || stored[0].summary.starts_with("Needs a person: ")
    );
    assert!(!stored[0].summary.contains("Domovoi"));
    let mut other = TriageOutcome::Report(measured());
    assert!(!other.cap_security(&check("disk.free"), TITLE));
}

#[test]
fn only_whole_words_and_the_conclusion_count() {
    let mut r = report("ACTION_NEEDED");
    r.headline = "An unexpected login".to_owned();
    r.summary = "Someone signed in from a new address.".to_owned();
    r.cause = "Not established.".to_owned();
    r.next_step = "Check who did this.".to_owned();
    r.details = "It might be routine, but nothing shows it.".to_owned();
    r.evidence.clear();
    assert!(!r.claims_without_evidence());
    assert!(!r.cap_security(&check("security.ssh_login"), TITLE));
    r.manual_steps = vec!["Run sudo visudo and set passwordless sudo.".to_owned()];
    assert!(r.claims_without_evidence());
}

fn blaming_domovoi() -> TriageReport {
    let mut r = report("MONITOR");
    r.headline = "Domovoi restarted nginx".to_owned();
    r.summary = "The Domovoi agent restarted the unit.".to_owned();
    r.cause = "The agent's restart.".to_owned();
    r.next_step = "Check the journal.".to_owned();
    r
}

#[test]
fn a_stored_report_that_names_a_recorded_action_is_not_withheld_when_shown_again() {
    let mut r = blaming_domovoi();
    r.record_action("operation 0190-aa: unit.restart unit=nginx.service");
    assert!(!r.cap_security(&check("security.sudo_failure"), TITLE));
    assert!(r.cause.starts_with("Recorded: operation 0190-aa"));
    // The same text without the engine's record line is the model's word alone.
    let mut bare = blaming_domovoi();
    assert!(bare.cap_security(&check("security.sudo_failure"), TITLE));
    assert_eq!(bare.cause, "Not established.");
}

#[test]
fn a_question_asserting_a_cause_is_detected_by_the_same_phrases() {
    use crate::triage::question_asserts_a_claim;
    assert!(question_asserts_a_claim(
        "Is this the agent's periodic check?",
        false
    ));
    assert!(!question_asserts_a_claim(
        "Is this the agent's periodic check?",
        true
    ));
    assert!(question_asserts_a_claim("Is this a routine login?", true));
    assert!(question_asserts_a_claim("May I set NOPASSWD?", true));
    assert!(!question_asserts_a_claim("Was this you?", false));
    assert!(!question_asserts_a_claim(
        "Was this an unexpected login?",
        false
    ));
}

// ---- a person's answer to the investigation's confirmation question ----

fn answered(choice: &str) -> IncidentTimelineEntry {
    entry(
        super::super::owner::OWNER_ANSWERED_KIND,
        "owner answered",
        super::super::owner::answer_detail(
            if choice == "yes" {
                crate::AnswerChoice::Yes
            } else {
                crate::AnswerChoice::No
            },
            "user",
            "op",
            "step",
            None,
        ),
    )
}

fn stored_report(verdict: &str) -> IncidentTimelineEntry {
    let outcome = TriageOutcome::Report(report(verdict));
    entry(
        "triage.report",
        "model headline",
        serde_json::to_value(outcome).expect("an outcome"),
    )
}

fn shown_report(entries: &[IncidentTimelineEntry], index: usize) -> TriageReport {
    match serde_json::from_value::<TriageOutcome>(entries[index].detail.clone()) {
        Ok(TriageOutcome::Report(report)) => report,
        other => panic!("not a report: {other:?}"),
    }
}

#[test]
fn a_report_after_a_persons_yes_is_expected_with_the_confirmation_cause() {
    let check = check("security.new_port");
    let mut entries = vec![
        stored_report("ACTION_NEEDED"),
        entry("human.dismissed", "dismissed", json!({})),
        answered("yes"),
        stored_report("EXPECTED"),
    ];
    show_timeline(&check, TITLE, &mut entries);
    let after = shown_report(&entries, 3);
    assert_eq!(after.verdict, Verdict::Expected);
    assert!(
        after
            .cause
            .starts_with("You confirmed you made this change (")
    );
    assert_eq!(after.next_step, "Nothing to do.");
    assert!(
        after.details.contains("reasoning"),
        "the model's text stays"
    );
    // The report written before the answer is not rewritten.
    assert_eq!(shown_report(&entries, 0).verdict, Verdict::ActionNeeded);
}

#[test]
fn a_report_after_a_persons_no_is_action_needed_with_the_security_next_step() {
    let check = check("security.new_port");
    let mut entries = vec![answered("no"), stored_report("EXPECTED")];
    show_timeline(&check, TITLE, &mut entries);
    let after = shown_report(&entries, 1);
    assert_eq!(after.verdict, Verdict::ActionNeeded);
    assert!(after.cause.contains("did not make this change"));
    assert!(after.next_step.contains("credentials"));
    let mut monitor = vec![answered("no"), stored_report("MONITOR")];
    show_timeline(&check, TITLE, &mut monitor);
    assert_eq!(shown_report(&monitor, 1).verdict, Verdict::ActionNeeded);
}

#[test]
fn a_yes_without_the_dismissal_it_comes_with_decides_nothing() {
    let check = check("security.new_port");
    let mut entries = vec![answered("yes"), stored_report("EXPECTED")];
    show_timeline(&check, TITLE, &mut entries);
    let after = shown_report(&entries, 1);
    assert_eq!(after.verdict, Verdict::ActionNeeded);
    assert!(after.details.starts_with(NOT_DECIDED));
}

#[test]
fn a_model_expected_without_the_persons_answer_is_still_withheld() {
    let check = check("security.new_port");
    let mut r = report("EXPECTED");
    assert!(r.cap_security_with(&check, TITLE, None));
    assert_eq!(r.verdict, Verdict::ActionNeeded);
    assert!(r.details.starts_with(NOT_DECIDED));
    // A model that writes the confirmation sentence itself gains nothing.
    let mut forged = report("EXPECTED");
    forged.details = format!("{}\n\nreasoning", super::super::owner::OWNER_CONFIRMED);
    assert!(forged.cap_security(&check, TITLE));
    assert_eq!(forged.verdict, Verdict::ActionNeeded);
    assert!(forged.details.starts_with(NOT_DECIDED));
}

#[test]
fn an_answer_does_not_rewrite_another_check_or_a_reused_report() {
    let mut other = report("EXPECTED");
    let answer = super::super::owner::OwnerAnswer {
        choice: crate::AnswerChoice::Yes,
        at: jiff::Timestamp::UNIX_EPOCH,
    };
    assert!(!other.cap_security_with(&check("disk.free"), TITLE, Some(&answer)));
    assert_eq!(other.verdict, Verdict::Expected);
    let mut cached = TriageOutcome::Cached {
        report: report("EXPECTED"),
        from: IncidentId::new(),
    };
    cached.cap_security_with(&check("security.new_port"), TITLE, Some(&answer));
    let TriageOutcome::Cached { report, .. } = &cached else {
        panic!("the kind is kept");
    };
    assert_eq!(report.verdict, Verdict::ActionNeeded);
}

fn two_reports_around(choice: &str, dismissed: bool) -> Vec<IncidentTimelineEntry> {
    let mut entries = vec![
        stored_report("ACTION_NEEDED"),
        stored_report("ACTION_NEEDED"),
    ];
    if dismissed {
        entries.push(entry("human.dismissed", "dismissed", json!({})));
    }
    entries.push(answered(choice));
    entries
}

#[test]
fn the_newest_report_written_before_a_yes_shows_the_owners_decision() {
    let check = check("security.new_port");
    let mut entries = two_reports_around("yes", true);
    show_timeline(&check, TITLE, &mut entries);
    let newest = shown_report(&entries, 1);
    assert_eq!(newest.verdict, Verdict::Expected);
    assert!(
        newest
            .cause
            .starts_with("You confirmed you made this change (")
    );
    assert_eq!(newest.next_step, "Nothing to do.");
    assert!(newest.headline.starts_with("Expected: "));
    // An older report is history.
    assert_eq!(shown_report(&entries, 0).verdict, Verdict::ActionNeeded);
}

#[test]
fn the_newest_report_written_before_a_no_shows_the_owner_denied_text() {
    let check = check("security.new_port");
    let mut entries = two_reports_around("no", false);
    show_timeline(&check, TITLE, &mut entries);
    let newest = shown_report(&entries, 1);
    assert_eq!(newest.verdict, Verdict::ActionNeeded);
    assert!(newest.cause.contains("did not make this change"));
    assert!(newest.details.starts_with(OWNER_DENIED));
}

#[test]
fn a_report_before_a_yes_without_its_dismissal_is_shown_as_if_unanswered() {
    let check = check("security.new_port");
    let mut entries = two_reports_around("yes", false);
    let mut unanswered = entries[..2].to_vec();
    show_timeline(&check, TITLE, &mut entries);
    show_timeline(&check, TITLE, &mut unanswered);
    assert_eq!(entries[..2], unanswered[..]);
    assert!(
        !shown_report(&entries, 1)
            .details
            .starts_with(OWNER_CONFIRMED)
    );
}

#[test]
fn without_an_answer_a_stored_report_is_capped_as_always() {
    let check = check("security.new_port");
    let mut entries = vec![stored_report("EXPECTED")];
    show_timeline(&check, TITLE, &mut entries);
    let shown = shown_report(&entries, 0);
    assert_eq!(shown.verdict, Verdict::ActionNeeded);
    assert!(shown.details.starts_with(NOT_DECIDED));
}

fn rewritten(choice: crate::AnswerChoice) -> TriageReport {
    let mut r = report("EXPECTED");
    let answer = super::super::owner::OwnerAnswer {
        choice,
        at: "2026-12-05T22:48:21.266Z".parse().expect("a timestamp"),
    };
    assert!(r.cap_security_with(&check("security.sudo_failure"), TITLE, Some(&answer)));
    r
}

#[test]
fn the_owners_answer_names_the_time_as_a_clock_not_an_iso_string() {
    for choice in [crate::AnswerChoice::Yes, crate::AnswerChoice::No] {
        let r = rewritten(choice);
        assert!(r.cause.contains("(22:48 UTC)"), "{}", r.cause);
        assert!(!r.cause.contains("2026-"), "{}", r.cause);
        assert!(!r.summary.contains("2026-"), "{}", r.summary);
    }
}

#[test]
fn a_report_rewritten_from_the_owners_answer_is_not_judged_a_repeat() {
    for choice in [crate::AnswerChoice::Yes, crate::AnswerChoice::No] {
        let r = rewritten(choice);
        assert!(r.field_problems().is_empty(), "{:?}", r.field_problems());
    }
}

#[test]
fn a_report_rewritten_by_an_earlier_build_gets_the_clock_and_no_repeat_note() {
    let mut r = rewritten(crate::AnswerChoice::Yes);
    r.cause = "You confirmed you made this change (2026-12-05T22:48:21.266Z).".to_owned();
    r.summary = format!("A security event was recorded: {TITLE}. {}", r.cause);
    let answer = super::super::owner::OwnerAnswer {
        choice: crate::AnswerChoice::Yes,
        at: "2026-12-05T22:48:21.266Z".parse().expect("a timestamp"),
    };
    assert!(r.cap_security_with(&check("security.sudo_failure"), TITLE, Some(&answer)));
    assert!(r.cause.contains("(22:48 UTC)"), "{}", r.cause);
    assert!(r.field_problems().is_empty());
    assert!(!r.cap_security_with(&check("security.sudo_failure"), TITLE, Some(&answer)));
}
