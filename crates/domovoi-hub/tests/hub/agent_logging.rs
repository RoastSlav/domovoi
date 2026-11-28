//! What the hub logs when an agent is refused or leaves.

use domovoi_core::AgentId;
use domovoi_proto::PROTOCOL_VERSION;
use domovoi_proto::messages::RejectReason;
use domovoi_testkit::log_capture::LogCapture;
use jiff::SignedDuration;

use crate::agent::{FakeAgent, enroll, new_key, rejected};
use crate::harness::{Hub, pump};

#[tokio::test]
async fn a_wrong_enrollment_token_is_logged_with_the_peer_and_a_sentence() {
    let hub = Hub::start().await;
    let (logs, _guard) = LogCapture::start();
    let mut agent = FakeAgent::connect(hub.addr).await;
    let reply = pump(
        &hub.clock,
        SignedDuration::from_millis(100),
        agent.enroll("not-a-token", &new_key()),
    )
    .await;
    assert_eq!(rejected(&reply), Some(RejectReason::BadToken));
    agent.closed().await;
    let lines = logs.lines_with("agent handshake failed");
    assert_eq!(lines.len(), 1, "{}", logs.text());
    for field in ["WARN", "peer=127.0.0.1", "not one this hub issued"] {
        assert!(lines[0].contains(field), "lacks {field}: {}", lines[0]);
    }
    assert!(
        !lines[0].contains("BadToken"),
        "an enum name is not a reason"
    );
    assert!(
        !lines[0].contains("not-a-token"),
        "the token is never logged"
    );
}

/// The refusal line a wrong enrollment token produced, after `attempt` ran once.
async fn token_refusal_line(hub: &Hub, token: &str) -> String {
    let (logs, _guard) = LogCapture::start();
    let mut agent = FakeAgent::connect(hub.addr).await;
    let reply = pump(
        &hub.clock,
        SignedDuration::from_millis(100),
        agent.enroll(token, &new_key()),
    )
    .await;
    assert_eq!(rejected(&reply), Some(RejectReason::BadToken));
    agent.closed().await;
    logs.lines_with("agent handshake failed").remove(0)
}

#[tokio::test]
async fn the_log_tells_an_unknown_a_used_and_an_expired_enrollment_token_apart() {
    let hub = Hub::start().await;
    let unknown = token_refusal_line(&hub, "not-a-token").await;
    assert!(unknown.contains("not one this hub issued"), "{unknown}");

    let (_, used_token) = hub.token("nas").await;
    let mut agent = FakeAgent::connect(hub.addr).await;
    agent.enroll(&used_token, &new_key()).await;
    drop(agent);
    let used = token_refusal_line(&hub, &used_token).await;
    assert!(used.contains("already used"), "{used}");
    assert!(!used.contains(&used_token), "the token is never logged");

    let (_, late_token) = hub.token("stale").await;
    hub.clock.advance(SignedDuration::from_mins(16));
    let expired = token_refusal_line(&hub, &late_token).await;
    assert!(expired.contains("expired before it was used"), "{expired}");
}

#[tokio::test]
async fn a_scanner_repeating_the_same_refusal_gets_one_line_not_one_per_connection() {
    let hub = Hub::start().await;
    let (logs, _guard) = LogCapture::start();
    for _ in 0..5 {
        let mut agent = FakeAgent::connect(hub.addr).await;
        let reply = pump(
            &hub.clock,
            SignedDuration::from_millis(100),
            agent.enroll("guess", &new_key()),
        )
        .await;
        assert_eq!(rejected(&reply), Some(RejectReason::BadToken));
        agent.closed().await;
    }
    let lines = logs.lines_with("agent handshake failed");
    assert_eq!(lines.len(), 1, "five refusals, one line: {}", logs.text());
    assert!(lines[0].contains("suppressed=0"), "{}", lines[0]);
}

#[tokio::test]
async fn a_connection_that_fails_tls_is_logged_once_at_info_with_its_peer() {
    use tokio::io::AsyncWriteExt;
    let hub = Hub::start().await;
    let (logs, _guard) = LogCapture::start();
    for _ in 0..3 {
        let mut plain = tokio::net::TcpStream::connect(hub.addr).await.unwrap();
        plain
            .write_all(
                b"GET / HTTP/1.1
Host: x

",
            )
            .await
            .unwrap();
        let mut sink = Vec::new();
        let _ = tokio::io::AsyncReadExt::read_to_end(&mut plain, &mut sink).await;
    }
    let mut lines = Vec::new();
    for _ in 0..50 {
        lines = logs.lines_with("agent connection refused before the handshake");
        if !lines.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(lines.len(), 1, "{}", logs.text());
    for field in ["INFO", "peer=127.0.0.1", "suppressed=0", "TLS"] {
        assert!(lines[0].contains(field), "lacks {field}: {}", lines[0]);
    }
}

#[tokio::test]
async fn a_revoked_agent_is_named_by_host_and_ids() {
    let hub = Hub::start().await;
    let ident = enroll(&hub, "nas").await;
    assert!(hub.server.revoke_agent(ident.host).await.unwrap());
    let (logs, _guard) = LogCapture::start();
    let mut agent = FakeAgent::connect(hub.addr).await;
    let reply = agent.hello(ident.agent, PROTOCOL_VERSION).await;
    assert_eq!(rejected(&reply), Some(RejectReason::Revoked));
    agent.closed().await;
    let lines = logs.lines_with("agent handshake failed");
    assert_eq!(lines.len(), 1, "{}", logs.text());
    for field in [
        "host=nas".to_owned(),
        format!("host_id={}", ident.host),
        format!("agent_id={}", ident.agent),
        "revoked or replaced".to_owned(),
        "peer=127.0.0.1".to_owned(),
    ] {
        assert!(lines[0].contains(&field), "lacks {field}: {}", lines[0]);
    }
}

#[tokio::test]
async fn an_unknown_agent_is_refused_with_the_id_it_claimed() {
    let hub = Hub::start().await;
    let (logs, _guard) = LogCapture::start();
    let claimed = AgentId::new();
    let mut agent = FakeAgent::connect(hub.addr).await;
    let reply = agent.hello(claimed, PROTOCOL_VERSION).await;
    assert_eq!(rejected(&reply), Some(RejectReason::UnknownAgent));
    let line = logs.lines_with("agent handshake failed").remove(0);
    assert!(line.contains(&format!("agent_id={claimed}")), "{line}");
    assert!(line.contains("never enrolled here"), "{line}");
}
