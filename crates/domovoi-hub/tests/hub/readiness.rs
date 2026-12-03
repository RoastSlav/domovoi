//! `GET /readyz`: readiness separate from liveness, and what it discloses.

use std::sync::Arc;

use async_trait::async_trait;
use axum::http::{Method, StatusCode};
use domovoi_core::ports::{StoreError, StoreHealth};
use serde_json::json;

use crate::api_harness::{Api, Reply, api};

async fn readyz(a: &Api) -> Reply {
    a.send(Method::GET, "/readyz", None, None).await
}

/// A store that answers each readiness question as a test wants it answered.
struct Stub {
    writable: Result<(), StoreError>,
    current: Result<bool, StoreError>,
}

#[async_trait]
impl StoreHealth for Stub {
    async fn writable(&self) -> Result<(), StoreError> {
        self.writable.clone()
    }

    async fn migrations_current(&self) -> Result<bool, StoreError> {
        self.current.clone()
    }
}

#[tokio::test]
async fn readyz_is_ready_when_the_store_and_services_are_up() {
    let a = api().await;
    let reply = readyz(&a).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    assert_eq!(reply.body, json!({ "ready": true, "failing": [] }));
    assert_eq!(
        a.send(Method::GET, "/healthz", None, None).await.text,
        "ok",
        "liveness is unchanged"
    );
}

#[tokio::test]
async fn readyz_names_each_failing_check_and_nothing_else() {
    let unwritable = api().await;
    let app = unwritable.with_store_health(Arc::new(Stub {
        writable: Err(StoreError::Backend("disk is read-only".to_owned())),
        current: Ok(true),
    }));
    let reply = unwritable
        .send_to(app, Method::GET, "/readyz", None, None)
        .await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text
    );
    assert_eq!(reply.body["ready"], false);
    assert_eq!(reply.body["failing"], json!(["store_writable"]));
    let text = reply.text.to_lowercase();
    assert!(
        !text.contains("disk"),
        "error text is never returned: {text}"
    );
    assert!(!text.contains("read-only"), "{text}");

    let behind = api().await;
    let app = behind.with_store_health(Arc::new(Stub {
        writable: Ok(()),
        current: Ok(false),
    }));
    let reply = behind
        .send_to(app, Method::GET, "/readyz", None, None)
        .await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(reply.body["failing"], json!(["migrations"]));

    let unreadable = api().await;
    let app = unreadable.with_store_health(Arc::new(Stub {
        writable: Ok(()),
        current: Err(StoreError::Backend("the file went away".to_owned())),
    }));
    assert_eq!(
        unreadable
            .send_to(app, Method::GET, "/readyz", None, None)
            .await
            .body["failing"],
        json!(["migrations"]),
        "an error counts as failing"
    );
}

#[tokio::test]
async fn readyz_reports_a_stopped_service() {
    let manager_down = api().await;
    manager_down.stop_manager().await;
    let reply = readyz(&manager_down).await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text
    );
    assert_eq!(reply.body["failing"], json!(["incident_manager"]));
}

#[tokio::test]
async fn readyz_says_in_a_sentence_that_the_database_cannot_be_written() {
    let (logs, _guard) = domovoi_testkit::log_capture::LogCapture::start();
    let a = api().await;
    let app = a.with_store_health(Arc::new(Stub {
        writable: Err(StoreError::Unwritable(
            "database or disk is full".to_owned(),
        )),
        current: Ok(true),
    }));
    let reply = a.send_to(app, Method::GET, "/readyz", None, None).await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text
    );
    assert_eq!(reply.body["failing"], json!(["store_writable"]));
    let why = reply.headers["x-domovoi-not-ready"].to_str().unwrap();
    assert!(
        why.contains("the hub cannot write to its database (the disk is full or read-only)"),
        "{why}"
    );
    // The sentence is fixed text; the error's own words stay in the log.
    assert!(!why.contains("database or disk is full"), "{why}");
    assert!(
        !reply.text.contains("database or disk is full"),
        "the error's own words stay out of the body: {}",
        reply.text
    );
    let line = logs.lines_with("the hub cannot write to its database; every change");
    assert_eq!(line.len(), 1, "{}", logs.text());
    assert!(
        line[0].contains("cause=\"database or disk is full\""),
        "{}",
        line[0]
    );
}

/// A store that is unwritable until a test lets it recover.
struct Flaky(std::sync::atomic::AtomicBool);

#[async_trait]
impl StoreHealth for Flaky {
    async fn writable(&self) -> Result<(), StoreError> {
        if self.0.load(std::sync::atomic::Ordering::SeqCst) {
            Ok(())
        } else {
            Err(StoreError::Unwritable("no space left".to_owned()))
        }
    }

    async fn migrations_current(&self) -> Result<bool, StoreError> {
        Ok(true)
    }
}

#[tokio::test]
async fn readyz_gives_a_sentence_per_failing_check_and_logs_once_when_it_recovers() {
    let (logs, _guard) = domovoi_testkit::log_capture::LogCapture::start();
    let a = api().await;
    let store = Arc::new(Flaky(std::sync::atomic::AtomicBool::new(false)));
    let app = a.with_store_health(store.clone());

    let down = a
        .send_to(app.clone(), Method::GET, "/readyz", None, None)
        .await;
    assert_eq!(
        down.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        down.text
    );
    assert_eq!(
        down.body["reasons"]["store_writable"],
        "the hub cannot write to its database (the disk is full or read-only)",
        "{}",
        down.text
    );
    assert!(logs.lines_with("the hub is ready again").is_empty());

    store.0.store(true, std::sync::atomic::Ordering::SeqCst);
    let up = a
        .send_to(app.clone(), Method::GET, "/readyz", None, None)
        .await;
    assert_eq!(up.status, StatusCode::OK, "{}", up.text);
    assert_eq!(up.body, json!({ "ready": true, "failing": [] }));
    a.send_to(app, Method::GET, "/readyz", None, None).await;
    assert_eq!(
        logs.lines_with("the hub is ready again").len(),
        1,
        "{}",
        logs.text()
    );
}
