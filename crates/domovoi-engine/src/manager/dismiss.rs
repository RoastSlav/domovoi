//! Dismissing an incident: a human says the condition is not a real problem, so the
//! incident closes now and its verdict is `Expected`.
//!
//! The hub creates the ack rule for the check after the dismiss, so this decision writes
//! only the incident and its timeline.

use domovoi_core::ports::IncidentTimelineEntry;
use domovoi_core::triage::{OWNER_ANSWERED_KIND, answer_detail, is_security_check};
use domovoi_core::{
    AnswerChoice, IncidentChange, IncidentEvent, IncidentId, UserId, Verdict, apply,
};
use jiff::Timestamp;
use serde_json::json;

use super::command::{CommandError, OwnerAnswerRef};
use super::decide::{Decision, State, Write};
use super::fold::status_name;
use crate::events::{DomainEvent, EventKind};
use crate::policy::EnginePolicy;

/// Closes `incident` on behalf of `by`, recording `reason` in its timeline and setting the
/// verdict to `Expected`, so grouping files the incident under "being handled". The status
/// change publishes `IncidentResolved` like any other resolution, so cards, digests and
/// chat see it close.
pub(crate) fn dismiss(
    state: &State,
    incident: IncidentId,
    by: UserId,
    reason: &str,
    policy: &EnginePolicy,
    now: Timestamp,
) -> Result<Decision, CommandError> {
    let mut found = state
        .active
        .iter()
        .find(|i| i.id() == incident)
        .map(|i| domovoi_core::Incident::clone(i))
        .ok_or(CommandError::UnknownIncident(incident))?;
    let changes = apply(
        &mut found,
        IncidentEvent::Dismiss { by },
        &policy.incident,
        now,
    )
    .map_err(|err| CommandError::NotAllowed(err.to_string()))?;
    found.set_verdict(Some(Verdict::Expected));
    let mut out = Decision::default();
    out.writes.push(Write::UpdateIncident(found.clone()));
    out.writes.push(Write::Timeline(IncidentTimelineEntry {
        incident,
        at: now,
        kind: "human.dismissed".to_owned(),
        summary: format!("dismissed by user:{by}: {reason}"),
        detail: json!({ "by": by.to_string(), "reason": reason }),
    }));
    let Some(IncidentChange::StatusChanged { from, to }) = changes.first() else {
        return Ok(out);
    };
    out.writes.push(Write::Timeline(IncidentTimelineEntry {
        incident,
        at: now,
        kind: "status.changed".to_owned(),
        summary: format!("{} → {}", status_name(*from), status_name(*to)),
        detail: json!({ "from": *from, "to": *to }),
    }));
    out.events
        .push(DomainEvent::new(EventKind::IncidentResolved, &found, true));
    Ok(out)
}

/// The timeline entry that records a person's answer to the confirmation question.
fn owner_entry(
    incident: IncidentId,
    now: Timestamp,
    choice: AnswerChoice,
    by: UserId,
    answer: &OwnerAnswerRef,
) -> IncidentTimelineEntry {
    IncidentTimelineEntry {
        incident,
        at: now,
        kind: OWNER_ANSWERED_KIND.to_owned(),
        summary: format!(
            "user:{by} answered \"{}\" in the investigation",
            choice.words()
        ),
        detail: answer_detail(
            choice,
            &by.to_string(),
            &answer.operation.to_string(),
            &answer.question.to_string(),
            answer.note.as_deref(),
        ),
    }
}

/// The security incident `incident` as it stands, or why a confirmation cannot apply.
fn security_incident(state: &State, incident: IncidentId) -> Result<(), CommandError> {
    let found = state
        .active
        .iter()
        .find(|i| i.id() == incident)
        .ok_or(CommandError::UnknownIncident(incident))?;
    if is_security_check(found.check()) {
        Ok(())
    } else {
        Err(CommandError::NotAllowed(
            "only a security event can be confirmed by an answer".to_owned(),
        ))
    }
}

/// "Yes, this was me": [`dismiss`] with the answer recorded beside the dismissal, so the
/// report shown afterwards may be rewritten from it. The dismissal is the same one, with the
/// same effects.
pub(crate) fn confirm_by_owner(
    state: &State,
    incident: IncidentId,
    by: UserId,
    reason: &str,
    answer: &OwnerAnswerRef,
    policy: &EnginePolicy,
    now: Timestamp,
) -> Result<Decision, CommandError> {
    security_incident(state, incident)?;
    let mut out = dismiss(state, incident, by, reason, policy, now)?;
    out.writes.push(Write::Timeline(owner_entry(
        incident,
        now,
        AnswerChoice::Yes,
        by,
        answer,
    )));
    Ok(out)
}

/// "No, I didn't do this": the answer goes on the timeline and nothing else changes.
pub(crate) fn deny_by_owner(
    state: &State,
    incident: IncidentId,
    by: UserId,
    answer: &OwnerAnswerRef,
    now: Timestamp,
) -> Result<Decision, CommandError> {
    security_incident(state, incident)?;
    let mut out = Decision::default();
    out.writes.push(Write::Timeline(owner_entry(
        incident,
        now,
        AnswerChoice::No,
        by,
        answer,
    )));
    Ok(out)
}
