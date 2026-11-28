//! What the self-test's counts mean: pass, fail or inconclusive.
//!
//! `Pass` needs no leaked packet in any scenario, a control that leaked more than 1% (so the
//! test could see a window), the replacement minimum reached and enough exposure: the packets
//! that crossed during the replacements, times the smallest leak window ever seen, must come to
//! at least [`MIN_EXPOSURE`] expected packets. A leaked packet is `Fail`.
//! Everything else, including a minimum not reached, is `Inconclusive`, which blocks.

use domovoi_core::containment::Verdict;

/// The fewest replacements a scenario must complete, whatever the packet rate.
pub const MIN_REPLACEMENTS: u64 = 200;
/// The fewest sender runs a scenario must make.
pub const MIN_RUNS: u32 = 2;
/// How long one run of senders lasts, in seconds.
pub const RUN_SECONDS: u32 = 2;
/// The most seconds the replacement runs of one scenario may take before it is inconclusive.
pub const SCENARIO_CAP_SECONDS: u64 = 8;
/// Scenarios in a full run: four per set type, two set types.
pub const SCENARIOS_PER_RUN: u64 = 8;
/// What building a scenario's table and listing it takes at most, in seconds.
pub const SETUP_SECONDS: u64 = 2;
/// The most seconds a full run may take with these limits: per scenario the capped replacement
/// runs plus the run that passes the cap, the one control run and the setup. The installer
/// promises "about two minutes" on a Raspberry Pi 5; this is the ceiling that promise rests on.
#[must_use]
pub fn worst_case_seconds(cap_seconds: u64, run_seconds: u32) -> u64 {
    SCENARIOS_PER_RUN * (cap_seconds + 2 * u64::from(run_seconds) + SETUP_SECONDS)
}

/// The shortest window, in seconds, in which a replacement was ever seen to pass a packet of a
/// blocked source (about 0.1 microsecond, on the kernels that leak).
pub const LEAK_WINDOW_SECONDS: f64 = 1e-7;
/// How many packets a leaking kernel would be expected to pass in a scenario for the scenario to
/// count. Seeing none then happens by chance with probability below e^-10 (about 0.005%).
pub const MIN_EXPOSURE: f64 = 10.0;
/// The share of packets the control must leak for the test to count as able to see a window.
pub const CONTROL_MIN_LEAK_RATIO: f64 = 0.01;

/// What one scenario measured.
#[derive(Debug, Clone, PartialEq)]
pub struct Counts {
    /// The scenario's name.
    pub name: String,
    /// Packets that passed the drop while the exact `confirm` template replaced the element.
    pub leaked: u64,
    /// Packets the senders sent in the replacement runs.
    pub sent: u64,
    /// Replacements completed.
    pub replacements: u64,
    /// Packets that passed the drop in the split `delete`/`add` control.
    pub control_leaked: u64,
    /// Packets the senders sent in the control.
    pub control_sent: u64,
    /// Seconds the replacement runs lasted (runs times the run length).
    pub measured_seconds: u32,
    /// Why the scenario could not finish, when it could not.
    pub fault: Option<String>,
}

impl Counts {
    /// How many packets a kernel with the smallest leak window ever seen would have been expected
    /// to pass during the replacement runs: packets per second times replacements times the
    /// window. A scenario that saw none of them with this much exposure is evidence of no leak.
    #[must_use]
    pub fn exposure(&self) -> f64 {
        if self.measured_seconds == 0 {
            return 0.0;
        }
        let rate = self.sent as f64 / f64::from(self.measured_seconds);
        rate * self.replacements as f64 * LEAK_WINDOW_SECONDS
    }

    /// The share of control packets that leaked.
    #[must_use]
    pub fn control_ratio(&self) -> f64 {
        if self.control_sent == 0 {
            0.0
        } else {
            self.control_leaked as f64 / self.control_sent as f64
        }
    }
}

/// The verdict of one set type from its scenarios.
#[must_use]
pub fn verdict(scenarios: &[Counts]) -> Verdict {
    if scenarios.is_empty() {
        return Verdict::Inconclusive {
            reason: "no_scenario_ran".to_owned(),
        };
    }
    let leaked: u64 = scenarios.iter().map(|s| s.leaked).sum();
    if leaked > 0 {
        return Verdict::Fail { leaked };
    }
    if let Some(fault) = scenarios.iter().find_map(|s| s.fault.clone()) {
        return Verdict::Inconclusive { reason: fault };
    }
    if scenarios
        .iter()
        .any(|s| s.control_ratio() <= CONTROL_MIN_LEAK_RATIO)
    {
        return Verdict::Inconclusive {
            reason: "control_did_not_leak".to_owned(),
        };
    }
    if scenarios.iter().any(|s| s.replacements < MIN_REPLACEMENTS) {
        return Verdict::Inconclusive {
            reason: "replacements_not_reached".to_owned(),
        };
    }
    if scenarios.iter().any(|s| s.exposure() < MIN_EXPOSURE) {
        return Verdict::Inconclusive {
            reason: "exposure_not_reached".to_owned(),
        };
    }
    Verdict::Pass
}

/// The lowest replacement count across `scenarios`, as stored in the result.
#[must_use]
pub fn lowest_replacements(scenarios: &[Counts]) -> u64 {
    scenarios.iter().map(|s| s.replacements).min().unwrap_or(0)
}

/// The lowest control leak ratio across `scenarios`.
#[must_use]
pub fn lowest_control_ratio(scenarios: &[Counts]) -> f64 {
    scenarios
        .iter()
        .map(Counts::control_ratio)
        .fold(f64::INFINITY, f64::min)
        .min(1.0)
}
