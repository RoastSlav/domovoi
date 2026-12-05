//! Advisories, the digest, `/healthz` and `/metrics`.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use domovoi_core::OutboundMessageId;
use domovoi_core::ports::{MessageKind, OutboundMessage};

use super::dto_admin::{AdvisoryDto, DigestHostDto, DigestPreview};
use super::error::{ApiError, ErrorBody};
use super::{ApiState, Authed};
use crate::services::BriefingError;

/// Open advisories, newest first.
#[utoipa::path(
    get, path = "/api/v1/advisories", operation_id = "list_advisories", tag = "system",
    responses(
        (status = 200, description = "Open advisories", body = Vec<AdvisoryDto>),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn advisories(
    State(state): State<ApiState>,
    _auth: Authed,
) -> Result<Json<Vec<AdvisoryDto>>, ApiError> {
    let open = state.deps.advisories.list_open().await?;
    Ok(Json(
        open.iter()
            .map(|a| AdvisoryDto {
                id: a.id.to_string(),
                kind: serde_json::to_value(a.kind)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default(),
                host_id: a.host.map(|h| h.to_string()),
                title: a.title.clone(),
                detail: a.detail.clone(),
                created_at: a.created_at.to_string(),
            })
            .collect(),
    ))
}

/// Today's digest, built now.
pub(crate) async fn build(state: &ApiState) -> Result<DigestPreview, ApiError> {
    let briefing = state
        .services()
        .briefing
        .digest()
        .await
        .map_err(|err| match err {
            BriefingError::Store(err) => ApiError::from(err),
            BriefingError::DayStart(err) => ApiError::internal("digest day start", err),
        })?;
    Ok(DigestPreview {
        date: briefing.date,
        markdown: briefing.markdown,
        next_send_at: briefing.next_send_at.map(|at| at.to_string()),
        hosts: briefing
            .hosts
            .into_iter()
            .map(|host| DigestHostDto {
                host: host.host.to_string(),
                quiet: host.quiet,
                lines: host.lines,
            })
            .collect(),
    })
}

/// Today's digest as it would be sent now.
#[utoipa::path(
    get, path = "/api/v1/digest/preview", operation_id = "preview_digest", tag = "system",
    responses(
        (status = 200, description = "The digest", body = DigestPreview),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn digest_preview(
    State(state): State<ApiState>,
    _auth: Authed,
) -> Result<Json<DigestPreview>, ApiError> {
    Ok(Json(build(&state).await?))
}

/// Sends today's digest now.
#[utoipa::path(
    post, path = "/api/v1/digest/send", operation_id = "send_digest", tag = "system",
    responses(
        (status = 200, description = "Sent", body = DigestPreview),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 502, description = "The chat platform did not take the digest", body = ErrorBody),
        (status = 503, description = "No notifier is configured", body = ErrorBody),
    )
)]
pub(super) async fn digest_send(
    State(state): State<ApiState>,
    _auth: Authed,
) -> Result<Json<DigestPreview>, ApiError> {
    let notifier = state.deps.notifier.clone().ok_or_else(|| {
        ApiError::Unavailable(
            "no notifier is configured (enable [discord] or [telegram], set discord.webhook_url, or add a [notifiers.<name>] table)".to_owned(),
        )
    })?;
    let digest = build(&state).await?;
    let message = OutboundMessage::new(
        MessageKind::Digest,
        OutboundMessageId::new(),
        format!("Daily digest for {}", digest.date),
        digest.markdown.clone(),
        None,
    );
    notifier
        .send(&message)
        .await
        .map_err(|e| ApiError::Delivery(e.to_string()))?;
    Ok(Json(digest))
}

/// Liveness: `ok` while the hub serves requests.
#[utoipa::path(
    get, path = "/healthz", operation_id = "healthz", tag = "system",
    responses((status = 200, description = "Healthy", body = String, content_type = "text/plain"))
)]
pub(super) async fn healthz() -> &'static str {
    "ok"
}

/// Prometheus metrics: readable by a logged-in session, or by a scraper holding the
/// configured bearer token. Without either, 401.
#[utoipa::path(
    get, path = "/metrics", operation_id = "metrics", tag = "system",
    responses(
        (status = 200, description = "Prometheus text format", body = String, content_type = "text/plain"),
        (status = 401, description = "No session and no valid bearer token", body = ErrorBody),
    )
)]
pub(super) async fn metrics(
    State(state): State<ApiState>,
    headers: HeaderMap,
    auth: Result<Authed, ApiError>,
) -> Result<Response, ApiError> {
    let token_ok = state
        .deps
        .config
        .metrics
        .token
        .as_ref()
        .is_some_and(|token| {
            crate::auth::bearer::verify_bearer(token.value(), headers.get(header::AUTHORIZATION))
        });
    if !token_ok {
        auth?;
    }
    let body = state
        .deps
        .metrics
        .as_ref()
        .map(|render| render())
        .unwrap_or_default();
    Ok((
        StatusCode::OK,
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        body,
    )
        .into_response())
}
