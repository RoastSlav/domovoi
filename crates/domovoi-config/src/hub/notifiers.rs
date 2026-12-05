//! `[notifiers.<name>]`: outgoing JSON webhooks and Matrix rooms that receive one-way
//! messages.

use schemars::JsonSchema;
use secrecy::ExposeSecret;
use serde::Deserialize;

use crate::duration::Duration;
use crate::issue::ConfigIssue;
use crate::secret::Secret;

/// The shortest request timeout a notifier accepts, in seconds.
pub const MIN_TIMEOUT_SECS: i64 = 1;

/// The longest request timeout a notifier accepts, in seconds.
pub const MAX_TIMEOUT_SECS: i64 = 60;

/// `[notifiers.<name>]`: one outgoing notifier, a JSON webhook or a Matrix room. It
/// receives the digest, the quiet-hours summary, the first-findings summary and
/// `domovoi notify test`, and it receives incident events (opened, escalated, reopened,
/// resolved).
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NotifierConfig {
    /// What this notifier posts to: `"webhook"` (a JSON webhook, the default) or
    /// `"matrix"` (a Matrix room).
    #[serde(default)]
    pub kind: NotifierKind,
    /// Webhook only. The address requests are posted to. It often embeds a token, so it
    /// is a secret. Required for a webhook.
    #[serde(default)]
    pub url: Option<Secret>,
    /// Webhook only. How the receiver knows a request came from this hub. Default
    /// `"none"`.
    #[serde(default)]
    pub auth: NotifierAuth,
    /// Webhook only. The bearer token or HMAC key. Required unless `auth = "none"`.
    #[serde(default)]
    pub secret: Option<Secret>,
    /// Matrix only. The homeserver's address, such as `"https://matrix.example.org"`.
    /// Required for Matrix.
    #[serde(default)]
    pub homeserver: Option<String>,
    /// Matrix only. The bot account's access token. Required for Matrix.
    #[serde(default)]
    pub access_token: Option<Secret>,
    /// Matrix only. The room's id, such as `"!abc123:matrix.example.org"`; an alias such
    /// as `#room:server` does not work. Required for Matrix. The room must not be
    /// encrypted.
    #[serde(default)]
    pub room_id: Option<String>,
    /// Whether messages are sent here. Default `true`.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// How long one request may take, from `"1s"` to `"60s"`. Default `"15s"`.
    #[serde(default = "default_timeout")]
    pub timeout: Duration,
    /// Messages below this severity are skipped; messages with no severity always go.
    /// Optional.
    #[serde(default)]
    pub min_severity: Option<NotifierSeverity>,
    /// Allow plain `http` to a public address. `http` to loopback and private addresses is
    /// always allowed. Default `false`.
    #[serde(default)]
    pub allow_http: bool,
}

/// What a notifier posts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotifierKind {
    /// A JSON webhook such as ntfy, Home Assistant or n8n.
    #[default]
    Webhook,
    /// A Matrix room.
    Matrix,
}

impl NotifierKind {
    /// The name used in the config and in messages.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Webhook => "webhook",
            Self::Matrix => "matrix",
        }
    }
}

/// How an outgoing webhook proves a request is genuine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotifierAuth {
    /// No credentials.
    #[default]
    None,
    /// `Authorization: Bearer <secret>`.
    Bearer,
    /// An HMAC-SHA256 signature of the timestamp and body, the same scheme inbound webhooks
    /// verify.
    Hmac,
}

/// The lowest severity a notifier receives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum NotifierSeverity {
    /// Everything.
    Info,
    /// Warnings and critical alerts.
    Warning,
    /// Critical alerts only.
    Critical,
}

impl NotifierSeverity {
    /// The severity this setting names.
    #[must_use]
    pub fn severity(self) -> domovoi_core::Severity {
        match self {
            Self::Info => domovoi_core::Severity::Info,
            Self::Warning => domovoi_core::Severity::Warning,
            Self::Critical => domovoi_core::Severity::Critical,
        }
    }
}

/// Checks one `[notifiers.<name>]` and reports problems at their TOML paths.
pub(crate) fn validate(name: &str, notifier: &NotifierConfig, issues: &mut Vec<ConfigIssue>) {
    if !crate::validate::valid_webhook_name(name) {
        issues.push(ConfigIssue::error(
            format!("notifiers.{name}"),
            "notifier names may use only a-z, 0-9, '-' and '_' (at most 64 characters)",
        ));
    }
    match notifier.kind {
        NotifierKind::Webhook => validate_webhook(name, notifier, issues),
        NotifierKind::Matrix => validate_matrix(name, notifier, issues),
    }
    let seconds = notifier.timeout.as_signed().as_secs();
    if !(MIN_TIMEOUT_SECS..=MAX_TIMEOUT_SECS).contains(&seconds) {
        issues.push(ConfigIssue::error(
            format!("notifiers.{name}.timeout"),
            "must be between \"1s\" and \"60s\"",
        ));
    }
}

/// Refuses a key that belongs to the other kind, naming both kinds.
fn wrong_kind(name: &str, key: &str, kind: NotifierKind, issues: &mut Vec<ConfigIssue>) {
    let other = match kind {
        NotifierKind::Webhook => NotifierKind::Matrix,
        NotifierKind::Matrix => NotifierKind::Webhook,
    };
    issues.push(ConfigIssue::error(
        format!("notifiers.{name}.{key}"),
        format!(
            "is only for kind = \"{}\"; this notifier's kind is \"{}\", so remove it",
            other.as_str(),
            kind.as_str()
        ),
    ));
}

fn validate_webhook(name: &str, notifier: &NotifierConfig, issues: &mut Vec<ConfigIssue>) {
    match notifier.url.as_ref() {
        None => issues.push(ConfigIssue::error(
            format!("notifiers.{name}.url"),
            "is required for a webhook, such as \"https://ntfy.example.net/domovoi\"",
        )),
        Some(url) => match url.value().expose_secret().parse::<url::Url>() {
            Ok(url) if matches!(url.scheme(), "http" | "https") && url.host().is_some() => {}
            _ => issues.push(ConfigIssue::error(
                format!("notifiers.{name}.url"),
                "must be an http or https URL such as \"https://ntfy.example.net/domovoi\"",
            )),
        },
    }
    if notifier.auth != NotifierAuth::None && notifier.secret.is_none() {
        issues.push(ConfigIssue::error(
            format!("notifiers.{name}.secret"),
            "is required when auth is \"bearer\" or \"hmac\"; set one or use auth = \"none\"",
        ));
    }
    if notifier.auth == NotifierAuth::None && notifier.secret.is_some() {
        issues.push(ConfigIssue::error(
            format!("notifiers.{name}.secret"),
            "is unused with auth = \"none\"; remove it or set auth to \"bearer\" or \"hmac\"",
        ));
    }
    for (key, present) in [
        ("homeserver", notifier.homeserver.is_some()),
        ("access_token", notifier.access_token.is_some()),
        ("room_id", notifier.room_id.is_some()),
    ] {
        if present {
            wrong_kind(name, key, NotifierKind::Webhook, issues);
        }
    }
}

fn validate_matrix(name: &str, notifier: &NotifierConfig, issues: &mut Vec<ConfigIssue>) {
    for (key, present) in [
        ("url", notifier.url.is_some()),
        ("auth", notifier.auth != NotifierAuth::None),
        ("secret", notifier.secret.is_some()),
    ] {
        if present {
            wrong_kind(name, key, NotifierKind::Matrix, issues);
        }
    }
    match notifier.homeserver.as_deref() {
        None => issues.push(ConfigIssue::error(
            format!("notifiers.{name}.homeserver"),
            "is required for Matrix, such as \"https://matrix.example.org\"",
        )),
        Some(address) => match address.trim().parse::<url::Url>() {
            Ok(url) if matches!(url.scheme(), "http" | "https") && url.host().is_some() => {}
            _ => issues.push(ConfigIssue::error(
                format!("notifiers.{name}.homeserver"),
                "must be an http or https address such as \"https://matrix.example.org\"",
            )),
        },
    }
    if notifier.access_token.is_none() {
        issues.push(ConfigIssue::error(
            format!("notifiers.{name}.access_token"),
            "is required for Matrix: the bot account's access token",
        ));
    }
    match notifier.room_id.as_deref() {
        None => issues.push(ConfigIssue::error(
            format!("notifiers.{name}.room_id"),
            "is required for Matrix, such as \"!abc123:matrix.example.org\"",
        )),
        Some(room) if room.starts_with('#') => issues.push(ConfigIssue::error(
            format!("notifiers.{name}.room_id"),
            "is a room alias; use the room id, which starts with ! (in Element: Room settings, Advanced)",
        )),
        Some(room) if !is_room_id(room) => issues.push(ConfigIssue::error(
            format!("notifiers.{name}.room_id"),
            "must look like \"!abc123:matrix.example.org\"",
        )),
        Some(_) => {}
    }
}

/// Whether `room` is `!opaque:server` without spaces.
fn is_room_id(room: &str) -> bool {
    room.strip_prefix('!')
        .and_then(|rest| rest.split_once(':'))
        .is_some_and(|(id, server)| {
            !id.is_empty()
                && !server.is_empty()
                && !room.chars().any(|c| c.is_whitespace() || c.is_control())
        })
}

fn default_true() -> bool {
    true
}

fn default_timeout() -> Duration {
    Duration::secs(15)
}
