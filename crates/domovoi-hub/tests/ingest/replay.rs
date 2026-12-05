//! Timestamped HMAC requests: good inside a five-minute window, and only once.

use axum::body::Body;
use axum::http::{HeaderValue, Request, StatusCode};
use domovoi_config::hub::WebhookAuth;
use domovoi_core::ports::Clock;
use hmac::{Hmac, KeyInit, Mac};
use jiff::SignedDuration;
use sha2::Sha256;
use tower::ServiceExt;

use super::{BODY, Harness, SECRET, config, signature};

fn stamped_signature(stamp: &str, body: &str) -> String {
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(SECRET.as_bytes()).unwrap();
    mac.update(stamp.as_bytes());
    mac.update(b".");
    mac.update(body.as_bytes());
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

impl Harness {
    fn now_secs(&self) -> i64 {
        self.clock.now().as_second()
    }

    /// Sends `body` with `stamp` in the timestamp header and `signature` as given.
    async fn send_stamped(&self, body: &str, stamp: &str, signature: String) -> StatusCode {
        let request = Request::post("/hooks/alerts")
            .header("x-domovoi-timestamp", HeaderValue::from_str(stamp).unwrap())
            .header(
                "x-domovoi-signature",
                HeaderValue::from_str(&signature).unwrap(),
            )
            .body(Body::from(body.to_owned()))
            .unwrap();
        self.router.clone().oneshot(request).await.unwrap().status()
    }

    /// Sends `body` signed correctly at the Unix second `at`.
    async fn stamped(&self, body: &str, at: i64) -> StatusCode {
        let stamp = at.to_string();
        let signature = stamped_signature(&stamp, body);
        self.send_stamped(body, &stamp, signature).await
    }
}

#[tokio::test]
async fn a_timestamped_request_is_accepted_once_and_a_replay_is_409() {
    let harness = Harness::new(WebhookAuth::Hmac);
    let now = harness.now_secs();
    assert_eq!(harness.stamped(BODY, now).await, StatusCode::ACCEPTED);
    harness.clock.advance(SignedDuration::from_secs(30));
    assert_eq!(harness.stamped(BODY, now).await, StatusCode::CONFLICT);
    assert_eq!(harness.sink.batches().len(), 1, "the replay raised nothing");
}

#[tokio::test]
async fn the_same_body_signed_at_another_second_is_a_new_request() {
    let harness = Harness::new(WebhookAuth::Hmac);
    let now = harness.now_secs();
    assert_eq!(harness.stamped(BODY, now).await, StatusCode::ACCEPTED);
    assert_eq!(harness.stamped(BODY, now + 1).await, StatusCode::ACCEPTED);
    assert_eq!(harness.sink.batches().len(), 2);
}

#[tokio::test]
async fn a_timestamp_more_than_five_minutes_off_is_refused() {
    let harness = Harness::new(WebhookAuth::Hmac);
    let now = harness.now_secs();
    assert_eq!(
        harness.stamped(BODY, now - 301).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        harness.stamped(BODY, now + 301).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(harness.stamped(BODY, now - 299).await, StatusCode::ACCEPTED);
    assert_eq!(harness.sink.batches().len(), 1);
}

#[tokio::test]
async fn a_captured_request_is_refused_once_its_window_has_passed() {
    let harness = Harness::new(WebhookAuth::Hmac);
    let now = harness.now_secs();
    assert_eq!(harness.stamped(BODY, now).await, StatusCode::ACCEPTED);
    harness.clock.advance(SignedDuration::from_mins(10));
    assert_eq!(
        harness.stamped(BODY, now).await,
        StatusCode::UNAUTHORIZED,
        "forgotten by the replay set, but too old to accept"
    );
}

#[tokio::test]
async fn a_timestamp_the_signature_does_not_cover_is_refused() {
    let harness = Harness::new(WebhookAuth::Hmac);
    let now = harness.now_secs();
    let old = (now - 3600).to_string();
    let fresh = now.to_string();
    // An old request with its timestamp swapped for a fresh one.
    let status = harness
        .send_stamped(BODY, &fresh, stamped_signature(&old, BODY))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // A body-only signature with a timestamp added.
    let status = harness.send_stamped(BODY, &fresh, signature(BODY)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(harness.sink.batches().is_empty());
}

#[tokio::test]
async fn a_timestamp_that_is_not_unix_seconds_is_refused() {
    let harness = Harness::new(WebhookAuth::Hmac);
    let stamp = "2026-10-31T12:00:00Z";
    let status = harness
        .send_stamped(BODY, stamp, stamped_signature(stamp, BODY))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn require_timestamp_refuses_a_body_only_signature() {
    let mut strict = config(WebhookAuth::Hmac, None);
    strict.require_timestamp = true;
    let harness = Harness::with_config(strict);
    assert_eq!(harness.hmac(BODY).await.status(), StatusCode::UNAUTHORIZED);
    let now = harness.now_secs();
    assert_eq!(harness.stamped(BODY, now).await, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn a_signed_request_refused_by_the_rate_limit_can_be_retried() {
    let harness = Harness::new(WebhookAuth::Hmac);
    let now = harness.now_secs();
    for i in 0..60 {
        let body = BODY.replace("Backup failed", &format!("Backup failed {i}"));
        assert_eq!(harness.stamped(&body, now).await, StatusCode::ACCEPTED);
    }
    assert_eq!(
        harness.stamped(BODY, now).await,
        StatusCode::TOO_MANY_REQUESTS
    );
    harness.clock.advance(SignedDuration::from_secs(1));
    assert_eq!(
        harness.stamped(BODY, now).await,
        StatusCode::ACCEPTED,
        "a 429 does not mark the request as seen"
    );
}

#[tokio::test]
async fn a_signature_made_by_the_json_notifier_passes_the_inbound_verifier() {
    let harness = Harness::new(WebhookAuth::Hmac);
    let now = harness.now_secs();
    let signature =
        domovoi_chat::webhook::payload::signature(SECRET.as_bytes(), now, BODY.as_bytes()).unwrap();
    assert_eq!(
        harness
            .send_stamped(BODY, &now.to_string(), signature)
            .await,
        StatusCode::ACCEPTED,
        "one recipe verifies both directions"
    );
}
