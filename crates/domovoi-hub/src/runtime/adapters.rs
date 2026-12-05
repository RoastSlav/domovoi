//! Adapters and stored state shared by the runtime, offline admin commands and selftest.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use domovoi_config::hub::HubConfig;
use domovoi_core::audit_chain::{ChainStatus, VerifyScope};
use domovoi_core::ports::{
    AuditEvent, AuditFilter, AuditLog, ChatGateway, Clock, HostRepo, InteractionSink, Notifier,
    Page, SettingsRepo,
};
use domovoi_core::{Actor, Host, HostId, HostKind, HostName, SYSTEM_AUDIT};
use domovoi_store::{Store, StoreOptions};

use super::{AdapterOverrides, RuntimeError, STARTUP_AUDIT_VERIFY_ROWS};
use crate::auth::interactions::{ChatDeps, InteractionAuthorizer};
use crate::services::Services;

/// Opens (and migrates) `<data_dir>/hub.db` with the configured backups.
pub(crate) async fn open_store(
    config: &HubConfig,
    clock: &dyn Clock,
) -> Result<Store, RuntimeError> {
    let options = options_from_config(config, clock);
    Ok(Store::open(&config.hub.data_dir.join("hub.db"), options).await?)
}

/// The store options of a complete effective configuration.
fn options_from_config(config: &HubConfig, clock: &dyn Clock) -> StoreOptions {
    StoreOptions {
        backup_dir: config
            .backup
            .dir
            .clone()
            .unwrap_or_else(|| config.hub.data_dir.join("backups")),
        keep_backups: config.backup.keep as usize,
        keep_pre_migrate: config.backup.keep_pre_migrate as usize,
        now: clock.now(),
    }
}

/// Opens (and migrates) `<data_dir>/hub.db`, keeping `keep` nightly and
/// `keep_pre_migrate` pre-migration backups in `backup_dir` (default `<data_dir>/backups`).
pub(crate) async fn open_store_at(
    data_dir: &std::path::Path,
    backup_dir: Option<&std::path::Path>,
    keep: usize,
    keep_pre_migrate: usize,
    clock: &dyn Clock,
) -> Result<Store, RuntimeError> {
    let options = StoreOptions {
        backup_dir: backup_dir
            .map_or_else(|| data_dir.join("backups"), std::path::Path::to_path_buf),
        keep_backups: keep,
        keep_pre_migrate,
        now: clock.now(),
    };
    Ok(Store::open(&data_dir.join("hub.db"), options).await?)
}

/// Checks the newest chained audit rows at hub start and records one `audit.chain_broken` row if
/// the chain does not hold. A broken chain never stops the hub: the chain is evidence, not a gate.
pub(crate) async fn verify_audit_on_start(store: &Store, clock: &dyn Clock) {
    let report = match store
        .verify_audit(VerifyScope::Last(STARTUP_AUDIT_VERIFY_ROWS))
        .await
    {
        Ok(report) => report,
        Err(err) => {
            tracing::warn!(error = %err, "cannot verify the audit chain at start");
            return;
        }
    };
    let ChainStatus::Broken {
        checked,
        first_broken_seq,
        reason,
    } = report.chained
    else {
        return;
    };
    tracing::error!(
        seq = first_broken_seq,
        checked,
        reason = %reason,
        "the audit chain is broken"
    );
    if newest_broken_seq(store).await == Some(first_broken_seq) {
        return;
    }
    let event = AuditEvent {
        at: clock.now(),
        actor: Actor::System(SYSTEM_AUDIT.to_owned()).to_string(),
        kind: "audit.chain_broken".to_owned(),
        subject: "audit".to_owned(),
        detail: serde_json::json!({
            "first_broken_seq": first_broken_seq,
            "reason": reason.to_string(),
            "checked": checked,
        }),
    };
    if let Err(err) = AuditLog::append(store, &event).await {
        tracing::warn!(error = %err, "cannot record the broken audit chain");
    }
}

/// The `first_broken_seq` of the newest `audit.chain_broken` row, if there is one.
async fn newest_broken_seq(store: &Store) -> Option<u64> {
    let filter = AuditFilter {
        kind: Some("audit.chain_broken".to_owned()),
        ..AuditFilter::default()
    };
    let page = store.list(&filter, &Page::first(1)).await.ok()?;
    page.items
        .first()?
        .detail
        .get("first_broken_seq")
        .and_then(serde_json::Value::as_u64)
}

pub(crate) async fn ensure_hub_host(
    store: &Store,
    config: &HubConfig,
    now: jiff::Timestamp,
) -> Result<(), RuntimeError> {
    if hub_host(store).await.is_ok() {
        return Ok(());
    }
    let name = HostName::parse(&config.hub.name)
        .or_else(|_| HostName::parse("domovoi"))
        .map_err(|err| RuntimeError::Url(err.to_string()))?;
    let id = if let Some(existing) = store.get_host_by_name(&name).await? {
        existing.id
    } else {
        let id = HostId::new();
        store
            .upsert_host(&Host {
                id,
                name,
                kind: HostKind::Local,
                labels: BTreeMap::new(),
                created_at: now,
            })
            .await?;
        id
    };
    SettingsRepo::set(store, "hub_host_id", &serde_json::json!(id.to_string())).await?;
    Ok(())
}

pub(crate) async fn hub_host(store: &Store) -> Result<HostId, RuntimeError> {
    let value = SettingsRepo::get(store, "hub_host_id")
        .await?
        .and_then(|value| value.as_str().map(str::to_owned))
        .ok_or_else(|| RuntimeError::Serve("the hub host id is not initialized".to_owned()))?;
    value
        .parse()
        .map_err(|err| RuntimeError::Serve(format!("invalid stored hub host id: {err}")))
}

pub(crate) type ChatAdapters = (Vec<Arc<dyn ChatGateway>>, Vec<Arc<dyn Notifier>>);

pub(crate) fn build_chat(
    config: &HubConfig,
    clock: &Arc<dyn Clock>,
    public_url: &url::Url,
    overrides: &AdapterOverrides,
) -> Result<ChatAdapters, RuntimeError> {
    if overrides.gateways.is_some() || overrides.notifiers.is_some() {
        return Ok((
            overrides.gateways.clone().unwrap_or_default(),
            overrides.notifiers.clone().unwrap_or_default(),
        ));
    }
    let mut gateways: Vec<Arc<dyn ChatGateway>> = Vec::new();
    let mut notifiers: Vec<Arc<dyn Notifier>> = Vec::new();
    if let Some(discord) = &config.discord {
        let bot = discord.enabled.then(|| {
            Arc::new(domovoi_chat::discord::DiscordGateway::new(
                "discord-gateway",
                discord.bot_token.value().clone(),
                domovoi_chat::discord::DiscordSettings {
                    channel_id: discord.channel_id,
                    web_base: public_url.clone(),
                },
                clock.clone(),
            ))
        });
        // The webhook or the bot, never both: every notifier gets every message, so with
        // both each digest would land in the channel twice.
        if let Some(url) = &discord.webhook_url {
            notifiers.push(Arc::new(
                domovoi_chat::discord::DiscordWebhookNotifier::new(
                    "discord-webhook",
                    url.value().clone(),
                    clock.clone(),
                )
                .map_err(|err| RuntimeError::Chat(err.to_string()))?,
            ));
        } else if let Some(bot) = &bot {
            notifiers.push(bot.clone());
        }
        if let Some(bot) = bot {
            gateways.push(bot);
        }
    }
    if let Some(telegram) = config.telegram.as_ref().filter(|t| t.enabled) {
        let bot = Arc::new(telegram_gateway(telegram, public_url, clock)?);
        notifiers.push(bot.clone());
        gateways.push(bot);
    }
    notifiers.extend(json_notifiers(config, clock)?);
    Ok((gateways, notifiers))
}

/// The Telegram bot for `[telegram]`, enabled or not.
pub(crate) fn telegram_gateway(
    telegram: &domovoi_config::hub::TelegramSection,
    public_url: &url::Url,
    clock: &Arc<dyn Clock>,
) -> Result<domovoi_chat::telegram::TelegramGateway, RuntimeError> {
    let chat_id = telegram.chat_id_number().ok_or_else(|| {
        RuntimeError::Chat("telegram.chat_id must be a numeric chat id".to_owned())
    })?;
    domovoi_chat::telegram::TelegramGateway::new(
        "telegram-gateway",
        telegram.bot_token.value().clone(),
        domovoi_chat::telegram::TelegramSettings::new(chat_id, public_url.clone()),
        clock.clone(),
    )
    .map_err(|err| RuntimeError::Chat(err.to_string()))
}

/// One notifier per enabled `[notifiers.<name>]`, called `webhook:<name>`.
fn json_notifiers(
    config: &HubConfig,
    clock: &Arc<dyn Clock>,
) -> Result<Vec<Arc<dyn Notifier>>, RuntimeError> {
    let mut built: Vec<Arc<dyn Notifier>> = Vec::new();
    for (name, notifier) in config.notifiers.iter().filter(|(_, n)| n.enabled) {
        built.push(Arc::new(json_notifier(config, name, notifier, clock)?));
    }
    Ok(built)
}

/// The notifier `webhook:<name>` for one `[notifiers.<name>]`, enabled or not.
pub(crate) fn json_notifier(
    config: &HubConfig,
    name: &str,
    notifier: &domovoi_config::hub::NotifierConfig,
    clock: &Arc<dyn Clock>,
) -> Result<domovoi_chat::webhook::JsonWebhookNotifier, RuntimeError> {
    use domovoi_chat::webhook::{JsonWebhookNotifier, WebhookAuth, WebhookSettings};
    use domovoi_config::hub::NotifierAuth;

    let key = || {
        notifier
            .secret
            .as_ref()
            .map(|secret| secret.value().clone())
            .ok_or_else(|| RuntimeError::Chat(format!("notifiers.{name}.secret is required")))
    };
    let auth = match notifier.auth {
        NotifierAuth::None => WebhookAuth::None,
        NotifierAuth::Bearer => WebhookAuth::Bearer(key()?),
        NotifierAuth::Hmac => WebhookAuth::Hmac(key()?),
    };
    let settings = WebhookSettings {
        url: notifier.url.value().clone(),
        auth,
        timeout: std::time::Duration::from_secs(
            notifier.timeout.as_signed().as_secs().unsigned_abs(),
        ),
        min_severity: notifier.min_severity.map(|s| s.severity()),
        allow_http: notifier.allow_http,
        hub_name: config.hub.name.clone(),
        public_url: config.web.public_url.clone(),
    };
    JsonWebhookNotifier::new(format!("webhook:{name}"), settings, clock.clone())
        .map_err(|err| RuntimeError::Chat(format!("notifiers.{name}.url: {err}")))
}

/// What chat renders from besides the services: the store, the clock, where `/digest`
/// sends and the hub's public URL.
pub(crate) struct ChatReads<'a> {
    pub(crate) store: &'a Arc<Store>,
    pub(crate) clock: &'a Arc<dyn Clock>,
    pub(crate) notifier: Option<Arc<dyn Notifier>>,
    pub(crate) public_url: &'a url::Url,
}

impl<'a> ChatReads<'a> {
    pub(crate) fn new(
        store: &'a Arc<Store>,
        clock: &'a Arc<dyn Clock>,
        notifier: Option<Arc<dyn Notifier>>,
        public_url: &'a url::Url,
    ) -> Self {
        Self {
            store,
            clock,
            notifier,
            public_url,
        }
    }
}

/// The user ids allowed to act through `platform`. Each platform has its own list: a Discord
/// id and a Telegram id can be the same number.
pub(crate) fn allowed_on(config: &HubConfig, platform: &str) -> BTreeSet<String> {
    let ids: &[u64] = match platform {
        domovoi_chat::discord::PLATFORM => config
            .discord
            .as_ref()
            .map_or(&[], |discord| discord.allowed_user_ids.as_slice()),
        domovoi_chat::telegram::PLATFORM => config
            .telegram
            .as_ref()
            .map_or(&[], |telegram| telegram.allowed_user_ids.as_slice()),
        _ => &[],
    };
    ids.iter().map(ToString::to_string).collect()
}

pub(crate) fn gateway_sinks(
    config: &HubConfig,
    services: &Services,
    reads: ChatReads<'_>,
    gateways: Vec<Arc<dyn ChatGateway>>,
) -> Vec<(Arc<dyn ChatGateway>, Arc<dyn InteractionSink>)> {
    let store = reads.store;
    gateways
        .into_iter()
        .map(|gateway| {
            let sink: Arc<dyn InteractionSink> = Arc::new(InteractionAuthorizer::new(
                services,
                ChatDeps {
                    users: store.clone(),
                    notify: store.clone(),
                    audit: store.clone(),
                    gateway: gateway.clone(),
                    allowed: allowed_on(config, gateway.platform()),
                    incidents: store.clone(),
                    hosts: store.clone(),
                    notifier: reads.notifier.clone(),
                    clock: reads.clock.clone(),
                    public_url: reads.public_url.clone(),
                },
            ));
            (gateway, sink)
        })
        .collect()
}

#[cfg(test)]
mod tests;
