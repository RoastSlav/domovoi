//! The Bot API client. The token is part of every request URL, so this is the only place a
//! URL is built, and every error text is scrubbed of the token before it leaves.

use std::time::Duration;

use domovoi_core::ports::ChatError;
use jiff::SignedDuration;
use secrecy::{ExposeSecret, SecretString};
use serde_json::Value;
use url::Url;

use super::settings::DEFAULT_API_BASE;

/// How long an ordinary call may take.
pub const TIMEOUT: Duration = Duration::from_secs(30);

/// What replaces the token in any text.
pub const REDACTED: &str = "[REDACTED]";

/// A Bot API client for one bot.
pub struct BotApi {
    token: SecretString,
    base: Url,
    client: reqwest::Client,
}

impl std::fmt::Debug for BotApi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BotApi")
            .field("host", &self.base.host_str())
            .finish_non_exhaustive()
    }
}

impl BotApi {
    /// A client for the bot with `token`, talking to `base` (the real API when `None`).
    /// Redirects are never followed, so the token cannot travel to another address. TLS uses
    /// the process-wide rustls provider.
    pub fn new(token: SecretString, base: Option<Url>) -> Result<Self, ChatError> {
        let base = match base {
            Some(base) => base,
            None => Url::parse(DEFAULT_API_BASE)
                .map_err(|e| ChatError::Rejected(format!("the Telegram API address: {e}")))?,
        };
        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("domovoi/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| ChatError::Transport(format!("http client: {}", e.without_url())))?;
        Ok(Self {
            token,
            base,
            client,
        })
    }

    /// `text` with the token, and the `bot<token>` path piece, replaced by [`REDACTED`].
    #[must_use]
    pub fn scrub(&self, text: &str) -> String {
        let token = self.token.expose_secret();
        if token.is_empty() {
            return text.to_owned();
        }
        text.replace(token, REDACTED)
    }

    fn url(&self, method: &str) -> Result<Url, ChatError> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|()| {
                ChatError::Rejected("the Telegram API address cannot be a base".to_owned())
            })?
            .pop_if_empty()
            .push(&format!("bot{}", self.token.expose_secret()))
            .push(method);
        Ok(url)
    }

    /// Calls `method` with the JSON `body` and returns its `result`. `timeout` replaces the
    /// default for long polls.
    pub async fn call(
        &self,
        method: &str,
        body: &Value,
        timeout: Option<Duration>,
    ) -> Result<Value, ChatError> {
        let mut request = self.client.post(self.url(method)?).json(body);
        if let Some(timeout) = timeout {
            request = request.timeout(timeout);
        }
        let response = request.send().await.map_err(|e| {
            ChatError::Transport(
                self.scrub(&format!("telegram request failed: {}", e.without_url())),
            )
        })?;
        let status = response.status().as_u16();
        let bytes = response.bytes().await.map_err(|e| {
            ChatError::Transport(self.scrub(&format!("telegram response: {}", e.without_url())))
        })?;
        let parsed: Option<Value> = serde_json::from_slice(&bytes).ok();
        let ok = parsed
            .as_ref()
            .and_then(|v| v.get("ok"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if ok {
            return Ok(parsed
                .and_then(|mut v| v.get_mut("result").map(Value::take))
                .unwrap_or(Value::Null));
        }
        let description = parsed
            .as_ref()
            .and_then(|v| v.get("description"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let retry_after = parsed
            .as_ref()
            .and_then(|v| v.get("parameters"))
            .and_then(|p| p.get("retry_after"))
            .and_then(Value::as_i64);
        Err(classify(status, &self.scrub(description), retry_after))
    }
}

/// The [`ChatError`] for a failed call. Telegram's own descriptions never carry the token,
/// and the caller scrubs them anyway.
#[must_use]
pub fn classify(status: u16, description: &str, retry_after: Option<i64>) -> ChatError {
    let lower = description.to_lowercase();
    match status {
        429 => ChatError::RateLimited {
            retry_after: retry_after
                .filter(|s| *s >= 0)
                .map(SignedDuration::from_secs),
        },
        401 | 404 => ChatError::Rejected("telegram does not accept the bot token".to_owned()),
        409 => ChatError::Transport(
            "telegram says another process polls this bot or a webhook is set for it".to_owned(),
        ),
        400 if lower.contains("message to edit not found")
            || lower.contains("message to be replied not found")
            || lower.contains("message thread not found")
            || lower.contains("message to delete not found") =>
        {
            ChatError::NotFound
        }
        400..=499 => ChatError::Rejected(format!("telegram {status}: {description}")),
        _ => ChatError::Transport(format!("telegram {status}: {description}")),
    }
}

/// Whether `err` is Telegram saying an edit changed nothing, which is success for a card.
#[must_use]
pub fn is_not_modified(err: &ChatError) -> bool {
    matches!(err, ChatError::Rejected(text) if text.contains("message is not modified"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api() -> BotApi {
        let _ = rustls::crypto::ring::default_provider().install_default();
        BotApi::new(SecretString::from("123456:SECRET-token_x".to_owned()), None).unwrap()
    }

    #[test]
    fn the_url_carries_the_token_in_the_path_and_debug_never_shows_it() {
        let api = api();
        let url = api.url("getMe").unwrap();
        assert_eq!(url.path(), "/bot123456:SECRET-token_x/getMe");
        let shown = format!("{api:?}");
        assert!(!shown.contains("SECRET"), "{shown}");
    }

    #[test]
    fn scrub_replaces_every_copy_of_the_token() {
        let api = api();
        let text = api.scrub("GET /bot123456:SECRET-token_x/getMe failed: 123456:SECRET-token_x");
        assert!(!text.contains("SECRET"), "{text}");
        assert_eq!(text.matches(REDACTED).count(), 2);
    }

    #[test]
    fn statuses_map_to_chat_errors() {
        assert_eq!(
            classify(429, "Too Many Requests", Some(7)),
            ChatError::RateLimited {
                retry_after: Some(SignedDuration::from_secs(7))
            }
        );
        assert!(matches!(
            classify(401, "Unauthorized", None),
            ChatError::Rejected(_)
        ));
        assert!(matches!(
            classify(404, "Not Found", None),
            ChatError::Rejected(_)
        ));
        assert!(matches!(
            classify(409, "Conflict", None),
            ChatError::Transport(_)
        ));
        assert_eq!(
            classify(400, "Bad Request: message to edit not found", None),
            ChatError::NotFound
        );
        assert!(matches!(
            classify(400, "Bad Request: chat not found", None),
            ChatError::Rejected(_)
        ));
        assert!(matches!(
            classify(502, "Bad Gateway", None),
            ChatError::Transport(_)
        ));
        assert!(is_not_modified(&classify(
            400,
            "Bad Request: message is not modified: specified new message content",
            None
        )));
    }
}
