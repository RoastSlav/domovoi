//! Finding model prices: the provider's own list, the public list, the admin's price, and
//! keeping the last good lists when a refresh fails.

use std::sync::Arc;

use domovoi_config::{HubConfig, MapEnv};
use domovoi_core::ports::{CostSource, SettingsRepo};
use domovoi_hub::runtime::prices::PriceWatch;
use domovoi_testkit::InMemoryStore;
use jiff::Timestamp;
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn config(router: &str, public: bool) -> HubConfig {
    // The binary installs this at start; a test run alone has nothing else that does.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let text = format!(
        "[llm]\npublic_prices = {public}\n\
         [llm.primary]\nkind = \"openai_compatible\"\nbase_url = \"{router}/v1\"\n\
         model = \"anthropic/claude-sonnet-4.5\"\nfallback_models = [\"local/unlisted\"]\n\
         price = {{ input_per_mtok_usd = 9.0, output_per_mtok_usd = 9.0 }}\n\
         [llm.secondary]\nkind = \"anthropic\"\nmodel = \"claude-haiku-4-5\"\napi_key = {{ env = \"TEST_ANTHROPIC_KEY\" }}\n"
    );
    domovoi_config::parse::<HubConfig>(&text, &MapEnv::new().with("TEST_ANTHROPIC_KEY", "sk-test"))
        .expect("a valid config")
        .0
}

/// A server that lists one priced model under `/v1/models` and the public list under
/// `/prices.json`.
async fn lists() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": [
            { "id": "anthropic/claude-sonnet-4.5",
              "pricing": { "prompt": "0.000003", "completion": "0.000015" } }
        ]})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/prices.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "claude-haiku-4-5": { "mode": "chat", "input_cost_per_token": 1e-6, "output_cost_per_token": 5e-6 }
        })))
        .mount(&server)
        .await;
    server
}

fn now() -> Timestamp {
    "2026-12-03T10:00:00Z".parse().unwrap()
}

fn sources(watch: &PriceWatch) -> Vec<(&'static str, Option<String>, Option<CostSource>)> {
    watch
        .current()
        .into_iter()
        .map(|m| (m.slot, m.model, m.price.map(|tag| tag.source)))
        .collect()
}

#[tokio::test]
async fn prices_each_model_from_the_strongest_source_and_the_admins_price_last() {
    let server = lists().await;
    let store = Arc::new(InMemoryStore::new());
    let watch = PriceWatch::new(&config(&server.uri(), true), store.clone())
        .with_public_url(&format!("{}/prices.json", server.uri()));
    assert_eq!(
        sources(&watch)[0].2,
        Some(CostSource::Manual),
        "before any refresh, only the admin's price is known"
    );

    watch.refresh(now()).await;
    assert_eq!(
        sources(&watch),
        vec![
            (
                "primary",
                Some("anthropic/claude-sonnet-4.5".to_owned()),
                Some(CostSource::ProviderList)
            ),
            (
                "primary",
                Some("local/unlisted".to_owned()),
                Some(CostSource::Manual)
            ),
            (
                "secondary",
                Some("claude-haiku-4-5".to_owned()),
                Some(CostSource::PublicList)
            ),
        ]
    );
    let sonnet = watch.current()[0].price.unwrap().price;
    assert!((sonnet.input_per_mtok_usd - 3.0).abs() < 1e-9);

    let reloaded = PriceWatch::load(&config(&server.uri(), true), store.clone()).await;
    assert_eq!(
        sources(&reloaded),
        sources(&watch),
        "the lists are saved, so a restart prices at once"
    );
}

#[tokio::test]
async fn keeps_the_last_lists_when_a_refresh_fails() {
    let server = lists().await;
    let store: Arc<dyn SettingsRepo> = Arc::new(InMemoryStore::new());
    let url = format!("{}/prices.json", server.uri());
    let watch = PriceWatch::new(&config(&server.uri(), true), store.clone()).with_public_url(&url);
    watch.refresh(now()).await;
    let before = sources(&watch);
    server.reset().await;
    watch.refresh(now()).await;
    assert_eq!(
        sources(&watch),
        before,
        "an offline refresh prices with what it had"
    );
}

#[tokio::test]
async fn does_not_download_the_public_list_when_it_is_off() {
    let server = lists().await;
    let watch = PriceWatch::new(
        &config(&server.uri(), false),
        Arc::new(InMemoryStore::new()),
    )
    .with_public_url(&format!("{}/prices.json", server.uri()));
    watch.refresh(now()).await;
    assert!(!watch.public());
    assert_eq!(
        sources(&watch)[2].2,
        None,
        "haiku has no price without the public list"
    );
    let asked: Vec<String> = server
        .received_requests()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|request| request.url.path().to_owned())
        .collect();
    assert_eq!(asked, ["/v1/models"]);
}
