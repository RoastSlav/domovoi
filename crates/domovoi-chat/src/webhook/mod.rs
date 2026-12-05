//! [`JsonWebhookNotifier`]: posts each one-way message (the digest and the summaries) as a
//! JSON body to a URL the owner chose, such as ntfy, Home Assistant or n8n.
//!
//! One request carries one message, so a retry never repeats part of it. Redirects are
//! not followed, certificates are always verified, and the response body is never read.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use domovoi_core::Severity;
use domovoi_core::ports::{ChatError, Clock, Notifier, OutboundMessage};
use jiff::SignedDuration;
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, RETRY_AFTER};
use secrecy::{ExposeSecret, SecretString};
use url::{Host, Url};

pub mod guard;
pub mod payload;

use guard::{GuardedResolver, check_ip};
pub use payload::{IDEMPOTENCY_HEADER, SIGNATURE_HEADER, TIMESTAMP_HEADER};

/// The longest wait a `Retry-After` can ask for; longer asks are cut to this.
pub const MAX_RETRY_AFTER: SignedDuration = SignedDuration::from_secs(60);

/// How a notifier proves a request came from this hub.
#[derive(Clone)]
pub enum WebhookAuth {
    /// No credentials.
    None,
    /// `Authorization: Bearer <token>`.
    Bearer(SecretString),
    /// An HMAC-SHA256 signature of `<timestamp>.<body>` in `X-Domovoi-Signature`, with the
    /// time in `X-Domovoi-Timestamp`.
    Hmac(SecretString),
}

/// What one notifier needs; the hub fills it from `[notifiers.<name>]`.
pub struct WebhookSettings {
    /// Where requests go. It often embeds a token, so it is never logged.
    pub url: SecretString,
    /// How requests authenticate.
    pub auth: WebhookAuth,
    /// How long one request may take.
    pub timeout: Duration,
    /// Messages below this severity are skipped; messages with none always go.
    pub min_severity: Option<Severity>,
    /// Allow plain `http` to a public address.
    pub allow_http: bool,
    /// This hub's name, sent in every body.
    pub hub_name: String,
    /// The address people reach the web UI at, sent in every body. Optional.
    pub public_url: Option<Url>,
}

/// A generic JSON webhook.
pub struct JsonWebhookNotifier {
    id: String,
    url: SecretString,
    auth: WebhookAuth,
    min_severity: Option<Severity>,
    hub_name: String,
    public_url: Option<String>,
    client: reqwest::Client,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for JsonWebhookNotifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JsonWebhookNotifier")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl JsonWebhookNotifier {
    /// A notifier called `id`. Refuses a URL that is not `http` or `https`, an address
    /// literal that is link-local or a metadata address, and plain `http` to a public
    /// address literal unless `allow_http`. Names are checked when they resolve. TLS
    /// uses the process-wide rustls provider, which the binary installs.
    pub fn new(
        id: impl Into<String>,
        settings: WebhookSettings,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, ChatError> {
        let id = id.into();
        let url = Url::parse(settings.url.expose_secret())
            .map_err(|_| ChatError::Rejected("the URL is not valid".to_owned()))?;
        let plain_http_needs_private = match url.scheme() {
            "https" => false,
            "http" => !settings.allow_http,
            _ => {
                return Err(ChatError::Rejected(
                    "the URL must be http or https".to_owned(),
                ));
            }
        };
        let literal = match url.host() {
            Some(Host::Ipv4(ip)) => Some(ip.into()),
            Some(Host::Ipv6(ip)) => Some(ip.into()),
            Some(Host::Domain(_)) => None,
            None => return Err(ChatError::Rejected("the URL has no host".to_owned())),
        };
        if let Some(ip) = literal {
            check_ip(ip, plain_http_needs_private)
                .map_err(|refusal| ChatError::Rejected(refusal.to_string()))?;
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
        Ok(Self {
            id,
            url: settings.url,
            auth: settings.auth,
            min_severity: settings.min_severity,
            hub_name: settings.hub_name,
            public_url: settings.public_url.map(String::from),
            client,
            clock,
        })
    }

    /// The seconds a `Retry-After` header asks for, cut to [`MAX_RETRY_AFTER`].
    fn retry_after(headers: &reqwest::header::HeaderMap) -> Option<SignedDuration> {
        let seconds = headers
            .get(RETRY_AFTER)?
            .to_str()
            .ok()?
            .trim()
            .parse::<f64>()
            .ok()?;
        (seconds.is_finite() && seconds >= 0.0)
            .then(|| SignedDuration::from_secs_f64(seconds.min(60.0)).min(MAX_RETRY_AFTER))
    }
}

#[async_trait]
impl Notifier for JsonWebhookNotifier {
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
        let now = self.clock.now();
        let body = serde_json::to_vec(&payload::body(
            msg,
            &self.hub_name,
            now,
            self.public_url.as_deref(),
        ))
        .map_err(|_| ChatError::Rejected("the message cannot be encoded".to_owned()))?;
        let mut request = self
            .client
            .post(self.url.expose_secret())
            .header(CONTENT_TYPE, "application/json")
            .header(IDEMPOTENCY_HEADER, msg.id.as_uuid().to_string());
        match &self.auth {
            WebhookAuth::None => {}
            WebhookAuth::Bearer(token) => {
                request =
                    request.header(AUTHORIZATION, format!("Bearer {}", token.expose_secret()));
            }
            WebhookAuth::Hmac(key) => {
                let stamp = now.as_second();
                let signature = payload::signature(key.expose_secret().as_bytes(), stamp, &body)
                    .ok_or_else(|| ChatError::Rejected("the HMAC key is unusable".to_owned()))?;
                request = request
                    .header(TIMESTAMP_HEADER, stamp.to_string())
                    .header(SIGNATURE_HEADER, signature);
            }
        }
        let response = request
            .body(body)
            .send()
            .await
            .map_err(|e| ChatError::Transport(describe(e)))?;
        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        // Only the status leaves this function: the response body may echo secrets.
        let reason = format!("the webhook answered {}", status.as_u16());
        Err(if status == StatusCode::TOO_MANY_REQUESTS {
            ChatError::RateLimited {
                retry_after: Self::retry_after(response.headers()),
            }
        } else if status == StatusCode::REQUEST_TIMEOUT || status.is_server_error() {
            ChatError::Transport(reason)
        } else {
            ChatError::Rejected(reason)
        })
    }
}

/// Why a request failed, without the URL and without anything the server sent.
pub(crate) fn describe(error: reqwest::Error) -> String {
    let error = error.without_url();
    if error.is_timeout() {
        "the request timed out".to_owned()
    } else if error.is_connect() {
        "could not connect".to_owned()
    } else if error.is_redirect() {
        "redirects are not followed".to_owned()
    } else {
        "the request failed".to_owned()
    }
}
