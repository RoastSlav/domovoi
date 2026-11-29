//! The web port's accept loop, with the limits plain `axum::serve` does not have.
//!
//! Without them one host with a script can take the UI and the API down: a connection that
//! never sends a request, or sends half of one, is kept open for ever, and every one costs a
//! file descriptor. Here a request's headers must arrive within [`HEADER_READ_TIMEOUT`] (an
//! idle keep-alive connection is closed by the same timer, since the next request's headers
//! must arrive within it too), and the number of open connections is capped in total and per
//! source address. These are constants, not settings: they protect the hub from its own
//! descriptor limit, and a value nobody should need to change is not worth a settings key.

mod evict;
mod reserve;
#[cfg(test)]
mod tests;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::{ConnectInfo, Extension, Request};
use axum::middleware::{self, Next};
use domovoi_core::log_gate::{Gate, RateLimitedLog};
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use self::evict::{Idlers, Registered};
use crate::agent_server::accept_log::AcceptErrors;
use crate::agent_server::conn_gate::{ConnGate, ConnLimits, ConnPermit, Refused};

/// How long a client may take to send a request's headers, and how long a keep-alive
/// connection may wait for the next request.
pub(crate) const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);

/// Open web connections allowed at once: 512 in all, 128 from one address. A browser uses a
/// handful. Behind a reverse proxy every browser has the proxy's address, so the per-address
/// limit applies to the proxy as a whole; it is set well above what one household or team
/// opens.
pub(crate) const WEB_LIMITS: ConnLimits = ConnLimits {
    total: 512,
    per_source: 128,
};

/// Places kept beyond the limits, for the two kinds of caller that must still get through
/// when a crowd (or a flood behind one shared address) has filled the port: see
/// [`WebLimits::reserve_lane`] and [`WebLimits::loopback_reserve`].
const RESERVE: usize = 16;

/// How long a connection in the reserve lane may take to send its headers.
const RESERVE_HEADER_READ: Duration = Duration::from_secs(3);

/// How old a connection that has sent no request must be before a newcomer from the same
/// address may close it: long enough that a client which has just connected can send its
/// request, short enough that a flood of idle connections cannot keep every place young.
const EVICT_AFTER: Duration = Duration::from_millis(100);

/// How often a full port writes a line.
const LINE_EVERY: Duration = Duration::from_secs(10);

/// The limits one web server runs with.
#[derive(Debug, Clone)]
pub(crate) struct WebLimits {
    /// Open connections allowed.
    pub(crate) connections: ConnLimits,
    /// The header read and keep-alive idle timeout.
    pub(crate) header_read: Duration,
    /// Extra places for connections that arrive when their address or the port is full:
    /// they may only ask for `/healthz` and `/readyz` or carry a session cookie, so a
    /// monitor and a signed-in person get through while a crowd behind the same address
    /// (Docker's NAT, a reverse proxy) holds the normal places.
    pub(crate) reserve_lane: usize,
    /// A newcomer from an address that is over its limit closes that address's oldest
    /// connection which has sent no request, if it is at least this old. A probe behind
    /// the same NAT as a flood of idle connections gets through that way.
    pub(crate) evict_after: Duration,
    /// Extra places only a loopback peer may use, for the hub's own health check.
    pub(crate) loopback_reserve: usize,
    /// Peers that are reverse proxies. Every client reaches the hub from their address, so
    /// the per-address limit does not apply to them; the total limit still does.
    pub(crate) trusted_proxies: Vec<IpAddr>,
}

impl Default for WebLimits {
    fn default() -> Self {
        Self {
            connections: WEB_LIMITS,
            header_read: HEADER_READ_TIMEOUT,
            reserve_lane: RESERVE,
            evict_after: EVICT_AFTER,
            loopback_reserve: RESERVE,
            trusted_proxies: Vec::new(),
        }
    }
}

/// Where a connection was admitted, which decides what it may ask for.
enum Admission {
    /// A normal place, or a loopback peer's reserve: everything is served.
    Full(ConnPermit),
    /// A reserve-lane place: only health probes and requests with a session cookie.
    Lane(ConnPermit),
}

/// Finds a place for a connection from `peer`, or says why there is none.
async fn admit(
    gate: &ConnGate,
    idlers: &Idlers,
    peer: IpAddr,
    limits: &WebLimits,
) -> Result<Admission, Refused> {
    let base = limits.connections;
    let normal = if limits.trusted_proxies.contains(&peer) {
        ConnLimits {
            per_source: usize::MAX,
            ..base
        }
    } else {
        base
    };
    let refused = match gate.try_acquire_under(peer, normal) {
        Ok(permit) => return Ok(Admission::Full(permit)),
        Err(refused) => refused,
    };
    if idlers.evict_oldest_idle(peer, Instant::now(), limits.evict_after) {
        // The closed connection gives its place back as its task ends, a moment from now:
        // judge the newcomer with one place of room, and look again if that is still taken.
        let roomy = ConnLimits {
            total: normal.total + 1,
            per_source: normal.per_source.saturating_add(1),
        };
        for _ in 0..8 {
            if let Ok(permit) = gate.try_acquire_under(peer, roomy) {
                return Ok(Admission::Full(permit));
            }
            tokio::task::yield_now().await;
        }
    }
    if peer.is_loopback() && limits.loopback_reserve > 0 {
        let extra = limits.reserve_lane + limits.loopback_reserve;
        let wider = ConnLimits {
            total: base.total + extra,
            per_source: base.per_source.saturating_add(extra),
        };
        if let Ok(permit) = gate.try_acquire_under(peer, wider) {
            return Ok(Admission::Full(permit));
        }
    }
    if limits.reserve_lane > 0 {
        let wider = ConnLimits {
            total: base.total + limits.reserve_lane,
            per_source: base.per_source.saturating_add(limits.reserve_lane),
        };
        if let Ok(permit) = gate.try_acquire_under(peer, wider) {
            return Ok(Admission::Lane(permit));
        }
    }
    Err(refused)
}

/// Serves `app` on `listener` until `shutdown` fires: each connection is limited as
/// [`WebLimits`] says and finishes its running request before it closes.
pub(crate) async fn serve(
    listener: TcpListener,
    app: Router,
    shutdown: CancellationToken,
    limits: WebLimits,
) {
    let gate = ConnGate::new(limits.connections);
    let idlers = Arc::new(Idlers::default());
    let refusals = RateLimitedLog::new(LINE_EVERY);
    let mut errors = AcceptErrors::new("a web connection");
    let mut connections = JoinSet::new();
    loop {
        let accepted = tokio::select! {
            () = shutdown.cancelled() => break,
            accepted = listener.accept() => accepted,
        };
        match accepted {
            Ok((tcp, peer)) => {
                errors.succeeded();
                match admit(&gate, &idlers, peer.ip(), &limits).await {
                    Ok(admission) => {
                        let (app, header_read, permit) = match admission {
                            Admission::Full(permit) => (app.clone(), limits.header_read, permit),
                            Admission::Lane(permit) => (
                                reserve::only_probes_and_sessions(app.clone()),
                                limits.header_read.min(RESERVE_HEADER_READ),
                                permit,
                            ),
                        };
                        let registered = idlers.register(peer.ip(), Instant::now());
                        connections.spawn(connection(
                            tcp,
                            peer,
                            app,
                            shutdown.clone(),
                            header_read,
                            (permit, registered),
                        ));
                    }
                    Err(refused) => {
                        drop(tcp);
                        log_refused(&refusals, peer, &refused, limits.connections);
                    }
                }
            }
            Err(err) => {
                let pause = errors.failed(&err, Instant::now());
                tokio::select! {
                    () = shutdown.cancelled() => break,
                    () = tokio::time::sleep(pause) => {}
                }
            }
        }
        // Finished connections leave the set as they end, so it never grows without bound.
        while connections.try_join_next().is_some() {}
    }
    while connections.join_next().await.is_some() {}
}

/// One connection: HTTP/1 with the header timeout, until it ends or the server stops.
async fn connection(
    tcp: TcpStream,
    peer: SocketAddr,
    app: Router,
    shutdown: CancellationToken,
    header_read: Duration,
    (_permit, registered): (ConnPermit, Registered),
) {
    let served = registered.served();
    let app = app.layer(middleware::from_fn(move |request: Request, next: Next| {
        let served = served.clone();
        async move {
            served.store(true, Ordering::Relaxed);
            next.run(request).await
        }
    }));
    let evicted = registered.evicted();
    let service = TowerToHyperService::new(app.layer(Extension(ConnectInfo(peer))));
    let conn = hyper::server::conn::http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(header_read)
        .keep_alive(true)
        .serve_connection(TokioIo::new(tcp), service)
        .with_upgrades();
    tokio::pin!(conn);
    let result = tokio::select! {
        result = conn.as_mut() => result,
        // Closed for a newcomer from the same address: it had sent nothing.
        () = evicted.cancelled() => return,
        () = shutdown.cancelled() => {
            conn.as_mut().graceful_shutdown();
            conn.await
        }
    };
    if let Err(err) = result {
        // A client that vanished or sent garbage is routine; it is not a hub fault.
        tracing::debug!(%peer, %err, "web connection ended with an error");
    }
}

fn log_refused(gate: &RateLimitedLog, peer: SocketAddr, why: &Refused, limits: ConnLimits) {
    if let Gate::Log { suppressed } = gate.hit_now("web") {
        tracing::warn!(
            peer = %peer.ip(),
            open_from_peer = why.from_source,
            open_total = why.in_total,
            limit_per_peer = limits.per_source,
            limit_total = limits.total,
            suppressed,
            "refused a web connection: too many open connections{}; connections that send no complete request within {} seconds are closed, so this clears by itself (check what is connecting to the web port if the UI is unreachable)",
            if why.source_full { " from this address" } else { "" },
            HEADER_READ_TIMEOUT.as_secs(),
        );
    }
}
