//! The triage cache and LLM usage totals and breakdowns.

use async_trait::async_trait;
use domovoi_core::ports::{
    CostSource, ModelUsage, StoreError, TriageCacheRepo, UsageBreakdown, UsageEntry, UsageRepo,
    UsageSlice, UsageTotal,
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
    let start = first
        .to_zoned_datetime(TimeZone::UTC)
        .map_err(bad)?
        .timestamp();
    let end = next
        .to_zoned_datetime(TimeZone::UTC)
        .map_err(bad)?
        .timestamp();
    Ok((start, end))
}

#[async_trait]
impl UsageRepo for Store {
    async fn record_call(&self, entry: &UsageEntry<'_>) -> Result<(), StoreError> {
        const SQL: &str = "INSERT INTO llm_usage (provider, model, outcome, tokens_in, \
            tokens_out, cost_micros, usage_source, cost_source, cache_read_tokens, \
            cache_write_tokens, latency_ms, at) \
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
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
            .bind(entry.cost_source.map(CostSource::as_str))
            .bind(int(entry.cache_read))
            .bind(int(entry.cache_write))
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
            coalesce(sum(tokens_out), 0), coalesce(sum(cache_read_tokens), 0), \
            coalesce(sum(cache_write_tokens), 0), coalesce(sum(cost_micros), 0), \
            coalesce(sum(usage_source IS NOT NULL AND cost_micros IS NULL), 0), \
            coalesce(sum(latency_ms), 0) \
            FROM llm_usage WHERE at >= ? AND at < ? GROUP BY day ORDER BY day";
        // The price source shown for a model is its latest priced call's, so a model that
        // moved from the admin's price to a price list shows the list.
        const MODELS: &str = "SELECT g.provider, g.model, \
            (SELECT u.cost_source FROM llm_usage u WHERE u.provider = g.provider \
                AND u.model IS g.model AND u.at >= ? AND u.at < ? \
                AND u.cost_source IS NOT NULL ORDER BY u.at DESC, u.id DESC LIMIT 1), \
            count(*), coalesce(sum(g.outcome <> 'ok'), 0), coalesce(sum(g.tokens_in), 0), \
            coalesce(sum(g.tokens_out), 0), coalesce(sum(g.cache_read_tokens), 0), \
            coalesce(sum(g.cache_write_tokens), 0), coalesce(sum(g.cost_micros), 0), \
            coalesce(sum(g.usage_source IS NOT NULL AND g.cost_micros IS NULL), 0), \
            coalesce(sum(g.latency_ms), 0) \
            FROM llm_usage g WHERE g.at >= ? AND g.at < ? GROUP BY g.provider, g.model \
            ORDER BY sum(coalesce(g.cost_micros, 0)) DESC, count(*) DESC, g.provider, g.model";
        let (start, end) = month_bounds(month)?;
        // Each row is a label, then the nine sums `slice` reads, in its order.
        type Sums = (i64, i64, i64, i64, i64, i64, i64, i64, i64);
        let days: Vec<(String, i64, i64, i64, i64, i64, i64, i64, i64, i64)> = sqlx::query_as(DAYS)
            .bind(ms(start))
            .bind(ms(end))
            .fetch_all(&self.read)
            .await
            .map_err(db)?;
        type ModelRow = (
            String,
            Option<String>,
            Option<String>,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
        );
        let models: Vec<ModelRow> = sqlx::query_as(MODELS)
            .bind(ms(start))
            .bind(ms(end))
            .bind(ms(start))
            .bind(ms(end))
            .fetch_all(&self.read)
            .await
            .map_err(db)?;
        let days = days
            .into_iter()
            .map(|(day, a, b, c, d, e, f, g, h, k)| {
                let date: Date = day
                    .parse()
                    .map_err(|e| StoreError::Backend(format!("usage day {day}: {e}")))?;
                let sums: Sums = (a, b, c, d, e, f, g, h, k);
                Ok((date, slice(sums)))
            })
            .collect::<Result<_, StoreError>>()?;
        let models = models
            .into_iter()
            .map(
                |(provider, model, source, a, b, c, d, e, f, g, h, k)| ModelUsage {
                    provider,
                    model,
                    priced_by: source.as_deref().and_then(CostSource::parse),
                    usage: slice((a, b, c, d, e, f, g, h, k)),
                },
            )
            .collect();
        Ok(UsageBreakdown { days, models })
    }
}

/// One slice from a row of sums: calls, failed calls, tokens in and out, cache reads and
/// writes, known cost, unpriced responses and total latency.
fn slice(
    (calls, failed, tokens_in, tokens_out, cache_read, cache_write, cost, unpriced, latency): (
        i64,
        i64,
        i64,
        i64,
        i64,
        i64,
        i64,
        i64,
        i64,
    ),
) -> UsageSlice {
    UsageSlice {
        calls: uint(calls),
        failed: uint(failed),
        tokens_in: uint(tokens_in),
        tokens_out: uint(tokens_out),
        cache_read: uint(cache_read),
        cache_write: uint(cache_write),
        cost_micros: uint(cost),
        unpriced_responses: uint(unpriced),
        latency_ms: uint(latency),
    }
}
