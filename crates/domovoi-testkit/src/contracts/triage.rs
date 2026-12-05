//! Contracts for [`TriageCacheRepo`] and [`UsageRepo`], including the month's breakdown.

use domovoi_core::ports::{
    CallOutcome, CostSource, ModelUsage, TriageCacheRepo, UsageBreakdown, UsageEntry, UsageRepo,
    UsageSlice, UsageSource, UsageTotal,
};
use domovoi_core::{HostId, TriageReport, Verdict};
use jiff::Timestamp;
use jiff::civil::date;

use super::{ContractError, ContractResult};
use crate::build::{at, signal};

fn report(headline: &str) -> TriageReport {
    TriageReport {
        headline: headline.to_owned(),
        summary: "summary".to_owned(),
        cause: "cause".to_owned(),
        evidence: Vec::new(),
        verdict: Verdict::Monitor,
        next_step: "watch it".to_owned(),
        manual_steps: Vec::new(),
        proposals: Vec::new(),
        details: String::new(),
        related: None,
    }
}

/// Exercises cache keys, freshness and replacement on an empty `repo`.
pub async fn triage_cache_repo_contract(repo: &dyn TriageCacheRepo) -> ContractResult {
    let host = HostId::new();
    let fp = signal(host, "disk.smart", Some("/dev/sda"))?.fingerprint();
    let other_fp = signal(host, "disk.smart", Some("/dev/sdb"))?.fingerprint();
    assert_eq!(repo.get(&fp, &[1; 32], at(0)).await?, None);

    repo.put(&fp, &[1; 32], &report("first"), at(10)).await?;
    assert_eq!(
        repo.get(&fp, &[1; 32], at(10)).await?,
        Some(report("first"))
    );
    assert_eq!(
        repo.get(&fp, &[1; 32], at(11)).await?,
        None,
        "older than `since`"
    );
    assert_eq!(
        repo.get(&fp, &[2; 32], at(0)).await?,
        None,
        "digest is part of the key"
    );
    assert_eq!(repo.get(&other_fp, &[1; 32], at(0)).await?, None);

    repo.put(&fp, &[1; 32], &report("second"), at(20)).await?;
    assert_eq!(
        repo.get(&fp, &[1; 32], at(15)).await?,
        Some(report("second")),
        "put replaces"
    );
    Ok(())
}

fn utc(y: i16, m: i8, d: i8, h: i8) -> Result<Timestamp, ContractError> {
    date(y, m, d)
        .at(h, 0, 0, 0)
        .in_tz("UTC")
        .map(|z| z.timestamp())
        .map_err(|e| ContractError::Setup(e.to_string()))
}

/// Exercises monthly totals on an empty `repo`.
pub async fn usage_repo_contract(repo: &dyn UsageRepo) -> ContractResult {
    assert_eq!(
        repo.month_total(date(2026, 3, 1)).await?,
        UsageTotal::default()
    );
    let rows = [
        ("anthropic", 100, 10, 1_000, utc(2026, 3, 1, 0)?),
        ("openai", 200, 20, 2_000, utc(2026, 3, 31, 23)?),
        ("anthropic", 400, 40, 4_000, utc(2026, 2, 28, 23)?),
        ("anthropic", 800, 80, 8_000, utc(2026, 4, 1, 0)?),
    ];
    for (provider, tokens_in, tokens_out, cost, when) in rows {
        repo.record(provider, tokens_in, tokens_out, cost, when)
            .await?;
    }
    let march = UsageTotal {
        tokens_in: 300,
        tokens_out: 30,
        cost_micros: 3_000,
        unpriced_responses: 0,
    };
    assert_eq!(
        repo.month_total(date(2026, 3, 1)).await?,
        march,
        "UTC calendar month"
    );
    assert_eq!(
        repo.month_total(date(2026, 3, 17)).await?,
        march,
        "any day of the month"
    );
    assert_eq!(
        repo.month_total(date(2025, 3, 17)).await?,
        UsageTotal::default(),
        "year matters"
    );

    // Per-call attribution: every outcome is a row, a failed call has no usage source and
    // no cost, and an unknown price is not a free call.
    let may = utc(2026, 5, 2, 0)?;
    let entry = |provider: &'static str,
                 outcome: CallOutcome,
                 tokens_in: u64,
                 tokens_out: u64,
                 cost_micros: Option<u64>,
                 usage_source: Option<UsageSource>,
                 cost_source: Option<CostSource>| UsageEntry {
        provider,
        model: Some("test-model"),
        outcome,
        tokens_in,
        tokens_out,
        cost_micros,
        usage_source,
        cost_source,
        latency_ms: 12,
        at: may,
        cache_read: if tokens_in == 10 { 4 } else { 0 },
        cache_write: if tokens_in == 10 { 2 } else { 0 },
    };
    for row in [
        entry(
            "anthropic",
            CallOutcome::Ok,
            10,
            5,
            Some(1_000),
            Some(UsageSource::Reported),
            Some(CostSource::Manual),
        ),
        entry(
            "anthropic",
            CallOutcome::Ok,
            20,
            7,
            Some(2_000),
            Some(UsageSource::Estimated),
            Some(CostSource::PublicList),
        ),
        entry(
            "openai",
            CallOutcome::Ok,
            30,
            9,
            None,
            Some(UsageSource::Unknown),
            None,
        ),
        entry("openai", CallOutcome::Timeout, 0, 0, None, None, None),
        entry(
            "openai",
            CallOutcome::Ok,
            1,
            1,
            Some(0),
            Some(UsageSource::Reported),
            Some(CostSource::Reported),
        ),
    ] {
        repo.record_call(&row).await?;
    }
    assert_eq!(
        repo.month_total(date(2026, 5, 1)).await?,
        UsageTotal {
            tokens_in: 61,
            tokens_out: 22,
            cost_micros: 3_000,
            unpriced_responses: 1,
        },
        "known costs add up, the unknown price is counted apart, and the failed row adds nothing"
    );

    let may = repo.month_breakdown(date(2026, 5, 20)).await?;
    assert_eq!(
        may.days,
        vec![(
            date(2026, 5, 2),
            cached(slice([5, 1, 61, 22, 3_000, 1, 60]), 4, 2)
        )],
        "one day, every call counted, the timeout as failed, cache tokens summed"
    );
    assert_eq!(
        may.models,
        vec![
            ModelUsage {
                provider: "anthropic".to_owned(),
                model: Some("test-model".to_owned()),
                priced_by: Some(CostSource::PublicList),
                usage: cached(slice([2, 0, 30, 12, 3_000, 0, 24]), 4, 2),
            },
            ModelUsage {
                provider: "openai".to_owned(),
                model: Some("test-model".to_owned()),
                priced_by: Some(CostSource::Reported),
                usage: slice([3, 1, 31, 10, 0, 1, 36]),
            },
        ],
        "by provider and model, most expensive first, each priced by its latest priced call"
    );

    let march = repo.month_breakdown(date(2026, 3, 9)).await?;
    assert_eq!(
        march
            .days
            .iter()
            .map(|(d, u)| (*d, u.calls))
            .collect::<Vec<_>>(),
        vec![(date(2026, 3, 1), 1), (date(2026, 3, 31), 1)],
        "UTC days of that month only, oldest first"
    );
    assert_eq!(
        march
            .models
            .iter()
            .map(|m| (m.provider.as_str(), m.usage.cost_micros))
            .collect::<Vec<_>>(),
        vec![("openai", 2_000), ("anthropic", 1_000)],
        "a provider's calls in other months are left out"
    );
    assert_eq!(
        repo.month_breakdown(date(2025, 3, 1)).await?,
        UsageBreakdown::default(),
        "an empty month"
    );
    Ok(())
}

/// A slice from calls, failed, tokens in, tokens out, cost, unpriced and summed latency.
/// `slice` with `read` and `write` of its prompt tokens from and to the cache.
fn cached(slice: UsageSlice, read: u64, write: u64) -> UsageSlice {
    UsageSlice {
        cache_read: read,
        cache_write: write,
        ..slice
    }
}

fn slice(
    [
        calls,
        failed,
        tokens_in,
        tokens_out,
        cost_micros,
        unpriced,
        latency_ms,
    ]: [u64; 7],
) -> UsageSlice {
    UsageSlice {
        calls,
        failed,
        tokens_in,
        tokens_out,
        cost_micros,
        unpriced_responses: unpriced,
        latency_ms,
        cache_read: 0,
        cache_write: 0,
    }
}
