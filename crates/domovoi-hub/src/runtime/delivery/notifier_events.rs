//! Sending incident events to the notifiers that take them, each tracked on its own.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use domovoi_core::ports::{
    ChatError, HostRepo, IncidentNotice, IncidentRepo, MessageKind, Notifier, NotifierEventRepo,
    NotifierMarker, NotifyStateRepo, OutboundMessage,
};
use domovoi_core::{
    Advisory, AdvisoryKind, Incident, IncidentId, NotifyState, OutboundMessageId, Severity,
};
use domovoi_engine::advisories::advisory_id;
use domovoi_engine::events::EventKind;
use jiff::{SignedDuration, Timestamp};

use super::Delivery;
use super::event_kinds::{Projected, kind_label, project};

/// The most events one notifier is sent in a minute.
pub(super) const EVENTS_PER_MINUTE: usize = 30;

/// An event still undelivered after this long is dropped.
const GIVE_UP_AFTER: SignedDuration = SignedDuration::from_hours(24);

/// When each notifier was last sent an event, for the per-minute limit.
pub(super) type SendLog = Arc<Mutex<BTreeMap<String, VecDeque<Timestamp>>>>;

/// The marker `last_kind` of an event that was not sent because nobody should hear it.
const DROPPED: &str = "dropped";

/// The marker `last_kind` of an event below the notifier's `min_severity`.
const SKIPPED: &str = "skipped";

/// The kind of incident event a domain event stands for, if it is one.
pub(super) fn event_kind(kind: &EventKind) -> Option<MessageKind> {
    match kind {
        EventKind::IncidentOpened => Some(MessageKind::IncidentOpened),
        EventKind::IncidentEscalated { .. } => Some(MessageKind::IncidentEscalated),
        EventKind::IncidentReopened => Some(MessageKind::IncidentReopened),
        EventKind::IncidentResolved => Some(MessageKind::IncidentResolved),
        _ => None,
    }
}

/// What to do with one event for one notifier.
enum Verdict {
    /// Send it.
    Send,
    /// Move the marker with this `last_kind`, send nothing.
    Move(&'static str),
}

/// What quiet hours and summaries say about the incident, as far as a notifier cares.
struct Context<'a> {
    state: &'a NotifyState,
    /// The one event the people-facing plan chose not to announce (maintenance, ack rule).
    silent: Option<u64>,
    /// The floor of the notifier.
    min: Option<Severity>,
}

fn decide(event: &Projected, marker: &NotifierMarker, cx: &Context<'_>) -> Verdict {
    if cx.state.summarized {
        return Verdict::Move(DROPPED);
    }
    if cx.silent == Some(event.seq) {
        return Verdict::Move(DROPPED);
    }
    if marker.announced {
        // Told once, always told: the severity floor no longer applies.
        return Verdict::Send;
    }
    let opening = matches!(
        event.kind,
        MessageKind::IncidentOpened | MessageKind::IncidentReopened
    );
    let reaches = cx.min.is_none_or(|min| event.severity >= min);
    match (marker.last_kind.as_str(), event.kind) {
        (DROPPED, _) => Verdict::Move(DROPPED),
        // An incident older than the notifier: none of its later events.
        ("baseline", _) if !opening => Verdict::Move(DROPPED),
        (_, MessageKind::IncidentResolved) => Verdict::Move(SKIPPED),
        (_, _) if reaches => Verdict::Send,
        _ => Verdict::Move(SKIPPED),
    }
}

impl Delivery {
    /// Whether any notifier takes incident events.
    pub(super) fn takes_incident_events(&self) -> bool {
        self.notifiers.iter().any(|n| n.receives_incident_events())
    }

    /// The notifiers that take incident events.
    fn event_notifiers(&self) -> impl Iterator<Item = &Arc<dyn Notifier>> {
        self.notifiers
            .iter()
            .filter(|notifier| notifier.receives_incident_events())
    }

    /// Records the baseline of every notifier that takes incident events.
    pub(in crate::runtime) async fn start_notifier_events(&self) {
        for notifier in self.event_notifiers() {
            if let Err(err) = self
                .store
                .ensure_baseline(notifier.id(), self.clock.now())
                .await
            {
                tracing::warn!(%err, notifier = %notifier.id(), "could not record where incident events start");
            }
        }
    }

    /// Incidents with an event some notifier has not been through yet.
    pub(in crate::runtime) async fn pending_incidents(&self) -> Vec<IncidentId> {
        let mut ids = std::collections::BTreeSet::new();
        for notifier in self.event_notifiers() {
            match self.store.pending(notifier.id()).await {
                Ok(found) => ids.extend(found),
                Err(err) => {
                    tracing::warn!(%err, notifier = %notifier.id(), "could not look for unsent incident events");
                }
            }
        }
        ids.into_iter().collect()
    }

    /// Sends `incident`'s unsent events to every notifier that takes them. `planned` is the
    /// notification state the events were planned with, when they are live; `silent` is the
    /// kind of the live event that people were told nothing about.
    pub(in crate::runtime) async fn notifier_events(
        &self,
        incident: &Incident,
        planned: Option<&NotifyState>,
        silent: Option<MessageKind>,
    ) {
        if !self.takes_incident_events() {
            return;
        }
        let state = match planned {
            Some(state) => state.clone(),
            None => match NotifyStateRepo::get(&*self.store, incident.id()).await {
                Ok(state) => state.unwrap_or_default(),
                Err(err) => {
                    tracing::warn!(%err, incident = %incident.id(), "could not read notification state; incident events wait");
                    return;
                }
            },
        };
        let jobs = self
            .event_notifiers()
            .map(|notifier| self.catch_up(notifier, incident, &state, silent));
        futures::future::join_all(jobs).await;
    }

    /// [`notifier_events`](Self::notifier_events) for an incident known only by id.
    pub(in crate::runtime) async fn notifier_events_for(&self, id: IncidentId) {
        match IncidentRepo::get(&*self.store, id).await {
            Ok(Some(incident)) => self.notifier_events(&incident, None, None).await,
            Ok(None) => {}
            Err(err) => {
                tracing::warn!(%err, incident = %id, "could not load an incident for its events")
            }
        }
    }

    async fn catch_up(
        &self,
        notifier: &Arc<dyn Notifier>,
        incident: &Incident,
        state: &NotifyState,
        silent: Option<MessageKind>,
    ) {
        let name = notifier.id();
        let id = incident.id();
        let mut marker = match self.store.marker(name, id).await {
            Ok(marker) => marker,
            Err(err) => {
                tracing::warn!(%err, notifier = name, "could not read the incident event marker");
                return;
            }
        };
        let stored = match self.store.events_after(id, marker.last_seq).await {
            Ok(stored) => stored,
            Err(err) => {
                tracing::warn!(%err, notifier = name, "could not read incident events");
                return;
            }
        };
        let events = project(&stored, incident);
        let silent_seq = silent.and_then(|kind| {
            events
                .iter()
                .rev()
                .find(|event| event.kind == kind)
                .map(|event| event.seq)
        });
        let cx = Context {
            state,
            silent: silent_seq,
            min: notifier.min_severity(),
        };
        // An event of an incident whose alert waits for quiet hours is not sent now. One
        // that resolved while held is gone with it: the quiet summary covers it.
        let held = state.held.as_ref().map(|held| {
            held.resolved
                .then(|| {
                    events
                        .iter()
                        .rposition(|e| e.kind == MessageKind::IncidentResolved)
                })
                .flatten()
        });
        let mut completed = true;
        for (index, event) in events.iter().enumerate() {
            let now = self.clock.now();
            let verdict = if let Some(through) = held {
                if through.is_none_or(|last| index > last) {
                    completed = false;
                    break;
                }
                Verdict::Move(DROPPED)
            } else if now.duration_since(event.at) > GIVE_UP_AFTER {
                self.dropped_event(name, event).await;
                Verdict::Move(DROPPED)
            } else {
                decide(event, &marker, &cx)
            };
            let kind = match verdict {
                Verdict::Move(kind) => kind,
                Verdict::Send => {
                    if self.over_limit(name, now) {
                        let superseded = event.kind == MessageKind::IncidentEscalated
                            && events[index + 1..]
                                .iter()
                                .any(|later| later.kind == MessageKind::IncidentEscalated);
                        if !superseded {
                            completed = false;
                            break;
                        }
                        DROPPED
                    } else {
                        match self.send_event(notifier, incident, event).await {
                            Sent::Yes => kind_label(event.kind),
                            Sent::Refused => "rejected",
                            Sent::No => {
                                completed = false;
                                break;
                            }
                        }
                    }
                }
            };
            let really = kind == kind_label(event.kind);
            marker = NotifierMarker {
                last_seq: event.seq,
                last_kind: kind.to_owned(),
                announced: marker.announced || really,
                sent_at: self.clock.now(),
            };
            if let Err(err) = self.store.put_marker(name, id, &marker).await {
                tracing::warn!(%err, notifier = name, incident = %id, "could not move the incident event marker");
                completed = false;
                break;
            }
        }
        // Changes that are no event (a pending incident's, an ack) are done with, so the
        // incident is not looked at again until something new is stored.
        if completed
            && held.is_none()
            && let Some(last) = stored.last()
            && last.seq > marker.last_seq
        {
            marker.last_seq = last.seq;
            if let Err(err) = self.store.put_marker(name, id, &marker).await {
                tracing::warn!(%err, notifier = name, incident = %id, "could not move the incident event marker");
            }
        }
    }

    /// Whether `notifier` has used its events for the last minute, and if not, counts one.
    fn over_limit(&self, notifier: &str, now: Timestamp) -> bool {
        let mut log = self
            .sent_events
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let sent = log.entry(notifier.to_owned()).or_default();
        while sent
            .front()
            .is_some_and(|at| now.duration_since(*at) >= SignedDuration::from_mins(1))
        {
            sent.pop_front();
        }
        if sent.len() >= EVENTS_PER_MINUTE {
            return true;
        }
        sent.push_back(now);
        false
    }

    async fn send_event(
        &self,
        notifier: &Arc<dyn Notifier>,
        incident: &Incident,
        event: &Projected,
    ) -> Sent {
        let name = notifier.id();
        let host = match self.store.get_host(incident.host()).await {
            Ok(Some(host)) => host.name.to_string(),
            _ => incident.host().to_string(),
        };
        let status = match event.kind {
            MessageKind::IncidentResolved => "resolved",
            MessageKind::IncidentOpened | MessageKind::IncidentReopened => "open",
            _ => incident.status().name(),
        };
        let notice = IncidentNotice {
            id: incident.id(),
            host: host.clone(),
            severity: event.severity,
            previous_severity: event.previous,
            title: incident.title().to_owned(),
            status,
            sequence: event.seq,
            occurred_at: event.at,
        };
        let message = OutboundMessage::new(
            event.kind,
            OutboundMessageId::for_incident_event(name, event.seq),
            incident.title(),
            format!("[{}] {} on {host}", event.severity, incident.title()),
            Some(event.severity),
        )
        .with_incident(notice);
        match self.retry(|| notifier.send(&message)).await {
            Ok(()) => {
                self.succeeded(name).await;
                Sent::Yes
            }
            Err(err @ ChatError::Rejected(_)) => {
                tracing::warn!(%err, notifier = name, "an incident event was refused; it is not sent again");
                self.failed(name).await;
                Sent::Refused
            }
            Err(err) => {
                tracing::warn!(%err, notifier = name, "incident event failed after retries; it is tried again at the next tick");
                self.failed(name).await;
                Sent::No
            }
        }
    }

    /// Raises the advisory for an event given up after a day.
    async fn dropped_event(&self, notifier: &str, event: &Projected) {
        let advisory = Advisory {
            id: advisory_id(
                AdvisoryKind::DeliveryFailed,
                None,
                &format!("{notifier}/events"),
            ),
            kind: AdvisoryKind::DeliveryFailed,
            host: None,
            title: format!("Dropped an incident event for {notifier}"),
            detail: format!(
                "{} could not be delivered within a day and was dropped.",
                kind_label(event.kind)
            ),
            created_at: self.clock.now(),
            resolved_at: None,
        };
        if let Err(err) = domovoi_core::ports::AdvisoryRepo::upsert(&*self.store, &advisory).await {
            tracing::warn!(%err, %notifier, "could not record a dropped event advisory");
        }
    }
}

/// How one send ended.
enum Sent {
    /// The notifier accepted it.
    Yes,
    /// The notifier refused it for good.
    Refused,
    /// It failed and is tried again later.
    No,
}
