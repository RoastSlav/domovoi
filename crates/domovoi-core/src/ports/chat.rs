//! Chat gateways and one-way notifiers.

use std::sync::Arc;

use async_trait::async_trait;
use jiff::{SignedDuration, Timestamp};

use crate::card::Card;
use crate::id::{IncidentId, OutboundMessageId};
use crate::interaction::{Interaction, InteractionReply};
use crate::severity::Severity;

/// A posted chat message, opaque outside its gateway.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct MessageRef {
    /// The platform that issued it.
    pub platform: String,
    /// The platform's message id.
    pub id: String,
}

/// A chat thread, opaque outside its gateway.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct ThreadRef {
    /// The platform that issued it.
    pub platform: String,
    /// The platform's thread id.
    pub id: String,
}

/// Why a chat call failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChatError {
    /// Network or protocol failure; retrying may help.
    #[error("transport error: {0}")]
    Transport(String),
    /// The platform asked to slow down.
    #[error("rate limited")]
    RateLimited {
        /// How long to wait, when the platform said.
        retry_after: Option<SignedDuration>,
    },
    /// The message or thread no longer exists.
    #[error("not found")]
    NotFound,
    /// The platform refused the call (permissions, size limits, bad config).
    #[error("rejected: {0}")]
    Rejected(String),
}

/// Receives interactions from a gateway. Implemented by the hub's interaction authorizer,
/// which alone decides whether the platform user may do anything.
#[async_trait]
pub trait InteractionSink: Send + Sync {
    /// Handles one interaction and says what to tell the user.
    async fn deliver(&self, i: Interaction) -> InteractionReply;
}

/// What a chat gateway tells the hub about its connection, so a gateway that is not
/// connected shows as a finding and a log line instead of being silent.
#[async_trait]
pub trait GatewayStatus: Send + Sync {
    /// The gateway connected (or reconnected) and is receiving events.
    async fn connected(&self, platform: &str);

    /// The connection is failing. The gateway keeps retrying by itself, with a growing
    /// pause; `reason` says what went wrong.
    async fn trouble(&self, platform: &str, reason: &str);
}

/// A two-way chat platform: cards with buttons, threads, and incoming interactions.
///
/// The gateway only translates. It never authorizes; every interaction goes to the sink.
#[async_trait]
pub trait ChatGateway: Send + Sync {
    /// Platform name, for example `discord`.
    fn platform(&self) -> &str;

    /// Posts a new card in the configured channel.
    async fn post_card(&self, card: &Card) -> Result<MessageRef, ChatError>;

    /// Replaces a posted card in place. [`ChatError::NotFound`] if it was deleted.
    async fn update_card(&self, msg: &MessageRef, card: &Card) -> Result<(), ChatError>;

    /// Opens a thread on a posted message. Opening a second thread on the same message
    /// returns the existing one.
    async fn open_thread(&self, msg: &MessageRef, title: &str) -> Result<ThreadRef, ChatError>;

    /// Posts plain text in a thread.
    async fn reply(&self, thread: &ThreadRef, text: &str) -> Result<(), ChatError>;

    /// Receives platform events and delivers each as an [`Interaction`] to `sink`, answering
    /// the user with the reply. Runs until the gateway shuts down or fails for good.
    async fn run(&self, sink: Arc<dyn InteractionSink>) -> Result<(), ChatError>;

    /// Where [`run`](Self::run) reports connects and connection trouble. Set before `run`;
    /// a gateway with nothing to report ignores it.
    fn set_status(&self, _status: Arc<dyn GatewayStatus>) {}

    /// Asks the platform whether the configured credentials log in. Only a
    /// [`ChatError::Rejected`] means they do not; any other error is a network problem the
    /// gateway retries by itself. A gateway with nothing to check accepts.
    async fn verify_login(&self) -> Result<(), ChatError> {
        Ok(())
    }
}

/// What an outbound message is, so a notifier can label or route it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MessageKind {
    /// The daily digest.
    Digest,
    /// The summary of what happened while quiet hours held notifications back.
    QuietSummary,
    /// The summary posted when a host finishes joining.
    JoinSummary,
    /// A test message that checks a channel is reachable.
    Test,
    /// An incident was confirmed.
    IncidentOpened,
    /// An incident's severity rose.
    IncidentEscalated,
    /// A resolved incident fired again.
    IncidentReopened,
    /// An incident resolved.
    IncidentResolved,
}

impl MessageKind {
    /// Whether this kind describes an incident, so the message carries an
    /// [`IncidentNotice`].
    #[must_use]
    pub fn is_incident_event(self) -> bool {
        matches!(
            self,
            Self::IncidentOpened
                | Self::IncidentEscalated
                | Self::IncidentReopened
                | Self::IncidentResolved
        )
    }
}

/// The incident a one-way incident event is about, as the event happened. It carries no
/// triage text, evidence or log lines: a webhook is a lower-trust channel than the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncidentNotice {
    /// The incident.
    pub id: IncidentId,
    /// Name of the host it is on.
    pub host: String,
    /// Severity at the time of the event.
    pub severity: Severity,
    /// The severity before, for an escalation.
    pub previous_severity: Option<Severity>,
    /// The incident's title.
    pub title: String,
    /// Status name after the event: `open` or `resolved`.
    pub status: &'static str,
    /// The `incident_events.seq` the event stands for.
    pub sequence: u64,
    /// When the event happened.
    pub occurred_at: Timestamp,
}

/// A one-way message such as a digest or an alert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundMessage {
    /// What the message is.
    pub kind: MessageKind,
    /// Stable id, created where the message is built and kept across retries.
    pub id: OutboundMessageId,
    /// Short title.
    pub title: String,
    /// Body in Markdown.
    pub markdown: String,
    /// Severity, for notifiers that colour or prioritise; `None` for informational messages.
    pub severity: Option<Severity>,
    /// The incident an incident event is about; `None` for every other kind.
    pub incident: Option<IncidentNotice>,
}

impl OutboundMessage {
    /// Builds a message with the id the caller made for it.
    #[must_use]
    pub fn new(
        kind: MessageKind,
        id: OutboundMessageId,
        title: impl Into<String>,
        markdown: impl Into<String>,
        severity: Option<Severity>,
    ) -> Self {
        Self {
            kind,
            id,
            title: title.into(),
            markdown: markdown.into(),
            severity,
            incident: None,
        }
    }

    /// Attaches the incident this message reports.
    #[must_use]
    pub fn with_incident(mut self, incident: IncidentNotice) -> Self {
        self.incident = Some(incident);
        self
    }
}

/// A one-way notification channel, for example a generic webhook. It receives digests,
/// summaries, test messages and, if it opts in, incident events, and never receives input.
#[async_trait]
pub trait Notifier: Send + Sync {
    /// Stable notifier id from config.
    fn id(&self) -> &str;

    /// Whether the quiet-hours summary goes here, standing in for the cards of incidents
    /// that resolved while held. Incidents still open get cards either way, because buttons
    /// and reminders hang off them, so the chat bot itself answers no and only posts those.
    fn replaces_held_cards(&self) -> bool {
        true
    }

    /// Whether this notifier takes incident events. Only a one-way JSON webhook does: cards
    /// need buttons, edits and threads that it cannot keep.
    fn receives_incident_events(&self) -> bool {
        false
    }

    /// The lowest severity this notifier wants incident events for, if it has a floor. The
    /// hub applies it to each event; `send` does not filter incident events itself.
    fn min_severity(&self) -> Option<Severity> {
        None
    }

    /// Sends one message. Does not retry failures; it may wait out a rate limit the
    /// platform announces before giving up.
    async fn send(&self, msg: &OutboundMessage) -> Result<(), ChatError>;
}
