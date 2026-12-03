//! This month's model usage, for the usage card on the Settings page.

use axum::http::{Method, StatusCode};
use domovoi_core::ports::{CallOutcome, UsageEntry, UsageRepo, UsageSource};
use jiff::Timestamp;

use crate::api_harness::{Api, api, t0};

async fn call(a: &Api, model: &str, outcome: CallOutcome, cost: Option<u64>, at: Timestamp) {
    let ok = outcome == CallOutcome::Ok;
    UsageRepo::record_call(
        &*a.store,
        &UsageEntry {
            provider: "anthropic",
            model: Some(model),
            outcome,
            tokens_in: if ok { 1_000 } else { 0 },
            tokens_out: if ok { 100 } else { 0 },
            cost_micros: cost,
            usage_source: ok.then_some(UsageSource::Reported),
            latency_ms: 2_000,
            at,
            cost_source: None,
            cache_read: 0,
            cache_write: 0,
        },
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn usage_adds_up_the_month_by_day_and_by_model() {
    let a = api().await;
    let login = a.admin().await;
    let oct_2: Timestamp = "2026-10-02T09:00:00Z".parse().unwrap();
    let sept: Timestamp = "2026-09-30T23:00:00Z".parse().unwrap();
    call(&a, "big", CallOutcome::Ok, Some(300_000), oct_2).await;
    call(&a, "big", CallOutcome::Ok, Some(200_000), t0()).await;
    call(&a, "small", CallOutcome::Timeout, None, t0()).await;
    call(&a, "big", CallOutcome::Ok, Some(9_000_000), sept).await;

    let reply = a.get("/api/v1/settings/usage", &login).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    let body = reply.body;
    assert_eq!(body["month"], "2026-10");
    assert_eq!(body["days_elapsed"], 31, "the clock is on the 31st");
    assert_eq!(body["days_in_month"], 31);
    let total = &body["total"];
    assert_eq!(total["calls"], 3, "September is left out: {body}");
    assert_eq!(total["failed"], 1);
    assert_eq!(total["tokens_in"], 2_000);
    assert_eq!(total["cost_usd"], 0.5);
    assert_eq!(total["avg_latency_ms"], 2_000);
    let days: Vec<&str> = body["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["date"].as_str().unwrap())
        .collect();
    assert_eq!(days, ["2026-10-02", "2026-10-31"]);
    assert_eq!(body["models"][0]["model"], "big", "most expensive first");
    assert_eq!(body["models"][0]["usage"]["calls"], 2);
    assert_eq!(body["models"][1]["usage"]["failed"], 1);
}

#[tokio::test]
async fn usage_needs_a_login() {
    let a = api().await;
    let reply = a
        .send(Method::GET, "/api/v1/settings/usage", None, None)
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
}
