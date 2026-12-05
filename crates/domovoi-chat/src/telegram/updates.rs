//! Telegram updates as [`Interaction`]s: button presses, messages in incident threads and
//! bot commands, each handed to the hub's sink. Nothing here decides who may do what.
//!
//! Updates arrive by long polling `getUpdates`, so no inbound port is needed. The offset is
//! kept in memory. Updates that piled up while the hub was not running are dropped on start,
//! because a button pressed minutes ago, or a command typed before a restart, should not run
//! now.

use std::sync::Arc;
use std::time::Duration;

use domovoi_core::ports::{ChatError, GatewayStatus, InteractionSink};
use domovoi_core::{IncidentId, Interaction, InteractionKind, InteractionReply};
use jiff::SignedDuration;
use serde::Deserialize;
use serde_json::{Value, json};

use super::commands::{command_kind, definitions};
use super::gateway::PLATFORM;
use super::shared::{Dest, Shared};
use crate::discord::embed::clip;
use crate::discord::events::{NOT_ALLOWED, reply_text};

/// How long Telegram holds a `getUpdates` call open waiting for news, in seconds.
pub const LONG_POLL_SECONDS: u64 = 50;

/// How long the request itself may take: the long poll and some slack.
pub const POLL_TIMEOUT: Duration = Duration::from_secs(LONG_POLL_SECONDS + 15);

/// The longest pause between attempts after a failure.
pub const MAX_PAUSE: SignedDuration = SignedDuration::from_secs(60);

/// The longest text `answerCallbackQuery` shows, in characters.
pub const MAX_ANSWER: usize = 200;

/// What a button the gateway no longer knows tells the user.
pub const EXPIRED: &str = "This button has expired; use the latest card or the web UI";

#[derive(Debug, Deserialize)]
struct Update {
    update_id: i64,
    message: Option<Message>,
    callback_query: Option<CallbackQuery>,
}

#[derive(Debug, Deserialize)]
struct User {
    id: i64,
    #[serde(default)]
    is_bot: bool,
}

#[derive(Debug, Deserialize)]
struct Chat {
    id: i64,
}

#[derive(Debug, Deserialize)]
struct Entity {
    #[serde(rename = "type")]
    kind: String,
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Message {
    message_id: i64,
    message_thread_id: Option<i64>,
    #[serde(default)]
    is_topic_message: bool,
    from: Option<User>,
    chat: Chat,
    text: Option<String>,
    reply_to_message: Option<Box<Message>>,
    #[serde(default)]
    entities: Vec<Entity>,
}

#[derive(Debug, Deserialize)]
struct CallbackQuery {
    id: String,
    from: User,
    message: Option<Message>,
    data: Option<String>,
}

/// Handles updates for one connection.
struct Handler {
    shared: Arc<Shared>,
    sink: Arc<dyn InteractionSink>,
    /// The bot's own username, so `/status@other_bot` is left to the other bot.
    bot: Option<String>,
}

impl Handler {
    fn interaction(&self, user: i64, kind: InteractionKind) -> Interaction {
        Interaction {
            platform: PLATFORM.to_owned(),
            platform_user: user.to_string(),
            kind,
            received_at: self.shared.clock.now(),
        }
    }

    async fn answer(&self, query: &str, text: &str) {
        let body = json!({ "callback_query_id": query, "text": clip(text, MAX_ANSWER) });
        if let Err(err) = self
            .shared
            .api
            .call("answerCallbackQuery", &body, None)
            .await
        {
            tracing::warn!(%err, "could not answer a button press");
        }
    }

    async fn on_callback(&self, query: CallbackQuery) {
        let foreign = query
            .message
            .as_ref()
            .is_some_and(|m| m.chat.id != self.shared.settings.chat_id);
        if foreign || query.from.is_bot {
            self.answer(&query.id, NOT_ALLOWED).await;
            return;
        }
        let known = query
            .data
            .as_deref()
            .and_then(|data| self.shared.callbacks.resolve(data));
        let Some((incident, button)) = known else {
            self.answer(&query.id, EXPIRED).await;
            return;
        };
        let kind = InteractionKind::Button { button, incident };
        let reply = self
            .sink
            .deliver(self.interaction(query.from.id, kind))
            .await;
        self.answer(&query.id, &reply_text(&reply)).await;
    }

    /// The incident a free-text message is about: the topic it was written in, or the card
    /// or bot message it replies to. A reply to a card is also found by the card's title
    /// link, which survives a restart.
    fn incident_of(&self, message: &Message) -> Option<IncidentId> {
        let threads = &self.shared.threads;
        if message.is_topic_message
            && let Some(incident) = message
                .message_thread_id
                .and_then(|t| threads.incident_of_topic(t))
        {
            return Some(incident);
        }
        let replied = message.reply_to_message.as_deref()?;
        threads.incident_of_message(replied.message_id).or_else(|| {
            replied
                .entities
                .iter()
                .filter(|e| e.kind == "text_link")
                .find_map(|e| {
                    e.url
                        .as_deref()
                        .and_then(|url| self.shared.settings.incident_of_url(url))
                })
        })
    }

    async fn on_message(&self, message: Message) {
        let Some(from) = message.from.as_ref().filter(|f| !f.is_bot) else {
            return;
        };
        let Some(text) = message.text.as_deref().filter(|t| !t.trim().is_empty()) else {
            return;
        };
        if message.chat.id != self.shared.settings.chat_id {
            return;
        }
        if text.trim_start().starts_with('/') {
            let Some(kind) = command_kind(text.trim_start(), self.bot.as_deref()) else {
                return;
            };
            let reply = self.sink.deliver(self.interaction(from.id, kind)).await;
            let dest = Dest {
                thread: message
                    .message_thread_id
                    .filter(|_| message.is_topic_message),
                reply_to: Some(message.message_id),
            };
            if let Err(err) = self
                .shared
                .send_markdown(None, &reply_text(&reply), dest, None)
                .await
            {
                tracing::warn!(%err, "could not answer a command");
            }
            return;
        }
        let Some(incident) = self.incident_of(&message) else {
            return;
        };
        let kind = InteractionKind::ThreadMessage {
            incident,
            text: text.to_owned(),
        };
        // The hub posts its answer in the thread itself; a rejection stays silent.
        let reply = self.sink.deliver(self.interaction(from.id, kind)).await;
        if let InteractionReply::Rejected { reason } = reply {
            tracing::info!(user = from.id, %reason, "thread message not accepted");
        }
    }

    async fn handle(&self, update: Update) {
        if let Some(query) = update.callback_query {
            self.on_callback(query).await;
        } else if let Some(message) = update.message {
            self.on_message(message).await;
        }
    }
}

/// Logs in, registers the commands and skips what piled up while the hub was down.
/// Returns the handler for the connection and the offset to poll from.
async fn connect(
    shared: &Arc<Shared>,
    sink: &Arc<dyn InteractionSink>,
) -> Result<(Arc<Handler>, Option<i64>), ChatError> {
    let me = shared.api.call("getMe", &json!({}), None).await?;
    let bot = me
        .get("username")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let commands = definitions(shared.settings.chat_id);
    if let Err(err) = shared.api.call("setMyCommands", &commands, None).await {
        tracing::warn!(%err, "could not register the bot commands");
    }
    let newest = shared
        .api
        .call("getUpdates", &json!({ "offset": -1, "timeout": 0 }), None)
        .await?;
    let offset = newest
        .as_array()
        .and_then(|updates| updates.last())
        .and_then(|u| u.get("update_id"))
        .and_then(Value::as_i64)
        .map(|id| id + 1);
    let handler = Arc::new(Handler {
        shared: shared.clone(),
        sink: sink.clone(),
        bot,
    });
    Ok((handler, offset))
}

/// One long poll: hands each update to the handler on its own task and returns the offset
/// to ask from next.
async fn poll(
    shared: &Shared,
    handler: &Arc<Handler>,
    offset: Option<i64>,
) -> Result<Option<i64>, ChatError> {
    let mut body = json!({
        "timeout": LONG_POLL_SECONDS,
        "allowed_updates": ["message", "callback_query"],
    });
    if let Some(offset) = offset {
        body["offset"] = json!(offset);
    }
    let result = shared
        .api
        .call("getUpdates", &body, Some(POLL_TIMEOUT))
        .await?;
    let mut next = offset;
    for raw in result.as_array().map(Vec::as_slice).unwrap_or_default() {
        let Some(id) = raw.get("update_id").and_then(Value::as_i64) else {
            continue;
        };
        next = Some(id + 1);
        match serde_json::from_value::<Update>(raw.clone()) {
            Ok(update) => {
                debug_assert_eq!(update.update_id, id);
                let handler = handler.clone();
                tokio::spawn(async move { handler.handle(update).await });
            }
            Err(err) => tracing::debug!(%err, "ignored an update that is not one we read"),
        }
    }
    Ok(next)
}

/// Polls until Telegram refuses the bot token, which ends the gateway for good. Other
/// failures are reported and retried with a growing pause.
pub async fn run(
    shared: Arc<Shared>,
    sink: Arc<dyn InteractionSink>,
    status: Option<Arc<dyn GatewayStatus>>,
) -> Result<(), ChatError> {
    let mut handler: Option<Arc<Handler>> = None;
    let mut offset: Option<i64> = None;
    let mut pause = SignedDuration::from_secs(1);
    let mut troubled = false;
    loop {
        let step = match handler.clone() {
            None => connect(&shared, &sink).await.map(|(made, from)| {
                tracing::info!("connected to telegram");
                handler = Some(made);
                offset = from;
                true
            }),
            Some(current) => poll(&shared, &current, offset).await.map(|next| {
                offset = next;
                false
            }),
        };
        let wait = match step {
            Ok(fresh) => {
                if (fresh || troubled)
                    && let Some(status) = &status
                {
                    status.connected(PLATFORM).await;
                }
                troubled = false;
                pause = SignedDuration::from_secs(1);
                continue;
            }
            Err(ChatError::RateLimited { retry_after }) => retry_after
                .unwrap_or(SignedDuration::from_secs(1))
                .min(MAX_PAUSE),
            Err(err @ ChatError::Rejected(_)) => {
                tracing::error!(%err, "telegram refused the bot; the gateway stops");
                if let Some(status) = &status {
                    status.trouble(PLATFORM, &err.to_string()).await;
                }
                return Err(err);
            }
            Err(err) => {
                tracing::warn!(%err, "telegram connection trouble");
                troubled = true;
                if let Some(status) = &status {
                    status.trouble(PLATFORM, &err.to_string()).await;
                }
                let wait = pause;
                pause = pause.saturating_mul(2).min(MAX_PAUSE);
                wait
            }
        };
        // A failed poll starts over from the same offset; only a failed connect logs in again.
        let now = shared.clock.now();
        if let Ok(until) = now.checked_add(wait) {
            shared.clock.sleep_until(until).await;
        }
    }
}
