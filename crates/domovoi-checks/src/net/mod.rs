//! Network probes: TCP, HTTP and the default gateway.
//!
//! Probes are checks like any other, but the hub builds them itself from `[[probes]]`, one
//! per target, so they are not in the agent's registry. Every timeout races the clock, so
//! tests never wait on real time.

pub mod cert;
pub mod gateway;
pub mod http;
pub mod tcp;

use jiff::Timestamp;

pub use gateway::{
    DefaultRoute, GatewayProbe, GatewayStatus, gateway_reachable, gateway_status,
    parse_default_gateway,
};
pub use http::HttpProbe;
pub use tcp::{HostPort, TcpProbe};

/// The ring crypto provider every Domovoi TLS config is built from.
///
/// rustls 0.23.48 deprecates `rustls::crypto::ring::default_provider` because ring has no
/// post-quantum key exchange. We keep ring for now: moving to aws-lc-rs adds a C toolchain
/// to every target and is a separate decision. This is the one place that names the
/// deprecated function.
#[must_use]
#[allow(deprecated)]
pub fn ring_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// Why a probe could not be built.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProbeError {
    /// The target is not something the probe can reach.
    #[error("invalid probe target: {0}")]
    InvalidTarget(String),
    /// The TLS client could not be set up.
    #[error("setting up TLS: {0}")]
    Tls(String),
}

/// Milliseconds between `start` and `end`.
pub(crate) fn elapsed_ms(start: Timestamp, end: Timestamp) -> f64 {
    end.duration_since(start).as_secs_f64() * 1000.0
}
