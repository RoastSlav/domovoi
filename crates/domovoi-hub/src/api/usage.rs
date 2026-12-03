//! How the model was used this month: totals, each day and each provider and model, for the
//! usage card on the Settings page.

use axum::Json;
use axum::extract::State;
use domovoi_core::ports::UsageSlice;
use jiff::tz::TimeZone;
use serde::Serialize;
use utoipa::ToSchema;

use super::error::{ApiError, ErrorBody};
use super::{ApiState, Authed};

/// What a set of model calls added up to.
#[derive(Debug, Clone, Copy, Default, Serialize, ToSchema)]
pub struct UsageSliceDto {
    /// Model calls, whatever their outcome.
    pub calls: u64,
    /// Calls that ended without a response (refused, timed out, rate limited).
    pub failed: u64,
    /// Prompt tokens.
    pub tokens_in: u64,
    /// Generated tokens.
    pub tokens_out: u64,
    /// Cost in US dollars, of the calls whose price is known.
    pub cost_usd: f64,
    /// Responses whose price is unknown, so their cost is not in `cost_usd`.
    pub unpriced_responses: u64,
    /// The average time of one call, in milliseconds; 0 with no calls.
    pub avg_latency_ms: u64,
}

impl From<UsageSlice> for UsageSliceDto {
    fn from(s: UsageSlice) -> Self {
        Self {
            calls: s.calls,
            failed: s.failed,
            tokens_in: s.tokens_in,
            tokens_out: s.tokens_out,
            cost_usd: usd(s.cost_micros),
            unpriced_responses: s.unpriced_responses,
            avg_latency_ms: s.latency_ms.checked_div(s.calls).unwrap_or(0),
        }
    }
}

/// One UTC day of the month that had calls.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UsageDayDto {
    /// The day, `YYYY-MM-DD` (UTC).
    pub date: String,
    /// Its calls.
    pub usage: UsageSliceDto,
}

/// One provider and model called this month.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UsageModelDto {
    /// Provider id, as configured.
    pub provider: String,
    /// Model name, when it was known.
    pub model: Option<String>,
    /// Its calls.
    pub usage: UsageSliceDto,
}

/// This month's model usage.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UsageDto {
    /// The UTC calendar month, `YYYY-MM`.
    pub month: String,
    /// Days of the month so far, today included: what averages are taken over.
    pub days_elapsed: u32,
    /// Days in the month, for a projection to its end.
    pub days_in_month: u32,
    /// The monthly triage budget in US dollars, when one is set.
    pub budget_usd: Option<f64>,
    /// The month so far.
    pub total: UsageSliceDto,
    /// Each day that had calls, oldest first.
    pub days: Vec<UsageDayDto>,
    /// Each provider and model, most expensive first, then most called.
    pub models: Vec<UsageModelDto>,
}

/// Millionths of a dollar as dollars.
fn usd(micros: u64) -> f64 {
    micros as f64 / 1_000_000.0
}

/// This month's model usage, by day and by model.
#[utoipa::path(
    get, path = "/api/v1/settings/usage", operation_id = "get_usage", tag = "system",
    responses(
        (status = 200, description = "This month's model usage", body = UsageDto),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn show(
    State(state): State<ApiState>,
    _auth: Authed,
) -> Result<Json<UsageDto>, ApiError> {
    let deps = &state.deps;
    let today = deps.clock.now().to_zoned(TimeZone::UTC).date();
    let breakdown = deps.usage.month_breakdown(today).await?;
    let mut total = UsageSlice::default();
    for (_, day) in &breakdown.days {
        total.calls += day.calls;
        total.failed += day.failed;
        total.tokens_in += day.tokens_in;
        total.tokens_out += day.tokens_out;
        total.cost_micros += day.cost_micros;
        total.unpriced_responses += day.unpriced_responses;
        total.latency_ms += day.latency_ms;
    }
    Ok(Json(UsageDto {
        month: today.strftime("%Y-%m").to_string(),
        days_elapsed: u32::try_from(today.day()).unwrap_or(1),
        days_in_month: u32::try_from(today.days_in_month()).unwrap_or(30),
        budget_usd: deps.config.triage.monthly_budget_usd,
        total: total.into(),
        days: breakdown
            .days
            .into_iter()
            .map(|(date, usage)| UsageDayDto {
                date: date.to_string(),
                usage: usage.into(),
            })
            .collect(),
        models: breakdown
            .models
            .into_iter()
            .map(|m| UsageModelDto {
                provider: m.provider,
                model: m.model,
                usage: m.usage.into(),
            })
            .collect(),
    }))
}
