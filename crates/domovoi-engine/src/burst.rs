//! Problems that start together on one host are one incident. Pure: no I/O, no clock.
//!
//! An unattended upgrade that leaves a driver mismatched takes down a GPU helper unit, the
//! media server that needs it, the server's listeners and the exporter that scrapes it, one
//! after the other within a couple of minutes. Each check sees its own piece; told apart they
//! are a card each, and a triage run each that finds the same cause. So a firing signal that
//! would open an incident joins the host's incident that is still gathering a burst: one that
//! opened or took in a new problem within the burst window, and opened no longer ago than
//! [`SPAN_WINDOWS`] windows. The person hears about the burst once, with each new piece as a
//! line under it, and triage looks at all of it together.
//!
//! What never joins a burst, and what a burst never takes in:
//! - a security event other than a gone listener, and a gone listener joins only other gone
//!   listeners: a security check keeps its own triage rules, and a login or a failed `sudo` is
//!   each its own question for a person;
//! - a finding of a host's first scan, which a person reviews one by one;
//! - a check that cannot see (its target is the blind marker);
//! - an incident a person acknowledged or muted, so a new problem never hides under it.

use std::sync::Arc;

use domovoi_core::triage::is_security_check;
use domovoi_core::{BLIND_TARGET, CheckKey, Incident, IncidentStatus, Signal, is_first_scan};
use jiff::{SignedDuration, Timestamp};

/// The longest a burst gathers, in burst windows from when its incident opened.
pub const SPAN_WINDOWS: i32 = 3;

/// The only security check whose incidents gather bursts.
const GONE_LISTENER: &str = "security.listener_gone";

/// The bursts a check may be part of: a check gathers only with checks of its own kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Anything that is not a security check: a unit, a container, a disk, an alert.
    Problem,
    /// A listener that was expected and is gone.
    GoneListener,
}

/// The kind of burst `check` may be part of; `None` for a security event of its own.
fn kind_of(check: &CheckKey) -> Option<Kind> {
    if !is_security_check(check) {
        return Some(Kind::Problem);
    }
    (check.as_str() == GONE_LISTENER).then_some(Kind::GoneListener)
}

fn blind(target: Option<&str>) -> bool {
    target == Some(BLIND_TARGET)
}

/// The active incident on `signal`'s host whose burst a firing `signal` joins, the one that
/// gathered last; `None` when bursts are off (`window` is `None`) or none is gathering.
#[must_use]
pub fn burst_with<'a>(
    signal: &Signal,
    active: &'a [Arc<Incident>],
    window: Option<SignedDuration>,
    now: Timestamp,
) -> Option<&'a Arc<Incident>> {
    let window = window.filter(|w| w.is_positive())?;
    let span = window.checked_mul(SPAN_WINDOWS)?;
    let kind = kind_of(signal.check())?;
    if is_first_scan(signal.evidence()) || blind(signal.target().map(|t| t.as_str())) {
        return None;
    }
    active
        .iter()
        .filter(|i| i.host() == signal.host())
        .filter(|i| matches!(i.status(), IncidentStatus::Pending | IncidentStatus::Open))
        .filter(|i| i.source().is_some() && !i.first_scan() && !i.is_monitoring_blind())
        .filter(|i| kind_of(i.check()) == Some(kind))
        .filter(|i| now.duration_since(i.opened_at()) <= span)
        .filter(|i| now.duration_since(i.last_gathered_at()) <= window)
        .max_by_key(|i| (i.last_gathered_at(), i.opened_at(), i.id()))
}
