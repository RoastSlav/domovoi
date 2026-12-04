//! Listener twins: one port bound on every IPv4 address (`0.0.0.0`) and on every IPv6
//! address (`[::]`).
//!
//! Most services that listen on all addresses open both sockets, so an agent reports one new
//! listener as two targets, and one stopped service as two gone listeners. Twins are one
//! finding: they share an incident, and a person's "this is expected" for one covers the other.

use crate::fingerprint::Fingerprint;
use crate::signal::{CheckKey, Signal, TargetKey};

/// The checks whose targets are listeners, `addr:port/proto`.
const LISTENER_CHECKS: [&str; 2] = ["security.new_port", "security.listener_gone"];
/// The IPv4 any-address prefix of a listener target.
const ANY_V4: &str = "0.0.0.0:";
/// The IPv6 any-address prefix of a listener target.
const ANY_V6: &str = "[::]:";

/// The other twin of `target` for `check`: `[::]:P/proto` for `0.0.0.0:P/proto` and the
/// reverse. `None` for any other address, or for a check that does not watch listeners.
#[must_use]
pub fn listener_twin(check: &str, target: &str) -> Option<String> {
    if !LISTENER_CHECKS.contains(&check) {
        return None;
    }
    if let Some(rest) = target.strip_prefix(ANY_V4) {
        return Some(format!("{ANY_V6}{rest}"));
    }
    target
        .strip_prefix(ANY_V6)
        .map(|rest| format!("{ANY_V4}{rest}"))
}

/// The fingerprint `signal` would have if it named its listener twin, so the engine can find
/// the incident the twin opened. `None` when the signal has no twin.
#[must_use]
pub fn twin_fingerprint(signal: &Signal) -> Option<Fingerprint> {
    twin_of(signal.check(), signal.target()?)
        .map(|twin| Fingerprint::of(signal.host(), signal.check(), Some(&twin)))
}

fn twin_of(check: &CheckKey, target: &TargetKey) -> Option<TargetKey> {
    TargetKey::parse(&listener_twin(check.as_str(), target.as_str())?).ok()
}

#[cfg(test)]
mod tests {
    use super::listener_twin;

    #[test]
    fn any_address_listeners_on_one_port_are_twins_both_ways() {
        let new = "security.new_port";
        assert_eq!(
            listener_twin(new, "0.0.0.0:9090/tcp").as_deref(),
            Some("[::]:9090/tcp")
        );
        assert_eq!(
            listener_twin("security.listener_gone", "[::]:53/udp").as_deref(),
            Some("0.0.0.0:53/udp")
        );
    }

    #[test]
    fn a_specific_address_or_another_check_has_no_twin() {
        assert_eq!(
            listener_twin("security.new_port", "192.168.1.5:53/udp"),
            None
        );
        assert_eq!(
            listener_twin("security.new_port", "[fe80::1]:5353/udp"),
            None
        );
        assert_eq!(listener_twin("disk.free", "0.0.0.0:22/tcp"), None);
    }
}
