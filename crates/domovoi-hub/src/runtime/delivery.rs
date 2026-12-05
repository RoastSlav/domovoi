//! Chat delivery, reference persistence and bounded retries.

use std::collections::{BTreeMap, VecDeque};
use std::future::Future;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use domovoi_config::HubConfig;
use domovoi_core::ports::{
    AdvisoryRepo, ChatError, ChatGateway, Clock, MessageRef, Notifier, NotifyStateRepo,
    OutboundMessage, StoreError,
};
use domovoi_core::{Advisory, AdvisoryKind, Card, ChatRefs, Incident, NotifyState};
use domovoi_engine::advisories::advisory_id;
use domovoi_engine::events::{DomainEvent, EventKind};
use domovoi_engine::notify::{self, NotifyAction, NotifySettings};
use domovoi_store::Store;
use jiff::SignedDuration;

mod card;
mod event_kinds;
mod joining;
mod notifier_events;
mod public_url;
mod state;

use state::{Delivered, Working};

const BACKOFF: [i64; 5] = [1, 2, 4, 8, 16];

/// Longest wait honoured when a platform asks to slow down, in seconds. A larger
/// `retry_after` is clamped to it so one bad header cannot stall delivery for long.
const MAX_RETRY_AFTER_SECS: i64 = 60;

/// Counts a notification state read or write that failed, by `op`.
pub(super) fn state_error(op: &'static str) {
    metrics::counter!("domovoi_notify_state_errors_total", "op" => op).increment(1);
}

/// How many notifiers accepted a message.
pub(super) struct Accepted {
    /// Every notifier that accepted it.
    pub(super) accepted: usize,
    /// Those among them that can stand in for the cards of a gateway.
    pub(super) stand_in: usize,
}

/// Whether `notifier`'s acceptance of a summary can stand in for the cards a gateway would
/// post. A webhook that also gets each incident event is an extra copy, never a stand-in.
fn stands_in_for_cards(notifier: &dyn Notifier) -> bool {
    notifier.replaces_held_cards() && !notifier.receives_incident_events()
}

#[derive(Clone)]
pub(super) struct Delivery {
    config: Arc<HubConfig>,
    clock: Arc<dyn Clock>,
    store: Arc<Store>,
    gateways: Vec<Arc<dyn ChatGateway>>,
    notifiers: Vec<Arc<dyn Notifier>>,
    settings: NotifySettings,
    failures: Arc<Mutex<BTreeMap<String, u32>>>,
    url_checked: Arc<AtomicBool>,
    sent_events: notifier_events::SendLog,
}

impl Delivery {
    pub(super) fn new(
        config: Arc<HubConfig>,
        clock: Arc<dyn Clock>,
        store: Arc<Store>,
        gateways: Vec<Arc<dyn ChatGateway>>,
        notifiers: Vec<Arc<dyn Notifier>>,
        settings: NotifySettings,
    ) -> Self {
        Self {
            config,
            clock,
            store,
            gateways,
            notifiers,
            settings,
            failures: Arc::new(Mutex::new(BTreeMap::new())),
            url_checked: Arc::new(AtomicBool::new(false)),
            sent_events: Arc::default(),
        }
    }

    pub(super) async fn event(&self, event: DomainEvent) {
        self.note_public_url().await;
        let id = event.incident.id();
        // A state that cannot be read is not the same as one that was never written: a
        // default state has no card reference, so planning from it would post a second card.
        let base = match self.state(id).await {
            Ok(state) => state,
            Err(err) => {
                tracing::error!(
                    %err,
                    %id,
                    "could not read notification state; this event is not delivered"
                );
                state_error("read");
                return;
            }
        };
        let joining = self.joining(&event).await;
        let now = self.clock.now();
        let plan = notify::plan_with(&event, &base, &self.settings, now, joining.as_ref());
        self.announce_holds(&plan.actions);
        let incident_event = notifier_events::event_kind(&event.kind);
        let tokens = match event.kind {
            EventKind::TriageCompleted { tokens, .. } => tokens,
            _ => BTreeMap::new(),
        };
        let planned = plan.state.clone();
        let delivered = self
            .actions(
                event.incident.clone(),
                plan.actions,
                Working {
                    base: base.clone(),
                    current: plan.state,
                },
                tokens,
            )
            .await;
        self.save_after(id, &base, delivered).await;
        if incident_event.is_some() {
            let silent = incident_event.filter(|_| !event.notify);
            self.notifier_events(&event.incident, Some(&planned), silent)
                .await;
        }
    }

    /// Delivers a tick's actions for one incident and saves the planned state only when every
    /// one of them was confirmed; otherwise only the references that were. Returns whether
    /// they all were.
    pub(super) async fn tick_actions(
        &self,
        incident: Incident,
        before: NotifyState,
        after: NotifyState,
        actions: Vec<NotifyAction>,
    ) -> bool {
        let id = incident.id();
        let delivered = self
            .actions(
                incident,
                actions,
                Working {
                    base: before.clone(),
                    current: after,
                },
                BTreeMap::new(),
            )
            .await;
        let ok = delivered.ok;
        self.save_after(id, &before, delivered).await;
        ok
    }

    async fn actions(
        &self,
        incident: Incident,
        actions: Vec<NotifyAction>,
        working: Working,
        tokens: BTreeMap<domovoi_core::ExecutionId, String>,
    ) -> Delivered {
        if actions.is_empty() || self.gateways.is_empty() {
            // Nothing to confirm: the plan's state is the truth, as with no chat configured.
            return Delivered {
                ok: true,
                state: working.current,
            };
        }
        let Some(card) = self.card(&incident, tokens).await else {
            return Delivered {
                ok: false,
                state: working.base,
            };
        };
        let working = Arc::new(tokio::sync::Mutex::new(working));
        let jobs = self.gateways.iter().map(|gateway| {
            let working = working.clone();
            let actions = actions.clone();
            let card = card.clone();
            let incident = incident.clone();
            async move {
                let mut ok = true;
                for action in actions {
                    // Every action still runs; one failure only marks the pass unconfirmed.
                    ok &= self
                        .perform(gateway, &incident, &card, &working, action)
                        .await;
                }
                ok
            }
        });
        let confirmed = futures::future::join_all(jobs)
            .await
            .into_iter()
            .all(|ok| ok);
        let state = working.lock().await.current.clone();
        Delivered {
            ok: confirmed,
            state,
        }
    }

    async fn perform(
        &self,
        gateway: &Arc<dyn ChatGateway>,
        incident: &Incident,
        card: &Card,
        state: &Arc<tokio::sync::Mutex<Working>>,
        action: NotifyAction,
    ) -> bool {
        let platform = gateway.platform().to_owned();
        let result = match action {
            NotifyAction::PostCard { .. } => {
                self.post(gateway, incident, card, state).await.map(|_| ())
            }
            NotifyAction::UpdateCard { .. } => self.update(gateway, incident, card, state).await,
            NotifyAction::ThreadReply { text, .. } => {
                self.reply(gateway, incident, card, state, &text).await
            }
            NotifyAction::Hold { .. } => Ok(()),
        };
        match result {
            Ok(()) => {
                self.succeeded(&platform).await;
                true
            }
            Err(err) => {
                tracing::warn!(%err, gateway = %platform, incident = %incident.id(), "delivery failed after retries");
                self.failed(&platform).await;
                false
            }
        }
    }

    async fn post(
        &self,
        gateway: &Arc<dyn ChatGateway>,
        incident: &Incident,
        card: &Card,
        state: &Arc<tokio::sync::Mutex<Working>>,
    ) -> Result<MessageRef, ChatError> {
        if let Some(message) = self.message(state, gateway.platform()).await {
            return Ok(message);
        }
        let message = self.retry(|| gateway.post_card(card)).await?;
        {
            let mut current = state.lock().await;
            current.current.messages.insert(
                gateway.platform().to_owned(),
                ChatRefs {
                    message: message.clone(),
                    thread: None,
                },
            );
            self.save_refs(incident.id(), &current).await;
        }
        let thread = self
            .retry(|| gateway.open_thread(&message, incident.title()))
            .await?;
        let mut current = state.lock().await;
        if let Some(refs) = current.current.messages.get_mut(gateway.platform()) {
            refs.thread = Some(thread);
        }
        self.save_refs(incident.id(), &current).await;
        Ok(message)
    }

    async fn update(
        &self,
        gateway: &Arc<dyn ChatGateway>,
        incident: &Incident,
        card: &Card,
        state: &Arc<tokio::sync::Mutex<Working>>,
    ) -> Result<(), ChatError> {
        let Some(message) = self.message(state, gateway.platform()).await else {
            return self.post(gateway, incident, card, state).await.map(|_| ());
        };
        match self.retry(|| gateway.update_card(&message, card)).await {
            Ok(()) => Ok(()),
            Err(ChatError::NotFound) => {
                state
                    .lock()
                    .await
                    .current
                    .messages
                    .remove(gateway.platform());
                self.post(gateway, incident, card, state).await.map(|_| ())
            }
            Err(err) => Err(err),
        }
    }

    async fn reply(
        &self,
        gateway: &Arc<dyn ChatGateway>,
        incident: &Incident,
        card: &Card,
        state: &Arc<tokio::sync::Mutex<Working>>,
        text: &str,
    ) -> Result<(), ChatError> {
        let message = self.post(gateway, incident, card, state).await?;
        let existing = state
            .lock()
            .await
            .current
            .messages
            .get(gateway.platform())
            .and_then(|refs| refs.thread.clone());
        let thread = match existing {
            Some(thread) => thread,
            None => {
                let thread = self
                    .retry(|| gateway.open_thread(&message, incident.title()))
                    .await?;
                let mut current = state.lock().await;
                if let Some(refs) = current.current.messages.get_mut(gateway.platform()) {
                    refs.thread = Some(thread.clone());
                }
                self.save_refs(incident.id(), &current).await;
                thread
            }
        };
        self.retry(|| gateway.reply(&thread, text)).await
    }

    /// Brings `incident`'s card up to date after missed events: an existing card is updated,
    /// and one whose opening event was missed is posted.
    pub(super) async fn recover(&self, incident: Incident) {
        let state = match NotifyStateRepo::get(&*self.store, incident.id()).await {
            Ok(Some(state)) => state,
            Ok(None) => NotifyState {
                first_alert_at: Some(incident.opened_at()),
                ..NotifyState::default()
            },
            Err(err) => {
                tracing::warn!(%err, incident = %incident.id(), "could not reload notification state");
                return;
            }
        };
        let actions = notify::card_changed(&incident, &state);
        let id = incident.id();
        let delivered = self
            .actions(
                incident,
                actions,
                Working {
                    base: state.clone(),
                    current: state.clone(),
                },
                BTreeMap::new(),
            )
            .await;
        // Recovery never advances the policy fields: only the references it confirmed change.
        self.save_after(id, &state, delivered).await;
    }

    /// Whether any one-way notifier is configured.
    pub(super) fn has_notifiers(&self) -> bool {
        !self.notifiers.is_empty()
    }

    /// Whether a notifier takes the quiet-hours summary.
    pub(super) fn can_replace_held_cards(&self) -> bool {
        self.notifiers.iter().any(|n| n.replaces_held_cards())
    }

    /// Sends `message` through every notifier and returns how many accepted it.
    pub(super) async fn send_all(&self, message: OutboundMessage) -> usize {
        self.send_counted(message).await.accepted
    }

    /// Sends `message` through every notifier. A notifier whose `min_severity` is above the
    /// message's severity is skipped and does not count as having accepted it.
    pub(super) async fn send_counted(&self, message: OutboundMessage) -> Accepted {
        let jobs = self.notifiers.iter().map(|notifier| async {
            if let (Some(min), Some(severity)) = (notifier.min_severity(), message.severity)
                && severity < min
            {
                return (false, false);
            }
            match self.retry(|| notifier.send(&message)).await {
                Ok(()) => {
                    self.succeeded(notifier.id()).await;
                    (true, stands_in_for_cards(notifier.as_ref()))
                }
                Err(err) => {
                    tracing::warn!(%err, notifier = %notifier.id(), "notification failed after retries");
                    self.failed(notifier.id()).await;
                    (false, false)
                }
            }
        });
        let done = futures::future::join_all(jobs).await;
        Accepted {
            accepted: done.iter().filter(|(sent, _)| *sent).count(),
            stand_in: done.iter().filter(|(_, stand_in)| *stand_in).count(),
        }
    }

    /// Whether a gateway posts cards.
    pub(super) fn has_gateways(&self) -> bool {
        !self.gateways.is_empty()
    }

    async fn retry<T, F>(&self, mut call: impl FnMut() -> F) -> Result<T, ChatError>
    where
        F: Future<Output = Result<T, ChatError>>,
    {
        let mut waits = VecDeque::from(BACKOFF);
        loop {
            match call().await {
                Ok(value) => return Ok(value),
                // A permanent refusal (bad URL, deleted webhook, missing permission) never
                // succeeds later, so it is not retried.
                Err(err @ ChatError::Rejected(_)) => return Err(err),
                Err(err) => {
                    let Some(mut seconds) = waits.pop_front() else {
                        return Err(err);
                    };
                    if let ChatError::RateLimited {
                        retry_after: Some(asked),
                    } = &err
                    {
                        // Round up: waiting a fraction too little earns another rate limit.
                        let whole = asked.as_secs() + i64::from(asked.subsec_nanos() > 0);
                        let asked = whole.clamp(0, MAX_RETRY_AFTER_SECS);
                        seconds = seconds.max(asked);
                    }
                    let now = self.clock.now();
                    self.clock
                        .sleep_until(
                            now.checked_add(SignedDuration::from_secs(seconds))
                                .unwrap_or(now),
                        )
                        .await;
                }
            }
        }
    }

    async fn failed(&self, gateway: &str) {
        metrics::counter!("domovoi_delivery_failures_total", "gateway" => gateway.to_owned())
            .increment(1);
        let count = {
            let mut counts = self
                .failures
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let count = counts.entry(gateway.to_owned()).or_default();
            *count = count.saturating_add(1);
            *count
        };
        let id = advisory_id(AdvisoryKind::DeliveryFailed, None, gateway);
        let created_at = self
            .store
            .list_open()
            .await
            .ok()
            .and_then(|open| open.into_iter().find(|a| a.id == id).map(|a| a.created_at))
            .unwrap_or_else(|| self.clock.now());
        let advisory = Advisory {
            id,
            kind: AdvisoryKind::DeliveryFailed,
            host: None,
            title: format!("Delivery to {gateway} is failing"),
            detail: format!(
                "{count} deliveries exhausted every retry. Check the gateway configuration and network."
            ),
            created_at,
            resolved_at: None,
        };
        if let Err(err) = self.store.upsert(&advisory).await {
            tracing::warn!(%err, %gateway, "could not record a delivery advisory");
        }
    }

    async fn succeeded(&self, gateway: &str) {
        let id = advisory_id(AdvisoryKind::DeliveryFailed, None, gateway);
        match self.store.resolve(id, self.clock.now()).await {
            Ok(()) | Err(StoreError::NotFound) => {}
            Err(err) => tracing::warn!(%err, %gateway, "could not clear a delivery advisory"),
        }
    }
}
