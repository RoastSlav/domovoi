//! Whether a change is told to people. Pure. Suppressed incidents still change state and
//! are still stored; only their events carry `notify: false`.

use domovoi_core::{AckRule, AckRuleId, HostId, Incident, MaintenanceWindow, Severity, Signal};
use jiff::Timestamp;

/// Why a change is not notified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuppressReason {
    /// The host is in a maintenance window.
    Maintenance,
    /// An ack rule matches the signal.
    Ack(AckRuleId),
}

/// Whether a maintenance window covers `host` at `now`.
#[must_use]
pub fn in_maintenance(host: HostId, windows: &[MaintenanceWindow], now: Timestamp) -> bool {
    windows.iter().any(|w| w.host == host && w.covers(now))
}

/// Why the change `signal` makes to `incident` should not be notified, if it should not.
/// Maintenance is checked first.
#[must_use]
pub fn suppression(
    signal: &Signal,
    incident: &Incident,
    acks: &[AckRule],
    windows: &[MaintenanceWindow],
    now: Timestamp,
) -> Option<SuppressReason> {
    if in_maintenance(incident.host(), windows, now) {
        return Some(SuppressReason::Maintenance);
    }
    if is_critical(signal, incident) {
        // A known condition made for a warning never silences a critical.
        return None;
    }
    acks.iter()
        .find(|rule| rule.matches(signal, now))
        .map(|rule| SuppressReason::Ack(rule.id))
}

fn is_critical(signal: &Signal, incident: &Incident) -> bool {
    signal.severity() == Severity::Critical || incident.severity() == Severity::Critical
}

/// The known condition that would have silenced this change had it not been critical, so
/// the critical goes out and says which rule covers the target.
#[must_use]
pub fn overridden_by_critical(
    signal: &Signal,
    incident: &Incident,
    acks: &[AckRule],
    now: Timestamp,
) -> Option<AckRuleId> {
    if !is_critical(signal, incident) {
        return None;
    }
    acks.iter()
        .find(|rule| rule.matches(signal, now))
        .map(|rule| rule.id)
}
