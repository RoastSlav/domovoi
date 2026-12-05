//! `security.listener_gone`: a listener seen before is no longer there.
//!
//! - **Source:** the same listener tables as `security.new_port`, and `/proc/uptime`.
//! - **Reported:** a listener seen in an earlier run and missing in [`RUNS_ABSENT`] runs in a
//!   row, once, as a firing event. Whether that matters is the hub's decision: it opens an
//!   incident only when a person's known condition names that exact listener.
//! - **After a boot:** services and the network interfaces they bind to (Docker's bridges, a
//!   VPN) come up over minutes, so for the first [`BOOT_GRACE`] of uptime nothing is reported
//!   gone and the listeners from before the boot stay remembered. After that a listener still
//!   missing in [`RUNS_ABSENT`] runs is gone.
//! - **Coming back:** a listener reported gone that is listening again within
//!   [`GONE_MEMORY`] is reported as returned, which resolves its incident.
//! - Never reports anything when the listener tables cannot be read: that run fails instead
//!   and changes nothing.
//! - **Target:** `addr:port/proto`. **Severity:** warning. **Class:** immediate.
//! - **Evidence:** `address`, `port`, `proto`, `runs_absent`, `gone_noticed_at`.

use std::collections::{BTreeMap, BTreeSet};

use async_trait::async_trait;
use domovoi_core::{CheckKey, EvidenceValue, Severity, SignalClass, ValidationError};
use jiff::{SignedDuration, Timestamp};

use super::ports::{Listener, try_listeners};
use crate::framework::{Check, CheckContext, CheckError, CheckReport, Observation, key, target};
use crate::system::reboot::parse_uptime;

/// The state key holding the listeners the previous run saw, one `addr:port/proto` per line.
pub const SEEN_STATE: &str = "seen";
/// The state key holding listeners that were missing in earlier runs, `listener<TAB>count`.
pub const ABSENT_STATE: &str = "absent";
/// The state key holding listeners reported gone, `listener<TAB>unix seconds`, so their return
/// can be reported.
pub const GONE_STATE: &str = "gone";
/// Consecutive runs a listener must be missing before it is reported gone.
pub const RUNS_ABSENT: u32 = 2;
/// How long after a boot nothing is reported gone.
pub const BOOT_GRACE: SignedDuration = SignedDuration::from_mins(10);
/// How long a listener reported gone is remembered, so that its return closes its incident.
pub const GONE_MEMORY: SignedDuration = SignedDuration::from_hours(7 * 24);

/// The `security.listener_gone` check.
pub struct ListenerGone {
    key: CheckKey,
}

impl ListenerGone {
    /// The check.
    pub fn new() -> Result<Self, ValidationError> {
        Ok(Self {
            key: key("security.listener_gone")?,
        })
    }
}

fn parse_seen(text: Option<&str>) -> BTreeSet<String> {
    text.unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

fn parse_counts<T: std::str::FromStr>(text: Option<&str>) -> BTreeMap<String, T> {
    text.unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let (name, value) = line.split_once('\t')?;
            Some((name.to_owned(), value.parse().ok()?))
        })
        .collect()
}

fn join_counts<T: std::fmt::Display>(map: &BTreeMap<String, T>) -> String {
    map.iter()
        .map(|(name, value)| format!("{name}\t{value}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether the host booted less than [`BOOT_GRACE`] ago. An unreadable uptime counts as
/// settled, so the check never goes silent for good.
async fn just_booted(ctx: &CheckContext<'_>) -> bool {
    let Ok(text) = ctx.fs.read_to_string("/proc/uptime").await else {
        return false;
    };
    parse_uptime(&text).is_some_and(|secs| secs < BOOT_GRACE.as_secs_f64())
}

fn gone_observation(name: &str, runs: u32, now: Timestamp) -> Observation {
    let mut observation = Observation::firing(
        target(name),
        Severity::Warning,
        format!("expected listener {name} is gone"),
    )
    .with("runs_absent", EvidenceValue::Int(i64::from(runs)))
    .with_text("gone_noticed_at", now.to_string());
    if let Some((addr, rest)) = name.rsplit_once(':') {
        observation = observation.with_text("address", addr.trim_matches(['[', ']']).to_owned());
        if let Some((port, proto)) = rest.split_once('/') {
            if let Ok(port) = port.parse::<i64>() {
                observation = observation.with("port", EvidenceValue::Int(port));
            }
            observation = observation.with_text("proto", proto.to_owned());
        }
    }
    observation
}

#[async_trait]
impl Check for ListenerGone {
    fn key(&self) -> CheckKey {
        self.key.clone()
    }

    fn default_cadence(&self) -> SignedDuration {
        SignedDuration::from_mins(1)
    }

    fn class(&self) -> SignalClass {
        SignalClass::Immediate
    }

    fn first_scan_class(&self) -> domovoi_core::FirstScanClass {
        domovoi_core::FirstScanClass::Real
    }

    fn resolves_itself(&self) -> bool {
        false
    }

    async fn run(&self, ctx: &mut CheckContext<'_>) -> Result<CheckReport, CheckError> {
        // Fails before touching the state: an unreadable table is not "everything is gone".
        let current: BTreeMap<String, Listener> = try_listeners(ctx.fs)
            .await?
            .into_iter()
            .map(|l| (l.to_string(), l))
            .collect();
        let now = ctx.clock.now();
        let settling = just_booted(ctx).await;
        let mut report = CheckReport::default();

        // Listeners reported gone: back ones resolve, old ones are forgotten.
        let mut gone: BTreeMap<String, i64> = parse_counts(ctx.state.get(GONE_STATE));
        gone.retain(|name, at| {
            if current.contains_key(name) {
                report.observations.push(Observation::returned(
                    target(name),
                    format!("listener {name} is back"),
                ));
                return false;
            }
            now.as_second() - *at < GONE_MEMORY.as_secs()
        });

        let mut absent: BTreeMap<String, u32> = parse_counts(ctx.state.get(ABSENT_STATE));
        let mut tracked = parse_seen(ctx.state.get(SEEN_STATE));
        tracked.extend(absent.keys().cloned());
        let mut seen: BTreeSet<String> = current.keys().cloned().collect();
        let mut next_absent = BTreeMap::new();
        for name in tracked {
            if current.contains_key(&name) {
                continue;
            }
            if settling {
                // Just booted: remember it, count nothing yet.
                seen.insert(name);
                continue;
            }
            let runs = absent.remove(&name).unwrap_or(0) + 1;
            if runs >= RUNS_ABSENT {
                // Reported once; a listener that comes back and goes again is a new event.
                report.observations.push(gone_observation(&name, runs, now));
                gone.insert(name, now.as_second());
            } else {
                next_absent.insert(name.clone(), runs);
                seen.insert(name);
            }
        }
        ctx.state
            .set(SEEN_STATE, seen.into_iter().collect::<Vec<_>>().join("\n"));
        ctx.state.set(ABSENT_STATE, join_counts(&next_absent));
        ctx.state.set(GONE_STATE, join_counts(&gone));
        Ok(report)
    }
}
