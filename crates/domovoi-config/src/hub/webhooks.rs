//! `[webhooks.<name>]`: inbound alert webhooks.

use domovoi_core::HostName;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::secret::Secret;

/// `[webhooks.<name>]`.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WebhookConfig {
    /// The payload format.
    pub kind: WebhookKind,
    /// How requests prove they are genuine.
    pub auth: WebhookAuth,
    /// The HMAC key or bearer token.
    pub secret: Secret,
    /// Host used when the payload names none. Optional.
    #[serde(default)]
    #[schemars(schema_with = "crate::schema::host_name")]
    pub default_host: Option<HostName>,
    /// For Alertmanager, the label that names the host. Default: `host`, then `instance`
    /// without its port.
    #[serde(default)]
    pub host_label: Option<String>,
    /// For `auth = "hmac"`, refuse requests without an `X-Domovoi-Timestamp` header, so a
    /// captured request cannot be sent again later. Default `false`, which still accepts
    /// the older body-only signature; turn it on once every sender signs the timestamp.
    #[serde(default)]
    pub require_timestamp: bool,
}

/// An inbound webhook payload format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WebhookKind {
    /// Domovoi's own JSON format.
    Generic,
    /// Prometheus Alertmanager.
    Alertmanager,
    /// Uptime Kuma.
    UptimeKuma,
}

/// How an inbound webhook is authenticated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WebhookAuth {
    /// An HMAC-SHA256 signature of the body.
    Hmac,
    /// An `Authorization: Bearer` token.
    Bearer,
}
