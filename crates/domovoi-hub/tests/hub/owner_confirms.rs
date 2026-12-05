//! A person's pick on a security event's confirmation question, over the API: "yes" dismisses
//! the incident as expected exactly once, "no" leaves it open, a stale question changes
//! nothing, and the model alone still cannot call the event expected.

use axum::http::{Method, StatusCode};
use domovoi_core::ports::IncidentRepo;
use domovoi_core::{
    CheckKey, Incident, IncidentStatus, OperationId, Severity, Signal, SignalClass, SourceKind,
    StepId, StepIntent, StepKind, StepOutcome, TargetKey, TriageOutcome, TriageReport, Verdict,
};
use domovoi_engine::operations::NewStep;
use jiff::SignedDuration;
use serde_json::{Value, json};

use crate::api_harness::{Api, Login, api_with_operations};

const QUESTION: &str = "Did you open port 3000 on this host?";

async fn security_incident(a: &Api) -> Incident {
    let signal = Signal::firing(
        SourceKind::Agent,
        a.nas.id,
        CheckKey::parse("security.new_port").unwrap(),
        Some(TargetKey::parse("0.0.0.0:3000/tcp").unwrap()),
        Severity::Warning,
        "new listener".to_owned(),
        a.now(),
    )
    .with_class(SignalClass::Immediate);
    a.manager.ingest(vec![signal.clone()]).await.unwrap();
    IncidentRepo::find_active_by_fingerprint(&*a.store, &signal.fingerprint())
        .await
        .unwrap()
        .unwrap()
}

/// An investigation of `incident` with one open question, a confirmation one or a plain one.
async fn asking(a: &Api, incident: &Incident, confirm: bool) -> (OperationId, StepId) {
    // The harness links operations to its own incident only, so this one is seeded here.
    let seed = domovoi_engine::operations::OperationSeed {
        kind: domovoi_core::OperationKind::Investigate,
        goal: "Investigate: new listener".to_owned(),
        pinned: vec![domovoi_core::PinnedSubject {
            host: a.nas.id,
            check: incident.check().clone(),
            target: incident.target().cloned(),
        }],
        incidents: vec![incident.id()],
        parent: None,
        budgets: None,
        first_steps: Vec::new(),
        effects: Vec::new(),
        actor: domovoi_core::Actor::System("tests".to_owned()),
    };
    let op = a.ops().create(seed).await.unwrap();
    let question = StepId::new();
    let expires_at = a.now() + SignedDuration::from_hours(24);
    let text = QUESTION.to_owned();
    let intent = if confirm {
        StepIntent::ConfirmQuestion { text, expires_at }
    } else {
        StepIntent::Question { text, expires_at }
    };
    a.ops()
        .propose(
            op,
            vec![NewStep {
                id: question,
                kind: StepKind::Question,
                phase: "ask".to_owned(),
                parent: None,
                intent,
            }],
            Vec::new(),
        )
        .await
        .unwrap();
    (op, question)
}

async fn answer(
    a: &Api,
    login: &Login,
    op: OperationId,
    question: StepId,
    body: Value,
) -> crate::api_harness::Reply {
    a.send(
        Method::POST,
        &format!("/api/v1/operations/{op}/steps/{question}/answer"),
        Some(login),
        Some(body),
    )
    .await
}

async fn stored(a: &Api, incident: &Incident) -> Incident {
    IncidentRepo::get(&*a.store, incident.id())
        .await
        .unwrap()
        .unwrap()
}

async fn timeline_kinds(a: &Api, incident: &Incident) -> Vec<String> {
    IncidentRepo::timeline(&*a.store, incident.id())
        .await
        .unwrap()
        .into_iter()
        .map(|entry| entry.kind)
        .collect()
}

#[tokio::test]
async fn a_yes_by_a_person_dismisses_the_security_event_as_expected_with_one_audit_entry() {
    let a = api_with_operations().await;
    let login = a.admin().await;
    let incident = security_incident(&a).await;
    let (op, question) = asking(&a, &incident, true).await;

    let reply = answer(
        &a,
        &login,
        op,
        question,
        json!({"choice": "yes", "text": "for the demo"}),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    assert_eq!(reply.body["effect"], "dismissed");

    let closed = stored(&a, &incident).await;
    assert_eq!(closed.status(), IncidentStatus::Resolved);
    assert_eq!(closed.verdict(), Some(Verdict::Expected));
    let kinds = timeline_kinds(&a, &incident).await;
    assert_eq!(kinds.iter().filter(|k| *k == "human.dismissed").count(), 1);
    assert_eq!(kinds.iter().filter(|k| *k == "owner.answered").count(), 1);
    let timeline = IncidentRepo::timeline(&*a.store, incident.id())
        .await
        .unwrap();
    let dismissed = timeline
        .iter()
        .find(|e| e.kind == "human.dismissed")
        .unwrap();
    let reason = dismissed.detail["reason"].as_str().unwrap();
    assert!(
        reason.starts_with("Confirmed by admin in the investigation: \"for the demo"),
        "{reason}"
    );

    let audit = a.audit_events("incident.dismissed").await;
    assert_eq!(audit.len(), 1, "one audit entry");
    assert_eq!(audit[0].subject, format!("incident:{}", incident.id()));
    assert_eq!(audit[0].detail["operation"], op.to_string());
    assert_eq!(audit[0].detail["question"], question.to_string());
    assert_eq!(audit[0].detail["reason"], reason);

    // The question is answered: the operation no longer waits.
    let snapshot = a
        .state
        .deps()
        .operation_repo
        .load(op)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        snapshot.step(question).unwrap().progress.outcome,
        StepOutcome::Succeeded
    );
}

#[tokio::test]
async fn a_yes_without_a_note_records_the_question_in_the_reason() {
    let a = api_with_operations().await;
    let login = a.admin().await;
    let incident = security_incident(&a).await;
    let (op, question) = asking(&a, &incident, true).await;
    let reply = answer(&a, &login, op, question, json!({"choice": "yes"})).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    let timeline = IncidentRepo::timeline(&*a.store, incident.id())
        .await
        .unwrap();
    let reason = timeline
        .iter()
        .find(|e| e.kind == "human.dismissed")
        .unwrap()
        .detail["reason"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        reason,
        format!("Confirmed by admin in the investigation: \"{QUESTION}\"")
    );
}

#[tokio::test]
async fn a_no_records_the_answer_and_leaves_the_incident_open() {
    let a = api_with_operations().await;
    let login = a.admin().await;
    let incident = security_incident(&a).await;
    let (op, question) = asking(&a, &incident, true).await;
    let reply = answer(&a, &login, op, question, json!({"choice": "no"})).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    assert_eq!(reply.body["effect"], "escalated");
    assert_ne!(
        stored(&a, &incident).await.status(),
        IncidentStatus::Resolved
    );
    let kinds = timeline_kinds(&a, &incident).await;
    assert!(kinds.contains(&"owner.answered".to_owned()));
    assert!(!kinds.contains(&"human.dismissed".to_owned()));
    assert!(a.audit_events("incident.dismissed").await.is_empty());
}

#[tokio::test]
async fn a_question_on_a_plain_form_cannot_take_a_pick() {
    let a = api_with_operations().await;
    let login = a.admin().await;
    let incident = security_incident(&a).await;
    let (op, question) = asking(&a, &incident, false).await;
    let reply = answer(&a, &login, op, question, json!({"choice": "yes"})).await;
    assert_eq!(reply.status, StatusCode::CONFLICT, "{}", reply.text);
    assert_ne!(
        stored(&a, &incident).await.status(),
        IncidentStatus::Resolved
    );
    assert!(a.audit_events("incident.dismissed").await.is_empty());
}

#[tokio::test]
async fn a_stale_question_after_a_manual_dismiss_changes_nothing() {
    let a = api_with_operations().await;
    let login = a.admin().await;
    let incident = security_incident(&a).await;
    let (op, question) = asking(&a, &incident, true).await;
    let dismissed = a
        .post(
            &format!("/api/v1/incidents/{}/dismiss", incident.id()),
            &login,
            json!({"reason": "it was me", "ignore_for_minutes": null}),
        )
        .await;
    assert_eq!(
        dismissed.status,
        StatusCode::NO_CONTENT,
        "{}",
        dismissed.text
    );

    let reply = answer(&a, &login, op, question, json!({"choice": "yes"})).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    assert_eq!(reply.body["effect"], "closed");
    let kinds = timeline_kinds(&a, &incident).await;
    assert_eq!(kinds.iter().filter(|k| *k == "human.dismissed").count(), 1);
    assert!(!kinds.contains(&"owner.answered".to_owned()));
    assert_eq!(
        a.audit_events("incident.dismissed").await.len(),
        1,
        "only the manual one"
    );
}

#[tokio::test]
async fn a_written_answer_to_a_confirmation_question_dismisses_nothing() {
    let a = api_with_operations().await;
    let login = a.admin().await;
    let incident = security_incident(&a).await;
    let (op, question) = asking(&a, &incident, true).await;
    let reply = answer(&a, &login, op, question, json!({"text": "yes i did"})).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    assert_ne!(
        stored(&a, &incident).await.status(),
        IncidentStatus::Resolved
    );
    assert!(a.audit_events("incident.dismissed").await.is_empty());
}

#[tokio::test]
async fn the_pending_question_says_it_is_a_confirmation_and_the_answer_is_shown_after() {
    let a = api_with_operations().await;
    let login = a.admin().await;
    let incident = security_incident(&a).await;
    let (op, question) = asking(&a, &incident, true).await;
    let before = a.get(&format!("/api/v1/operations/{op}"), &login).await;
    assert_eq!(
        before.body["operation"]["question"]["confirm"], true,
        "{}",
        before.text
    );
    assert!(before.body["operation"]["answer"].is_null());
    answer(
        &a,
        &login,
        op,
        question,
        json!({"choice": "no", "text": "not me"}),
    )
    .await;
    let after = a.get(&format!("/api/v1/operations/{op}"), &login).await;
    assert_eq!(
        after.body["operation"]["answer"]["choice"], "no",
        "{}",
        after.text
    );
    assert_eq!(
        after.body["operation"]["answer"]["text"],
        "No, I didn't do this: not me"
    );
    assert_eq!(after.body["operation"]["answer"]["question"], QUESTION);
}

#[tokio::test]
async fn a_report_written_before_the_yes_shows_the_owners_decision_and_no_needs_a_person_text() {
    let a = api_with_operations().await;
    let login = a.admin().await;
    let incident = security_incident(&a).await;
    a.advance(SignedDuration::from_secs(60));
    a.manager
        .attach_triage(
            incident.id(),
            TriageOutcome::Report(TriageReport {
                verdict: Verdict::ActionNeeded,
                headline: "New listener on port 3000".to_owned(),
                summary: "Something opened port 3000.".to_owned(),
                cause: "Not established.".to_owned(),
                evidence: Vec::new(),
                next_step: "Check who opened it.".to_owned(),
                manual_steps: Vec::new(),
                proposals: Vec::new(),
                details: String::new(),
                related: None,
            }),
            std::collections::BTreeMap::new(),
        )
        .await
        .unwrap();
    let (op, question) = asking(&a, &incident, true).await;
    a.advance(SignedDuration::from_secs(60));
    let reply = answer(&a, &login, op, question, json!({"choice": "yes"})).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);

    let page = a
        .get(&format!("/api/v1/incidents/{}", incident.id()), &login)
        .await;
    let card = &page.body["card"];
    let headline = card["headline"].as_str().unwrap();
    assert!(headline.contains("Expected: "), "{headline}");
    assert!(!headline.contains("Needs a person"), "{headline}");
    assert_eq!(card["next_step"], "Nothing to do.");
    assert_eq!(page.body["report"]["verdict"], "EXPECTED");
    assert!(
        page.body["report"]["cause"]
            .as_str()
            .unwrap()
            .starts_with("You confirmed you made this change")
    );
}
