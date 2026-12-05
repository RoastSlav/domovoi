//! Dismissing an incident as a known condition.

use domovoi_core::{
    AckRule, AckRuleId, CheckKey, HostId, IncidentId, IncidentStatus, TargetPattern, UserId,
    Verdict,
};
use domovoi_engine::OwnerAnswerRef;
use domovoi_engine::manager::{Command, CommandError, Decision, Write};
use domovoi_engine::{EnginePolicy, EventKind};
use domovoi_testkit::build::at;

use crate::harness::{Sig, Sim, kinds};

use EventKind::IncidentResolved;

const REASON: &str = "the nightly backup fills the disk and the job cleans it up";

fn dismiss(sim: &mut Sim, id: IncidentId, secs: i64) -> Decision {
    sim.run(
        Command::Dismiss {
            incident: id,
            by: UserId::new(),
            reason: REASON.to_owned(),
        },
        secs,
    )
}

#[test]
fn dismiss_closes_the_incident_with_the_expected_verdict() {
    let mut sim = Sim::new(EnginePolicy::default());
    let disk = Sig::new(HostId::new(), "disk.free", Some("/")).immediate();
    sim.ingest(disk.firing(0), 0);
    let id = sim.only_active().id();

    let decision = dismiss(&mut sim, id, 100);
    assert_eq!(kinds(&decision), [IncidentResolved]);
    assert!(sim.state.active.is_empty(), "the incident is not active");

    let closed = &sim.state.resolved[&disk.firing(0).fingerprint()];
    assert_eq!(closed.status(), IncidentStatus::Resolved);
    assert_eq!(closed.resolved_at(), Some(at(100)));
    assert_eq!(closed.verdict(), Some(Verdict::Expected));

    let entry = decision
        .writes
        .iter()
        .find(|w| matches!(w, Write::Timeline(e) if e.kind == "human.dismissed"))
        .expect("the dismiss is recorded in the timeline");
    let Write::Timeline(entry) = entry else {
        unreachable!()
    };
    assert_eq!(entry.incident, id);
    assert_eq!(entry.at, at(100));
    assert!(
        entry.summary.contains("dismissed by user:") && entry.summary.contains(REASON),
        "the summary is a plain sentence: {}",
        entry.summary
    );
    assert_eq!(entry.detail["reason"], REASON);
}

#[test]
fn dismissing_an_incident_that_is_not_active_is_unknown() {
    let mut sim = Sim::new(EnginePolicy::default());
    let disk = Sig::new(HostId::new(), "disk.free", Some("/")).immediate();
    sim.ingest(disk.firing(0), 0);
    sim.ingest(disk.resolved(100), 100);
    let id = sim.state.resolved[&disk.firing(0).fingerprint()].id();

    let err = sim
        .try_run(
            Command::Dismiss {
                incident: id,
                by: UserId::new(),
                reason: "not a real problem".to_owned(),
            },
            200,
        )
        .unwrap_err();
    assert!(
        matches!(err, CommandError::UnknownIncident(_)),
        "a resolved incident cannot be dismissed: {err:?}"
    );
}

#[test]
fn known_condition_alerts_quietly_after_a_dismiss_rule() {
    let mut sim = Sim::new(EnginePolicy::default());
    let host = HostId::new();
    let disk = Sig::new(host, "disk.free", Some("/")).immediate();
    sim.ingest(disk.firing(0), 0);
    let id = sim.only_active().id();

    let decision = dismiss(&mut sim, id, 100);
    assert_eq!(kinds(&decision), [IncidentResolved]);

    // The hub creates the rule for the dismissed check, and the check fires again.
    sim.state.acks.push(AckRule {
        id: AckRuleId::new(),
        host: Some(host),
        check: CheckKey::parse("disk.free").unwrap(),
        target_pattern: Some(TargetPattern::parse("/").unwrap()),
        predicates: Vec::new(),
        note: REASON.to_owned(),
        expires_at: None,
        created_at: None,
        created_by: None,
    });
    let again = sim.ingest(disk.firing(200), 200);
    assert!(
        again.events.iter().all(|e| !e.notify),
        "a known condition must not alert: {:?}",
        kinds(&again)
    );
    assert_eq!(
        sim.state.resolved[&disk.firing(0).fingerprint()].verdict(),
        Some(Verdict::Expected),
        "the verdict stays EXPECTED, so grouping keeps it as handled"
    );
}

fn security_incident(sim: &mut Sim) -> (IncidentId, Sig) {
    let port = Sig::new(HostId::new(), "security.new_port", Some("0.0.0.0:3000/tcp")).immediate();
    sim.ingest(port.firing(0), 0);
    (sim.only_active().id(), port)
}

fn answer_ref() -> OwnerAnswerRef {
    OwnerAnswerRef {
        operation: domovoi_core::OperationId::new(),
        question: domovoi_core::StepId::new(),
        note: Some("for the demo".to_owned()),
    }
}

#[test]
fn a_persons_yes_dismisses_a_security_event_like_a_dismiss_and_records_the_answer() {
    let mut sim = Sim::new(EnginePolicy::default());
    let (id, port) = security_incident(&mut sim);
    let by = UserId::new();
    let decision = sim.run(
        Command::ConfirmByOwner {
            incident: id,
            by,
            reason: "Confirmed in the investigation".to_owned(),
            answer: answer_ref(),
        },
        100,
    );
    assert_eq!(kinds(&decision), [IncidentResolved]);
    let closed = &sim.state.resolved[&port.firing(0).fingerprint()];
    assert_eq!(closed.status(), IncidentStatus::Resolved);
    assert_eq!(closed.verdict(), Some(Verdict::Expected));
    let timeline: Vec<_> = decision
        .writes
        .iter()
        .filter_map(|w| match w {
            Write::Timeline(entry) => Some(entry),
            _ => None,
        })
        .collect();
    let dismissed = timeline
        .iter()
        .filter(|e| e.kind == "human.dismissed")
        .count();
    assert_eq!(
        dismissed, 1,
        "one dismissal, the same entry a dismiss writes"
    );
    let answer = timeline
        .iter()
        .find(|e| e.kind == "owner.answered")
        .expect("the answer is on the timeline");
    assert_eq!(answer.detail["choice"], "yes");
    assert_eq!(answer.detail["by"], by.to_string());
    assert_eq!(answer.detail["note"], "for the demo");
}

#[test]
fn a_persons_no_records_the_answer_and_closes_nothing() {
    let mut sim = Sim::new(EnginePolicy::default());
    let (id, _) = security_incident(&mut sim);
    let decision = sim.run(
        Command::DenyByOwner {
            incident: id,
            by: UserId::new(),
            answer: answer_ref(),
        },
        100,
    );
    assert!(kinds(&decision).is_empty());
    assert!(
        decision
            .writes
            .iter()
            .all(|w| matches!(w, Write::Timeline(e) if e.kind == "owner.answered"))
    );
    assert_eq!(sim.state.active.len(), 1, "the incident stays open");
}

#[test]
fn an_answer_cannot_confirm_an_incident_that_is_not_a_security_event() {
    let mut sim = Sim::new(EnginePolicy::default());
    let disk = Sig::new(HostId::new(), "disk.free", Some("/")).immediate();
    sim.ingest(disk.firing(0), 0);
    let id = sim.only_active().id();
    let err = sim
        .try_run(
            Command::ConfirmByOwner {
                incident: id,
                by: UserId::new(),
                reason: "x".to_owned(),
                answer: answer_ref(),
            },
            100,
        )
        .unwrap_err();
    assert!(matches!(err, CommandError::NotAllowed(_)), "{err:?}");
    assert_eq!(sim.state.active.len(), 1);
}

#[test]
fn a_yes_after_the_incident_was_dismissed_by_hand_is_refused_and_changes_nothing() {
    let mut sim = Sim::new(EnginePolicy::default());
    let (id, port) = security_incident(&mut sim);
    dismiss(&mut sim, id, 50);
    let err = sim
        .try_run(
            Command::ConfirmByOwner {
                incident: id,
                by: UserId::new(),
                reason: "x".to_owned(),
                answer: answer_ref(),
            },
            100,
        )
        .unwrap_err();
    assert!(matches!(err, CommandError::UnknownIncident(_)), "{err:?}");
    let closed = &sim.state.resolved[&port.firing(0).fingerprint()];
    assert_eq!(
        closed.resolved_at(),
        Some(at(50)),
        "the first dismissal stands"
    );
}

fn model_says_expected() -> domovoi_core::TriageReport {
    serde_json::from_value(serde_json::json!({
        "headline": "Expected: you opened it",
        "summary": "The owner said so.",
        "cause": "The owner.",
        "verdict": "EXPECTED",
        "next_step": "None.",
        "details": "the model's reasoning",
    }))
    .unwrap()
}

/// The report the incident stores when `Command::AttachTriage` carries the model's EXPECTED.
fn attached_report(sim: &mut Sim, id: IncidentId) -> domovoi_core::TriageReport {
    let decision = sim.run(
        Command::AttachTriage {
            incident: id,
            outcome: domovoi_core::TriageOutcome::Report(model_says_expected()),
            tokens: std::collections::BTreeMap::new(),
            seen_until: None,
        },
        200,
    );
    decision
        .writes
        .iter()
        .find_map(|w| match w {
            Write::Timeline(e) if e.kind == "triage.report" => {
                match serde_json::from_value(e.detail.clone()) {
                    Ok(domovoi_core::TriageOutcome::Report(report)) => Some(report),
                    _ => None,
                }
            }
            _ => None,
        })
        .expect("the report is on the timeline")
}

#[test]
fn a_report_attached_after_the_persons_yes_is_expected_and_without_it_is_not() {
    let mut sim = Sim::new(EnginePolicy::default());
    let (id, port) = security_incident(&mut sim);
    let confirmed = sim.run(
        Command::ConfirmByOwner {
            incident: id,
            by: UserId::new(),
            reason: "Confirmed in the investigation".to_owned(),
            answer: answer_ref(),
        },
        100,
    );
    sim.state.triaged = Some(sim.state.resolved[&port.firing(0).fingerprint()].clone());

    // Without the answer on the timeline, the model's EXPECTED is withheld.
    let report = attached_report(&mut sim, id);
    assert_eq!(report.verdict, Verdict::ActionNeeded);
    assert!(report.headline.starts_with("Needs a person"));

    // With it, the report is rewritten from the person's answer.
    sim.state.timeline = confirmed
        .writes
        .iter()
        .filter_map(|w| match w {
            Write::Timeline(e) => Some(e.clone()),
            _ => None,
        })
        .collect();
    let report = attached_report(&mut sim, id);
    assert_eq!(report.verdict, Verdict::Expected);
    assert!(
        report
            .cause
            .starts_with("You confirmed you made this change")
    );
    assert_eq!(report.next_step, "Nothing to do.");
}
