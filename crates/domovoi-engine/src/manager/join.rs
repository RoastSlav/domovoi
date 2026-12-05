//! A fingerprint joining an active incident as a new member: when it counts, what the
//! timeline says and who is told.
//!
//! A member is a new problem, not a repeat of the incident's own. Like a problem of its own it
//! counts only once it is confirmed: after `confirm_runs` firings, or at once for an immediate
//! signal. Until then it keeps nothing open, tells nobody and adds nothing to the incident's
//! count, and if it clears first it is dropped as a flap. Once it counts, an open incident
//! says so in its thread and asks triage to look again; a pending one counts its firings
//! towards opening.

use domovoi_core::{Fingerprint, Incident, IncidentStatus, Signal, SignalClass, SignalStatus};
use serde_json::json;

use super::decide::{Builder, Write};
use crate::events::EventKind;

impl Builder<'_> {
    /// Takes in `signal` from `fingerprint`, which is joining `incident` or joined it without
    /// counting yet. Returns whether that handled the signal; otherwise the caller folds it in
    /// as usual, the member now counting.
    pub(super) fn join(
        &mut self,
        incident: &mut Incident,
        signal: &Signal,
        fingerprint: Fingerprint,
    ) -> bool {
        let firing = signal.status() == SignalStatus::Firing;
        if !incident.is_member(&fingerprint) {
            if !firing {
                return false;
            }
            incident.note_grouped(self.now);
            incident.describe_member(signal);
            if signal.class() == SignalClass::Immediate || self.policy.incident.confirm_runs <= 1 {
                incident.relate(fingerprint, true);
                self.counted(incident, signal, fingerprint);
                return false;
            }
            incident.relate_unconfirmed(fingerprint);
            self.keep(incident, signal);
            return true;
        }
        if !incident.is_unconfirmed(&fingerprint) {
            return false;
        }
        if !firing {
            incident.drop_unconfirmed(&fingerprint);
            self.out.flaps += 1;
            self.keep(incident, signal);
            return true;
        }
        let runs = self.policy.incident.confirm_runs;
        if signal.class() == SignalClass::Immediate || incident.count_unconfirmed(fingerprint, runs)
        {
            incident.confirm_member(&fingerprint);
            self.counted(incident, signal, fingerprint);
            return false;
        }
        self.keep(incident, signal);
        true
    }

    /// Stores `incident` and the signal linked to it, and nothing else.
    fn keep(&mut self, incident: &Incident, signal: &Signal) {
        self.out
            .writes
            .push(Write::UpdateIncident(incident.clone()));
        self.out
            .writes
            .push(Write::InsertSignal(signal.clone(), Some(incident.id())));
    }

    /// The member `fingerprint` counts from now: the timeline names it, and an open incident
    /// says so and is triaged again.
    fn counted(&mut self, incident: &Incident, signal: &Signal, fingerprint: Fingerprint) {
        self.timeline(
            incident,
            "incident.grouped",
            format!("also: {}", signal.summary()),
            json!({
                "fingerprint": fingerprint,
                "check": signal.check(),
                "target": signal.target(),
                "source": signal.source(),
                "summary": signal.summary(),
            }),
        );
        if incident.status() == IncidentStatus::Pending {
            return;
        }
        let notify = self.notify_for(signal, incident, false);
        // Problems that count in the same batch (a server's listeners all going at once) are
        // one line and one fresh look, not one each.
        let earlier = self.out.events.iter_mut().find(|e| {
            e.incident.id() == incident.id() && matches!(e.kind, EventKind::IncidentGrouped { .. })
        });
        if let Some(earlier) = earlier {
            if let EventKind::IncidentGrouped { summary } = &mut earlier.kind {
                summary.push_str("; ");
                summary.push_str(signal.summary());
            }
            earlier.notify |= notify;
            return;
        }
        let kind = EventKind::IncidentGrouped {
            summary: signal.summary().to_owned(),
        };
        self.event(kind, incident, notify);
        self.request_triage(incident, notify);
    }
}
