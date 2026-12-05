//! The process that owns a listener, as the helper's `net.read` group reports it.
//!
//! `/proc/net` names the socket but not its owner; finding the owner of another user's socket
//! needs the helper. Without a helper, or when it does not answer, a listener simply has no
//! owner and is reported as before.

use domovoi_core::helper::read::{ListenerWire, WireProto};
use domovoi_core::ports::PrivilegedReads;

use super::ports::{Listener, Proto};

/// The process that owns one listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner<'a> {
    /// The process name, such as `sshd`.
    pub process: &'a str,
    /// The process id, when the helper saw it.
    pub pid: Option<u32>,
}

/// Every listener the helper can name an owner for. Empty without a helper, when the helper
/// does not answer, or when `wanted` is false (nothing to look up), so a run never fails for
/// lack of owners.
pub async fn read_owners(
    privileged: Option<&dyn PrivilegedReads>,
    wanted: bool,
) -> Vec<ListenerWire> {
    let Some(port) = privileged.filter(|_| wanted) else {
        return Vec::new();
    };
    match port.net_listeners().await {
        Ok(owners) => owners,
        Err(err) => {
            tracing::debug!("listener owners unavailable: {err}");
            Vec::new()
        }
    }
}

fn same_proto(wire: WireProto, proto: Proto) -> bool {
    matches!(
        (wire, proto),
        (WireProto::Tcp, Proto::Tcp) | (WireProto::Udp, Proto::Udp)
    )
}

/// The owner of `listener` among `owners`: the entry on the same address, port and protocol,
/// else one on the same port and protocol (`ss` may print a dual-stack socket as `*`).
#[must_use]
pub fn owner_of<'a>(listener: &Listener, owners: &'a [ListenerWire]) -> Option<Owner<'a>> {
    let named = |o: &&ListenerWire| {
        o.process.is_some() && o.port == listener.port && same_proto(o.proto, listener.proto)
    };
    let addr = listener.addr.to_string();
    let wire = owners
        .iter()
        .filter(named)
        .find(|o| o.addr == addr)
        .or_else(|| owners.iter().find(named))?;
    Some(Owner {
        process: wire.process.as_deref()?,
        pid: wire.pid,
    })
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use super::*;

    fn wire(proto: WireProto, addr: &str, port: u16, process: Option<&str>) -> ListenerWire {
        ListenerWire {
            proto,
            addr: addr.to_owned(),
            port,
            process: process.map(str::to_owned),
            pid: Some(7),
        }
    }

    fn listener(addr: &str, port: u16, proto: Proto) -> Listener {
        Listener {
            addr: addr.parse::<IpAddr>().unwrap(),
            port,
            proto,
        }
    }

    #[test]
    fn the_same_address_wins_over_another_on_the_same_port() {
        let owners = [
            wire(WireProto::Tcp, "10.0.0.5", 80, Some("caddy")),
            wire(WireProto::Tcp, "0.0.0.0", 80, Some("nginx")),
        ];
        let owner = owner_of(&listener("0.0.0.0", 80, Proto::Tcp), &owners).unwrap();
        assert_eq!(owner.process, "nginx");
        assert_eq!(owner.pid, Some(7));
    }

    #[test]
    fn a_wildcard_entry_names_a_listener_on_its_port() {
        let owners = [wire(WireProto::Tcp, "*", 22, Some("sshd"))];
        let owner = owner_of(&listener("::", 22, Proto::Tcp), &owners).unwrap();
        assert_eq!(owner.process, "sshd");
    }

    #[test]
    fn another_protocol_or_an_unnamed_entry_is_no_owner() {
        let owners = [
            wire(WireProto::Udp, "0.0.0.0", 53, Some("dnsmasq")),
            wire(WireProto::Tcp, "0.0.0.0", 53, None),
        ];
        assert_eq!(
            owner_of(&listener("0.0.0.0", 53, Proto::Tcp), &owners),
            None
        );
    }
}
