//! Listener twins that were already open as two incidents become one.
//!
//! Twins (`0.0.0.0:P` and `[::]:P`, see [`domovoi_core::listener`]) share one incident from
//! the start. Two incidents may still exist for one pair: opened before twins were joined, or
//! loaded apart. When a signal finds both active, the newer incident closes into the older:
//! the older takes its fingerprint as a member, and the newer resolves with a timeline line
//! naming the incident it joined.

use std::sync::Arc;

use domovoi_core::{Fingerprint, IncidentChange, IncidentEvent, Signal, apply};
use serde_json::json;

use super::decide::{Builder, Write};

impl Builder<'_> {
    /// Joins the incidents of `signal`'s fingerprint and of its listener twin, when both are
    /// active and differ.
    pub(super) fn merge_twins(&mut self, signal: &Signal, fingerprint: Fingerprint) {
        let Some(twin) = domovoi_core::listener::twin_fingerprint(signal) else {
            return;
        };
        let find = |fp: &Fingerprint| self.state.active.iter().position(|i| i.is_member(fp));
        let (Some(own), Some(other)) = (find(&fingerprint), find(&twin)) else {
            return;
        };
        if own == other {
            return;
        }
        let age = |at: usize| {
            let incident = &self.state.active[at];
            (incident.opened_at(), incident.id())
        };
        let (keep, close) = if age(own) <= age(other) {
            (own, other)
        } else {
            (other, own)
        };
        let mut closing = domovoi_core::Incident::clone(&self.state.active[close]);
        let mut kept = domovoi_core::Incident::clone(&self.state.active[keep]);
        let changes = match apply(
            &mut closing,
            IncidentEvent::Resolved {
                observed_at: signal.observed_at(),
            },
            &self.policy.incident,
            self.now,
        ) {
            Ok(changes) => changes,
            Err(err) => {
                tracing::warn!(%err, incident = %closing.id(), "a listener twin did not close");
                return;
            }
        };
        let members: Vec<Fingerprint> = std::iter::once(closing.fingerprint())
            .chain(closing.related().copied())
            .collect();
        for member in members {
            kept.relate(member, true);
        }
        self.timeline(
            &kept,
            "incident.grouped",
            format!(
                "joined its twin on the other address family, {}",
                closing.target().map_or("", |t| t.as_str())
            ),
            json!({ "fingerprint": closing.fingerprint(), "incident": closing.id() }),
        );
        self.out.writes.push(Write::UpdateIncident(kept.clone()));
        if changes.contains(&IncidentChange::Dropped) {
            self.out.writes.push(Write::DiscardPending(closing.id()));
        } else {
            self.timeline(
                &closing,
                "incident.grouped",
                format!(
                    "the same listener on the other address family; followed in {}",
                    kept.target().map_or("", |t| t.as_str())
                ),
                json!({ "into": kept.id() }),
            );
            self.out.writes.push(Write::UpdateIncident(closing.clone()));
            self.record(&closing, &changes, None, false);
            self.state
                .resolved
                .insert(closing.fingerprint(), closing.clone());
        }
        self.state.active[keep] = Arc::new(kept);
        self.state.active.remove(close);
    }
}
