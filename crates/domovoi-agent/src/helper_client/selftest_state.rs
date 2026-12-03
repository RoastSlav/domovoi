//! The firewall self-test's state as the agent reports it to the hub, and how fast it re-asks.
//!
//! The self-test runs in the background after the agent starts, so the first probe often sees
//! "not started" and the state changes within minutes. While it has neither passed nor failed
//! the agent asks again every [`SELFTEST_POLL`] instead of every status interval, so the hub's
//! host page shows "running since" within a minute of enrollment.

use domovoi_core::containment::FirewallSelftestState;
use domovoi_core::ports::Clock;
use jiff::SignedDuration;

use super::HelperClient;
use crate::link::STATUS_PROBE_INTERVAL;

/// How often the helper is asked while the self-test has not finished.
pub const SELFTEST_POLL: SignedDuration = SignedDuration::from_secs(10);

/// What the helper says the self-test is doing; `None` when it cannot say (an older helper, or
/// one that does not answer), which the hub reads as unknown.
pub async fn probe_firewall_selftest(
    client: &HelperClient,
    clock: &dyn Clock,
) -> Option<FirewallSelftestState> {
    client.groups(clock).await.ok()?.firewall_selftest
}

/// How long to wait before the next status probe, given the last known self-test state.
#[must_use]
pub fn next_probe_wait(state: Option<&FirewallSelftestState>) -> SignedDuration {
    match state {
        Some(FirewallSelftestState::NotStarted | FirewallSelftestState::Running { .. }) => {
            SELFTEST_POLL
        }
        _ => STATUS_PROBE_INTERVAL,
    }
}
