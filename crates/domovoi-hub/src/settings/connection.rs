//! Connection tests: one test message, one minimal model call or one ping with candidate
//! values, before they are saved. Nothing is stored. Results are short and never carry
//! a secret.

use std::time::{Duration, Instant};

use domovoi_config::hub::HubConfig;
use domovoi_config::load_hub_layered;
use domovoi_core::ports::{
    AdvisoryRepo, ChatGateway, LlmMessage, LlmRequest, MessageKind, Notifier, OutboundMessage,
    Part, Role,
};
use domovoi_core::{HostName, OutboundMessageId};
use secrecy::ExposeSecret;
use serde_json::{Map, Value};

use super::patch::{self, SecretOp};
use super::service::{SettingsError, SettingsService};
use super::stored::StoredState;

/// How long one test may take.
pub const TEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Which connection to test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Post a test card with the Discord bot.
    Discord,
    /// One minimal call to a model provider; `secondary` picks the fallback slot.
    Llm {
        /// Whether the fallback provider is tested instead of the primary one.
        secondary: bool,
    },
    /// One GET of the heartbeat URL.
    Heartbeat,
    /// Post a test message to the Discord webhook, not through the bot.
    DiscordWebhook,
    /// Post a test card with the Telegram bot.
    Telegram,
    /// Send a test message to `[notifiers.<name>]`, enabled or not.
    Notifier(String),
}

/// The result of a test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestResult {
    /// Whether it worked.
    pub ok: bool,
    /// One line: what happened.
    pub message: String,
    /// How long it took.
    pub latency_ms: u64,
}

impl SettingsService {
    /// Tests `target` with the current settings changed by `patch`, which has the same
    /// shape as a save; a secret left as `{ keep: true }` uses the stored value. A
    /// Discord test whose patch lists no approvers is tried with a placeholder approver,
    /// so pressing Test works before "Users who may approve" is filled.
    pub async fn test(
        &self,
        target: Target,
        patch: &Map<String, Value>,
    ) -> Result<TestResult, SettingsError> {
        let test_patch = match target {
            Target::Discord | Target::DiscordWebhook => with_test_approver(patch, "discord"),
            Target::Telegram => with_test_approver(patch, "telegram"),
            _ => patch.clone(),
        };
        let (config, secrets) = self.candidate(&test_patch).await?;
        let started = Instant::now();
        let outcome = tokio::time::timeout(TEST_TIMEOUT, self.run_test(&target, &config)).await;
        let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let (ok, message) = match outcome {
            Ok(Ok(message)) => (true, message),
            Ok(Err(message)) => (false, message),
            Err(_) => (
                false,
                format!("no answer within {} s", TEST_TIMEOUT.as_secs()),
            ),
        };
        // A model that answers a test is no longer unreachable: the notice goes now, and a
        // model that is still down brings it back with the next failed run.
        if ok && target == (Target::Llm { secondary: false }) {
            self.resolve_model_notice().await;
        }
        Ok(TestResult {
            ok,
            message: scrub(&message, &config, &secrets),
            latency_ms,
        })
    }

    /// Resolves the stored "triage is degraded" notice, if one is open.
    async fn resolve_model_notice(&self) {
        let deps = self.deps();
        let id = domovoi_engine::advisories::triage_degraded("", deps.clock.now()).id;
        if let Err(err) = AdvisoryRepo::resolve(&*deps.store, id, deps.clock.now()).await {
            tracing::debug!(%err, "no open triage advisory to resolve");
        }
    }

    /// Lists models for the candidate provider; `secondary` picks the fallback slot
    /// without saving its settings.
    pub async fn models(
        &self,
        patch: &Map<String, Value>,
        secondary: bool,
    ) -> Result<Vec<String>, SettingsError> {
        let mut candidate = patch.clone();
        let slot = if secondary { "secondary" } else { "primary" };
        if let Some(section) = candidate
            .get_mut("llm")
            .and_then(Value::as_object_mut)
            .and_then(|llm| llm.get_mut(slot))
            .and_then(Value::as_object_mut)
        {
            let model = section.entry("model").or_insert(Value::Null);
            if model.is_null() {
                *model = Value::String("model-discovery-placeholder".to_owned());
            }
        }
        let (config, secrets) = self.candidate(&candidate).await?;
        let provider = (if secondary {
            config.llm.secondary.as_ref()
        } else {
            config.llm.primary.as_ref()
        })
        .ok_or_else(|| {
            SettingsError::Unavailable(
                (if secondary {
                    "no fallback model is set up"
                } else {
                    "no model provider is set up"
                })
                .to_owned(),
            )
        })?;
        let settings = crate::runtime::settings::provider(provider);
        let result = tokio::time::timeout(TEST_TIMEOUT, domovoi_llm::list_models(&settings))
            .await
            .map_err(|_| {
                SettingsError::Unavailable(format!(
                    "model discovery did not answer within {} s",
                    TEST_TIMEOUT.as_secs()
                ))
            })?
            .map_err(|e| {
                SettingsError::Unavailable(scrub(
                    &format!("could not list models: {e}"),
                    &config,
                    &secrets,
                ))
            })?;
        Ok(result)
    }

    async fn candidate(
        &self,
        patch: &Map<String, Value>,
    ) -> Result<(HubConfig, StoredState), SettingsError> {
        let deps = self.deps();
        let mut stored = StoredState::load(&*deps.store, &deps.key).await?;
        let patched = patch::apply(&stored.doc.document, patch).map_err(|e| {
            SettingsError::Invalid(vec![domovoi_config::ConfigIssue::error(e.path, e.message)])
        })?;
        for (path, op) in patched.secrets {
            match op {
                SecretOp::Set(value) => stored.secrets.insert(path, value),
                SecretOp::Clear => stored.secrets.remove(&path),
            };
        }
        stored.doc.document = patched.document;
        let table = stored.doc.table().map_err(SettingsError::Unavailable)?;
        let layered = load_hub_layered(
            deps.sources.file.as_deref(),
            &table,
            &stored,
            &*deps.sources.env,
        )
        .map_err(|err| SettingsError::Invalid(err.issues))?;
        Ok((layered.config, stored))
    }

    async fn run_test(&self, target: &Target, config: &HubConfig) -> Result<String, String> {
        let deps = self.deps();
        match target {
            Target::Discord => {
                let discord = config.discord.as_ref().ok_or("Discord is not set up")?;
                let web_base =
                    crate::runtime::support_public_url(config).map_err(|e| e.to_string())?;
                let gateway = domovoi_chat::discord::DiscordGateway::new(
                    "discord-gateway",
                    discord.bot_token.value().clone(),
                    domovoi_chat::discord::DiscordSettings {
                        channel_id: discord.channel_id,
                        web_base,
                    },
                    deps.clock.clone(),
                );
                let host = HostName::parse(&config.hub.name)
                    .or_else(|_| HostName::parse("domovoi"))
                    .map_err(|e| e.to_string())?;
                let card = crate::admin::test_card(&host, "Domovoi test message");
                gateway
                    .post_card(&card)
                    .await
                    .map(|_| format!("posted a test message in channel {}", discord.channel_id))
                    .map_err(|e| format!("Discord refused: {e}"))
            }
            Target::Telegram => {
                let telegram = config.telegram.as_ref().ok_or("Telegram is not set up")?;
                let web_base =
                    crate::runtime::support_public_url(config).map_err(|e| e.to_string())?;
                let gateway =
                    crate::runtime::adapters::telegram_gateway(telegram, &web_base, &deps.clock)
                        .map_err(|e| e.to_string())?;
                let host = HostName::parse(&config.hub.name)
                    .or_else(|_| HostName::parse("domovoi"))
                    .map_err(|e| e.to_string())?;
                let card = crate::admin::test_card(&host, "Domovoi test message");
                gateway
                    .post_card(&card)
                    .await
                    .map(|_| format!("posted a test message in chat {}", telegram.chat_id))
                    .map_err(|e| format!("Telegram refused: {e}"))
            }
            Target::Llm { secondary } => {
                let provider = (if *secondary {
                    config.llm.secondary.as_ref()
                } else {
                    config.llm.primary.as_ref()
                })
                .ok_or(if *secondary {
                    "no fallback model is set up"
                } else {
                    "no model is set up"
                })?;
                let model = provider
                    .model
                    .clone()
                    .unwrap_or_else(|| "the default model".to_owned());
                let llm = domovoi_llm::build(
                    &crate::runtime::settings::provider(provider),
                    deps.executor.clone(),
                )
                .map_err(|e| e.to_string())?;
                llm.complete(LlmRequest {
                    system: "You are a connection test. Reply with OK.".to_owned(),
                    messages: vec![LlmMessage {
                        role: Role::User,
                        parts: vec![Part::Text("Reply with OK.".to_owned())],
                    }],
                    tools: Vec::new(),
                    max_output_tokens: 16,
                })
                .await
                .map(|_| format!("{model} answered"))
                .map_err(|e| format!("the model call failed: {e}"))
            }
            Target::DiscordWebhook => {
                let url = config
                    .discord
                    .as_ref()
                    .and_then(|d| d.webhook_url.as_ref())
                    .ok_or("no Discord webhook URL is set")?;
                let notifier = domovoi_chat::discord::DiscordWebhookNotifier::new(
                    "discord-webhook",
                    url.value().clone(),
                    deps.clock.clone(),
                )
                .map_err(|e| e.to_string())?;
                notifier
                    .send(&test_message())
                    .await
                    .map(|()| "posted a test message through the Discord webhook".to_owned())
                    .map_err(|e| format!("the Discord webhook failed: {e}"))
            }
            Target::Notifier(name) => {
                let notifier = config
                    .notifiers
                    .get(name)
                    .ok_or_else(|| format!("no notifier named {name} is set up"))?;
                let webhook =
                    crate::runtime::adapters::json_notifier(config, name, notifier, &deps.clock)
                        .map_err(|e| e.to_string())?;
                webhook
                    .send(&test_message())
                    .await
                    .map(|()| format!("{name} accepted a test message"))
                    .map_err(|e| format!("{name} failed: {e}"))
            }
            Target::Heartbeat => {
                let heartbeat = config.heartbeat.as_ref().ok_or("no heartbeat URL is set")?;
                let client = reqwest::Client::builder()
                    .timeout(TEST_TIMEOUT)
                    .user_agent(concat!("domovoi/", env!("CARGO_PKG_VERSION")))
                    .build()
                    .map_err(|e| e.without_url().to_string())?;
                let response = client
                    .get(heartbeat.url.value().expose_secret())
                    .send()
                    .await
                    .map_err(|e| format!("the ping failed: {}", e.without_url()))?;
                let status = response.status();
                if status.is_success() {
                    Ok(format!("the heartbeat URL answered {status}"))
                } else {
                    Err(format!("the heartbeat URL answered {status}"))
                }
            }
        }
    }
}

fn test_message() -> OutboundMessage {
    OutboundMessage::new(
        MessageKind::Test,
        OutboundMessageId::new(),
        "Domovoi test message",
        "If you can read this, notifications reach this channel.",
        None,
    )
}

/// `message` without any secret from the candidate settings.
fn scrub(message: &str, config: &HubConfig, stored: &StoredState) -> String {
    let mut config = config.clone();
    let mut secrets = Vec::new();
    domovoi_config::Secrets::secrets_mut(&mut config, &mut |_, secret| {
        secrets.push(secret.value().clone());
    });
    secrets.extend(stored.secrets.values().cloned());
    let redactor = domovoi_engine::PatternRedactor::new(secrets.iter().cloned());
    let mut out = domovoi_core::ports::Redactor::redact(&redactor, message);
    for secret in &secrets {
        let value = secret.expose_secret();
        if !value.is_empty() {
            out = out.replace(value, "[REDACTED]");
        }
    }
    out
}

/// `patch` for a chat test: `<section>.allowed_user_ids` becomes `["1"]` when the patch
/// lists none (missing, `null` or an empty list). A patch that removes the section with
/// `<section>: null` instead gets a section holding only the placeholder approvers, so the
/// test runs against the saved settings. Only the test candidate gets it, so saving still
/// needs the real approvers.
fn with_test_approver(patch: &Map<String, Value>, section: &str) -> Map<String, Value> {
    let mut candidate = patch.clone();
    let listed = candidate
        .get(section)
        .and_then(Value::as_object)
        .and_then(|chat| chat.get("allowed_user_ids"))
        .and_then(Value::as_array)
        .is_some_and(|ids| !ids.is_empty());
    if listed {
        return candidate;
    }
    let approvers = Value::Array(vec![Value::String("1".to_owned())]);
    if let Some(chat) = candidate.get_mut(section).and_then(Value::as_object_mut) {
        chat.insert("allowed_user_ids".to_owned(), approvers);
    } else {
        let mut members = Map::new();
        members.insert("allowed_user_ids".to_owned(), approvers);
        candidate.insert(section.to_owned(), Value::Object(members));
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::with_test_approver;
    use serde_json::{Map, Value, json};

    fn approver_of(patch: &Map<String, Value>, section: &str) -> Value {
        let found = patch
            .get(section)
            .and_then(Value::as_object)
            .and_then(|chat| chat.get("allowed_user_ids"));
        found.cloned().unwrap_or(json!([]))
    }

    fn as_map(object: Value) -> Map<String, Value> {
        object.as_object().unwrap().clone()
    }

    #[test]
    fn discord_test_patch_fills_placeholder_approver_for_absent_null_and_empty_approvers() {
        let expected = json!(["1"]);
        for case in [
            json!({}),
            json!({"discord": Value::Null}),
            json!({"discord": {"channel_id": 7, "allowed_user_ids": []}}),
        ] {
            let patch = as_map(case);
            assert_eq!(
                approver_of(&with_test_approver(&patch, "discord"), "discord"),
                expected
            );
        }
    }

    #[test]
    fn discord_test_patch_keeps_approvers_already_listed() {
        let patch = as_map(json!({"discord": {"allowed_user_ids": ["42"]}}));
        assert_eq!(
            approver_of(&with_test_approver(&patch, "discord"), "discord"),
            json!(["42"])
        );
    }

    #[test]
    fn telegram_test_patch_fills_its_own_placeholder_approver_and_leaves_discord_alone() {
        let patch = as_map(json!({"telegram": {"chat_id": "-100", "allowed_user_ids": []}}));
        let candidate = with_test_approver(&patch, "telegram");
        assert_eq!(approver_of(&candidate, "telegram"), json!(["1"]));
        assert!(candidate.get("discord").is_none());
        let listed = as_map(json!({"telegram": {"allowed_user_ids": ["42"]}}));
        assert_eq!(
            approver_of(&with_test_approver(&listed, "telegram"), "telegram"),
            json!(["42"])
        );
    }
}
