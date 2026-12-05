//! `[notifiers.<name>]`: outgoing JSON webhooks that receive one-way messages.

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

/// `[notifiers.<name>]`: one outgoing JSON webhook. It receives the digest, the
/// quiet-hours summary, the first-findings summary and `domovoi notify test`, and it
/// receives incident events (opened, escalated, reopened, resolved).
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NotifierConfig {
    /// The address requests are posted to. It often embeds a token, so it is a secret.
    pub url: Secret,
    /// How the receiver knows a request came from this hub. Default `"none"`.
    #[serde(default)]
    pub auth: NotifierAuth,
    /// The bearer token or HMAC key. Required unless `auth = "none"`.
    #[serde(default)]
    pub secret: Option<Secret>,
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
    match notifier.url.value().expose_secret().parse::<url::Url>() {
        Ok(url) if matches!(url.scheme(), "http" | "https") && url.host().is_some() => {}
        _ => issues.push(ConfigIssue::error(
            format!("notifiers.{name}.url"),
            "must be an http or https URL such as \"https://ntfy.example.net/domovoi\"",
        )),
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
    let seconds = notifier.timeout.as_signed().as_secs();
    if !(MIN_TIMEOUT_SECS..=MAX_TIMEOUT_SECS).contains(&seconds) {
        issues.push(ConfigIssue::error(
            format!("notifiers.{name}.timeout"),
            "must be between \"1s\" and \"60s\"",
        ));
    }
}

fn default_true() -> bool {
    true
}

fn default_timeout() -> Duration {
    Duration::secs(15)
}
