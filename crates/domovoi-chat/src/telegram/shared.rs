//! What the gateway's calls and its polling loop share: the client, the settings and the
//! memory of cards and threads, plus sending and editing messages.

use std::sync::Arc;

use domovoi_core::IncidentId;
use domovoi_core::ports::{ChatError, Clock};
use serde_json::{Value, json};

use super::api::BotApi;
use super::callbacks::Callbacks;
use super::html::{MAX_MESSAGE, escape, from_markdown};
use super::settings::TelegramSettings;
use super::threads::{Target, Threads};
use crate::discord::split::split_message;

/// How much Markdown goes into one message, in characters. Escaping can make text longer, so
/// this stays well under Telegram's limit.
pub const PART: usize = 2000;

/// Where a message goes within the chat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dest {
    /// The forum topic, if any.
    pub thread: Option<i64>,
    /// The message to reply to, if any.
    pub reply_to: Option<i64>,
}

impl From<Target> for Dest {
    fn from(target: Target) -> Self {
        match target {
            Target::Topic(id) => Self {
                thread: Some(id),
                reply_to: None,
            },
            Target::Reply(id) => Self {
                thread: None,
                reply_to: Some(id),
            },
        }
    }
}

/// How a message's text is to be read.
#[derive(Debug, Clone, Copy)]
enum Text<'a> {
    Html(&'a str),
    Plain(&'a str),
}

/// The state behind [`super::TelegramGateway`] and its polling loop.
pub struct Shared {
    /// The Bot API.
    pub api: BotApi,
    /// The chat and links.
    pub settings: TelegramSettings,
    /// Time.
    pub clock: Arc<dyn Clock>,
    /// Button callback data.
    pub callbacks: Callbacks,
    /// Cards, threads and forum state.
    pub threads: Threads,
}

fn is_parse_error(err: &ChatError) -> bool {
    matches!(err, ChatError::Rejected(text) if text.contains("parse entities"))
}

fn is_link_error(err: &ChatError) -> bool {
    matches!(err, ChatError::Rejected(text) if text.to_lowercase().contains("url"))
}

fn message_id(result: &Value) -> Result<i64, ChatError> {
    result
        .get("message_id")
        .and_then(Value::as_i64)
        .ok_or_else(|| ChatError::Transport("telegram sent no message id".to_owned()))
}

impl Shared {
    fn body(&self, text: Text<'_>, dest: Dest, markup: Option<&Value>) -> Value {
        let mut body = json!({
            "chat_id": self.settings.chat_id,
            "link_preview_options": { "is_disabled": true },
        });
        match text {
            Text::Html(html) => {
                body["text"] = json!(html);
                body["parse_mode"] = json!("HTML");
            }
            Text::Plain(plain) => body["text"] = json!(plain),
        }
        if let Some(thread) = dest.thread {
            body["message_thread_id"] = json!(thread);
        }
        if let Some(reply_to) = dest.reply_to {
            body["reply_parameters"] =
                json!({ "message_id": reply_to, "allow_sending_without_reply": true });
        }
        if let Some(markup) = markup {
            body["reply_markup"] = markup.clone();
        }
        body
    }

    async fn send_one(
        &self,
        text: Text<'_>,
        dest: Dest,
        markup: Option<&Value>,
    ) -> Result<i64, ChatError> {
        let result = self
            .api
            .call("sendMessage", &self.body(text, dest, markup), None)
            .await?;
        message_id(&result)
    }

    /// Sends a card's HTML with its keyboard to the chat. `keyboard` is asked for again
    /// without link buttons when Telegram refuses a link (a hub address it cannot open).
    pub async fn send_card(
        &self,
        html: &str,
        keyboard: impl Fn(bool) -> Value,
    ) -> Result<i64, ChatError> {
        let with_links = keyboard(true);
        match self
            .send_one(Text::Html(html), Dest::default(), Some(&with_links))
            .await
        {
            Err(err) if is_link_error(&err) => {
                let without = keyboard(false);
                self.send_one(Text::Html(html), Dest::default(), Some(&without))
                    .await
            }
            other => other,
        }
    }

    /// Replaces the text and keyboard of message `id`, asking again without link buttons
    /// when Telegram refuses a link. An edit that changes nothing succeeds.
    pub async fn edit_card(
        &self,
        id: i64,
        html: &str,
        keyboard: impl Fn(bool) -> Value,
    ) -> Result<(), ChatError> {
        let edit = |markup: Value| {
            json!({
                "chat_id": self.settings.chat_id,
                "message_id": id,
                "text": html,
                "parse_mode": "HTML",
                "link_preview_options": { "is_disabled": true },
                "reply_markup": markup,
            })
        };
        let mut result = self
            .api
            .call("editMessageText", &edit(keyboard(true)), None)
            .await;
        if result.as_ref().is_err_and(is_link_error) {
            result = self
                .api
                .call("editMessageText", &edit(keyboard(false)), None)
                .await;
        }
        match result {
            Ok(_) => Ok(()),
            Err(err) if super::api::is_not_modified(&err) => Ok(()),
            Err(err) => Err(err),
        }
    }

    /// Sends `markdown` (Discord-style: bold, code and fences) as messages, split to fit,
    /// with `title` in bold on the first. Text Telegram will not parse goes out as plain
    /// text instead. Each message sent is remembered as belonging to `incident`.
    pub async fn send_markdown(
        &self,
        title: Option<&str>,
        markdown: &str,
        dest: Dest,
        incident: Option<IncidentId>,
    ) -> Result<(), ChatError> {
        let mut parts = split_message(markdown, PART);
        if parts.is_empty() {
            parts.push(String::new());
        }
        for (i, part) in parts.iter().enumerate() {
            let title = if i == 0 { title } else { None };
            let (html, plain) = match title {
                Some(title) if part.is_empty() => {
                    (format!("<b>{}</b>", escape(title)), title.to_owned())
                }
                Some(title) => (
                    format!("<b>{}</b>\n\n{}", escape(title), from_markdown(part)),
                    format!("{title}\n\n{part}"),
                ),
                None => (from_markdown(part), part.clone()),
            };
            let sent = if html.chars().count() > MAX_MESSAGE {
                self.send_one(Text::Plain(&plain), dest, None).await
            } else {
                match self.send_one(Text::Html(&html), dest, None).await {
                    Err(err) if is_parse_error(&err) => {
                        self.send_one(Text::Plain(&plain), dest, None).await
                    }
                    other => other,
                }
            }?;
            if let Some(incident) = incident {
                self.threads.message(sent, incident);
            }
        }
        Ok(())
    }
}
