//! Links between incidents: confirming the cause triage proposed, undoing a link, and
//! making a proposed relation the owner's.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use domovoi_core::IncidentId;

use super::audit_note::note;
use super::dto_knowledge::RelationDto;
use super::error::{ApiError, ErrorBody};
use super::knowledge::command_error;
use super::operation_errors::command;
use super::{ApiState, Authed};

fn parse_id(id: &str) -> Result<IncidentId, ApiError> {
    id.parse().map_err(|_| ApiError::NotFound)
}

/// How to undo a link.
#[derive(Debug, Default, serde::Deserialize, utoipa::ToSchema)]
pub struct UnlinkRequest {
    /// Also withdraw the owner's relation that made the link, so it links nothing again.
    #[serde(default)]
    pub remove_relation: bool,
}

/// Confirms the cause triage proposed: the incident follows it and goes quiet, and the
/// relation proposed with it becomes the owner's.
#[utoipa::path(
    post, path = "/api/v1/incidents/{id}/link/confirm", operation_id = "confirm_incident_link",
    tag = "incidents",
    params(("id" = String, Path, description = "The incident that follows")),
    responses(
        (status = 204, description = "Linked"),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "No active incident", body = ErrorBody),
        (status = 409, description = "Nothing to confirm, or its cause resolved", body = ErrorBody),
    )
)]
pub(super) async fn confirm_link(
    State(state): State<ApiState>,
    auth: Authed,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    state
        .services()
        .incidents
        .confirm_link(&auth.caller(), parse_id(&id)?)
        .await
        .map_err(command)?;
    note(
        &state,
        format!("user:{}", auth.0.user.id),
        "incident.link_confirmed",
        format!("incident:{id}"),
        serde_json::Value::Null,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// Says the incident is not caused by the one it follows, or turns down the proposed cause.
#[utoipa::path(
    post, path = "/api/v1/incidents/{id}/unlink", operation_id = "unlink_incident",
    tag = "incidents",
    params(("id" = String, Path, description = "The incident that follows, or would")),
    request_body = UnlinkRequest,
    responses(
        (status = 204, description = "Unlinked"),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "No active incident", body = ErrorBody),
        (status = 409, description = "It follows nothing", body = ErrorBody),
    )
)]
pub(super) async fn unlink(
    State(state): State<ApiState>,
    auth: Authed,
    Path(id): Path<String>,
    Json(req): Json<UnlinkRequest>,
) -> Result<StatusCode, ApiError> {
    state
        .services()
        .incidents
        .unlink(&auth.caller(), parse_id(&id)?, req.remove_relation)
        .await
        .map_err(command)?;
    note(
        &state,
        format!("user:{}", auth.0.user.id),
        "incident.unlinked",
        format!("incident:{id}"),
        serde_json::json!({ "remove_relation": req.remove_relation }),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// Makes a relation someone else stated, such as one triage proposed, the owner's own; it
/// then links incidents about its two ends.
#[utoipa::path(
    post, path = "/api/v1/knowledge/relations/{id}/accept", operation_id = "accept_relation",
    tag = "knowledge",
    params(("id" = String, Path, description = "The relation id")),
    responses(
        (status = 200, description = "The owner's relation", body = RelationDto),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "No such relation", body = ErrorBody),
        (status = 409, description = "Not live, or someone changed it meanwhile", body = ErrorBody),
    )
)]
pub(super) async fn accept_relation(
    State(state): State<ApiState>,
    auth: Authed,
    Path(id): Path<String>,
) -> Result<Json<RelationDto>, ApiError> {
    let id = super::knowledge::parse_id(&id)?;
    let relation = state
        .services()
        .knowledge
        .accept_relation(&auth.caller(), id)
        .await
        .map_err(command_error)?;
    Ok(Json(RelationDto::new(&relation, state.deps.clock.now())))
}
