//! The signatures of timestamped webhook requests already accepted, so the same request
//! sent again within its window is refused.
//!
//! Only accepted requests are remembered, and each webhook's rate limit caps how many it
//! accepts, so the set stays small: at most one window's worth of accepted requests.

use std::collections::BTreeMap;

use jiff::Timestamp;

/// Accepted signatures and when each stops mattering.
#[derive(Debug, Default)]
pub(super) struct Seen {
    expires: BTreeMap<[u8; 32], Timestamp>,
}

impl Seen {
    /// Whether `mac` was accepted and has not expired by `now`.
    pub fn contains(&self, mac: &[u8; 32], now: Timestamp) -> bool {
        self.expires.get(mac).is_some_and(|until| *until > now)
    }

    /// Remembers `mac` until `expires`, dropping every entry expired by `now`.
    pub fn insert(&mut self, mac: [u8; 32], expires: Timestamp, now: Timestamp) {
        self.expires.retain(|_, until| *until > now);
        self.expires.insert(mac, expires);
    }

    /// The number of signatures remembered.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.expires.len()
    }
}

#[cfg(test)]
mod tests {
    use jiff::{SignedDuration, Timestamp};

    use super::Seen;

    #[test]
    fn a_signature_is_remembered_until_it_expires_and_then_dropped() {
        let t0 = Timestamp::UNIX_EPOCH;
        let later = t0.checked_add(SignedDuration::from_mins(5)).unwrap();
        let mut seen = Seen::default();
        seen.insert([1; 32], later, t0);
        assert!(seen.contains(&[1; 32], t0));
        assert!(!seen.contains(&[2; 32], t0));
        assert!(!seen.contains(&[1; 32], later), "expired at its deadline");

        seen.insert(
            [2; 32],
            later.checked_add(SignedDuration::from_mins(5)).unwrap(),
            later,
        );
        assert_eq!(seen.len(), 1, "the expired entry is swept on insert");
    }
}
