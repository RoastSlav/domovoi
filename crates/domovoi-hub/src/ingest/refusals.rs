//! The advisory raised while a webhook's rate limit refuses requests with 429.

use std::sync::atomic::Ordering;

use domovoi_core::log_gate::Gate;
use domovoi_core::{Advisory, AdvisoryKind};
use domovoi_engine::advisories::advisory_id;
use jiff::Timestamp;

use super::IngestState;

/// How long a refusal advisory stays open after the last refusal. The advisory scheduler
/// resolves it once the hook has been quiet this long.
pub(crate) const QUIET_AFTER: jiff::SignedDuration = jiff::SignedDuration::from_hours(24);

/// The advisory for `hook` having refused `count` requests since the hub started. Its
/// `created_at` is the time of the latest refusal, which is how the scheduler sees it go quiet.
fn advisory(hook: &str, count: u64, now: Timestamp) -> Advisory {
    Advisory {
        id: advisory_id(AdvisoryKind::WebhookRateLimited, None, hook),
        kind: AdvisoryKind::WebhookRateLimited,
        host: None,
        title: format!("Webhook {hook} refused {count} requests with 429 (rate limit spent)"),
        detail: format!(
            "The {hook} webhook allows a burst of 60 requests and one more per second, and \
             answered 429 to {count} requests since the hub started. Senders that do not \
             retry (Uptime Kuma, plain webhooks) lost those alerts; Alertmanager retries. The \
             count is as of the last update. Send fewer, batched requests or find the noisy \
             sender."
        ),
        created_at: now,
        resolved_at: None,
    }
}

impl IngestState {
    /// Counts one 429 on `hook` and records the advisory: at once for the first refusal, then
    /// at most once per log window, so a flood does not become a flood of writes.
    pub(super) async fn note_rate_limited(&self, hook: &str) {
        let Some(webhook) = self.webhooks.get(hook) else {
            return;
        };
        let count = webhook.refused.fetch_add(1, Ordering::Relaxed) + 1;
        let Some(repo) = &self.advisories else {
            return;
        };
        let due = count == 1
            || matches!(
                self.gate.hit_now(&format!("{hook}/advisory")),
                Gate::Log { .. }
            );
        if !due {
            return;
        }
        let record = advisory(hook, count, self.deps.clock.now());
        if let Err(err) = repo.upsert(&record).await {
            tracing::warn!(%err, hook, "could not record the webhook rate-limit finding");
        }
    }
}
