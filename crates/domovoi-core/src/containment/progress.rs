//! What the firewall self-test is doing now, in the words the helper, the agent, the hub and the
//! UI share.
//!
//! The self-test no longer runs inside the installer: a one-shot unit starts it in the
//! background when the enrolled agent starts. Until it has passed only the firewall actions wait
//! for it; everything else works at once. This module turns what is on disk (a marker written
//! while the test runs, and the stored result) into one state, and says in one sentence why a
//! firewall action waits.

use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};

use super::gate::{SelftestResult, Verdict};

/// How long the test usually takes on a small board, in minutes. Shown in the one-line promise of
/// the installer and in the waiting sentence.
pub const EXPECTED_MINUTES: u32 = 2;

/// A running marker older than this was left by a run that died: the unit's own timeout is ten
/// minutes, so a marker past eleven proves nothing is running.
pub const MARKER_MAX_AGE: SignedDuration = SignedDuration::from_mins(11);

/// The marker the test writes when it starts and removes when it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelftestRun {
    /// When the run started.
    pub since: Timestamp,
}

/// The state of the firewall self-test on one host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum FirewallSelftestState {
    /// No result for this kernel and nothing running: the unit starts with the enrolled agent.
    NotStarted,
    /// The test is running now.
    Running {
        /// When it started.
        since: Timestamp,
        /// How many minutes it usually takes.
        expected_minutes: u32,
    },
    /// A stored result for this kernel allows the firewall actions.
    Passed {
        /// When the test ran.
        at: Timestamp,
    },
    /// The test found a leak or could not settle: the firewall actions stay off.
    Failed {
        /// When the test ran.
        at: Timestamp,
        /// Why, as a short sentence part.
        reason: String,
    },
}

/// The state from what is on disk. A fresh marker means running whatever an older result says;
/// a result for another kernel counts as none. The state never opens the gate: the helper's gate
/// is computed from the result and the full key alone.
#[must_use]
pub fn selftest_state(
    result: Option<&SelftestResult>,
    running: Option<&SelftestRun>,
    kernel: &str,
    now: Timestamp,
) -> FirewallSelftestState {
    if let Some(run) = running {
        let age = now.duration_since(run.since);
        if age <= MARKER_MAX_AGE {
            return FirewallSelftestState::Running {
                since: run.since,
                expected_minutes: EXPECTED_MINUTES,
            };
        }
    }
    let Some(result) = result.filter(|r| r.key.kernel_release == kernel) else {
        return FirewallSelftestState::NotStarted;
    };
    let at = result.ran_at;
    match (&result.hosts, &result.prefixes) {
        (Verdict::Fail { leaked }, _) => FirewallSelftestState::Failed {
            at,
            reason: format!("{leaked} packets leaked while a block was replaced"),
        },
        (Verdict::Inconclusive { reason }, _) | (_, Some(Verdict::Inconclusive { reason })) => {
            FirewallSelftestState::Failed {
                at,
                reason: format!("the test could not settle ({reason})"),
            }
        }
        _ => FirewallSelftestState::Passed { at },
    }
}

impl FirewallSelftestState {
    /// Whether the firewall actions may be offered: only a pass.
    #[must_use]
    pub fn passed(&self) -> bool {
        matches!(self, Self::Passed { .. })
    }

    /// The sentence a firewall action answers while the test has not passed, or `None` once it
    /// has. Times are UTC, because the helper does not know the viewer's zone.
    #[must_use]
    pub fn waiting_sentence(&self) -> Option<String> {
        match self {
            Self::Passed { .. } => None,
            Self::NotStarted => Some(format!(
                "the firewall self-test has not finished yet (it starts after the agent is \
                 enrolled and running, usually about {EXPECTED_MINUTES} minutes)"
            )),
            Self::Running {
                since,
                expected_minutes,
            } => Some(format!(
                "the firewall self-test has not finished yet (running since {} UTC, usually \
                 about {expected_minutes} minutes)",
                clock_text(*since)
            )),
            Self::Failed { reason, .. } => Some(format!(
                "the firewall self-test failed ({reason}), so firewall blocks stay off"
            )),
        }
    }
}

/// `HH:MM` of `at` in UTC.
#[must_use]
pub fn clock_text(at: Timestamp) -> String {
    let zoned = at.to_zoned_datetime(TimeZone::UTC);
    format!("{:02}:{:02}", zoned.hour(), zoned.minute())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::containment::{Layout, SelftestKey};

    fn at(text: &str) -> Timestamp {
        text.parse().expect("timestamp")
    }

    fn result(hosts: Verdict, prefixes: Option<Verdict>, kernel: &str) -> SelftestResult {
        SelftestResult {
            key: SelftestKey {
                kernel_release: kernel.to_owned(),
                nft_version: "nftables v1.0.9".to_owned(),
                layout: Layout::HostsAndPrefixes,
            },
            hosts,
            prefixes,
            ran_at: at("2026-11-28T10:00:00Z"),
            replacements: 300,
            control_leak_ratio: 0.8,
        }
    }

    #[test]
    fn a_fresh_marker_reads_as_running_even_over_an_older_pass() {
        let old = result(Verdict::Pass, Some(Verdict::Pass), "6.8");
        let run = SelftestRun {
            since: at("2026-11-28T12:04:10Z"),
        };
        let state = selftest_state(Some(&old), Some(&run), "6.8", at("2026-11-28T12:05:00Z"));
        assert_eq!(
            state.waiting_sentence().as_deref(),
            Some(
                "the firewall self-test has not finished yet (running since 12:04 UTC, usually \
                 about 2 minutes)"
            )
        );
    }

    #[test]
    fn a_marker_from_a_dead_run_is_ignored() {
        let run = SelftestRun {
            since: at("2026-11-28T12:00:00Z"),
        };
        let state = selftest_state(None, Some(&run), "6.8", at("2026-11-28T12:30:00Z"));
        assert_eq!(state, FirewallSelftestState::NotStarted);
    }

    #[test]
    fn only_a_pass_for_this_kernel_is_passed() {
        let pass = result(Verdict::Pass, Some(Verdict::Pass), "6.8");
        let now = at("2026-11-28T12:00:00Z");
        assert!(selftest_state(Some(&pass), None, "6.8", now).passed());
        assert_eq!(
            selftest_state(Some(&pass), None, "6.9", now),
            FirewallSelftestState::NotStarted
        );
        let leak = result(Verdict::Fail { leaked: 3 }, None, "6.8");
        assert!(matches!(
            selftest_state(Some(&leak), None, "6.8", now),
            FirewallSelftestState::Failed { .. }
        ));
        let unsure = result(
            Verdict::Pass,
            Some(Verdict::Inconclusive {
                reason: "exposure_not_reached".to_owned(),
            }),
            "6.8",
        );
        let state = selftest_state(Some(&unsure), None, "6.8", now);
        assert!(!state.passed());
        assert!(
            state
                .waiting_sentence()
                .is_some_and(|s| s.contains("exposure_not_reached"))
        );
    }

    #[test]
    fn a_state_round_trips_and_an_unknown_one_is_left_to_the_reader() {
        let state = FirewallSelftestState::Running {
            since: at("2026-11-28T12:04:10Z"),
            expected_minutes: 2,
        };
        let text = serde_json::to_string(&state).expect("json");
        assert!(text.contains("\"state\":\"running\""));
        assert_eq!(
            serde_json::from_str::<FirewallSelftestState>(&text).expect("back"),
            state
        );
    }
}
