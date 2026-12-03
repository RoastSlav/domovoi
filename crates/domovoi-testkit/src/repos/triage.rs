//! In-memory triage cache and model usage.

use async_trait::async_trait;
use std::collections::BTreeMap;

use domovoi_core::ports::{
    CallOutcome, ModelUsage, StoreError, TriageCacheRepo, UsageBreakdown, UsageEntry, UsageRepo,
    UsageSlice, UsageTotal,
};
use domovoi_core::{Fingerprint, TriageReport};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use super::InMemoryStore;
use super::UsageRow;

#[async_trait]
impl TriageCacheRepo for InMemoryStore {
    async fn get(
        &self,
        fingerprint: &Fingerprint,
        evidence_digest: &[u8; 32],
        since: Timestamp,
    ) -> Result<Option<TriageReport>, StoreError> {
        Ok(self
            .begin()?
            .triage_cache
            .get(&(*fingerprint, *evidence_digest))
            .filter(|(_, at)| *at >= since)
            .map(|(report, _)| report.clone()))
    }

    async fn put(
        &self,
        fingerprint: &Fingerprint,
        evidence_digest: &[u8; 32],
        report: &TriageReport,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        self.begin()?
            .triage_cache
            .insert((*fingerprint, *evidence_digest), (report.clone(), at));
        Ok(())
    }
}

#[async_trait]
impl UsageRepo for InMemoryStore {
    async fn record_call(&self, entry: &UsageEntry<'_>) -> Result<(), StoreError> {
        self.begin()?.usage.push(UsageRow {
            provider: entry.provider.to_owned(),
            model: entry.model.map(str::to_owned),
            outcome: entry.outcome,
            tokens_in: entry.tokens_in,
            tokens_out: entry.tokens_out,
            cost_micros: entry.cost_micros,
            usage_source: entry.usage_source,
            cost_source: entry.cost_source,
            cache_read: entry.cache_read,
            cache_write: entry.cache_write,
            latency_ms: entry.latency_ms,
            at: entry.at,
        });
        Ok(())
    }

    async fn month_total(&self, month: Date) -> Result<UsageTotal, StoreError> {
        let state = self.begin()?;
        let mut total = UsageTotal::default();
        for row in &state.usage {
            let day = row.at.to_zoned_datetime(TimeZone::UTC).date();
            if day.year() == month.year() && day.month() == month.month() {
                total.tokens_in += row.tokens_in;
                total.tokens_out += row.tokens_out;
                total.cost_micros += row.cost_micros.unwrap_or(0);
                if row.usage_source.is_some() && row.cost_micros.is_none() {
                    total.unpriced_responses += 1;
                }
            }
        }
        Ok(total)
    }

    async fn month_breakdown(&self, month: Date) -> Result<UsageBreakdown, StoreError> {
        let state = self.begin()?;
        let mut days: BTreeMap<Date, UsageSlice> = BTreeMap::new();
        let mut models: Vec<ModelUsage> = Vec::new();
        for row in &state.usage {
            let day = row.at.to_zoned_datetime(TimeZone::UTC).date();
            if day.year() != month.year() || day.month() != month.month() {
                continue;
            }
            add(days.entry(day).or_default(), row);
            if let Some(seen) = models
                .iter_mut()
                .find(|m| m.provider == row.provider && m.model == row.model)
            {
                add(&mut seen.usage, row);
            } else {
                let mut usage = UsageSlice::default();
                add(&mut usage, row);
                models.push(ModelUsage {
                    provider: row.provider.clone(),
                    model: row.model.clone(),
                    priced_by: None,
                    usage,
                });
            }
            // Rows are in the order they were recorded, so the last priced one wins.
            if let Some(source) = row.cost_source
                && let Some(seen) = models
                    .iter_mut()
                    .find(|m| m.provider == row.provider && m.model == row.model)
            {
                seen.priced_by = Some(source);
            }
        }
        models.sort_by(|a, b| {
            (b.usage.cost_micros, b.usage.calls)
                .cmp(&(a.usage.cost_micros, a.usage.calls))
                .then_with(|| (&a.provider, &a.model).cmp(&(&b.provider, &b.model)))
        });
        Ok(UsageBreakdown {
            days: days.into_iter().collect(),
            models,
        })
    }
}

/// Adds one call to a slice.
fn add(slice: &mut UsageSlice, row: &UsageRow) {
    slice.calls += 1;
    slice.failed += u64::from(row.outcome != CallOutcome::Ok);
    slice.tokens_in += row.tokens_in;
    slice.tokens_out += row.tokens_out;
    slice.cache_read += row.cache_read;
    slice.cache_write += row.cache_write;
    slice.cost_micros += row.cost_micros.unwrap_or(0);
    slice.unpriced_responses += u64::from(row.usage_source.is_some() && row.cost_micros.is_none());
    slice.latency_ms += row.latency_ms;
}
