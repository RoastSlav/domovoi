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
            self.delivery.send_join_summary(&batch.summary).await
        } else {
            0
        };
        if sent > 0 {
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
        if self.has_notifiers() && !batch.overdue {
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
