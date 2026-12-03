//! The triage cache and LLM usage totals and breakdowns.

use async_trait::async_trait;
use domovoi_core::ports::{
    ModelUsage, StoreError, TriageCacheRepo, UsageBreakdown, UsageEntry, UsageRepo, UsageSlice,
    UsageTotal,
};
use domovoi_core::{Fingerprint, TriageReport};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::codec::{from_json, int, json, ms, name, uint};
use crate::db::Store;
use crate::error::db;

#[async_trait]
impl TriageCacheRepo for Store {
    async fn get(
        &self,
        fingerprint: &Fingerprint,
        evidence_digest: &[u8; 32],
        since: Timestamp,
    ) -> Result<Option<TriageReport>, StoreError> {
        const SQL: &str = "SELECT report FROM triage_cache \
            WHERE fingerprint = ? AND evidence_digest = ? AND stored_at >= ?";
        let row: Option<(String,)> = sqlx::query_as(SQL)
            .bind(name(fingerprint)?)
            .bind(&evidence_digest[..])
            .bind(ms(since))
            .fetch_optional(&self.read)
            .await
            .map_err(db)?;
        row.map(|(report,)| from_json(&report, "triage report"))
            .transpose()
    }

    async fn put(
        &self,
        fingerprint: &Fingerprint,
        evidence_digest: &[u8; 32],
        report: &TriageReport,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        const SQL: &str = "INSERT INTO triage_cache (fingerprint, evidence_digest, report, \
            stored_at) VALUES (?, ?, ?, ?) ON CONFLICT (fingerprint, evidence_digest) \
            DO UPDATE SET report = excluded.report, stored_at = excluded.stored_at";
        sqlx::query(SQL)
            .bind(name(fingerprint)?)
            .bind(&evidence_digest[..])
            .bind(json(report)?)
            .bind(ms(at))
            .execute(&self.write)
            .await
            .map_err(db)?;
        Ok(())
    }
}

/// The UTC instants bounding the calendar month that contains `day`.
fn month_bounds(day: Date) -> Result<(Timestamp, Timestamp), StoreError> {
    let bad = |e: jiff::Error| StoreError::Backend(format!("month out of range: {e}"));
    let first = day.first_of_month();
    let next = first
        .checked_add(jiff::Span::new().months(1))
        .map_err(bad)?;
    let start = first.to_zoned(TimeZone::UTC).map_err(bad)?.timestamp();
    let end = next.to_zoned(TimeZone::UTC).map_err(bad)?.timestamp();
    Ok((start, end))
}

#[async_trait]
impl UsageRepo for Store {
    async fn record_call(&self, entry: &UsageEntry<'_>) -> Result<(), StoreError> {
        const SQL: &str = "INSERT INTO llm_usage (provider, model, outcome, tokens_in, \
            tokens_out, cost_micros, usage_source, latency_ms, at) \
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)";
        sqlx::query(SQL)
            .bind(entry.provider)
            .bind(entry.model)
            .bind(entry.outcome.as_str())
            .bind(int(entry.tokens_in))
            .bind(int(entry.tokens_out))
            .bind(entry.cost_micros.map(int))
            .bind(
                entry
                    .usage_source
                    .map(domovoi_core::ports::UsageSource::as_str),
            )
            .bind(int(entry.latency_ms))
            .bind(ms(entry.at))
            .execute(&self.write)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn month_total(&self, month: Date) -> Result<UsageTotal, StoreError> {
        const SQL: &str = "SELECT coalesce(sum(tokens_in), 0), coalesce(sum(tokens_out), 0), \
            coalesce(sum(cost_micros), 0), \
            coalesce(sum(CASE WHEN usage_source IS NOT NULL AND cost_micros IS NULL \
                THEN 1 ELSE 0 END), 0) \
            FROM llm_usage WHERE at >= ? AND at < ?";
        let (start, end) = month_bounds(month)?;
        let (tokens_in, tokens_out, cost, unpriced): (i64, i64, i64, i64) = sqlx::query_as(SQL)
            .bind(ms(start))
            .bind(ms(end))
            .fetch_one(&self.read)
            .await
            .map_err(db)?;
        Ok(UsageTotal {
            tokens_in: uint(tokens_in),
            tokens_out: uint(tokens_out),
            cost_micros: uint(cost),
            unpriced_responses: uint(unpriced),
        })
    }

    async fn month_breakdown(&self, month: Date) -> Result<UsageBreakdown, StoreError> {
        const DAYS: &str = "SELECT date(at / 1000, 'unixepoch') AS day, count(*), \
            coalesce(sum(outcome <> 'ok'), 0), coalesce(sum(tokens_in), 0), \
            coalesce(sum(tokens_out), 0), coalesce(sum(cost_micros), 0), \
            coalesce(sum(usage_source IS NOT NULL AND cost_micros IS NULL), 0), \
            coalesce(sum(latency_ms), 0) \
            FROM llm_usage WHERE at >= ? AND at < ? GROUP BY day ORDER BY day";
        const MODELS: &str = "SELECT provider, model, count(*), \
            coalesce(sum(outcome <> 'ok'), 0), coalesce(sum(tokens_in), 0), \
            coalesce(sum(tokens_out), 0), coalesce(sum(cost_micros), 0), \
            coalesce(sum(usage_source IS NOT NULL AND cost_micros IS NULL), 0), \
            coalesce(sum(latency_ms), 0) \
            FROM llm_usage WHERE at >= ? AND at < ? GROUP BY provider, model \
            ORDER BY sum(coalesce(cost_micros, 0)) DESC, count(*) DESC, provider, model";
        let (start, end) = month_bounds(month)?;
        type DayRow = (String, i64, i64, i64, i64, i64, i64, i64);
        let days: Vec<DayRow> = sqlx::query_as(DAYS)
            .bind(ms(start))
            .bind(ms(end))
            .fetch_all(&self.read)
            .await
            .map_err(db)?;
        type ModelRow = (String, Option<String>, i64, i64, i64, i64, i64, i64, i64);
        let models: Vec<ModelRow> = sqlx::query_as(MODELS)
            .bind(ms(start))
            .bind(ms(end))
            .fetch_all(&self.read)
            .await
            .map_err(db)?;
        let days = days
            .into_iter()
            .map(|(day, calls, failed, tin, tout, cost, unpriced, latency)| {
                let date: Date = day
                    .parse()
                    .map_err(|e| StoreError::Backend(format!("usage day {day}: {e}")))?;
                Ok((
                    date,
                    slice(calls, failed, tin, tout, cost, unpriced, latency),
                ))
            })
            .collect::<Result<_, StoreError>>()?;
        let models = models
            .into_iter()
            .map(
                |(provider, model, calls, failed, tin, tout, cost, unpriced, latency)| ModelUsage {
                    provider,
                    model,
                    usage: slice(calls, failed, tin, tout, cost, unpriced, latency),
                },
            )
            .collect();
        Ok(UsageBreakdown { days, models })
    }
}

/// One slice from a row of sums.
fn slice(
    calls: i64,
    failed: i64,
    tokens_in: i64,
    tokens_out: i64,
    cost: i64,
    unpriced: i64,
    latency: i64,
) -> UsageSlice {
    UsageSlice {
        calls: uint(calls),
        failed: uint(failed),
        tokens_in: uint(tokens_in),
        tokens_out: uint(tokens_out),
        cost_micros: uint(cost),
        unpriced_responses: uint(unpriced),
        latency_ms: uint(latency),
    }
}
