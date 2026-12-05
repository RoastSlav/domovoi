//! Connection tests for settings candidates (ADR 0017): Discord, the Discord webhook, Telegram, a
//! model, the heartbeat and each notifier, plus model discovery. Nothing is stored and no
//! result carries a secret.

use std::net::{IpAddr, SocketAddr};

use axum::Json;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::HeaderMap;

use super::error::{ApiError, ErrorBody};
use super::settings_write::{ModelsDto, TestRequest, TestResultDto, api_error, service};
use super::{ApiState, Authed};
use crate::auth::proxy;
use crate::settings::Target;

async fn run_test(
    state: &ApiState,
    current: &crate::auth::Current,
    ip: IpAddr,
    target: Target,
    req: &TestRequest,
) -> Result<Json<TestResultDto>, ApiError> {
    let settings = service(state)?;
    settings
        .admit_test(current.session_hash)
        .map_err(api_error)?;
    settings
        .require_test_step_up(&current.user, ip, &req.changes, req.password.as_deref())
        .await
        .map_err(api_error)?;
    let result = settings
        .test(target, &req.changes)
        .await
        .map_err(api_error)?;
    Ok(Json(TestResultDto {
        ok: result.ok,
        message: result.message,
        latency_ms: result.latency_ms,
    }))
}

/// Posts "Domovoi test message" with candidate Discord settings.
#[utoipa::path(
    post, path = "/api/v1/settings/test/discord", operation_id = "test_discord", tag = "system",
    request_body = TestRequest,
    responses(
        (status = 200, description = "Tried", body = TestResultDto),
        (status = 400, description = "Invalid candidate", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 403, description = "A CLI candidate needs the password", body = ErrorBody),
        (status = 429, description = "More than 10 tests a minute", body = ErrorBody),
    )
)]
pub(super) async fn test_discord(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Authed(current): Authed,
    Json(req): Json<TestRequest>,
) -> Result<Json<TestResultDto>, ApiError> {
    let ip = proxy::client_ip(peer, &headers, &state.auth.web().trusted_proxies);
    run_test(&state, &current, ip, Target::Discord, &req).await
}

/// Posts "Domovoi test message" with candidate Telegram settings.
#[utoipa::path(
    post, path = "/api/v1/settings/test/telegram", operation_id = "test_telegram", tag = "system",
    request_body = TestRequest,
    responses(
        (status = 200, description = "Tried", body = TestResultDto),
        (status = 400, description = "Invalid candidate", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 403, description = "A CLI candidate needs the password", body = ErrorBody),
        (status = 429, description = "More than 10 tests a minute", body = ErrorBody),
    )
)]
pub(super) async fn test_telegram(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Authed(current): Authed,
    Json(req): Json<TestRequest>,
) -> Result<Json<TestResultDto>, ApiError> {
    let ip = proxy::client_ip(peer, &headers, &state.auth.web().trusted_proxies);
    run_test(&state, &current, ip, Target::Telegram, &req).await
}

/// Posts "Domovoi test message" through the candidate Discord webhook URL, not the bot.
#[utoipa::path(
    post, path = "/api/v1/settings/test/discord-webhook", operation_id = "test_discord_webhook", tag = "system",
    request_body = TestRequest,
    responses(
        (status = 200, description = "Tried", body = TestResultDto),
        (status = 400, description = "Invalid candidate", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 403, description = "A candidate secret needs the password", body = ErrorBody),
        (status = 429, description = "More than 10 tests a minute", body = ErrorBody),
    )
)]
pub(super) async fn test_discord_webhook(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Authed(current): Authed,
    Json(req): Json<TestRequest>,
) -> Result<Json<TestResultDto>, ApiError> {
    let ip = proxy::client_ip(peer, &headers, &state.auth.web().trusted_proxies);
    run_test(&state, &current, ip, Target::DiscordWebhook, &req).await
}

/// Sends a test message to the candidate `[notifiers.<name>]`, enabled or not.
#[utoipa::path(
    post, path = "/api/v1/settings/test/notifier/{name}", operation_id = "test_notifier", tag = "system",
    params(("name" = String, Path, description = "Notifier name")),
    request_body = TestRequest,
    responses(
        (status = 200, description = "Tried", body = TestResultDto),
        (status = 400, description = "Invalid candidate", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 403, description = "A candidate secret needs the password", body = ErrorBody),
        (status = 429, description = "More than 10 tests a minute", body = ErrorBody),
    )
)]
pub(super) async fn test_notifier(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Authed(current): Authed,
    Path(name): Path<String>,
    Json(req): Json<TestRequest>,
) -> Result<Json<TestResultDto>, ApiError> {
    let ip = proxy::client_ip(peer, &headers, &state.auth.web().trusted_proxies);
    run_test(&state, &current, ip, Target::Notifier(name), &req).await
}

/// One minimal call to the candidate model provider of the requested slot.
#[utoipa::path(
    post, path = "/api/v1/settings/test/llm", operation_id = "test_llm", tag = "system",
    request_body = TestRequest,
    responses(
        (status = 200, description = "Tried", body = TestResultDto),
        (status = 400, description = "Invalid candidate", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 403, description = "A CLI candidate needs the password", body = ErrorBody),
        (status = 429, description = "More than 10 tests a minute", body = ErrorBody),
    )
)]
pub(super) async fn test_llm(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Authed(current): Authed,
    Json(req): Json<TestRequest>,
) -> Result<Json<TestResultDto>, ApiError> {
    let ip = proxy::client_ip(peer, &headers, &state.auth.web().trusted_proxies);
    let target = Target::Llm {
        secondary: req.slot.as_deref() == Some("secondary"),
    };
    run_test(&state, &current, ip, target, &req).await
}

/// Lists models available to the candidate provider of the requested slot.
#[utoipa::path(
    post, path = "/api/v1/settings/models", operation_id = "list_models", tag = "system",
    request_body = TestRequest,
    responses(
        (status = 200, description = "Available models", body = ModelsDto),
        (status = 400, description = "Invalid candidate", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 403, description = "A CLI candidate needs the password", body = ErrorBody),
        (status = 429, description = "More than 10 tests a minute", body = ErrorBody),
        (status = 503, description = "Provider unavailable", body = ErrorBody),
    )
)]
pub(super) async fn list_models(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Authed(current): Authed,
    Json(req): Json<TestRequest>,
) -> Result<Json<ModelsDto>, ApiError> {
    let ip = proxy::client_ip(peer, &headers, &state.auth.web().trusted_proxies);
    let settings = service(&state)?;
    settings
        .admit_test(current.session_hash)
        .map_err(api_error)?;
    settings
        .require_test_step_up(&current.user, ip, &req.changes, req.password.as_deref())
        .await
        .map_err(api_error)?;
    let secondary = req.slot.as_deref() == Some("secondary");
    let models = settings
        .models(&req.changes, secondary)
        .await
        .map_err(api_error)?;
    Ok(Json(ModelsDto { models }))
}

/// One GET of the candidate heartbeat URL.
#[utoipa::path(
    post, path = "/api/v1/settings/test/heartbeat", operation_id = "test_heartbeat", tag = "system",
    request_body = TestRequest,
    responses(
        (status = 200, description = "Tried", body = TestResultDto),
        (status = 400, description = "Invalid candidate", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 403, description = "A CLI candidate needs the password", body = ErrorBody),
        (status = 429, description = "More than 10 tests a minute", body = ErrorBody),
    )
)]
pub(super) async fn test_heartbeat(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Authed(current): Authed,
    Json(req): Json<TestRequest>,
) -> Result<Json<TestResultDto>, ApiError> {
    let ip = proxy::client_ip(peer, &headers, &state.auth.web().trusted_proxies);
    run_test(&state, &current, ip, Target::Heartbeat, &req).await
}
