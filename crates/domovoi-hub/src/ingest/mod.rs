//! Signed webhook ingest for generic, Alertmanager and Uptime Kuma payloads.

pub(crate) mod auth;
mod handler;
mod limit;
mod refusals;
mod replay;

use std::collections::BTreeMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use domovoi_config::hub::WebhookConfig;
use domovoi_core::ports::{AdvisoryRepo, Clock, HostRepo, SignalSink};

pub(crate) use self::refusals::QUIET_AFTER as RATE_LIMIT_QUIET_AFTER;

use self::limit::TokenBucket;

/// Adapters shared by every configured webhook.
#[derive(Clone)]
pub struct IngestDeps {
    /// Time for signal timestamps and rate-limit refill.
    pub clock: Arc<dyn Clock>,
    /// Host lookup and creation.
    pub hosts: Arc<dyn HostRepo>,
    /// Where accepted signals go.
    pub sink: Arc<dyn SignalSink>,
}

struct Webhook {
    config: WebhookConfig,
    limit: Mutex<TokenBucket>,
    /// Requests this webhook has refused with 429 since the hub started.
    refused: AtomicU64,
    /// Timestamped requests already accepted, refused if sent again.
    seen: Mutex<replay::Seen>,
}

/// The configured webhooks and their adapters.
#[derive(Clone)]
pub struct IngestState {
    webhooks: Arc<BTreeMap<String, Webhook>>,
    deps: IngestDeps,
    /// Keeps a misconfigured sender from filling the log: one line per hook and status a
    /// while, with the number held back.
    gate: Arc<domovoi_core::log_gate::RateLimitedLog>,
    /// Where the finding about refused requests goes; none in tests that do not look at it.
    advisories: Option<Arc<dyn AdvisoryRepo>>,
}

impl IngestState {
    /// Builds independent rate limiters for `webhooks`.
    #[must_use]
    pub fn new(webhooks: BTreeMap<String, WebhookConfig>, deps: IngestDeps) -> Self {
        let now = deps.clock.now();
        let webhooks = webhooks
            .into_iter()
            .map(|(name, config)| {
                (
                    name,
                    Webhook {
                        config,
                        limit: Mutex::new(TokenBucket::new(now)),
                        refused: AtomicU64::new(0),
                        seen: Mutex::new(replay::Seen::default()),
                    },
                )
            })
            .collect();
        Self {
            webhooks: Arc::new(webhooks),
            deps,
            gate: Arc::new(domovoi_core::log_gate::RateLimitedLog::new(
                std::time::Duration::from_secs(10),
            )),
            advisories: None,
        }
    }

    /// Makes a spent rate limit raise an advisory in `repo`, with the refused count.
    #[must_use]
    pub fn with_advisories(mut self, repo: Arc<dyn AdvisoryRepo>) -> Self {
        self.advisories = Some(repo);
        self
    }
}

/// Routes signed webhook posts. The composition root merges this into the web server.
pub fn router(state: IngestState) -> axum::Router {
    use axum::extract::DefaultBodyLimit;
    use axum::routing::post;
    use domovoi_checks::sources::MAX_BODY_BYTES;

    axum::Router::new()
        .route("/hooks/{name}", post(handler::receive))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(state)
}
