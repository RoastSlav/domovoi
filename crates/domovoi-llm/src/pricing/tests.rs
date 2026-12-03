use std::collections::BTreeMap;

use domovoi_core::ports::CostSource;
use serde_json::json;

use super::{PriceBook, PriceLists, Pricing, parse_provider_list, parse_public_list};
use crate::settings::{Price, ProviderKind};

fn price(input: f64, output: f64) -> Price {
    Price {
        input_per_mtok_usd: input,
        output_per_mtok_usd: output,
        cache_read_per_mtok_usd: None,
        cache_write_per_mtok_usd: None,
    }
}

const OPENROUTER: &str = "https://openrouter.ai/api/v1";

#[test]
fn reads_openrouter_per_token_prices_as_dollars_per_million() {
    let list = parse_provider_list(&json!({ "data": [
        { "id": "anthropic/claude-sonnet-4.5", "pricing": { "prompt": "0.000003", "completion": "0.000015" } },
        { "id": "openrouter/auto", "pricing": { "prompt": "-1", "completion": "-1" } },
        { "id": "meta/free:free", "pricing": { "prompt": "0", "completion": "0" } },
        { "id": "local-model" }
    ]}));
    assert_eq!(
        list.len(),
        2,
        "a router's -1 and a model with no pricing are no price"
    );
    let sonnet = list["anthropic/claude-sonnet-4.5"];
    assert!((sonnet.input_per_mtok_usd - 3.0).abs() < 1e-9);
    assert!((sonnet.output_per_mtok_usd - 15.0).abs() < 1e-9);
    assert_eq!(
        list["meta/free:free"],
        price(0.0, 0.0),
        "zero is a real, free price"
    );
}

#[test]
fn keeps_only_chat_models_from_the_public_list() {
    let list = parse_public_list(&json!({
        "sample_spec": { "input_cost_per_token": 0.0, "output_cost_per_token": 0.0 },
        "Claude-Haiku-4-5": { "mode": "chat", "input_cost_per_token": 1e-6, "output_cost_per_token": 5e-6 },
        "text-embedding-3-small": { "mode": "embedding", "input_cost_per_token": 2e-8, "output_cost_per_token": 0.0 },
        "half-priced": { "mode": "chat", "input_cost_per_token": 1e-6 }
    }));
    assert_eq!(list.keys().collect::<Vec<_>>(), ["claude-haiku-4-5"]);
}

fn book() -> PriceBook {
    PriceBook::with_lists(PriceLists {
        providers: BTreeMap::from([(
            OPENROUTER.to_owned(),
            BTreeMap::from([("anthropic/claude-sonnet-4.5".to_owned(), price(3.0, 15.0))]),
        )]),
        public: BTreeMap::from([
            ("claude-haiku-4-5".to_owned(), price(1.0, 5.0)),
            ("openrouter/qwen/qwen3".to_owned(), price(0.2, 0.6)),
            ("gpt-5".to_owned(), price(1.25, 10.0)),
        ]),
    })
}

#[test]
fn prices_a_model_from_the_strongest_source_that_knows_it() {
    let book = book();
    let find = |kind, base: Option<&str>, model| book.find(kind, base, model);
    let listed = find(
        ProviderKind::OpenaiCompatible,
        Some(OPENROUTER),
        "anthropic/claude-sonnet-4.5",
    )
    .unwrap();
    assert_eq!(listed.source, CostSource::ProviderList);
    let public = find(ProviderKind::Anthropic, None, "claude-haiku-4-5").unwrap();
    assert_eq!(
        (public.price, public.source),
        (price(1.0, 5.0), CostSource::PublicList)
    );
    let routed = find(
        ProviderKind::OpenaiCompatible,
        Some(OPENROUTER),
        "qwen/qwen3",
    )
    .unwrap();
    assert_eq!(
        routed.price,
        price(0.2, 0.6),
        "OpenRouter models go by openrouter/<id>"
    );
    let vendored = find(
        ProviderKind::OpenaiCompatible,
        Some("http://proxy/v1"),
        "openai/GPT-5",
    )
    .unwrap();
    assert_eq!(
        vendored.price,
        price(1.25, 10.0),
        "a vendor prefix and case are ignored"
    );
    assert!(
        find(
            ProviderKind::OpenaiCompatible,
            Some("http://ollama/v1"),
            "llama3"
        )
        .is_none()
    );
}

#[test]
fn the_admins_price_is_used_only_when_no_list_knows_the_model() {
    let manual = Some(price(9.0, 9.0));
    let known = Pricing::new(
        ProviderKind::Anthropic,
        None,
        Some("claude-haiku-4-5".to_owned()),
        manual,
    )
    .with_book(book());
    assert_eq!(known.current().unwrap().source, CostSource::PublicList);
    let unknown = Pricing::new(
        ProviderKind::Anthropic,
        None,
        Some("claude-next".to_owned()),
        manual,
    )
    .with_book(book());
    assert_eq!(
        unknown.current().map(|tag| (tag.price, tag.source)),
        Some((price(9.0, 9.0), CostSource::Manual))
    );
    let none = Pricing::new(
        ProviderKind::Anthropic,
        None,
        Some("claude-next".to_owned()),
        None,
    );
    assert!(none.current().is_none());
}

#[test]
fn a_book_shares_its_lists_with_every_clone() {
    let book = PriceBook::default();
    let adapter = book.clone();
    book.replace(PriceLists {
        public: BTreeMap::from([("gpt-5".to_owned(), price(1.25, 10.0))]),
        ..PriceLists::default()
    });
    assert!(
        adapter
            .find(ProviderKind::OpenaiCompatible, None, "gpt-5")
            .is_some()
    );
}

#[test]
fn reads_cache_prices_and_the_vercel_and_requesty_list_shapes() {
    let openrouter = parse_provider_list(&json!({ "data": [
        { "id": "a", "pricing": { "prompt": "0.000003", "completion": "0.000015",
          "input_cache_read": "0.0000003", "input_cache_write": "0.00000375" } }
    ]}));
    let a = openrouter["a"];
    assert!((a.cache_read_per_mtok_usd.unwrap() - 0.3).abs() < 1e-9);
    assert!((a.cache_write_per_mtok_usd.unwrap() - 3.75).abs() < 1e-9);

    let vercel = parse_provider_list(&json!({ "data": [
        { "id": "v", "pricing": { "input": "0.000002", "output": "0.000012",
          "input_cache_read": "0.0000002" } }
    ]}));
    assert!((vercel["v"].output_per_mtok_usd - 12.0).abs() < 1e-9);
    assert!(vercel["v"].cache_write_per_mtok_usd.is_none());

    let requesty = parse_provider_list(&json!({ "data": [
        { "id": "r", "input_price": 1.4e-07, "output_price": 2.8e-07,
          "cached_price": 1.4e-08, "caching_price": 1.75e-07 }
    ]}));
    let r = requesty["r"];
    assert!((r.input_per_mtok_usd - 0.14).abs() < 1e-9);
    assert!((r.cache_read_per_mtok_usd.unwrap() - 0.014).abs() < 1e-9);
    assert!((r.cache_write_per_mtok_usd.unwrap() - 0.175).abs() < 1e-9);
}

#[test]
fn reads_cache_prices_from_the_public_list() {
    let list = parse_public_list(&json!({
        "claude-haiku-4-5": { "mode": "chat", "input_cost_per_token": 1e-6, "output_cost_per_token": 5e-6,
          "cache_read_input_token_cost": 1e-7, "cache_creation_input_token_cost": 1.25e-6 }
    }));
    let haiku = list["claude-haiku-4-5"];
    assert!((haiku.cache_read_per_mtok_usd.unwrap() - 0.1).abs() < 1e-9);
    assert!((haiku.cache_write_per_mtok_usd.unwrap() - 1.25).abs() < 1e-9);
}
