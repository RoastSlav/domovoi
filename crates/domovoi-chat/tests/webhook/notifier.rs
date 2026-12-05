//! Requests, headers, status mapping and the destination guard.

use std::sync::Arc;
use std::time::Duration;

use domovoi_chat::webhook::{JsonWebhookNotifier, WebhookAuth, WebhookSettings};
use domovoi_core::ports::{ChatError, IncidentNotice, MessageKind, Notifier, OutboundMessage};
use domovoi_core::{OutboundMessageId, Severity};
use domovoi_testkit::FakeClock;
use hmac::{Hmac, KeyInit, Mac};
use jiff::SignedDuration;
use secrecy::SecretString;
use sha2::Sha256;
use uuid::Uuid;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const HOOK: &str = "/hook/url-token-9f3a";
const START: &str = "2026-11-01T08:00:00Z";

fn tls() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

fn message(severity: Option<Severity>) -> OutboundMessage {
    OutboundMessage::new(
        MessageKind::Digest,
        OutboundMessageId::from_uuid(Uuid::from_u128(0x0192_0000_0000_7000_8000_0000_0000_0001)),
        "Daily digest, 2026-11-01",
        "- nas: all quiet\n- web: 1 warning",
        severity,
    )
}

fn settings(url: String, auth: WebhookAuth) -> WebhookSettings {
    WebhookSettings {
        url: SecretString::from(url),
        auth,
        timeout: Duration::from_secs(5),
        min_severity: None,
        allow_http: false,
        hub_name: "home".to_owned(),
        public_url: Some("https://domovoi.example.net/".parse().unwrap()),
    }
}

fn notifier(settings: WebhookSettings) -> Result<JsonWebhookNotifier, ChatError> {
    tls();
    let clock = Arc::new(FakeClock::new(START.parse().unwrap()));
    JsonWebhookNotifier::new("webhook:test", settings, clock)
}

async fn server_with(response: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(HOOK))
        .respond_with(response)
        .mount(&server)
        .await;
    server
}

fn local(server: &MockServer, auth: WebhookAuth) -> JsonWebhookNotifier {
    notifier(settings(format!("{}{HOOK}", server.uri()), auth)).unwrap()
}

#[tokio::test]
async fn json_webhook_payload_snapshot() {
    let server = server_with(ResponseTemplate::new(204)).await;
    local(&server, WebhookAuth::None)
        .send(&message(Some(Severity::Warning)))
        .await
        .unwrap();
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1, "one body per message");
    assert_eq!(
        requests[0].headers.get("content-type").unwrap(),
        "application/json"
    );
    let body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
    insta::assert_json_snapshot!(body);
}

#[tokio::test]
async fn json_webhook_sends_bearer_header() {
    let server = server_with(ResponseTemplate::new(200)).await;
    let auth = WebhookAuth::Bearer(SecretString::from("tok-123".to_owned()));
    local(&server, auth).send(&message(None)).await.unwrap();
    let requests = server.received_requests().await.unwrap();
    assert_eq!(
        requests[0].headers.get("authorization").unwrap(),
        "Bearer tok-123"
    );
    assert!(requests[0].headers.get("x-domovoi-signature").is_none());
}

/// The receiver recipe from the guide: HMAC-SHA256 over `<timestamp>.<body>` with the
/// shared secret, compared with `x-domovoi-signature` (`sha256=<hex>`). This is the scheme
/// the hub's inbound webhooks verify.
fn verifies(secret: &str, timestamp: &str, body: &[u8], signature: &str) -> bool {
    let Some(sent) = signature
        .strip_prefix("sha256=")
        .and_then(|hex| hex::decode(hex).ok())
    else {
        return false;
    };
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(body);
    mac.verify_slice(&sent).is_ok()
}

#[tokio::test]
async fn json_webhook_hmac_signature_verifies_with_ingest_verifier() {
    let server = server_with(ResponseTemplate::new(200)).await;
    let auth = WebhookAuth::Hmac(SecretString::from("shared-key".to_owned()));
    local(&server, auth).send(&message(None)).await.unwrap();
    let request = &server.received_requests().await.unwrap()[0];
    let header = |name: &str| {
        request
            .headers
            .get(name)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned()
    };
    let stamp = header("x-domovoi-timestamp");
    assert_eq!(stamp, "1793520000", "the fake clock's time in Unix seconds");
    assert!(verifies(
        "shared-key",
        &stamp,
        &request.body,
        &header("x-domovoi-signature")
    ));
    assert!(!verifies(
        "other-key",
        &stamp,
        &request.body,
        &header("x-domovoi-signature")
    ));
    assert!(!verifies(
        "shared-key",
        "1793520001",
        &request.body,
        &header("x-domovoi-signature")
    ));
    assert!(request.headers.get("authorization").is_none());
}

#[tokio::test]
async fn json_webhook_idempotency_key_equals_message_id() {
    let server = server_with(ResponseTemplate::new(200)).await;
    let notifier = local(&server, WebhookAuth::None);
    let msg = message(None);
    notifier.send(&msg).await.unwrap();
    notifier.send(&msg).await.unwrap();
    let requests = server.received_requests().await.unwrap();
    for request in &requests {
        let key = request
            .headers
            .get("idempotency-key")
            .unwrap()
            .to_str()
            .unwrap();
        assert_eq!(key, msg.id.as_uuid().to_string());
        let body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(body["id"], key);
    }
}

async fn status_of(response: ResponseTemplate) -> Result<(), ChatError> {
    let server = server_with(response).await;
    local(&server, WebhookAuth::None).send(&message(None)).await
}

#[tokio::test]
async fn json_webhook_maps_status_codes() {
    assert_eq!(status_of(ResponseTemplate::new(201)).await, Ok(()));
    assert!(matches!(
        status_of(ResponseTemplate::new(408)).await,
        Err(ChatError::Transport(_))
    ));
    assert!(matches!(
        status_of(ResponseTemplate::new(503).set_body_string("secret-in-body")).await,
        Err(ChatError::Transport(_))
    ));
    assert!(matches!(
        status_of(ResponseTemplate::new(404)).await,
        Err(ChatError::Rejected(_))
    ));
    assert!(matches!(
        status_of(ResponseTemplate::new(401)).await,
        Err(ChatError::Rejected(_))
    ));
    assert_eq!(
        status_of(ResponseTemplate::new(429).insert_header("Retry-After", "7")).await,
        Err(ChatError::RateLimited {
            retry_after: Some(SignedDuration::from_secs(7))
        })
    );
    assert_eq!(
        status_of(ResponseTemplate::new(429).insert_header("Retry-After", "86400")).await,
        Err(ChatError::RateLimited {
            retry_after: Some(SignedDuration::from_secs(60))
        }),
        "a long wait is cut to a minute"
    );
    assert_eq!(
        status_of(ResponseTemplate::new(429)).await,
        Err(ChatError::RateLimited { retry_after: None })
    );
}

#[tokio::test]
async fn json_webhook_does_not_follow_redirects() {
    let target = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&target)
        .await;
    let server = server_with(
        ResponseTemplate::new(307).insert_header("Location", format!("{}/elsewhere", target.uri())),
    )
    .await;
    let result = local(
        &server,
        WebhookAuth::Bearer(SecretString::from("t".to_owned())),
    )
    .send(&message(None))
    .await;
    assert!(matches!(result, Err(ChatError::Rejected(_))), "{result:?}");
    assert!(target.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn json_webhook_never_leaks_url_or_secret_in_errors_or_debug() {
    let secrets = ["url-token-9f3a", "bearer-secret-77"];
    let auth = || WebhookAuth::Bearer(SecretString::from(secrets[1].to_owned()));
    let server = server_with(ResponseTemplate::new(500).set_body_string(secrets.join(" "))).await;
    let live = local(&server, auth());
    let mut texts = vec![format!("{live:?}")];
    texts.push(format!("{:?}", live.send(&message(None)).await));
    let dead = MockServer::start().await;
    let dead_url = format!("{}{HOOK}", dead.uri());
    drop(dead);
    let down = notifier(settings(dead_url, auth())).unwrap();
    texts.push(format!("{:?}", down.send(&message(None)).await));
    let bad = notifier(settings(format!("ftp://example.net{HOOK}"), auth()));
    texts.push(format!("{:?}", bad.err()));
    for text in texts {
        for secret in secrets {
            assert!(!text.contains(secret), "{secret} leaked in {text}");
        }
        assert!(!text.contains("127.0.0.1"), "the address leaked in {text}");
    }
}

#[tokio::test]
async fn json_webhook_enforces_timeout() {
    let server = server_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(5))).await;
    let mut slow = settings(format!("{}{HOOK}", server.uri()), WebhookAuth::None);
    slow.timeout = Duration::from_millis(150);
    let result = notifier(slow).unwrap().send(&message(None)).await;
    assert!(matches!(result, Err(ChatError::Transport(_))), "{result:?}");
}

#[test]
fn json_webhook_refuses_link_local_destination() {
    for url in [
        "https://169.254.169.254/latest/meta-data",
        "http://169.254.169.254/",
        "https://[fe80::1]/hook",
        "https://[::ffff:169.254.169.254]/hook",
    ] {
        for allow_http in [false, true] {
            let mut s = settings(url.to_owned(), WebhookAuth::None);
            s.allow_http = allow_http;
            let result = notifier(s);
            assert!(matches!(result, Err(ChatError::Rejected(_))), "{url}");
        }
    }
}

#[test]
fn json_webhook_refuses_plain_http_to_public_host() {
    let public = "http://93.184.216.34/hook";
    assert!(matches!(
        notifier(settings(public.to_owned(), WebhookAuth::None)),
        Err(ChatError::Rejected(_))
    ));
    let mut allowed = settings(public.to_owned(), WebhookAuth::None);
    allowed.allow_http = true;
    assert!(notifier(allowed).is_ok(), "allow_http opens it");
    for private in [
        "http://127.0.0.1:8080/x",
        "http://192.168.1.20/x",
        "http://[::1]/x",
    ] {
        assert!(
            notifier(settings(private.to_owned(), WebhookAuth::None)).is_ok(),
            "{private}"
        );
    }
    assert!(
        notifier(settings(
            "https://93.184.216.34/x".to_owned(),
            WebhookAuth::None
        ))
        .is_ok()
    );
}

#[tokio::test]
async fn json_webhook_skips_messages_below_min_severity() {
    let server = server_with(ResponseTemplate::new(200)).await;
    let mut s = settings(format!("{}{HOOK}", server.uri()), WebhookAuth::None);
    s.min_severity = Some(Severity::Warning);
    let notifier = notifier(s).unwrap();
    notifier.send(&message(Some(Severity::Info))).await.unwrap();
    assert!(server.received_requests().await.unwrap().is_empty());
    notifier
        .send(&message(Some(Severity::Critical)))
        .await
        .unwrap();
    notifier.send(&message(None)).await.unwrap();
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

fn incident_event(
    kind: MessageKind,
    severity: Severity,
    previous: Option<Severity>,
) -> OutboundMessage {
    let incident = IncidentNotice {
        id: domovoi_core::IncidentId::from_uuid(Uuid::from_u128(
            0x0192_0000_0000_7000_8000_0000_0000_00aa,
        )),
        host: "nas".to_owned(),
        severity,
        previous_severity: previous,
        title: "Disk almost full".to_owned(),
        status: if kind == MessageKind::IncidentResolved {
            "resolved"
        } else {
            "open"
        },
        sequence: 42,
        occurred_at: "2026-11-01T07:59:30Z".parse().unwrap(),
    };
    OutboundMessage::new(
        kind,
        OutboundMessageId::for_incident_event("webhook:test", 42),
        "Disk almost full",
        format!("[{severity}] Disk almost full on nas"),
        Some(severity),
    )
    .with_incident(incident)
}

async fn incident_body(
    message: OutboundMessage,
    min: Option<Severity>,
) -> Option<serde_json::Value> {
    let server = server_with(ResponseTemplate::new(204)).await;
    let mut s = settings(format!("{}{HOOK}", server.uri()), WebhookAuth::None);
    s.min_severity = min;
    notifier(s).unwrap().send(&message).await.unwrap();
    let requests = server.received_requests().await.unwrap();
    requests
        .first()
        .map(|request| serde_json::from_slice(&request.body).unwrap())
}

#[tokio::test]
async fn incident_opened_payload_snapshot() {
    let message = incident_event(MessageKind::IncidentOpened, Severity::Warning, None);
    insta::assert_json_snapshot!(incident_body(message, None).await.unwrap());
}

#[tokio::test]
async fn incident_escalated_payload_snapshot() {
    let message = incident_event(
        MessageKind::IncidentEscalated,
        Severity::Critical,
        Some(Severity::Warning),
    );
    insta::assert_json_snapshot!(incident_body(message, None).await.unwrap());
}

#[tokio::test]
async fn incident_reopened_payload_snapshot() {
    let message = incident_event(MessageKind::IncidentReopened, Severity::Warning, None);
    insta::assert_json_snapshot!(incident_body(message, None).await.unwrap());
}

#[tokio::test]
async fn incident_resolved_payload_snapshot() {
    let message = incident_event(MessageKind::IncidentResolved, Severity::Warning, None);
    insta::assert_json_snapshot!(incident_body(message, None).await.unwrap());
}

#[tokio::test]
async fn incident_payload_carries_no_triage_text_and_the_message_id_is_stable() {
    let first = incident_body(
        incident_event(MessageKind::IncidentOpened, Severity::Warning, None),
        None,
    )
    .await
    .unwrap();
    let again = incident_body(
        incident_event(MessageKind::IncidentOpened, Severity::Warning, None),
        None,
    )
    .await
    .unwrap();
    assert_eq!(first["id"], again["id"], "the same event keeps its id");
    let text = first.to_string();
    for word in ["triage", "verdict", "evidence", "next_step"] {
        assert!(!text.contains(word), "{word} must not leave in an event");
    }
    assert_eq!(first["version"], 1);
}

#[tokio::test]
async fn json_webhook_leaves_the_severity_floor_of_incident_events_to_the_hub() {
    let message = incident_event(MessageKind::IncidentResolved, Severity::Info, None);
    assert!(
        incident_body(message, Some(Severity::Warning))
            .await
            .is_some(),
        "an announced incident's later events go out whatever their severity"
    );
}
