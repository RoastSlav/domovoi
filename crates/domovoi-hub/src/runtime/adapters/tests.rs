//! Tests of how the chat adapters are built from the configuration.

use std::sync::Arc;

use domovoi_config::MapEnv;
use domovoi_config::hub::HubConfig;
use domovoi_core::ports::{Clock, Notifier};
use domovoi_testkit::FakeClock;

use super::{ChatAdapters, build_chat, options_from_config};
use crate::runtime::AdapterOverrides;

fn config(discord: &str) -> HubConfig {
    let text = format!("{}{discord}\n", discord_text());
    let env = MapEnv::new()
        .with("BOT_TOKEN", "bot-token")
        .with("HOOK", "https://discord.com/api/webhooks/1/x");
    domovoi_config::parse(&text, &env).unwrap().0
}

fn discord_text() -> String {
    r#"
[hub]
name = "adapters-hub"
data_dir = "/nonexistent/never-used"

[web]
bind = "127.0.0.1:0"

[agent_server]
bind = "127.0.0.1:0"

[discord]
bot_token = { env = "BOT_TOKEN" }
channel_id = 1234
allowed_user_ids = [5678]
"#
    .to_owned()
}

fn adapters(discord: &str) -> ChatAdapters {
    adapters_for(&config(discord))
}

fn adapters_for(config: &HubConfig) -> ChatAdapters {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let start = "2026-11-01T08:00:00Z".parse().unwrap();
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(start));
    let url = url::Url::parse("https://domovoi.example.net").unwrap();
    build_chat(config, &clock, &url, &AdapterOverrides::default()).unwrap()
}

fn ids(notifiers: &[Arc<dyn Notifier>]) -> Vec<&str> {
    notifiers.iter().map(|notifier| notifier.id()).collect()
}

#[tokio::test]
async fn bot_mode_registers_gateway_notifier_for_digests() {
    let (gateways, notifiers) = adapters("");
    assert_eq!(gateways.len(), 1);
    assert_eq!(ids(&notifiers), ["discord-gateway"]);
    assert!(!notifiers[0].replaces_held_cards());
}

#[tokio::test]
async fn webhook_carries_one_way_messages_instead_of_the_bot() {
    let (gateways, notifiers) = adapters("webhook_url = { env = \"HOOK\" }");
    assert_eq!(gateways.len(), 1, "the bot still posts cards");
    assert_eq!(ids(&notifiers), ["discord-webhook"]);
}

#[tokio::test]
async fn build_chat_adds_one_notifier_per_config_with_unique_ids() {
    let text = r#"
[notifiers.ntfy]
url = { env = "NTFY" }
[notifiers.home-assistant]
url = { env = "NTFY" }
auth = "bearer"
secret = { env = "TOKEN" }
[notifiers.paused]
url = { env = "NTFY" }
enabled = false
"#;
    let env = MapEnv::new()
        .with("NTFY", "https://ntfy.example.net/domovoi")
        .with("TOKEN", "t");
    let config = domovoi_config::parse::<HubConfig>(text, &env).unwrap().0;
    let (gateways, notifiers) = adapters_for(&config);
    assert!(gateways.is_empty(), "notifiers are not chat gateways");
    assert_eq!(ids(&notifiers), ["webhook:home-assistant", "webhook:ntfy"]);

    let with_discord = format!("{}{text}", discord_text());
    let config = domovoi_config::parse::<HubConfig>(&with_discord, &env.with("BOT_TOKEN", "b"))
        .unwrap()
        .0;
    let (_, notifiers) = adapters_for(&config);
    assert_eq!(
        ids(&notifiers),
        ["discord-gateway", "webhook:home-assistant", "webhook:ntfy"],
        "the Discord rule is unchanged and the JSON notifiers follow it"
    );
}

fn telegram_text(enabled: bool) -> String {
    format!(
        "[telegram]\nenabled = {enabled}\nbot_token = {{ env = \"TG_TOKEN\" }}\nchat_id = \"-1001\"\nallowed_user_ids = [5678, 42]\n"
    )
}

fn with_telegram(discord: bool, enabled: bool) -> HubConfig {
    let base = if discord {
        discord_text()
    } else {
        discord_text().replace("[discord]", "[discord_off_marker]")
    };
    let text = if discord {
        format!("{base}{}", telegram_text(enabled))
    } else {
        format!(
            "{}{}",
            base.split("[discord_off_marker]").next().unwrap(),
            telegram_text(enabled)
        )
    };
    let env = MapEnv::new()
        .with("BOT_TOKEN", "bot-token")
        .with("TG_TOKEN", "123456:tg-token");
    domovoi_config::parse(&text, &env).unwrap().0
}

#[tokio::test]
async fn telegram_alone_is_a_gateway_and_the_notifier_for_digests() {
    let (gateways, notifiers) = adapters_for(&with_telegram(false, true));
    assert_eq!(gateways.len(), 1);
    assert_eq!(gateways[0].platform(), "telegram");
    assert_eq!(ids(&notifiers), ["telegram-gateway"]);
    assert!(!notifiers[0].replaces_held_cards());
}

#[tokio::test]
async fn discord_and_telegram_run_side_by_side() {
    let (gateways, notifiers) = adapters_for(&with_telegram(true, true));
    let platforms: Vec<&str> = gateways.iter().map(|g| g.platform()).collect();
    assert_eq!(platforms, ["discord", "telegram"]);
    assert_eq!(ids(&notifiers), ["discord-gateway", "telegram-gateway"]);
}

#[tokio::test]
async fn a_disabled_telegram_bot_is_neither_gateway_nor_notifier() {
    let (gateways, notifiers) = adapters_for(&with_telegram(true, false));
    assert_eq!(gateways.len(), 1, "only Discord");
    assert_eq!(ids(&notifiers), ["discord-gateway"]);
}

#[test]
fn each_platform_has_its_own_allowlist() {
    let config = with_telegram(true, true);
    let discord = super::allowed_on(&config, "discord");
    let telegram = super::allowed_on(&config, "telegram");
    assert_eq!(discord.into_iter().collect::<Vec<_>>(), ["5678"]);
    assert_eq!(telegram.into_iter().collect::<Vec<_>>(), ["42", "5678"]);
    assert!(super::allowed_on(&config, "matrix").is_empty());
    let no_telegram = with_telegram(true, true);
    let mut no_telegram = no_telegram;
    no_telegram.telegram = None;
    assert!(super::allowed_on(&no_telegram, "telegram").is_empty());
}

#[tokio::test]
async fn a_matrix_notifier_is_called_matrix_name_and_a_paused_one_is_left_out() {
    let text = r#"
[notifiers.room]
kind = "matrix"
homeserver = "https://matrix.example.org"
access_token = { env = "MX" }
room_id = "!abc123:matrix.example.org"
[notifiers.ntfy]
url = { env = "NTFY" }
[notifiers.quiet]
kind = "matrix"
homeserver = "https://matrix.example.org"
access_token = { env = "MX" }
room_id = "!def456:matrix.example.org"
enabled = false
"#;
    let env = MapEnv::new()
        .with("NTFY", "https://ntfy.example.net/domovoi")
        .with("MX", "syt_token");
    let config = domovoi_config::parse::<HubConfig>(text, &env).unwrap().0;
    let (_, notifiers) = adapters_for(&config);
    assert_eq!(ids(&notifiers), ["webhook:ntfy", "matrix:room"]);
}

#[tokio::test]
async fn disabled_bot_is_neither_gateway_nor_notifier() {
    let (gateways, notifiers) = adapters("enabled = false");
    assert!(gateways.is_empty());
    assert!(notifiers.is_empty());
}

#[test]
fn opening_a_store_uses_the_configured_backup_counts() {
    let text = "[hub]\ndata_dir = \"/srv/domovoi\"\n[backup]\n\
        dir = \"/srv/backups\"\nkeep = 4\nkeep_pre_migrate = 9\n";
    let config = domovoi_config::parse::<HubConfig>(text, &MapEnv::new())
        .expect("a valid config")
        .0;
    let clock = FakeClock::new("2026-11-01T08:00:00Z".parse().unwrap());
    let options = options_from_config(&config, &clock);
    assert_eq!(options.backup_dir, std::path::PathBuf::from("/srv/backups"));
    assert_eq!(options.keep_backups, 4);
    assert_eq!(options.keep_pre_migrate, 9);
}
