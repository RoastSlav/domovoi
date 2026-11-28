//! The web port's limits: half-sent and idle connections are closed, the number of open
//! connections is capped, and a normal request still works.

use std::net::SocketAddr;
use std::time::Duration;

use axum::Router;
use axum::extract::ConnectInfo;
use axum::routing::get;
use domovoi_testkit::log_capture::LogCapture;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

use super::{WebLimits, serve};
use crate::agent_server::conn_gate::ConnLimits;

/// A server with a short header timeout, so a test waits a moment, not ten seconds. No
/// reserve places: tests that want them use `start_with`.
async fn start(
    connections: ConnLimits,
) -> (SocketAddr, CancellationToken, tokio::task::JoinHandle<()>) {
    start_with(WebLimits {
        connections,
        header_read: Duration::from_millis(200),
        reserve_lane: 0,
        evict_after: NEVER,
        loopback_reserve: 0,
        trusted_proxies: Vec::new(),
    })
    .await
}

async fn start_with(
    limits: WebLimits,
) -> (SocketAddr, CancellationToken, tokio::task::JoinHandle<()>) {
    let app = Router::new()
        .route(
            "/",
            get(|ConnectInfo(peer): ConnectInfo<SocketAddr>| async move {
                format!("hello {}", peer.ip())
            }),
        )
        .route("/readyz", get(|| async { "ready" }))
        .route("/api/secret", get(|| async { "secret" }));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let stop = CancellationToken::new();
    let task = tokio::spawn(serve(listener, app, stop.clone(), limits));
    (addr, stop, task)
}

/// An age no connection reaches: the tests that are not about eviction keep their places.
const NEVER: Duration = Duration::from_secs(3600);

const ROOMY: ConnLimits = ConnLimits {
    total: 64,
    per_source: 32,
};

/// Whether the server closes `stream` within a few seconds (a read ends with EOF or an error).
async fn closed_by_server(stream: &mut TcpStream) -> bool {
    let mut buf = [0u8; 1024];
    loop {
        match tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buf)).await {
            Err(_) => return false,
            Ok(Ok(0) | Err(_)) => return true,
            Ok(Ok(_)) => {}
        }
    }
}

#[tokio::test]
async fn a_connection_that_never_sends_a_request_is_closed() {
    let (addr, stop, task) = start(ROOMY).await;
    let mut idle = TcpStream::connect(addr).await.unwrap();
    assert!(
        closed_by_server(&mut idle).await,
        "an idle connection was kept open"
    );
    stop.cancel();
    task.await.unwrap();
}

#[tokio::test]
async fn a_half_sent_request_is_closed() {
    let (addr, stop, task) = start(ROOMY).await;
    let mut half = TcpStream::connect(addr).await.unwrap();
    half.write_all(b"GET /readyz HTTP/1.1\r\nHost: x\r\n")
        .await
        .unwrap();
    assert!(
        closed_by_server(&mut half).await,
        "a half-sent request was kept open"
    );
    stop.cancel();
    task.await.unwrap();
}

#[tokio::test]
async fn a_keep_alive_connection_is_closed_when_it_goes_quiet_and_requests_still_work() {
    let (addr, stop, task) = start(ROOMY).await;
    let mut conn = TcpStream::connect(addr).await.unwrap();
    conn.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n")
        .await
        .unwrap();
    let mut buf = [0u8; 512];
    let n = conn.read(&mut buf).await.unwrap();
    let reply = String::from_utf8_lossy(&buf[..n]).into_owned();
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    assert!(
        reply.contains("hello 127.0.0.1"),
        "the peer address reaches handlers: {reply}"
    );
    assert!(
        closed_by_server(&mut conn).await,
        "a quiet keep-alive connection stayed open"
    );
    stop.cancel();
    task.await.unwrap();
}

#[tokio::test]
async fn too_many_connections_from_one_address_are_refused_and_logged_once() {
    let (logs, _guard) = LogCapture::start();
    let (addr, stop, task) = start(ConnLimits {
        total: 10,
        per_source: 2,
    })
    .await;
    // Two sockets that stay quiet use this address's places.
    let first = TcpStream::connect(addr).await.unwrap();
    let second = TcpStream::connect(addr).await.unwrap();
    // The server takes them in order, so a third connect is judged after both.
    let mut third = TcpStream::connect(addr).await.unwrap();
    let mut fourth = TcpStream::connect(addr).await.unwrap();
    assert!(
        closed_by_server(&mut third).await,
        "the third connection was not refused"
    );
    assert!(
        closed_by_server(&mut fourth).await,
        "the fourth connection was not refused"
    );
    let lines = logs.lines_with("refused a web connection");
    assert_eq!(lines.len(), 1, "one line for two refusals: {}", logs.text());
    for field in [
        "WARN",
        "open_from_peer=2",
        "limit_per_peer=2",
        "limit_total=10",
    ] {
        assert!(lines[0].contains(field), "line lacks {field}: {}", lines[0]);
    }
    drop((first, second));
    stop.cancel();
    task.await.unwrap();
}

/// Sends one request on a fresh connection and returns the start of the answer.
async fn ask(addr: SocketAddr, request: &str) -> String {
    let mut conn = TcpStream::connect(addr).await.unwrap();
    conn.write_all(request.as_bytes()).await.unwrap();
    let mut buf = [0u8; 1024];
    let n = tokio::time::timeout(Duration::from_secs(5), conn.read(&mut buf))
        .await
        .unwrap()
        .unwrap();
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

fn lane_limits() -> WebLimits {
    WebLimits {
        connections: ConnLimits {
            total: 10,
            per_source: 2,
        },
        header_read: Duration::from_millis(200),
        reserve_lane: 2,
        evict_after: NEVER,
        loopback_reserve: 0,
        trusted_proxies: Vec::new(),
    }
}

#[tokio::test]
async fn a_probe_and_a_signed_in_request_get_through_when_the_address_is_full() {
    let (addr, stop, task) = start_with(lane_limits()).await;
    // A crowd behind one address (Docker's NAT, a proxy) holds both normal places.
    let _first = TcpStream::connect(addr).await.unwrap();
    let _second = TcpStream::connect(addr).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let ready = ask(
        addr,
        "GET /readyz HTTP/1.1
Host: x
Connection: close

",
    )
    .await;
    assert!(ready.starts_with("HTTP/1.1 200"), "{ready}");
    let session = ask(
        addr,
        "GET /api/secret HTTP/1.1
Host: x
Cookie: domovoi_session=abc
Connection: close

",
    )
    .await;
    assert!(session.starts_with("HTTP/1.1 200"), "{session}");
    let anonymous = ask(
        addr,
        "GET /api/secret HTTP/1.1
Host: x
Connection: close

",
    )
    .await;
    assert!(
        anonymous.starts_with("HTTP/1.1 503"),
        "the lane serves nothing else: {anonymous}"
    );
    stop.cancel();
    task.await.unwrap();
}

#[tokio::test]
async fn a_trusted_proxy_is_not_held_to_the_per_address_limit() {
    let mut limits = lane_limits();
    limits.reserve_lane = 0;
    limits.trusted_proxies = vec!["127.0.0.1".parse().unwrap()];
    let (addr, stop, task) = start_with(limits).await;
    let mut held = Vec::new();
    for _ in 0..5 {
        held.push(TcpStream::connect(addr).await.unwrap());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let reply = ask(
        addr,
        "GET / HTTP/1.1
Host: x
Connection: close

",
    )
    .await;
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    stop.cancel();
    task.await.unwrap();
}

#[tokio::test]
async fn loopback_has_places_of_its_own_when_the_port_is_full() {
    let mut limits = lane_limits();
    limits.reserve_lane = 0;
    limits.loopback_reserve = 2;
    let (addr, stop, task) = start_with(limits).await;
    let _first = TcpStream::connect(addr).await.unwrap();
    let _second = TcpStream::connect(addr).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let reply = ask(
        addr,
        "GET / HTTP/1.1
Host: x
Connection: close

",
    )
    .await;
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    stop.cancel();
    task.await.unwrap();
}

#[tokio::test]
async fn a_probe_gets_through_while_a_flood_from_its_own_address_holds_every_place() {
    let mut limits = lane_limits();
    // The flood is more connections than the normal places and the reserve lane together.
    limits.reserve_lane = 1;
    limits.evict_after = Duration::ZERO;
    let (addr, stop, task) = start_with(limits).await;
    let mut flood = Vec::new();
    for _ in 0..8 {
        flood.push(TcpStream::connect(addr).await.unwrap());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    for _ in 0..3 {
        let ready = ask(
            addr,
            "GET /readyz HTTP/1.1
Host: x
Connection: close

",
        )
        .await;
        assert!(
            ready.starts_with("HTTP/1.1 200"),
            "the probe was refused: {ready:?}"
        );
    }
    // A signed-in person is served in full, not just the probe paths.
    let page = ask(
        addr,
        "GET /api/secret HTTP/1.1
Host: x
Cookie: domovoi_session=abc
Connection: close

",
    )
    .await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page:?}");
    drop(flood);
    stop.cancel();
    task.await.unwrap();
}

#[tokio::test]
async fn a_connection_that_has_sent_a_request_is_not_closed_for_a_newcomer() {
    let mut limits = lane_limits();
    limits.reserve_lane = 0;
    limits.evict_after = Duration::ZERO;
    let (addr, stop, task) = start_with(limits).await;
    let mut busy = TcpStream::connect(addr).await.unwrap();
    busy.write_all(
        b"GET / HTTP/1.1
Host: x

",
    )
    .await
    .unwrap();
    let mut buf = [0u8; 512];
    let n = busy.read(&mut buf).await.unwrap();
    assert!(String::from_utf8_lossy(&buf[..n]).starts_with("HTTP/1.1 200"));
    let _quiet = TcpStream::connect(addr).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    // The address is full; the newcomer closes the quiet one, never the one in use.
    let reply = ask(
        addr,
        "GET / HTTP/1.1
Host: x
Connection: close

",
    )
    .await;
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply:?}");
    busy.write_all(
        b"GET / HTTP/1.1
Host: x
Connection: close

",
    )
    .await
    .unwrap();
    let n = busy.read(&mut buf).await.unwrap();
    assert!(
        String::from_utf8_lossy(&buf[..n]).starts_with("HTTP/1.1 200"),
        "the connection in use was closed"
    );
    stop.cancel();
    task.await.unwrap();
}
