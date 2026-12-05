//! What a host's first scan finds, and how each kind of finding is treated.
//!
//! Everything an agent reports while it settles in was already true before Domovoi arrived.
//! Some of it is a known condition of the machine (the listeners other apps opened), some is
//! history (a login that already happened), and the rest is a real problem a person must look
//! at. Every check declares which, so a new check cannot be added without deciding.

use crate::ack::AckRule;
use crate::signal::{CheckKey, Evidence, EvidenceValue};

/// The evidence key the hub sets on a signal that was first seen during a host's first scan.
/// Only the hub sets it: a sender's own value is dropped on arrival.
pub const FIRST_SCAN_KEY: &str = "first_scan";

/// The evidence key an agent sets on an observation made by the first run of a check, so the
/// hub can tell what already existed from what is news.
pub const FIRST_RUN_KEY: &str = "first_run";

/// The note of a known condition the hub made from what an agent found on its first run;
/// editing the note marks the entry as reviewed.
pub const FIRST_RUN_NOTE: &str = "Found on first run (not reviewed)";

/// Who a known condition made from a host's first run is attributed to.
pub const FIRST_RUN_AUTHOR: &str = "agent first run";

/// Who a known condition made when an agent lost its state and started over is attributed to.
pub const REBASELINE_AUTHOR: &str = "agent re-baseline";

/// The incident timeline kind that records a person's decision that a first-scan incident is
/// a real problem. (Deciding that it is expected closes the incident as a dismissal.)
pub const DECIDED_KIND: &str = "first_scan.decided";

/// How a check's findings are treated when a host is scanned for the first time.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum FirstScanClass {
    /// A condition the machine already had that is probably another app's doing, such as an
    /// open listener. Recorded as a known condition, listed on the review page, never hidden.
    Known,
    /// An event that already happened, such as a login or a reboot. Shown on the review page
    /// below the real findings; never muted or marked known by itself.
    History,
    /// A real finding: it becomes an incident flagged as found on the first scan and a person
    /// decides about each one.
    Real,
}

impl FirstScanClass {
    /// The class as a lowercase word, as the API and the audit log carry it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Known => "known",
            Self::History => "history",
            Self::Real => "real",
        }
    }
}

/// The checks of the known class: listeners, and containers that already existed.
const KNOWN: [&str; 2] = ["security.new_port", "container.new"];

/// The checks of the history class.
const HISTORY: [&str; 3] = ["security.ssh_login", "security.fail2ban", "system.reboot"];

/// The class of `check`. A check this table does not name is a real finding, so an unknown
/// check can never be hidden by a mistake here. Each check also declares its own class, and
/// a test in `domovoi-checks` keeps the two in step.
#[must_use]
pub fn first_scan_class(check: &CheckKey) -> FirstScanClass {
    let name = check.as_str();
    if KNOWN.contains(&name) {
        FirstScanClass::Known
    } else if HISTORY.contains(&name) {
        FirstScanClass::History
    } else {
        FirstScanClass::Real
    }
}

/// Whether `evidence` carries the first-run mark of an agent's check.
#[must_use]
pub fn is_first_run(evidence: &Evidence) -> bool {
    matches!(evidence.get(FIRST_RUN_KEY), Some(EvidenceValue::Bool(true)))
}

/// Whether `rule` is a known condition the hub made by itself, from a first run or a
/// re-baseline, that no person has reviewed yet (its note is still [`FIRST_RUN_NOTE`]). Such an
/// entry records what was there; it is not anyone saying the thing is expected.
#[must_use]
pub fn is_unreviewed_first_run(rule: &AckRule) -> bool {
    matches!(
        rule.created_by.as_deref(),
        Some(FIRST_RUN_AUTHOR | REBASELINE_AUTHOR)
    ) && rule.note == FIRST_RUN_NOTE
}

/// Whether `evidence` says the signal was first seen during a host's first scan.
#[must_use]
pub fn is_first_scan(evidence: &Evidence) -> bool {
    matches!(
        evidence.get(FIRST_SCAN_KEY),
        Some(EvidenceValue::Bool(true))
    )
}

/// `evidence` without any [`FIRST_SCAN_KEY`], and with it set to true when `first_scan`.
#[must_use]
pub fn stamp_first_scan(evidence: &Evidence, first_scan: bool) -> Evidence {
    let mut stamped = Evidence::new();
    for (key, value) in evidence.iter().filter(|(key, _)| *key != FIRST_SCAN_KEY) {
        stamped.insert(key.clone(), value.clone());
    }
    if first_scan {
        stamped.insert(FIRST_SCAN_KEY, EvidenceValue::Bool(true));
    }
    stamped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class_of(name: &str) -> FirstScanClass {
        first_scan_class(&CheckKey::parse(name).unwrap())
    }

    #[test]
    fn listeners_and_existing_containers_are_known_conditions() {
        assert_eq!(class_of("security.new_port"), FirstScanClass::Known);
        assert_eq!(class_of("container.new"), FirstScanClass::Known);
    }

    #[test]
    fn logins_and_reboots_are_history() {
        for check in ["security.ssh_login", "security.fail2ban", "system.reboot"] {
            assert_eq!(class_of(check), FirstScanClass::History, "{check}");
        }
    }

    #[test]
    fn everything_else_is_a_real_finding_even_when_unknown() {
        for check in ["disk.free", "unit.failed", "kernel.errors", "made.up"] {
            assert_eq!(class_of(check), FirstScanClass::Real, "{check}");
        }
    }

    #[test]
    fn an_incident_opened_by_a_stamped_signal_is_flagged_and_a_plain_one_is_not() {
        use crate::{HostId, Incident, Severity, Signal, SourceKind};
        let now = jiff::Timestamp::UNIX_EPOCH;
        let signal = |first_scan: bool| {
            Signal::firing(
                SourceKind::Agent,
                HostId::new(),
                CheckKey::parse("unit.failed").unwrap(),
                None,
                Severity::Warning,
                "smartmontools.service failed",
                now,
            )
            .with_evidence(stamp_first_scan(&Evidence::new(), first_scan))
        };
        assert!(Incident::new_pending(&signal(true), now).first_scan());
        assert!(!Incident::new_pending(&signal(false), now).first_scan());
    }

    #[test]
    fn only_an_untouched_entry_the_hub_made_itself_is_unreviewed() {
        let rule = |by: Option<&str>, note: &str| AckRule {
            id: crate::AckRuleId::new(),
            host: None,
            check: CheckKey::parse("security.new_port").unwrap(),
            target_pattern: None,
            predicates: Vec::new(),
            note: note.to_owned(),
            expires_at: None,
            created_at: None,
            created_by: by.map(str::to_owned),
        };
        assert!(is_unreviewed_first_run(&rule(
            Some(FIRST_RUN_AUTHOR),
            FIRST_RUN_NOTE
        )));
        assert!(is_unreviewed_first_run(&rule(
            Some(REBASELINE_AUTHOR),
            FIRST_RUN_NOTE
        )));
        assert!(!is_unreviewed_first_run(&rule(
            Some(FIRST_RUN_AUTHOR),
            "ssh, expected"
        )));
        assert!(
            !is_unreviewed_first_run(&rule(Some("rostislav"), FIRST_RUN_NOTE)),
            "a person wrote it, whatever the note says"
        );
        assert!(!is_unreviewed_first_run(&rule(None, "expected")));
    }

    #[test]
    fn stamping_drops_a_value_a_sender_set_itself() {
        let mut forged = Evidence::new();
        forged.insert(FIRST_SCAN_KEY, EvidenceValue::Bool(true));
        assert!(!is_first_scan(&stamp_first_scan(&forged, false)));
        assert!(is_first_scan(&stamp_first_scan(&Evidence::new(), true)));
    }
}
