//! [`TelegramGateway`]: posting and updating cards, opening threads and replying through the
//! Bot API; [`ChatGateway::run`] hands updates to [`super::updates`]. It is also a
//! [`Notifier`], so one-way messages such as the digest can go to the chat.

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use domovoi_core::Card;
use domovoi_core::ports::{
    ChatError, ChatGateway, Clock, GatewayStatus, InteractionSink, MessageRef, Notifier,
    OutboundMessage, ThreadRef,
};
use secrecy::SecretString;
use serde_json::{Value, json};

use super::api::BotApi;
use super::callbacks::Callbacks;
use super::render;
use super::settings::TelegramSettings;
use super::shared::{Dest, Shared};
use super::threads::{Target, Threads};
use super::updates;

/// The platform name in refs and interactions.
pub const PLATFORM: &str = "telegram";

/// The longest forum topic name Telegram accepts, in characters.
pub const MAX_TOPIC_NAME: usize = 128;

/// The Telegram bot: cards in one chat, a topic or reply thread per incident, and updates
/// handed to the hub's sink.
pub struct TelegramGateway {
    id: String,
    shared: Arc<Shared>,
    /// Told when the gateway connects or has trouble; set by the hub before `run`.
    status: OnceLock<Arc<dyn GatewayStatus>>,
}

impl std::fmt::Debug for TelegramGateway {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelegramGateway")
            .field("id", &self.id)
            .field("chat_id", &self.shared.settings.chat_id)
            .finish_non_exhaustive()
    }
}

fn topic_name(title: &str) -> String {
    let title = title.trim();
    let name = if title.is_empty() { "incident" } else { title };
    name.chars().take(MAX_TOPIC_NAME).collect()
}

fn parse_id(text: &str) -> Result<i64, ChatError> {
    text.parse::<i64>()
        .map_err(|_| ChatError::Rejected(format!("{text:?} is not a Telegram message id")))
}

impl TelegramGateway {
    /// A gateway called `id` posting to `settings.chat_id` as the bot with `token`. Nothing
    /// connects until a call or [`ChatGateway::run`]. TLS uses the process-wide rustls
    /// provider.
    pub fn new(
        id: impl Into<String>,
        token: SecretString,
        settings: TelegramSettings,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, ChatError> {
        let api = BotApi::new(token, settings.api_base.clone())?;
        Ok(Self {
            id: id.into(),
            shared: Arc::new(Shared {
                api,
                settings,
                clock,
                callbacks: Callbacks::default(),
                threads: Threads::default(),
            }),
            status: OnceLock::new(),
        })
    }

    /// Whether the chat is a forum supergroup, asked once and remembered.
    async fn is_forum(&self) -> Result<bool, ChatError> {
        if let Some(known) = self.shared.threads.forum() {
            return Ok(known);
        }
        let chat = self
            .shared
            .api
            .call(
                "getChat",
                &json!({ "chat_id": self.shared.settings.chat_id }),
                None,
            )
            .await?;
        let forum = chat
            .get("is_forum")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.shared.threads.set_forum(forum);
        Ok(forum)
    }

    async fn create_topic(&self, title: &str) -> Result<Target, ChatError> {
        let topic = self
            .shared
            .api
            .call(
                "createForumTopic",
                &json!({
                    "chat_id": self.shared.settings.chat_id,
                    "name": topic_name(title),
                }),
                None,
            )
            .await?;
        topic
            .get("message_thread_id")
            .and_then(Value::as_i64)
            .map(Target::Topic)
            .ok_or_else(|| ChatError::Transport("telegram sent no topic id".to_owned()))
    }
}

#[async_trait]
impl ChatGateway for TelegramGateway {
    fn platform(&self) -> &str {
        PLATFORM
    }

    async fn post_card(&self, card: &Card) -> Result<MessageRef, ChatError> {
        let shared = &self.shared;
        let text = render::text(card, &shared.settings);
        let id = shared
            .send_card(&text, |links| {
                render::keyboard(card, &shared.settings, &shared.callbacks, links)
            })
            .await?;
        shared.threads.message(id, card.incident);
        Ok(MessageRef {
            platform: PLATFORM.to_owned(),
            id: id.to_string(),
        })
    }

    async fn update_card(&self, msg: &MessageRef, card: &Card) -> Result<(), ChatError> {
        let shared = &self.shared;
        let text = render::text(card, &shared.settings);
        shared
            .edit_card(parse_id(&msg.id)?, &text, |links| {
                render::keyboard(card, &shared.settings, &shared.callbacks, links)
            })
            .await
    }

    async fn open_thread(&self, msg: &MessageRef, title: &str) -> Result<ThreadRef, ChatError> {
        let card = parse_id(&msg.id)?;
        let threads = &self.shared.threads;
        if let Some(existing) = threads.thread_of(card) {
            return Ok(existing.thread_ref());
        }
        let incident = threads.incident_of_message(card);
        let target = if self.is_forum().await? {
            match self.create_topic(title).await {
                Ok(topic) => topic,
                // Without the right to manage topics, the card's replies are the thread.
                Err(ChatError::Rejected(reason)) => {
                    tracing::warn!(%reason, "could not open a forum topic; replying to the card instead");
                    Target::Reply(card)
                }
                Err(err) => return Err(err),
            }
        } else {
            Target::Reply(card)
        };
        threads.opened(card, target, incident);
        Ok(target.thread_ref())
    }

    async fn reply(&self, thread: &ThreadRef, text: &str) -> Result<(), ChatError> {
        let target = Target::of(thread)
            .ok_or_else(|| ChatError::Rejected("not a Telegram thread".to_owned()))?;
        let incident = self.shared.threads.incident_of(target);
        self.shared
            .send_markdown(None, text, Dest::from(target), incident)
            .await
    }

    async fn run(&self, sink: Arc<dyn InteractionSink>) -> Result<(), ChatError> {
        updates::run(self.shared.clone(), sink, self.status.get().cloned()).await
    }

    fn set_status(&self, status: Arc<dyn GatewayStatus>) {
        // Set once, before `run`; a second call keeps the first.
        let _ = self.status.set(status);
    }

    async fn verify_login(&self) -> Result<(), ChatError> {
        self.shared
            .api
            .call("getMe", &json!({}), None)
            .await
            .map(|_| ())
    }
}

#[async_trait]
impl Notifier for TelegramGateway {
    fn id(&self) -> &str {
        &self.id
    }

    fn replaces_held_cards(&self) -> bool {
        false
    }

    /// Posts the title in bold and the Markdown below it, split to fit. Link previews are
    /// off and nothing in the text can add a link or a mention.
    async fn send(&self, msg: &OutboundMessage) -> Result<(), ChatError> {
        self.shared
            .send_markdown(Some(&msg.title), &msg.markdown, Dest::default(), None)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topic_names_are_trimmed_and_capped() {
        assert_eq!(topic_name("  Disk full "), "Disk full");
        assert_eq!(topic_name(""), "incident");
        assert_eq!(topic_name(&"é".repeat(200)).chars().count(), MAX_TOPIC_NAME);
    }

    #[test]
    fn message_ids_must_be_numbers() {
        assert_eq!(parse_id("42").unwrap(), 42);
        assert!(parse_id("abc").is_err());
    }
}
