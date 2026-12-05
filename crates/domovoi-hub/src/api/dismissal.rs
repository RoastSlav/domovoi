//! Whether a dismissal still describes an incident, and which known condition it made.

use std::net::IpAddr;

use domovoi_core::ports::IncidentTimelineEntry;
use domovoi_core::triage::is_security_check;
use domovoi_core::{AckRule, AckRuleId, Incident, IncidentStatus, TargetPattern};
use jiff::SignedDuration;

use super::ApiState;
use super::error::ApiError;

/// The known condition a dismissal with a period creates, for `incident`: its host, check
/// and target, silenced for `minutes` (0 means always). For a security check or
/// `kernel.errors` it asks for the admin's password again, as creating such a rule does.
pub(super) async fn rule_for(
    state: &ApiState,
    actor: &crate::auth::Current,
    incident: &Incident,
    minutes: u32,
    reason: &str,
    ip: IpAddr,
    password: Option<&str>,
) -> Result<AckRule, ApiError> {
    // A target key allows `*` anywhere, a rule pattern only at the ends, so the target of
    // this incident may not be expressible. Silencing more than this one condition is not
    // what the dialog promises, so the dismiss is refused.
    if incident
        .target()
        .is_some_and(|target| target.as_str().contains('*'))
    {
        return Err(ApiError::BadRequest(
            "the target contains `*`, which a rule cannot match exactly; dismiss with no period, \
             or add the rule yourself with POST /api/v1/ack-rules"
                .to_owned(),
        ));
    }
    if super::rules_scope::is_guarded(incident.check()) {
        super::rules_scope::require_password(state, actor, ip, password).await?;
    }
    let now = state.deps.clock.now();
    let expires_at = match minutes {
        0 => None,
        mins => Some(
            now.checked_add(SignedDuration::from_mins(i64::from(mins)))
                .map_err(|e| ApiError::BadRequest(e.to_string()))?,
        ),
    };
    Ok(AckRule {
        id: AckRuleId::new(),
        host: Some(incident.host()),
        check: incident.check().clone(),
        target_pattern: incident
            .target()
            .map(|target| TargetPattern::parse(target.as_str()))
            .transpose()
            .map_err(|e| ApiError::internal("target pattern", e))?,
        predicates: Vec::new(),
        note: reason.to_owned(),
        expires_at,
        created_at: Some(now),
        created_by: Some(actor.user.username.clone()),
    })
}

/// Writes the audit row for a dismissal, with or without a rule: who, which incident and
/// the reason; `ignore_for_minutes` is null when no rule was made (0 means a rule that
/// never expires). A dismissal that makes a rule also leaves `ack_rule.created`.
pub(super) async fn audit_dismissed(
    state: &ApiState,
    actor: &crate::auth::Current,
    incident: &Incident,
    request: &super::dto::DismissRequest,
) {
    audit_dismissed_via(state, actor, incident, request, None).await;
}

/// [`audit_dismissed`] for a dismissal that an answer to an investigation's question made:
/// `via` names the operation and the question.
pub(super) async fn audit_dismissed_via(
    state: &ApiState,
    actor: &crate::auth::Current,
    incident: &Incident,
    request: &super::dto::DismissRequest,
    via: Option<(&str, &str)>,
) {
    let mut detail = serde_json::json!({
        "reason": request.reason.trim(),
        "ignore_for_minutes": request.ignore_for_minutes,
        "check": incident.check().as_str(),
        "host": incident.host().to_string(),
    });
    if let Some((operation, question)) = via {
        detail["operation"] = operation.into();
        detail["question"] = question.into();
    }
    super::audit_note::note(
        state,
        format!("user:{}", actor.user.id),
        "incident.dismissed",
        format!("incident:{}", incident.id()),
        detail,
    )
    .await;
}

/// The newest known condition made for a dismissed incident: same host and check, and a
/// target pattern equal to the incident's target. A dismissal without a period makes none.
/// Once the incident has reopened, the dismissal no longer describes it: it is named only
/// while its rule still applies, and never for a security event, which is a new one.
pub(super) async fn dismissed_rule(
    state: &ApiState,
    incident: &Incident,
    timeline: &[IncidentTimelineEntry],
) -> Result<Option<String>, ApiError> {
    let Some(dismissed) = timeline
        .iter()
        .rposition(|entry| entry.kind == "human.dismissed")
    else {
        return Ok(None);
    };
    let reopened = timeline[dismissed..].iter().any(|entry| {
        entry.kind == "status.changed"
            && serde_json::from_value::<IncidentStatus>(entry.detail["from"].clone())
                .is_ok_and(|from| from == IncidentStatus::Resolved)
    });
    if reopened && is_security_check(incident.check()) {
        return Ok(None);
    }
    let now = state.deps.clock.now();
    let target = incident.target().map(|t| t.as_str().to_owned());
    Ok(state
        .deps
        .acks
        .list_rules()
        .await?
        .into_iter()
        .filter(|rule| {
            rule.host == Some(incident.host())
                && rule.check == *incident.check()
                && rule.target_pattern.as_ref().map(ToString::to_string) == target
        })
        .max_by_key(|rule| rule.created_at)
        .filter(|rule| !reopened || rule.expires_at.is_none_or(|at| now < at))
        .map(|rule| rule.id.to_string()))
}
