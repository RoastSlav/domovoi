//! Where a notifier may send: never to link-local or cloud-metadata addresses, and to a
//! public address over plain `http` only when the owner allows it.

use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

/// Why a destination was refused. Never carries the address or the URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// A link-local, metadata, unspecified or multicast address.
    #[error("the destination is a link-local, metadata or otherwise unroutable address")]
    Forbidden,
    /// Plain `http` to a public address without `allow_http`.
    #[error("plain http to a public address needs allow_http = true; use https")]
    PlainHttpToPublic,
}

/// Checks one resolved address. `plain_http_needs_private` is true for an `http` URL
/// without `allow_http`: then only loopback and private addresses pass.
pub fn check_ip(ip: IpAddr, plain_http_needs_private: bool) -> Result<(), Refusal> {
    let ip = match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        v4 => v4,
    };
    if forbidden(ip) {
        return Err(Refusal::Forbidden);
    }
    if plain_http_needs_private && !(ip.is_loopback() || private(ip)) {
        return Err(Refusal::PlainHttpToPublic);
    }
    Ok(())
}

fn forbidden(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
                || v4 == Ipv4Addr::new(100, 100, 100, 200)
        }
        IpAddr::V6(v6) => {
            v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xffc0) == 0xfe80
                || v6 == Ipv6Addr::new(0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x254)
        }
    }
}

fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private(),
        IpAddr::V6(v6) => (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

/// Keeps `addrs` only when every one is allowed, so a name that also points somewhere
/// forbidden is refused whole.
pub fn filter(
    addrs: Vec<SocketAddr>,
    plain_http_needs_private: bool,
) -> Result<Vec<SocketAddr>, Refusal> {
    for addr in &addrs {
        check_ip(addr.ip(), plain_http_needs_private)?;
    }
    Ok(addrs)
}

/// Resolves names with the system resolver and refuses forbidden answers, so a name that
/// resolves to a metadata address after the URL was accepted is still stopped.
#[derive(Debug, Clone, Copy)]
pub struct GuardedResolver {
    /// Whether answers must be loopback or private (`http` without `allow_http`).
    pub plain_http_needs_private: bool,
}

impl Resolve for GuardedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let needs_private = self.plain_http_needs_private;
        let lookup: Pin<Box<dyn Future<Output = _> + Send>> = Box::pin(async move {
            let found = tokio::net::lookup_host((name.as_str(), 0))
                .await
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?
                .collect::<Vec<_>>();
            let allowed = filter(found, needs_private)
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?;
            Ok(Box::new(allowed.into_iter()) as Addrs)
        });
        lookup
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn link_local_and_metadata_addresses_are_forbidden() {
        for text in [
            "169.254.169.254",
            "169.254.0.1",
            "fe80::1",
            "febf::1",
            "::ffff:169.254.169.254",
            "fd00:ec2::254",
            "100.100.100.200",
            "0.0.0.0",
        ] {
            assert_eq!(check_ip(ip(text), false), Err(Refusal::Forbidden), "{text}");
        }
    }

    #[test]
    fn plain_http_is_for_loopback_and_private_addresses() {
        for text in [
            "127.0.0.1",
            "::1",
            "10.1.2.3",
            "192.168.1.5",
            "172.16.0.9",
            "fd12::1",
        ] {
            assert_eq!(check_ip(ip(text), true), Ok(()), "{text}");
        }
        for text in ["93.184.216.34", "2606:2800::1"] {
            assert_eq!(
                check_ip(ip(text), true),
                Err(Refusal::PlainHttpToPublic),
                "{text}"
            );
            assert_eq!(check_ip(ip(text), false), Ok(()), "{text}");
        }
    }

    #[test]
    fn one_forbidden_answer_refuses_the_whole_name() {
        let answers = vec![
            SocketAddr::new(ip("93.184.216.34"), 0),
            SocketAddr::new(ip("169.254.169.254"), 0),
        ];
        assert_eq!(filter(answers, false), Err(Refusal::Forbidden));
    }
}
