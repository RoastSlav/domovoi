//! Whether a change is told to people, and the note a critical carries when a known
//! condition covers its target.

use domovoi_core::{Incident, IncidentChange, Signal};
use serde_json::json;

use super::decide::Builder;
use crate::suppress::{overridden_by_critical, suppression};

impl Builder<'_> {
    /// Whether the change is notified. `announce` writes a timeline line when a known
    /// condition covers a critical that goes out anyway.
    pub(super) fn notify_for(
        &mut self,
        signal: &Signal,
        incident: &Incident,
        announce: bool,
    ) -> bool {
        if announce
            && let Some(rule) = overridden_by_critical(signal, incident, &self.state.acks, self.now)
        {
            self.timeline(
                incident,
                "known_condition.not_applied",
                format!("covered by known condition {rule}, severity is critical: sent anyway"),
                json!({ "rule": rule, "check": signal.check() }),
            );
        }
        suppression(
            signal,
            incident,
            &self.state.acks,
            &self.state.windows,
            self.now,
        )
        .is_none()
    }

    /// [`Self::notify_for`] for a folded signal: the line is written only when the
    /// severity changed, so a repeating critical does not add a row per run.
    pub(super) fn notify_for_fold(
        &mut self,
        signal: &Signal,
        incident: &Incident,
        changes: &[IncidentChange],
    ) -> bool {
        let announce = changes
            .iter()
            .any(|c| matches!(c, IncidentChange::SeverityChanged { .. }));
        self.notify_for(signal, incident, announce)
    }
}
