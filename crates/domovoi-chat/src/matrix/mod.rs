//! [`MatrixNotifier`]: posts each one-way message to one Matrix room as an `m.room.message`.
//!
//! One request carries one message. The transaction id is the message id, so a retried
//! delivery is the same event to the homeserver. Only unencrypted rooms work. Redirects
//! are not followed, certificates are always verified, and the access token appears in
//! no error, log line or `Debug` output.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use domovoi_core::Severity;
use domovoi_core::ports::{ChatError, Notifier, OutboundMessage};
use jiff::SignedDuration;
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, HeaderValue, RETRY_AFTER};
use secrecy::{ExposeSecret, SecretString};
use url::{Host, Url};

pub mod message;

use crate::webhook::guard::{GuardedResolver, check_ip};
use crate::webhook::{MAX_RETRY_AFTER, describe};

/// The most of an error answer that is read; the rest is dropped.
const MAX_ERROR_BODY: usize = 4096;

/// What one Matrix notifier needs; the hub fills it from `[notifiers.<name>]`.
pub struct MatrixSettings {
    /// The homeserver's base address, such as `https://matrix.example.org`.
    pub homeserver: String,
    /// The bot account's access token.
    pub access_token: SecretString,
    /// The room, as `!id:server`.
    pub room_id: String,
    /// How long one request may take.
    pub timeout: Duration,
    /// Messages below this severity are skipped; messages with none always go.
    pub min_severity: Option<Severity>,
    /// Allow plain `http` to a public address.
    pub allow_http: bool,
    /// The address people reach the web UI at, linked in messages. Optional.
    pub public_url: Option<Url>,
}

/// A notifier that posts to one Matrix room.
pub struct MatrixNotifier {
    id: String,
    send_base: String,
    access_token: SecretString,
    min_severity: Option<Severity>,
    public_url: Option<String>,
    client: reqwest::Client,
}

impl std::fmt::Debug for MatrixNotifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MatrixNotifier")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Whether `room` looks like a room id (`!opaque:server`) and not an alias (`#name:server`).
#[must_use]
pub fn is_room_id(room: &str) -> bool {
    room.strip_prefix('!')
        .and_then(|rest| rest.split_once(':'))
        .is_some_and(|(id, server)| {
            !id.is_empty()
                && !server.is_empty()
                && !room.chars().any(|c| c.is_whitespace() || c.is_control())
        })
}

impl MatrixNotifier {
    /// A notifier called `id`. Refuses a homeserver that is not an `http` or `https`
    /// address, an address literal that is link-local or a metadata address, plain `http`
    /// to a public address literal unless `allow_http`, a room alias and a token that
    /// cannot go in a header. Names are checked when they resolve. TLS uses the
    /// process-wide rustls provider, which the binary installs.
    pub fn new(id: impl Into<String>, settings: MatrixSettings) -> Result<Self, ChatError> {
        let url = Url::parse(&settings.homeserver)
            .map_err(|_| ChatError::Rejected("the homeserver address is not valid".to_owned()))?;
        let plain_http_needs_private = match url.scheme() {
            "https" => false,
            "http" => !settings.allow_http,
            _ => {
                return Err(ChatError::Rejected(
                    "the homeserver address must be http or https".to_owned(),
                ));
            }
        };
        let literal = match url.host() {
            Some(Host::Ipv4(ip)) => Some(ip.into()),
            Some(Host::Ipv6(ip)) => Some(ip.into()),
            Some(Host::Domain(_)) => None,
            None => {
                return Err(ChatError::Rejected(
                    "the homeserver address has no host".to_owned(),
                ));
            }
        };
        if let Some(ip) = literal {
            check_ip(ip, plain_http_needs_private)
                .map_err(|refusal| ChatError::Rejected(refusal.to_string()))?;
        }
        if !is_room_id(&settings.room_id) {
            return Err(ChatError::Rejected(
                "the room must be a room id such as !abc:example.org; aliases do not work"
                    .to_owned(),
            ));
        }
        if bearer(&settings.access_token).is_none() {
            return Err(ChatError::Rejected(
                "the access token cannot be sent in a header".to_owned(),
            ));
        }
        let client = reqwest::Client::builder()
            .timeout(settings.timeout)
            .redirect(reqwest::redirect::Policy::none())
            // A proxy would connect to the target itself, past the destination guard.
            .no_proxy()
            .dns_resolver(Arc::new(GuardedResolver {
                plain_http_needs_private,
            }))
            .user_agent(concat!("domovoi/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| ChatError::Transport(format!("http client: {}", e.without_url())))?;
        let room: String =
            url::form_urlencoded::byte_serialize(settings.room_id.as_bytes()).collect();
        let send_base = format!(
            "{}/_matrix/client/v3/rooms/{room}/send/m.room.message/",
            settings.homeserver.trim().trim_end_matches('/')
        );
        Ok(Self {
            id: id.into(),
            send_base,
            access_token: settings.access_token,
            min_severity: settings.min_severity,
            public_url: settings.public_url.map(String::from),
            client,
        })
    }
}

/// `Bearer <token>` as a header value that reqwest never prints, or `None` when the token
/// holds characters a header cannot carry.
fn bearer(token: &SecretString) -> Option<HeaderValue> {
    let mut value = HeaderValue::from_str(&format!("Bearer {}", token.expose_secret())).ok()?;
    value.set_sensitive(true);
    Some(value)
}

#[async_trait]
impl Notifier for MatrixNotifier {
    fn id(&self) -> &str {
        &self.id
    }

    fn receives_incident_events(&self) -> bool {
        true
    }

    fn min_severity(&self) -> Option<Severity> {
        self.min_severity
    }

    async fn send(&self, msg: &OutboundMessage) -> Result<(), ChatError> {
        // The hub applies the floor to each incident event, and lets an announced
        // incident's later events through; every other message is filtered here.
        if msg.incident.is_none()
            && let (Some(min), Some(severity)) = (self.min_severity, msg.severity)
            && severity < min
        {
            return Ok(());
        }
        let header = bearer(&self.access_token)
            .ok_or_else(|| ChatError::Rejected("the access token is unusable".to_owned()))?;
        let content = message::content(msg, self.public_url.as_deref());
        let url = format!("{}{}", self.send_base, msg.id.as_uuid());
        let response = self
            .client
            .put(url)
            .header(AUTHORIZATION, header)
            .json(&content)
            .send()
            .await
            .map_err(|e| ChatError::Transport(describe(e)))?;
        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        let headers = response.headers().clone();
        let answer = read_error(response).await;
        // Only the status and a Matrix error code leave this function: the body may echo
        // anything.
        let reason = match &answer.errcode {
            Some(code) => format!("the homeserver answered {} ({code})", status.as_u16()),
            None => format!("the homeserver answered {}", status.as_u16()),
        };
        Err(if status == StatusCode::TOO_MANY_REQUESTS {
            ChatError::RateLimited {
                retry_after: answer
                    .retry_after_ms
                    .map(|ms| SignedDuration::from_millis(ms.min(i64::MAX as u64) as i64))
                    .or_else(|| retry_after_header(&headers))
                    .map(|wait| wait.min(MAX_RETRY_AFTER)),
            }
        } else if status == StatusCode::REQUEST_TIMEOUT || status.is_server_error() {
            ChatError::Transport(reason)
        } else {
            ChatError::Rejected(reason)
        })
    }
}

/// The parts of a Matrix error answer that are safe to keep.
#[derive(Default)]
struct ErrorAnswer {
    errcode: Option<String>,
    retry_after_ms: Option<u64>,
}

/// Reads at most [`MAX_ERROR_BODY`] bytes of an error answer and keeps only an `M_…` code
/// and `retry_after_ms`.
async fn read_error(mut response: reqwest::Response) -> ErrorAnswer {
    let mut bytes = Vec::new();
    while bytes.len() < MAX_ERROR_BODY {
        match response.chunk().await {
            Ok(Some(chunk)) => bytes.extend_from_slice(&chunk),
            _ => break,
        }
    }
    bytes.truncate(MAX_ERROR_BODY);
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return ErrorAnswer::default();
    };
    ErrorAnswer {
        errcode: value
            .get("errcode")
            .and_then(|c| c.as_str())
            .filter(|c| {
                c.len() <= 40
                    && c.starts_with("M_")
                    && c.bytes().all(|b| b.is_ascii_uppercase() || b == b'_')
            })
            .map(str::to_owned),
        retry_after_ms: value.get("retry_after_ms").and_then(|v| v.as_u64()),
    }
}

fn retry_after_header(headers: &reqwest::header::HeaderMap) -> Option<SignedDuration> {
    let seconds = headers
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<f64>()
        .ok()?;
    (seconds.is_finite() && seconds >= 0.0)
        .then(|| SignedDuration::from_secs_f64(seconds.min(60.0)))
}
