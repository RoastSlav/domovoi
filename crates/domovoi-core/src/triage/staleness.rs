//! When a stored triage report no longer speaks for its incident.
//!
//! A report is superseded only when the incident materially changed after it was written:
//! the severity or the verdict changed, another problem joined, the incident reopened, or
//! more security events came. A condition that is seen again, unchanged, is not a change, so
//! a listener that stays up does not outdate its report. Cards, the incident page and chat
//! messages all ask this one function.

use crate::incident::IncidentStatus;
use crate::ports::IncidentTimelineEntry;
use crate::signal::CheckKey;

use super::coverage::uncovered_events;
use super::security::current_episode;

/// Whether the incident changed after its newest triage report, from its timeline. `false`
/// without a report. Resolution is not decided here: a resolved incident says so on its own.
#[must_use]
pub fn changed_since_report(check: &CheckKey, entries: &[IncidentTimelineEntry]) -> bool {
    let current = current_episode(check, entries);
    let Some(report) = current
        .iter()
        .rposition(|entry| matches!(entry.kind.as_str(), "triage.report" | "triage.cached"))
    else {
        return false;
    };
    current[report + 1..].iter().any(materially_changes)
        || !uncovered_events(check, entries).is_empty()
}

/// Whether `entry` records a change a report written before it did not see.
fn materially_changes(entry: &IncidentTimelineEntry) -> bool {
    match entry.kind.as_str() {
        "severity.changed" | "verdict" | "verdict.recapped" => true,
        // A problem that joined; a twin on the other address family is the same problem.
        "incident.grouped" => entry.detail.get("summary").is_some(),
        "status.changed" => serde_json::from_value::<IncidentStatus>(entry.detail["from"].clone())
            .is_ok_and(|from| from == IncidentStatus::Resolved),
        _ => false,
    }
}

#[cfg(test)]
#[path = "staleness_tests.rs"]
mod tests;
