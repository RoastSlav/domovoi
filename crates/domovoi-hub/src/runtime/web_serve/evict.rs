//! Making room for a newcomer by closing an idle connection of its own address.
//!
//! The per-address cap is applied before a request is read, so a probe cannot be told from
//! the flood it arrives in: behind Docker's NAT they share an address, and the flood holds
//! every place, reserve lane included. The registry lets a connection that has sent no
//! request yet (idle, or half-sent) be closed to give its place to the next one from the
//! same address. A connection younger than the minimum age is kept, so a client that has
//! just connected is not closed before it has had time to send its request.

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;

struct Entry {
    id: u64,
    since: Instant,
    served: Arc<AtomicBool>,
    evict: CancellationToken,
}

/// The open connections of each address, oldest first.
#[derive(Default)]
pub(super) struct Idlers {
    by_peer: Mutex<HashMap<IpAddr, VecDeque<Entry>>>,
    next: AtomicU64,
}

/// A connection's entry in the registry; dropping it removes the entry.
pub(super) struct Registered {
    idlers: Arc<Idlers>,
    peer: IpAddr,
    id: u64,
    served: Arc<AtomicBool>,
    evicted: CancellationToken,
}

impl Idlers {
    /// Records a new connection from `peer`, opened at `now`.
    pub(super) fn register(self: &Arc<Self>, peer: IpAddr, now: Instant) -> Registered {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let served = Arc::new(AtomicBool::new(false));
        let evicted = CancellationToken::new();
        self.lock().entry(peer).or_default().push_back(Entry {
            id,
            since: now,
            served: served.clone(),
            evict: evicted.clone(),
        });
        Registered {
            idlers: self.clone(),
            peer,
            id,
            served,
            evicted,
        }
    }

    /// Closes the oldest connection of `peer` that has sent no request and is at least
    /// `min_age` old; false when there is none.
    pub(super) fn evict_oldest_idle(&self, peer: IpAddr, now: Instant, min_age: Duration) -> bool {
        let map = self.lock();
        let Some(entries) = map.get(&peer) else {
            return false;
        };
        let victim = entries.iter().find(|entry| {
            !entry.served.load(Ordering::Relaxed)
                && !entry.evict.is_cancelled()
                && now.saturating_duration_since(entry.since) >= min_age
        });
        match victim {
            Some(entry) => {
                entry.evict.cancel();
                true
            }
            None => false,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<IpAddr, VecDeque<Entry>>> {
        self.by_peer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Registered {
    /// Marks the connection as having sent a request: it is no longer idle.
    pub(super) fn served(&self) -> Arc<AtomicBool> {
        self.served.clone()
    }

    /// Fires when the connection is closed to make room for another.
    pub(super) fn evicted(&self) -> CancellationToken {
        self.evicted.clone()
    }
}

impl Drop for Registered {
    fn drop(&mut self) {
        let mut map = self.idlers.lock();
        if let Some(entries) = map.get_mut(&self.peer) {
            entries.retain(|entry| entry.id != self.id);
            if entries.is_empty() {
                map.remove(&self.peer);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer() -> IpAddr {
        IpAddr::from([10, 0, 0, 1])
    }

    #[test]
    fn the_oldest_idle_connection_goes_first_and_busy_or_young_ones_stay() {
        let idlers = Arc::new(Idlers::default());
        let start = Instant::now();
        let busy = idlers.register(peer(), start);
        busy.served().store(true, Ordering::Relaxed);
        let old = idlers.register(peer(), start + Duration::from_millis(10));
        let young = idlers.register(peer(), start + Duration::from_secs(5));
        let now = start + Duration::from_secs(6);
        let min_age = Duration::from_secs(2);

        assert!(idlers.evict_oldest_idle(peer(), now, min_age));
        assert!(
            old.evicted().is_cancelled(),
            "the oldest idle one is closed"
        );
        assert!(
            !busy.evicted().is_cancelled(),
            "a connection that served a request stays"
        );
        assert!(!young.evicted().is_cancelled(), "a young connection stays");
        assert!(
            !idlers.evict_oldest_idle(peer(), now, min_age),
            "nothing else is old and idle"
        );
        assert!(
            !idlers.evict_oldest_idle(IpAddr::from([10, 0, 0, 2]), now, min_age),
            "another address has nothing to give"
        );
        drop((busy, old, young));
        assert!(
            idlers.by_peer.lock().unwrap().is_empty(),
            "entries leave with their connection"
        );
    }
}
