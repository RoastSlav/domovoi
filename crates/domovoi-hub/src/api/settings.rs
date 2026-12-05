//! `GET /api/v1/settings`: the effective configuration with every secret shown only as
//! `"[set]"` or `"[unset]"` (INV-5), plus this month's model usage and heartbeat status.

use axum::Json;
use axum::extract::State;
use domovoi_config::hub::{
    LlmKind, LlmProvider, NotifierAuth, NotifierSeverity, WebhookAuth, WebhookKind,
};
use domovoi_config::{HubConfig, Secret};
use domovoi_core::AdvisoryKind;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::error::{ApiError, ErrorBody};
use super::{ApiState, Authed};

/// Shown for a secret that is configured.
pub const SET: &str = "[set]";
/// Shown for a secret that is not configured.
pub const UNSET: &str = "[unset]";

fn secret(value: Option<&Secret>) -> String {
    if value.is_some() { SET } else { UNSET }.to_owned()
}

/// The hub's identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct HubSettings {
    /// The hub's name.
    pub name: String,
    /// The time zone for quiet hours and the digest.
    pub timezone: String,
    /// Where the web UI listens.
    pub bind: String,
    /// The URL people open, if set.
    pub public_url: Option<String>,
    /// Proxies whose forwarded headers are trusted.
    pub trusted_proxies: Vec<String>,
}

/// One language model provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct LlmSettings {
    /// `anthropic`, `openai_compatible` or `cli`.
    pub kind: String,
    /// The model, if set.
    pub model: Option<String>,
    /// The API base URL, if set.
    pub base_url: Option<String>,
    /// `[set]` or `[unset]`.
    pub api_key: String,
}

/// Triage limits.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct TriageSettings {
    /// Whether new incidents are triaged.
    pub enabled: bool,
    /// Runs at the same time.
    pub concurrency: u8,
    /// Runs per hour at most.
    pub per_hour_runs: u32,
    /// Of those runs, how many the hour keeps free for incidents: questions and
    /// chat may not use these last runs of the hour.
    pub reserved_for_incidents: u32,
    /// Monthly spending cap in US dollars, if set.
    pub monthly_budget_usd: Option<f64>,
}

/// Discord.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct DiscordSettings {
    /// Whether the bot runs.
    pub enabled: bool,
    /// The channel cards go to.
    pub channel_id: String,
    /// Discord user ids allowed to press buttons.
    pub allowed_user_ids: Vec<String>,
    /// `[set]` or `[unset]`.
    pub bot_token: String,
    /// `[set]` or `[unset]`.
    pub webhook_url: String,
}

/// Telegram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct TelegramSettings {
    /// Whether the bot runs.
    pub enabled: bool,
    /// The chat cards go to.
    pub chat_id: String,
    /// Telegram user ids allowed to press buttons.
    pub allowed_user_ids: Vec<String>,
    /// `[set]` or `[unset]`.
    pub bot_token: String,
}

/// One inbound webhook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct WebhookSettings {
    /// The name in its URL.
    pub name: String,
    /// `generic`, `alertmanager` or `uptime_kuma`.
    pub kind: String,
    /// `hmac` or `bearer`.
    pub auth: String,
    /// `[set]` or `[unset]`.
    pub secret: String,
    /// The host used when the payload names none.
    pub default_host: Option<String>,
}

/// One outgoing notifier, `[notifiers.<name>]`: a JSON webhook or a Matrix room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct NotifierSettings {
    /// The name in the config; its id is `webhook:<name>` or `matrix:<name>`.
    pub name: String,
    /// `webhook` or `matrix`.
    pub kind: String,
    /// `[set]` or `[unset]`. The address often embeds a token, so it is never shown.
    /// Webhooks only.
    pub url: String,
    /// `none`, `bearer` or `hmac`.
    pub auth: String,
    /// `[set]` or `[unset]`.
    pub secret: String,
    /// Whether messages are sent here.
    pub enabled: bool,
    /// How long one request may take, such as `15s`.
    pub timeout: String,
    /// `info`, `warning` or `critical`; messages below it are skipped. Absent means all.
    pub min_severity: Option<String>,
    /// Whether plain `http` to a public address is allowed.
    pub allow_http: bool,
    /// Matrix only: the homeserver's address.
    pub homeserver: Option<String>,
    /// Matrix only: the room id, such as `!abc:example.org`.
    pub room_id: Option<String>,
    /// Matrix only: `[set]` or `[unset]`. The token is never shown.
    pub access_token: String,
}

/// The dead man's switch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct HeartbeatSettings {
    /// Whether a heartbeat URL is configured.
    pub configured: bool,
    /// `[set]` or `[unset]`.
    pub url: String,
    /// How often it is pinged, if configured.
    pub interval: Option<String>,
    /// Whether the heartbeat-missing advisory is open.
    pub failing: bool,
}

/// Model usage this calendar month (UTC).
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct UsageSettings {
    /// Prompt tokens.
    pub tokens_in: u64,
    /// Generated tokens.
    pub tokens_out: u64,
    /// Cost in US dollars, as far as prices are configured.
    pub cost_usd: f64,
}

/// The retention periods in force and how many backups are kept.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct RetentionSettings {
    /// The nine `[retention]` periods, in registry order.
    pub entries: Vec<RetentionEntry>,
    /// Nightly backups kept.
    pub backups_keep: u32,
    /// Pre-upgrade backups kept.
    pub backups_keep_pre_migrate: u32,
}

/// One `[retention]` period.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct RetentionEntry {
    /// The setting's name, such as `signals_days`.
    pub key: String,
    /// The value in force, in days.
    pub days: u32,
    /// The default, in days.
    pub default_days: u32,
    /// `now` when the period is applied, `later` when it is declared but not applied yet.
    pub applies: String,
    /// What the period waits for, when `applies` is `later`.
    pub applies_once: Option<String>,
}

fn retention(config: &domovoi_config::HubConfig) -> RetentionSettings {
    let days = config.retention.days();
    let entries = domovoi_config::hub::RETENTION_KEYS
        .iter()
        .map(|key| {
            let (applies, applies_once) = match key.applies {
                domovoi_config::hub::Applies::Now => ("now", None),
                domovoi_config::hub::Applies::Once(reason) => ("later", Some(reason.to_owned())),
            };
            RetentionEntry {
                key: key.key.to_owned(),
                days: days
                    .iter()
                    .find(|(name, _)| *name == key.key)
                    .map_or(key.default_days, |(_, value)| *value),
                default_days: key.default_days,
                applies: applies.to_owned(),
                applies_once,
            }
        })
        .collect();
    RetentionSettings {
        entries,
        backups_keep: config.backup.keep,
        backups_keep_pre_migrate: config.backup.keep_pre_migrate,
    }
}

/// The effective settings.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct SettingsDto {
    /// The hub and web listener.
    pub hub: HubSettings,
    /// The primary model provider, if configured.
    pub llm_primary: Option<LlmSettings>,
    /// The fallback model provider, if configured.
    pub llm_secondary: Option<LlmSettings>,
    /// Triage limits.
    pub triage: TriageSettings,
    /// Discord, if configured.
    pub discord: Option<DiscordSettings>,
    /// Telegram, if configured.
    pub telegram: Option<TelegramSettings>,
    /// Inbound webhooks.
    pub webhooks: Vec<WebhookSettings>,
    /// Outgoing JSON webhooks.
    pub notifiers: Vec<NotifierSettings>,
    /// The heartbeat.
    pub heartbeat: HeartbeatSettings,
    /// Model usage this month.
    pub usage: UsageSettings,
    /// The retention periods in force and the backup counts.
    pub retention: RetentionSettings,
    /// Everything the settings page edits; `None` when the hub runs from a fixed
    /// configuration and settings are read-only.
    pub editable: Option<EditableSettings>,
}

/// The settings as the UI edits them.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct EditableSettings {
    /// The revision a save must name.
    pub revision: u64,
    /// The merged values, shaped like `hub.toml`; every secret that has a value is
    /// `"[set]"`, and a missing one is absent.
    #[schema(value_type = Object)]
    pub values: serde_json::Value,
    /// Where each field some layer set comes from: `ui`, `file` or `env:<VAR>`. A field
    /// not listed uses its default. An entry for an array or a secret covers everything
    /// under it. Fields from `file` or `env:` are locked in the UI.
    pub fields: std::collections::BTreeMap<String, String>,
    /// Problems with the current settings, each with its path.
    pub issues: Vec<super::error::IssueDto>,
    /// How the last apply went, or that one is still under way.
    pub last_apply: Option<LastApplyDto>,
}

/// The result of the last saved settings change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct LastApplyDto {
    /// `restarting` (passed preflight, the hub is starting again with it), `applied`
    /// (the hub runs it) or `rolled_back` (it could not be used; the previous settings
    /// are back). Absent in records written by older hubs, which only have `ok`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// True once applied, false when rolled back; absent while restarting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    /// When this was recorded (RFC 3339).
    pub at: String,
    /// The revision this record is about: the one restarting or applied, or for a rollback
    /// the revision that restored the previous settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    /// For a rollback: the revision that was undone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undone_revision: Option<u64>,
    /// Why it was rolled back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Applied, but something it configures did not start (a chat gateway).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

fn llm(provider: &LlmProvider) -> LlmSettings {
    LlmSettings {
        kind: match provider.kind {
            LlmKind::Anthropic => "anthropic",
            LlmKind::OpenaiCompatible => "openai_compatible",
            LlmKind::Cli => "cli",
        }
        .to_owned(),
        model: provider.model.clone(),
        base_url: provider.base_url.as_ref().map(ToString::to_string),
        api_key: secret(provider.api_key.as_ref()),
    }
}

/// The settings view of `config`, with secrets hidden.
#[must_use]
pub fn view(config: &HubConfig) -> (HubSettings, Option<DiscordSettings>, Vec<WebhookSettings>) {
    let hub = HubSettings {
        name: config.hub.name.clone(),
        timezone: config.hub.timezone.name().to_owned(),
        bind: config.web.bind.to_string(),
        public_url: config.web.public_url.as_ref().map(ToString::to_string),
        trusted_proxies: config
            .web
            .trusted_proxies
            .iter()
            .map(ToString::to_string)
            .collect(),
    };
    let discord = config.discord.as_ref().map(|d| DiscordSettings {
        enabled: d.enabled,
        channel_id: d.channel_id.to_string(),
        allowed_user_ids: d.allowed_user_ids.iter().map(ToString::to_string).collect(),
        bot_token: secret(Some(&d.bot_token)),
        webhook_url: secret(d.webhook_url.as_ref()),
    });
    let webhooks = config
        .webhooks
        .iter()
        .map(|(name, w)| WebhookSettings {
            name: name.clone(),
            kind: match w.kind {
                WebhookKind::Generic => "generic",
                WebhookKind::Alertmanager => "alertmanager",
                WebhookKind::UptimeKuma => "uptime_kuma",
            }
            .to_owned(),
            auth: match w.auth {
                WebhookAuth::Hmac => "hmac",
                WebhookAuth::Bearer => "bearer",
            }
            .to_owned(),
            secret: secret(Some(&w.secret)),
            default_host: w.default_host.as_ref().map(ToString::to_string),
        })
        .collect();
    (hub, discord, webhooks)
}

/// The Telegram settings of `config`, with the token hidden.
#[must_use]
pub fn telegram(config: &HubConfig) -> Option<TelegramSettings> {
    config.telegram.as_ref().map(|t| TelegramSettings {
        enabled: t.enabled,
        chat_id: t.chat_id.clone(),
        allowed_user_ids: t.allowed_user_ids.iter().map(ToString::to_string).collect(),
        bot_token: secret(Some(&t.bot_token)),
    })
}

/// The outgoing notifiers of `config`, with the address and keys hidden.
#[must_use]
pub fn notifiers(config: &HubConfig) -> Vec<NotifierSettings> {
    config
        .notifiers
        .iter()
        .map(|(name, n)| NotifierSettings {
            name: name.clone(),
            kind: n.kind.as_str().to_owned(),
            url: secret(n.url.as_ref()),
            auth: match n.auth {
                NotifierAuth::None => "none",
                NotifierAuth::Bearer => "bearer",
                NotifierAuth::Hmac => "hmac",
            }
            .to_owned(),
            secret: secret(n.secret.as_ref()),
            enabled: n.enabled,
            timeout: n.timeout.to_string(),
            min_severity: n.min_severity.map(|s| {
                match s {
                    NotifierSeverity::Info => "info",
                    NotifierSeverity::Warning => "warning",
                    NotifierSeverity::Critical => "critical",
                }
                .to_owned()
            }),
            allow_http: n.allow_http,
            homeserver: n.homeserver.clone(),
            room_id: n.room_id.clone(),
            access_token: secret(n.access_token.as_ref()),
        })
        .collect()
}

/// The effective configuration, secrets hidden.
#[utoipa::path(
    get, path = "/api/v1/settings", operation_id = "get_settings", tag = "system",
    responses(
        (status = 200, description = "The settings", body = SettingsDto),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn show(
    State(state): State<ApiState>,
    _auth: Authed,
) -> Result<Json<SettingsDto>, ApiError> {
    let deps = &state.deps;
    let config = &deps.config;
    let (hub, discord, webhooks) = view(config);
    let month = deps
        .clock
        .now()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .date();
    let usage = deps.usage.month_total(month).await?;
    let failing = deps
        .advisories
        .list_open()
        .await?
        .iter()
        .any(|a| a.kind == AdvisoryKind::HeartbeatMissing);
    let editable = match &deps.settings {
        Some(settings) => {
            let view = settings
                .view()
                .await
                .map_err(super::settings_write::api_error)?;
            Some(EditableSettings {
                revision: view.revision,
                values: view.values,
                fields: view.fields,
                issues: view
                    .issues
                    .iter()
                    .map(super::error::IssueDto::from)
                    .collect(),
                last_apply: view.last_apply.and_then(|v| serde_json::from_value(v).ok()),
            })
        }
        None => None,
    };
    let triage = &config.triage;
    let cost_usd = usage.cost_micros as f64 / 1_000_000.0;
    Ok(Json(SettingsDto {
        hub,
        llm_primary: config.llm.primary.as_ref().map(llm),
        llm_secondary: config.llm.secondary.as_ref().map(llm),
        triage: TriageSettings {
            enabled: triage.enabled,
            concurrency: triage.concurrency,
            per_hour_runs: triage.per_hour_runs,
            reserved_for_incidents: triage.runs_reserved_for_incidents(),
            monthly_budget_usd: triage.monthly_budget_usd,
        },
        discord,
        telegram: telegram(config),
        webhooks,
        notifiers: notifiers(config),
        heartbeat: HeartbeatSettings {
            configured: config.heartbeat.is_some(),
            url: secret(config.heartbeat.as_ref().map(|h| &h.url)),
            interval: config.heartbeat.as_ref().map(|h| h.interval.to_string()),
            failing,
        },
        usage: UsageSettings {
            tokens_in: usage.tokens_in,
            tokens_out: usage.tokens_out,
            cost_usd,
        },
        retention: retention(config),
        editable,
    }))
}
