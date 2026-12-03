//! Login attempts per client address and per username: five failures a minute, then a lockout that doubles
//! from one minute up to fifteen.

use std::collections::{BTreeMap, VecDeque};
use std::net::IpAddr;

use jiff::{SignedDuration, Timestamp};

/// Failed logins allowed per address in a rolling minute.
pub const FAILURES_PER_MINUTE: usize = 5;

/// The first lockout.
pub const FIRST_LOCKOUT: SignedDuration = SignedDuration::from_mins(1);

/// The longest lockout.
pub const MAX_LOCKOUT: SignedDuration = SignedDuration::from_mins(15);

/// How long a key with no failure and no lockout in effect is remembered. Forgetting it
/// also resets the doubling, so one quiet hour starts the next lockout at one minute.
pub const FORGET_AFTER: SignedDuration = SignedDuration::from_hours(1);

/// How often the forgotten keys are swept out, so a failure costs one sweep a minute at most.
const SWEEP_EVERY: SignedDuration = SignedDuration::from_mins(1);

#[derive(Debug, Default)]
struct Entry {
    failures: VecDeque<Timestamp>,
    lockouts: u32,
    locked_until: Option<Timestamp>,
    last_failure: Option<Timestamp>,
}

impl Entry {
    /// Whether the entry still matters at `cutoff`: a failure or a lockout end after it.
    fn active_after(&self, cutoff: Timestamp) -> bool {
        self.last_failure.is_some_and(|t| t > cutoff)
            || self.locked_until.is_some_and(|t| t > cutoff)
    }
}

/// Tracks failed logins in memory, by client address (the default key) or by username.
/// Keys that stay quiet for [`FORGET_AFTER`] are dropped, so addresses that fail once and
/// never come back do not grow it without bound.
#[derive(Debug)]
pub struct LoginLimiter<K: Ord = IpAddr> {
    entries: BTreeMap<K, Entry>,
    last_sweep: Option<Timestamp>,
}

impl<K: Ord> Default for LoginLimiter<K> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            last_sweep: None,
        }
    }
}

impl<K: Ord> LoginLimiter<K> {
    /// How long `ip` must still wait, or `None` when it may try.
    pub fn locked(&self, ip: K, now: Timestamp) -> Option<SignedDuration> {
        let until = self.entries.get(&ip)?.locked_until?;
        (until > now).then(|| until.duration_since(now))
    }

    /// Records a failed login from `ip`. Returns the length of the lockout when this failure
    /// started one, so the caller can log it once.
    pub fn failed(&mut self, ip: K, now: Timestamp) -> Option<SignedDuration> {
        self.sweep(now);
        let entry = self.entries.entry(ip).or_default();
        entry.last_failure = Some(now);
        let minute_ago = now.checked_sub(SignedDuration::from_mins(1)).unwrap_or(now);
        while entry.failures.front().is_some_and(|t| *t <= minute_ago) {
            entry.failures.pop_front();
        }
        entry.failures.push_back(now);
        let mut started = None;
        if entry.failures.len() >= FAILURES_PER_MINUTE {
            entry.failures.clear();
            let factor = 1_i64 << entry.lockouts.min(4);
            let lockout = FIRST_LOCKOUT
                .checked_mul(i32::try_from(factor).unwrap_or(i32::MAX))
                .unwrap_or(MAX_LOCKOUT)
                .min(MAX_LOCKOUT);
            entry.lockouts += 1;
            entry.locked_until = now.checked_add(lockout).ok();
            started = Some(lockout);
        }
        started
    }

    /// Forgets `ip` after a successful login.
    pub fn succeeded(&mut self, ip: K) {
        self.entries.remove(&ip);
    }

    /// Drops the keys quiet for [`FORGET_AFTER`], at most once per [`SWEEP_EVERY`].
    fn sweep(&mut self, now: Timestamp) {
        if self
            .last_sweep
            .is_some_and(|last| now.duration_since(last) < SWEEP_EVERY)
        {
            return;
        }
        self.last_sweep = Some(now);
        let Ok(cutoff) = now.checked_sub(FORGET_AFTER) else {
            return;
        };
        self.entries.retain(|_, entry| entry.active_after(cutoff));
    }

    /// The number of keys remembered.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use jiff::{SignedDuration, Timestamp};

    use super::{FAILURES_PER_MINUTE, FORGET_AFTER, LoginLimiter};

    #[test]
    fn quiet_addresses_are_forgotten_after_an_hour() {
        let mut limiter: LoginLimiter<u32> = LoginLimiter::default();
        let t0 = Timestamp::UNIX_EPOCH;
        for key in 0..1000 {
            limiter.failed(key, t0);
        }
        assert_eq!(limiter.len(), 1000);

        let later = t0
            .checked_add(FORGET_AFTER)
            .unwrap()
            .checked_add(SignedDuration::from_secs(1))
            .unwrap();
        limiter.failed(5000, later);
        assert_eq!(limiter.len(), 1, "only the fresh failure is left");
    }

    fn lock_out(limiter: &mut LoginLimiter<u32>, at: Timestamp) -> Option<SignedDuration> {
        (0..FAILURES_PER_MINUTE)
            .filter_map(|_| limiter.failed(1, at))
            .last()
    }

    #[test]
    fn lockouts_keep_doubling_within_the_hour_and_restart_after_it() {
        let mut limiter: LoginLimiter<u32> = LoginLimiter::default();
        let t0 = Timestamp::UNIX_EPOCH;
        assert_eq!(
            lock_out(&mut limiter, t0),
            Some(SignedDuration::from_mins(1))
        );

        let soon = t0.checked_add(SignedDuration::from_mins(30)).unwrap();
        assert_eq!(
            lock_out(&mut limiter, soon),
            Some(SignedDuration::from_mins(2)),
            "a second lockout within the hour doubles"
        );

        let quiet = soon
            .checked_add(FORGET_AFTER)
            .unwrap()
            .checked_add(SignedDuration::from_mins(5))
            .unwrap();
        assert_eq!(
            lock_out(&mut limiter, quiet),
            Some(SignedDuration::from_mins(1)),
            "after a quiet hour the doubling starts over"
        );
    }

    #[test]
    fn a_username_locks_after_five_failures_from_any_address() {
        let mut by_name: LoginLimiter<String> = LoginLimiter::default();
        let now = Timestamp::UNIX_EPOCH;
        for _ in 0..FAILURES_PER_MINUTE {
            by_name.failed("admin".to_owned(), now);
        }
        assert!(by_name.locked("admin".to_owned(), now).is_some());
        assert!(by_name.locked("other".to_owned(), now).is_none());
        by_name.succeeded("admin".to_owned());
        assert!(by_name.locked("admin".to_owned(), now).is_none());
    }
}
