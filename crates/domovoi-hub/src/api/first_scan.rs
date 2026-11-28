//! The review of a new host's first scan: what it found, grouped by kind, and a person's
//! decision about each finding.
//!
//! A person decides through the normal session, with the CSRF check every mutating call has:
//! "problem" keeps the incident (it is triaged as usual) and "expected" makes it a known
//! condition and closes it. Nothing here approves an action.

use std::net::SocketAddr;

use axum::Json;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::{HeaderMap, StatusCode};
use domovoi_core::FirstScanClass;
use domovoi_core::ports::AdminWrite;
use domovoi_core::{IncidentId, IncidentStatus};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;

use super::audit_note::{decide, note};
use super::dismissal::rule_for;
use super::dto::IncidentSummary;
use super::error::{ApiError, ErrorBody};
use super::operation_errors::command;
use super::{ApiState, Authed, host_named, rules};
use crate::auth::proxy;
use crate::services::first_scan::{self as review, Decision, Finding};

/// One finding of the first scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct FirstScanFindingDto {
    /// The incident, with its title, severity and status.
    pub incident: IncidentSummary,
    /// `real`, `history` or `known`; findings listed here are `real` or `history`.
    pub class: String,
    /// True while nobody has decided about it.
    pub waiting: bool,
    /// `problem` or `expected` once decided.
    pub decision: Option<String>,
    /// When it was decided.
    pub decided_at: Option<String>,
    /// The reason given with an `expected` decision.
    pub note: Option<String>,
}

/// Findings of one kind, worst first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct FirstScanGroupDto {
    /// `real` (needs a decision each) or `history` (events that already happened).
    pub class: String,
    /// The findings.
    pub findings: Vec<FirstScanFindingDto>,
}

/// A known condition the hub made for the host from what it found when it started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct FirstScanKnownDto {
    /// The rule's id, for the Known conditions page.
    pub rule_id: String,
    /// The check, `security.new_port` for a listener or `container.new` for a container.
    pub check: String,
    /// The listener or container.
    pub target: Option<String>,
    /// The rule's note; it still reads "Found on first run (not reviewed)" until reviewed.
    pub note: String,
    /// True once somebody edited the note or marked it expected.
    pub reviewed: bool,
    /// True when the agent lost its state and started over, so the rule was made again.
    pub rebaselined: bool,
    /// When the rule was made.
    pub created_at: Option<String>,
}

/// What a host's first scan found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct FirstScanReviewDto {
    /// The host's name.
    pub host: String,
    /// Findings nobody has decided about yet.
    pub waiting: u32,
    /// Real findings first, then history; a group with no findings is left out.
    pub groups: Vec<FirstScanGroupDto>,
    /// The listeners and containers accepted as known conditions; they stay listed.
    pub known: Vec<FirstScanKnownDto>,
    /// How many of `known` nobody has reviewed.
    pub known_unreviewed: u32,
}

fn finding_dto(finding: &Finding) -> FirstScanFindingDto {
    FirstScanFindingDto {
        incident: IncidentSummary::from(&finding.incident),
        class: finding.class.name().to_owned(),
        waiting: finding.waiting(),
        decision: finding.decision.map(|d| match d {
            Decision::Problem => "problem".to_owned(),
            Decision::Expected => "expected".to_owned(),
        }),
        decided_at: finding.decided_at.map(|at| at.to_string()),
        note: finding.note.clone(),
    }
}

/// What the host's first scan found: findings by kind and the known conditions accepted.
#[utoipa::path(
    get, path = "/api/v1/hosts/{name}/first-scan", operation_id = "get_first_scan", tag = "hosts",
    params(("name" = String, Path, description = "Host name")),
    responses(
        (status = 200, description = "The review", body = FirstScanReviewDto),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "No such host", body = ErrorBody),
    )
)]
pub(super) async fn get(
    State(state): State<ApiState>,
    _auth: Authed,
    Path(name): Path<String>,
) -> Result<Json<FirstScanReviewDto>, ApiError> {
    let host = host_named(&state, &name).await?;
    let findings = review::findings(&*state.deps.incidents, host.id).await?;
    let waiting = findings.iter().filter(|f| f.waiting()).count();
    let mut groups = Vec::new();
    for class in [FirstScanClass::Real, FirstScanClass::History] {
        let in_class: Vec<FirstScanFindingDto> = findings
            .iter()
            .filter(|f| f.class == class)
            .map(finding_dto)
            .collect();
        if !in_class.is_empty() {
            groups.push(FirstScanGroupDto {
                class: class.name().to_owned(),
                findings: in_class,
            });
        }
    }
    let rules = review::known_conditions(&*state.deps.acks, host.id).await?;
    let known: Vec<FirstScanKnownDto> = rules
        .iter()
        .map(|rule| FirstScanKnownDto {
            rule_id: rule.id.to_string(),
            check: rule.check.as_str().to_owned(),
            target: rule.target_pattern.as_ref().map(ToString::to_string),
            note: rule.note.clone(),
            reviewed: !review::unreviewed(rule),
            rebaselined: rule.created_by.as_deref()
                == Some(domovoi_core::first_scan::REBASELINE_AUTHOR),
            created_at: rule.created_at.map(|at| at.to_string()),
        })
        .collect();
    Ok(Json(FirstScanReviewDto {
        host: host.name.to_string(),
        waiting: u32::try_from(waiting).unwrap_or(u32::MAX),
        known_unreviewed: u32::try_from(known.iter().filter(|k| !k.reviewed).count())
            .unwrap_or(u32::MAX),
        groups,
        known,
    }))
}

/// A person's decision about one first-scan finding.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, ToSchema)]
pub struct FirstScanDecisionRequest {
    /// `problem` keeps the incident; `expected` makes it a known condition and closes it.
    pub decision: String,
    /// Why it is expected, 1 to 500 characters. Required for `expected`.
    #[serde(default)]
    pub note: Option<String>,
    /// For `expected`: minutes until the known condition ends; absent means it never does.
    #[serde(default)]
    pub expires_in_minutes: Option<u32>,
    /// The admin's password, typed again. Needed for `expected` on a security check or
    /// `kernel.errors`, as creating such a known condition always is.
    #[serde(default)]
    pub password: Option<String>,
}

/// Decides whether a first-scan finding is a problem or expected.
#[utoipa::path(
    post, path = "/api/v1/incidents/{id}/first-scan-decision", operation_id = "decide_first_scan",
    tag = "incidents",
    params(("id" = String, Path, description = "Incident id")),
    request_body = FirstScanDecisionRequest,
    responses(
        (status = 204, description = "Recorded"),
        (status = 400, description = "Unknown decision, a missing or too long note, or a target a rule cannot match", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 403, description = "A security check needs the password", body = ErrorBody),
        (status = 404, description = "No such incident, or it is already over", body = ErrorBody),
        (status = 409, description = "Not found on a first scan, or already decided", body = ErrorBody),
        (status = 429, description = "Too many wrong passwords", body = ErrorBody),
    )
)]
pub(super) async fn decide_finding(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Authed(current): Authed,
    Path(id): Path<String>,
    Json(req): Json<FirstScanDecisionRequest>,
) -> Result<StatusCode, ApiError> {
    let id: IncidentId = id.parse().map_err(|_| ApiError::NotFound)?;
    let incident = state
        .deps
        .incidents
        .get(id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if !incident.first_scan() {
        return Err(ApiError::Conflict(
            "this incident was not found on a first scan".to_owned(),
        ));
    }
    let already = review::findings(&*state.deps.incidents, incident.host())
        .await?
        .into_iter()
        .any(|f| f.incident.id() == id && f.decision.is_some());
    if already {
        return Err(ApiError::Conflict(
            "this finding is already decided".to_owned(),
        ));
    }
    let actor = format!("user:{}", current.user.id);
    match req.decision.as_str() {
        "problem" => {
            state
                .deps
                .manager
                .review_first_scan(id, current.user.id)
                .await
                .map_err(command)?;
        }
        "expected" => {
            let reason = req.note.as_deref().map(str::trim).unwrap_or_default();
            if reason.is_empty() || reason.chars().count() > rules::MAX_NOTE_CHARS {
                return Err(ApiError::BadRequest(format!(
                    "the note must have 1 to {} characters",
                    rules::MAX_NOTE_CHARS
                )));
            }
            let minutes = req.expires_in_minutes.unwrap_or(0);
            if minutes > rules::MAX_EXPIRY_MINUTES {
                return Err(ApiError::BadRequest(format!(
                    "minutes must be between 0 and {}",
                    rules::MAX_EXPIRY_MINUTES
                )));
            }
            if incident.status() == IncidentStatus::Resolved {
                return Err(ApiError::NotFound);
            }
            let ip = proxy::client_ip(peer, &headers, &state.auth.web().trusted_proxies);
            let rule = rule_for(
                &state,
                &current,
                &incident,
                minutes,
                reason,
                ip,
                req.password.as_deref(),
            )
            .await?;
            rules::put_rule_audited(&state, &current, &rule).await?;
            state
                .deps
                .manager
                .dismiss(id, current.user.id, reason.to_owned())
                .await
                .map_err(command)?;
        }
        other => {
            return Err(ApiError::BadRequest(format!(
                "unknown decision `{other}`; use `problem` or `expected`"
            )));
        }
    }
    note(
        &state,
        actor,
        "first_scan.decided",
        format!("incident:{id}"),
        json!({
            "decision": req.decision,
            "check": incident.check().as_str(),
            "host": incident.host().to_string(),
            "note": req.note.as_deref().map(str::trim),
        }),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// What the bulk review of the known conditions changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct AcceptKnownResponse {
    /// How many known conditions were marked as reviewed and expected.
    pub accepted: u32,
}

/// What to write on the known conditions that are marked expected together.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, ToSchema)]
pub struct AcceptKnownRequest {
    /// The new note, 1 to 500 characters; absent uses `Expected: reviewed on first scan`.
    #[serde(default)]
    pub note: Option<String>,
}

/// Marks every unreviewed listener and container of a host as expected. Only the known group
/// can be decided together; real findings and history need a decision each.
#[utoipa::path(
    post, path = "/api/v1/hosts/{name}/first-scan/accept-known",
    operation_id = "accept_first_scan_known", tag = "hosts",
    params(("name" = String, Path, description = "Host name")),
    request_body = AcceptKnownRequest,
    responses(
        (status = 200, description = "How many were marked", body = AcceptKnownResponse),
        (status = 400, description = "The note is too long", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "No such host", body = ErrorBody),
    )
)]
pub(super) async fn accept_known(
    State(state): State<ApiState>,
    Authed(current): Authed,
    Path(name): Path<String>,
    Json(req): Json<AcceptKnownRequest>,
) -> Result<Json<AcceptKnownResponse>, ApiError> {
    let host = host_named(&state, &name).await?;
    let text = req
        .note
        .as_deref()
        .map_or("Expected: reviewed on first scan", str::trim);
    if text.is_empty() || text.chars().count() > rules::MAX_NOTE_CHARS {
        return Err(ApiError::BadRequest(format!(
            "the note must have 1 to {} characters",
            rules::MAX_NOTE_CHARS
        )));
    }
    let mut accepted = 0_u32;
    for rule in review::known_conditions(&*state.deps.acks, host.id).await? {
        if !review::unreviewed(&rule) {
            continue;
        }
        let mut reviewed = rule.clone();
        reviewed.note = text.to_owned();
        decide(
            &state,
            AdminWrite::PutAckRule(reviewed),
            current.user.id,
            "ack_rule.reviewed",
            format!("ack_rule:{}", rule.id),
            json!({ "check": rule.check.as_str(), "note": text, "host": host.name.to_string() }),
        )
        .await?;
        accepted += 1;
    }
    Ok(Json(AcceptKnownResponse { accepted }))
}
