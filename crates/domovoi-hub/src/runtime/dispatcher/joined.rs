//! Releasing a host's join summary from the dispatcher's tick.

use domovoi_core::{Incident, NotifyState};
use domovoi_engine::notify::{JoinedBatch, NotifyAction};

use super::Dispatcher;

impl Dispatcher {
    /// Sends one host's summary. Once it is out the findings are marked as summarized and
    /// need no card. A summary that cannot be sent stays held and is tried again at the next
    /// tick; after [`GIVE_UP_AFTER`](domovoi_engine::notify::GIVE_UP_AFTER), or when nobody
    /// is configured to read it, every finding gets a card of its own instead.
    pub(super) async fn release_joined(
        &self,
        batch: &JoinedBatch,
        items: &[(Incident, NotifyState)],
    ) {
        let sent = if self.has_notifiers() {
            Some(self.delivery.send_join_summary(&batch.summary).await)
        } else {
            None
        };
        // The findings count as summarized only when a notifier that can stand in for the
        // cards took the summary, or no gateway would have posted them. A webhook that also
        // gets each incident event only had an extra copy.
        let summarized = sent.as_ref().is_some_and(|sent| {
            sent.stand_in > 0 || (sent.accepted > 0 && !self.delivery.has_gateways())
        });
        if summarized {
            tracing::info!(
                host = %batch.summary.host,
                findings = batch.summary.findings.len(),
                "sent the first-findings summary of {}: {}",
                batch.summary.host,
                batch.summary.title()
            );
            for (id, state) in &batch.states {
                self.delivery.save_state(*id, state).await;
            }
            return;
        }
        let any_accepted = sent.as_ref().is_some_and(|sent| sent.accepted > 0);
        if self.has_notifiers() && !batch.overdue && !any_accepted {
            return;
        }
        tracing::warn!(
            host = %batch.summary.host,
            findings = batch.summary.findings.len(),
            "the first-findings summary of {} could not be sent; posting a card for each finding",
            batch.summary.host
        );
        for (id, state) in &batch.states {
            let Some((incident, before)) = items.iter().find(|(i, _)| i.id() == *id) else {
                continue;
            };
            let mut state = state.clone();
            state.summarized = false;
            let action = NotifyAction::PostCard { incident: *id };
            self.in_order(*id, async {
                self.delivery
                    .tick_actions(incident.clone(), before.clone(), state, vec![action])
                    .await;
            })
            .await;
        }
    }
}
