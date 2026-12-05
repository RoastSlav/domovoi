//! The confirmation form of `ask_user`: a security event's question the person answers with a
//! pick, never put to anything but a security event.

use domovoi_core::ports::{
    EffectKind, IncidentRepo, LlmResponse, Part, StopReason, Usage, UsageSource,
};
use domovoi_core::{
    Actor, AnswerChoice, Evidence, OperationId, OperationStatus, StepIntent, StepKind, UserId,
};
use domovoi_engine::operations::{DecideError, OperationError};
use serde_json::{Value, json};

use domovoi_testkit::build::open_incident;

use crate::harness::host_id;
use crate::inv::{Inv, InvSetup, add_signal, inv, of_kind, report};

fn asking(input: Value) -> LlmResponse {
    LlmResponse {
        parts: vec![Part::ToolCall {
            id: "q".to_owned(),
            name: "ask_user".to_owned(),
            input,
        }],
        stop: StopReason::ToolUse,
        usage: Usage {
            input_tokens: 10,
            output_tokens: 5,
            cost_micros: Some(10),
            source: UsageSource::Reported,
            cost_source: None,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
        },
    }
}

const QUESTION: &str = "Did you open port 3000 on this host?";

async fn security_world() -> Inv {
    let mut w = inv(InvSetup::default()).await;
    let incident = open_incident(host_id(), "security.new_port", None).unwrap();
    IncidentRepo::insert(&*w.store, &incident).await.unwrap();
    add_signal(&w.store, &incident, Evidence::new(), w.now()).await;
    w.incident = incident;
    w
}

async fn question_of(w: &Inv, op: OperationId) -> domovoi_core::StepId {
    let snapshot = w
        .until(op, |s| !of_kind(s, StepKind::Question).is_empty())
        .await;
    of_kind(&snapshot, StepKind::Question)[0].step.id
}

#[tokio::test]
async fn a_security_events_question_may_use_the_confirmation_form() {
    let w = security_world().await;
    w.llm
        .push_ok(asking(json!({"question": QUESTION, "confirm": true})));
    let op = w.start().await;
    let snapshot = w
        .until(op, |s| !of_kind(s, StepKind::Question).is_empty())
        .await;
    let question = of_kind(&snapshot, StepKind::Question)[0];
    let StepIntent::ConfirmQuestion { text, .. } = &question.step.intent else {
        panic!("a confirmation question, not {:?}", question.step.intent);
    };
    assert_eq!(text, QUESTION);
    assert_eq!(snapshot.operation.status, OperationStatus::WaitingUser);
}

#[tokio::test]
async fn a_question_without_the_form_stays_a_plain_question_on_a_security_event() {
    let w = security_world().await;
    w.llm.push_ok(asking(json!({"question": QUESTION})));
    let op = w.start().await;
    let snapshot = w
        .until(op, |s| !of_kind(s, StepKind::Question).is_empty())
        .await;
    assert!(matches!(
        of_kind(&snapshot, StepKind::Question)[0].step.intent,
        StepIntent::Question { .. }
    ));
}

#[tokio::test]
async fn a_question_on_a_container_incident_cannot_use_the_confirmation_form() {
    let w = inv(InvSetup::default()).await;
    w.llm
        .push_ok(asking(json!({"question": QUESTION, "confirm": true})));
    w.llm.push_text(report());
    let op = w.start().await;
    let snapshot = w.until_closed(op).await;
    assert!(
        of_kind(&snapshot, StepKind::Question).is_empty(),
        "nothing was asked"
    );
    let second = format!("{:?}", w.llm.requests()[1].messages);
    assert!(
        second.contains("the confirmation form is only for security events"),
        "{second}"
    );
}

#[tokio::test]
async fn a_pick_is_recorded_as_the_persons_answer_and_the_model_reads_it() {
    let w = security_world().await;
    w.llm
        .push_ok(asking(json!({"question": QUESTION, "confirm": true})));
    w.llm.push_text(report());
    let op = w.start().await;
    let question = question_of(&w, op).await;
    w.ops
        .answer_confirmation(
            op,
            question,
            AnswerChoice::Yes,
            Some("for the demo"),
            Actor::User(UserId::new()),
        )
        .await
        .unwrap();
    let snapshot = w.until_closed(op).await;

    let note = of_kind(&snapshot, StepKind::Note)
        .into_iter()
        .find_map(|n| match &n.step.intent {
            StepIntent::ConfirmAnswer { text, choice, .. } => Some((text.clone(), *choice)),
            _ => None,
        })
        .expect("the pick is a note");
    assert_eq!(
        note,
        (
            "Yes, this was me: for the demo".to_owned(),
            AnswerChoice::Yes
        )
    );
    let resumed = format!("{:?}", w.llm.requests()[1].messages[0]);
    assert!(
        resumed.contains("Yes, this was me: for the demo"),
        "{resumed}"
    );
    assert_eq!(w.all_effects(op, EffectKind::BuildContext).await.len(), 2);
}

#[tokio::test]
async fn a_pick_cannot_answer_a_plain_question() {
    let w = security_world().await;
    w.llm.push_ok(asking(json!({"question": QUESTION})));
    let op = w.start().await;
    let question = question_of(&w, op).await;
    let err = w
        .ops
        .answer_confirmation(
            op,
            question,
            AnswerChoice::Yes,
            None,
            Actor::User(UserId::new()),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(err, OperationError::Decide(DecideError::Invalid(_))),
        "{err:?}"
    );
}

#[tokio::test]
async fn a_written_answer_still_answers_a_confirmation_question() {
    let w = security_world().await;
    w.llm
        .push_ok(asking(json!({"question": QUESTION, "confirm": true})));
    w.llm.push_text(report());
    let op = w.start().await;
    let question = question_of(&w, op).await;
    w.ops
        .answer(
            op,
            question,
            "Yes, I did.".to_owned(),
            Actor::User(UserId::new()),
        )
        .await
        .unwrap();
    let snapshot = w.until_closed(op).await;
    assert_eq!(snapshot.operation.status, OperationStatus::Succeeded);
}
