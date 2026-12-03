//! Failed logins, lockouts and CSRF refusals are counted on `/metrics`, labelled only by
//! a fixed reason, never by the name or address the caller sent.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use axum::http::{Method, StatusCode};
use metrics::{
    Counter, CounterFn, Gauge, Histogram, Key, KeyName, Metadata, Recorder, SharedString, Unit,
};

use crate::api_harness::{Login, PASSWORD, api};

/// Counts every counter by `name{label=value,...}`.
#[derive(Default)]
struct Counts(Arc<Mutex<BTreeMap<String, Arc<AtomicU64>>>>);

struct Cell(Arc<AtomicU64>);

impl CounterFn for Cell {
    fn increment(&self, value: u64) {
        self.0.fetch_add(value, Ordering::SeqCst);
    }

    fn absolute(&self, value: u64) {
        self.0.store(value, Ordering::SeqCst);
    }
}

impl Counts {
    fn get(&self, key: &str) -> u64 {
        self.0
            .lock()
            .unwrap()
            .get(key)
            .map_or(0, |c| c.load(Ordering::SeqCst))
    }
}

impl Recorder for Counts {
    fn describe_counter(&self, _: KeyName, _: Option<Unit>, _: SharedString) {}
    fn describe_gauge(&self, _: KeyName, _: Option<Unit>, _: SharedString) {}
    fn describe_histogram(&self, _: KeyName, _: Option<Unit>, _: SharedString) {}

    fn register_counter(&self, key: &Key, _: &Metadata<'_>) -> Counter {
        let labels: Vec<String> = key
            .labels()
            .map(|l| format!("{}={}", l.key(), l.value()))
            .collect();
        let name = format!("{}{{{}}}", key.name(), labels.join(","));
        let cell = self.0.lock().unwrap().entry(name).or_default().clone();
        Counter::from_arc(Arc::new(Cell(cell)))
    }

    fn register_gauge(&self, _: &Key, _: &Metadata<'_>) -> Gauge {
        Gauge::noop()
    }

    fn register_histogram(&self, _: &Key, _: &Metadata<'_>) -> Histogram {
        Histogram::noop()
    }
}

#[tokio::test]
async fn failed_logins_and_lockouts_are_counted() {
    let counts = Counts::default();
    let _metrics = metrics::set_default_local_recorder(&counts);
    let a = api().await;
    a.admin().await;

    for _ in 0..5 {
        assert_eq!(
            a.login("wrong password!").await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        a.login(PASSWORD).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );

    assert_eq!(counts.get("domovoi_auth_failures_total{kind=login}"), 5);
    assert_eq!(counts.get("domovoi_auth_lockouts_total{}"), 1);
    assert_eq!(
        counts.get("domovoi_auth_failures_total{kind=locked_out}"),
        1
    );
}

#[tokio::test]
async fn csrf_refusals_are_counted_by_reason() {
    let counts = Counts::default();
    let _metrics = metrics::set_default_local_recorder(&counts);
    let a = api().await;
    let login = a.admin().await;
    let forged = Login {
        cookie: login.cookie.clone(),
        csrf: "not the token".to_owned(),
    };

    let reply = a
        .send(Method::POST, "/api/v1/auth/logout", Some(&forged), None)
        .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(counts.get("domovoi_csrf_rejections_total{reason=token}"), 1);
    assert_eq!(
        counts.get("domovoi_csrf_rejections_total{reason=origin}"),
        0
    );
}
