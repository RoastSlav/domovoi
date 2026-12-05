//! `[incidents]`: when signals become incidents and how they group.

use schemars::JsonSchema;
use serde::Deserialize;

use crate::duration::Duration;

/// `[incidents]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IncidentsSection {
    /// Consecutive failing runs before an incident opens. Default 2.
    #[serde(default = "default_confirm_runs")]
    pub confirm_runs: u8,
    /// A resolved incident that fails again within this window reopens. Default `"6h"`.
    #[serde(default = "default_reopen_window")]
    pub reopen_window: Duration,
    /// Signals on one host this close together are grouped. Default `"5m"`.
    #[serde(default = "default_grouping_window")]
    pub grouping_window: Duration,
    /// Problems that start together on one host become one incident: a card, a thread and a
    /// triage run, with each new problem a line under it. Default `true`.
    #[serde(default = "default_group_bursts")]
    pub group_bursts: bool,
    /// How recently a host's incident must have opened or taken in a new problem for the next
    /// one to join it. A burst gathers for at most three times this. Default `"10m"`.
    #[serde(default = "default_burst_window")]
    pub burst_window: Duration,
    /// Incidents with no new signal for this long resolve. Optional.
    #[serde(default)]
    pub default_ttl: Option<Duration>,
}

impl Default for IncidentsSection {
    fn default() -> Self {
        Self {
            confirm_runs: default_confirm_runs(),
            reopen_window: default_reopen_window(),
            grouping_window: default_grouping_window(),
            group_bursts: true,
            burst_window: default_burst_window(),
            default_ttl: None,
        }
    }
}

fn default_confirm_runs() -> u8 {
    2
}
fn default_reopen_window() -> Duration {
    Duration::secs(6 * 3600)
}
fn default_grouping_window() -> Duration {
    Duration::secs(5 * 60)
}
fn default_burst_window() -> Duration {
    Duration::secs(10 * 60)
}
fn default_group_bursts() -> bool {
    true
}
