//! Path, headers, body, transaction ids, error mapping and the token staying secret.

use std::time::Duration;

use domovoi_chat::matrix::{MatrixNotifier, MatrixSettings};
use domovoi_core::ports::{ChatError, IncidentNotice, MessageKind, Notifier, OutboundMessage};
use domovoi_core::{IncidentId, OutboundMessageId, Severity};
use secrecy::SecretString;
use serde_json::Value;
use uuid::Uuid;
use wiremock::matchers::{method, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TOKEN: &str = "syt_c3VwZXJzZWNyZXQ_tokenvalue";
const ROOM: &str = "!abc123:example.org";

fn tls() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

fn settings(homeserver: String) -> MatrixSettings {
    MatrixSettings {
        homeserver,
        access_token: SecretString::from(TOKEN.to_owned()),
        room_id: ROOM.to_owned(),
        timeout: Duration::from_secs(5),
        min_severity: None,
        allow_http: false,
        public_url: Some("https://domovoi.example.net/".parse().unwrap()),
    }
}

fn notifier(settings: MatrixSettings) -> Result<MatrixNotifier, ChatError> {
    tls();
    MatrixNotifier::new("matrix:test", settings)
}

fn message(n: u128) -> OutboundMessage {
    OutboundMessage::new(
        MessageKind::Digest,
        OutboundMessageId::from_uuid(Uuid::from_u128(
            0x0192_0000_0000_7000_8000_0000_0000_0000 + n,
        )),
        "Daily digest <today>",
        "- nas: all quiet\n- web: 1 warning & a note",
        Some(Severity::Warning),
    )
}

async fn server_with(response: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path_regex(
            r"^/_matrix/client/v3/rooms/.+/send/m\.room\.message/.+$",
        ))
        .respond_with(response)
        .mount(&server)
        .await;
    server
}

fn ok() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(serde_json::json!({"event_id": "$e"}))
}

async fn status_of(response: ResponseTemplate) -> Result<(), ChatError> {
    let server = server_with(response).await;
    notifier(settings(server.uri()))
        .unwrap()
        .send(&message(1))
        .await
}

#[tokio::test]
async fn matrix_puts_an_m_text_message_with_bearer_to_the_send_path() {
    let server = server_with(ok()).await;
    notifier(settings(server.uri()))
        .unwrap()
        .send(&message(1))
        .await
        .unwrap();
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method.as_str(), "PUT");
    assert_eq!(
        request.url.path(),
        "/_matrix/client/v3/rooms/%21abc123%3Aexample.org/send/m.room.message/01920000-0000-7000-8000-000000000001"
    );
    assert_eq!(
        request.headers.get("authorization").unwrap(),
        &format!("Bearer {TOKEN}")
    );
    let body: Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(body["msgtype"], "m.text");
    assert_eq!(body["format"], "org.matrix.custom.html");
    insta::assert_json_snapshot!(body);
}

#[tokio::test]
async fn matrix_escapes_html_but_keeps_the_plain_body_as_written() {
    let server = server_with(ok()).await;
    notifier(settings(server.uri()))
        .unwrap()
        .send(&message(1))
        .await
        .unwrap();
    let body: Value =
        serde_json::from_slice(&server.received_requests().await.unwrap()[0].body).unwrap();
    let html = body["formatted_body"].as_str().unwrap();
    assert!(
        html.contains("&lt;today&gt;") && html.contains("&amp; a note"),
        "{html}"
    );
    assert!(!html.contains("<today>"), "{html}");
    assert!(body["body"].as_str().unwrap().contains("<today>"));
}

#[tokio::test]
async fn matrix_uses_a_distinct_transaction_id_per_message_and_the_same_for_a_retry() {
    let server = server_with(ok()).await;
    let matrix = notifier(settings(server.uri())).unwrap();
    matrix.send(&message(1)).await.unwrap();
    matrix.send(&message(2)).await.unwrap();
    matrix.send(&message(1)).await.unwrap();
    let txns: Vec<String> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().rsplit('/').next().unwrap().to_owned())
        .collect();
    assert_ne!(txns[0], txns[1]);
    assert_eq!(txns[0], txns[2], "a retried message is the same event");
}

fn incident(host: &str) -> OutboundMessage {
    OutboundMessage::new(
        MessageKind::IncidentOpened,
        OutboundMessageId::from_uuid(Uuid::from_u128(7)),
        "Disk almost full",
        "",
        Some(Severity::Critical),
    )
    .with_incident(IncidentNotice {
        id: IncidentId::from_uuid(Uuid::from_u128(0x0192_0000_0000_7000_8000_0000_0000_00aa)),
        host: host.to_owned(),
        severity: Severity::Critical,
        previous_severity: None,
        title: "Disk almost full".to_owned(),
        status: "open",
        sequence: 1,
        occurred_at: "2026-11-01T08:00:00Z".parse().unwrap(),
    })
}

#[tokio::test]
async fn matrix_incident_message_names_severity_host_and_links_the_incident() {
    let server = server_with(ok()).await;
    notifier(settings(server.uri()))
        .unwrap()
        .send(&incident("nas"))
        .await
        .unwrap();
    let body: Value =
        serde_json::from_slice(&server.received_requests().await.unwrap()[0].body).unwrap();
    insta::assert_json_snapshot!("incident", body);
}

#[tokio::test]
async fn matrix_message_has_no_link_without_a_public_url() {
    let server = server_with(ok()).await;
    let mut s = settings(server.uri());
    s.public_url = None;
    notifier(s).unwrap().send(&message(1)).await.unwrap();
    let body: Value =
        serde_json::from_slice(&server.received_requests().await.unwrap()[0].body).unwrap();
    assert!(!body["body"].as_str().unwrap().contains("http"));
    assert!(!body["formatted_body"].as_str().unwrap().contains("<a "));
}

#[tokio::test]
async fn matrix_maps_status_codes() {
    assert!(matches!(
        status_of(ResponseTemplate::new(403).set_body_json(serde_json::json!({
            "errcode": "M_FORBIDDEN", "error": "You are not in the room"
        })))
        .await,
        Err(ChatError::Rejected(m)) if m == "the homeserver answered 403 (M_FORBIDDEN)"
    ));
    assert!(matches!(
        status_of(ResponseTemplate::new(502)).await,
        Err(ChatError::Transport(m)) if m == "the homeserver answered 502"
    ));
    assert!(matches!(
        status_of(ResponseTemplate::new(408)).await,
        Err(ChatError::Transport(_))
    ));
}

#[tokio::test]
async fn matrix_honours_retry_after_ms_on_429() {
    let limited = ResponseTemplate::new(429).set_body_json(serde_json::json!({
        "errcode": "M_LIMIT_EXCEEDED", "error": "Too many requests", "retry_after_ms": 2500
    }));
    match status_of(limited).await {
        Err(ChatError::RateLimited { retry_after }) => {
            assert_eq!(retry_after.unwrap().as_millis(), 2500);
        }
        other => panic!("{other:?}"),
    }
    let huge = ResponseTemplate::new(429).set_body_json(
        serde_json::json!({"errcode": "M_LIMIT_EXCEEDED", "retry_after_ms": 9_999_999}),
    );
    match status_of(huge).await {
        Err(ChatError::RateLimited { retry_after }) => {
            assert_eq!(
                retry_after.unwrap().as_secs(),
                60,
                "cut to the longest wait"
            );
        }
        other => panic!("{other:?}"),
    }
    match status_of(ResponseTemplate::new(429).insert_header("retry-after", "3")).await {
        Err(ChatError::RateLimited { retry_after }) => {
            assert_eq!(retry_after.unwrap().as_secs(), 3);
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn matrix_errors_and_debug_never_carry_the_token_or_what_the_server_sent() {
    let echo = ResponseTemplate::new(401).set_body_json(serde_json::json!({
        "errcode": "M_UNKNOWN_TOKEN",
        "error": format!("Unknown access token {TOKEN}")
    }));
    let err = status_of(echo).await.unwrap_err().to_string();
    assert!(
        !err.contains(TOKEN) && !err.contains("Unknown access"),
        "{err}"
    );
    assert!(err.contains("M_UNKNOWN_TOKEN"));

    let server = server_with(ok()).await;
    let matrix = notifier(settings(server.uri())).unwrap();
    let debug = format!("{matrix:?}");
    assert!(
        !debug.contains(TOKEN) && !debug.contains("abc123"),
        "{debug}"
    );

    let unreachable = notifier(settings("http://127.0.0.1:9".to_owned()))
        .unwrap()
        .send(&message(1))
        .await
        .unwrap_err()
        .to_string();
    assert!(
        !unreachable.contains(TOKEN) && !unreachable.contains("127.0.0.1"),
        "{unreachable}"
    );
}

#[tokio::test]
async fn matrix_error_text_for_a_timeout_does_not_carry_the_token() {
    let slow = ResponseTemplate::new(200).set_delay(Duration::from_secs(5));
    let server = server_with(slow).await;
    let mut s = settings(server.uri());
    s.timeout = Duration::from_millis(100);
    let err = notifier(s).unwrap().send(&message(1)).await.unwrap_err();
    assert!(
        matches!(&err, ChatError::Transport(m) if m == "the request timed out"),
        "{err:?}"
    );
    assert!(!err.to_string().contains(TOKEN));
}

#[tokio::test]
async fn matrix_does_not_follow_redirects() {
    let redirect = ResponseTemplate::new(302).insert_header("location", "http://127.0.0.1:1/x");
    let err = status_of(redirect).await.unwrap_err();
    assert!(matches!(err, ChatError::Rejected(_)), "{err:?}");
}

#[test]
fn matrix_refuses_an_alias_a_bad_homeserver_and_an_unusable_token() {
    let refused = |s: MatrixSettings| notifier(s).err().map(|e| e.to_string()).unwrap();
    let mut s = settings("https://matrix.example.org".to_owned());
    s.room_id = "#room:example.org".to_owned();
    assert!(refused(s).contains("aliases do not work"));
    assert!(refused(settings("ftp://matrix.example.org".to_owned())).contains("http or https"));
    assert!(refused(settings("http://169.254.169.254".to_owned())).contains("link-local"));
    assert!(refused(settings("http://203.0.113.9".to_owned())).contains("allow_http"));
    let mut s = settings("https://matrix.example.org".to_owned());
    s.access_token = SecretString::from("bad\ntoken".to_owned());
    let message = refused(s);
    assert!(!message.contains("bad"), "{message}");
}

#[tokio::test]
async fn matrix_skips_messages_below_min_severity() {
    let server = server_with(ok()).await;
    let mut s = settings(server.uri());
    s.min_severity = Some(Severity::Critical);
    notifier(s).unwrap().send(&message(1)).await.unwrap();
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn matrix_shows_markdown_bold_as_bold_and_leaves_an_unpaired_marker_alone() {
    let server = server_with(ok()).await;
    let matrix = notifier(settings(server.uri())).unwrap();
    let mut msg = message(1);
    msg.markdown = "**Advisories**\n- a ** b\n**<b>**".to_owned();
    matrix.send(&msg).await.unwrap();
    let body: Value =
        serde_json::from_slice(&server.received_requests().await.unwrap()[0].body).unwrap();
    let html = body["formatted_body"].as_str().unwrap();
    assert!(
        html.contains("<strong>Advisories</strong><br>- a ** b<br><strong>&lt;b&gt;</strong>"),
        "{html}"
    );
}
