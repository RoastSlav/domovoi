use std::collections::BTreeMap;

use domovoi_core::ports::{CostSource, Usage};
use domovoi_llm::{Price, PriceBook, PriceLists, build, cost_micros};
use serde_json::json;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::support::{anthropic, ask, openai};

const PRICE: Price = Price {
    input_per_mtok_usd: 3.0,
    output_per_mtok_usd: 15.0,
    cache_read_per_mtok_usd: None,
    cache_write_per_mtok_usd: None,
};

#[tokio::test]
async fn cost_is_computed_only_with_configured_prices() {
    let usage = Usage {
        input_tokens: 1000,
        output_tokens: 200,
        cost_micros: None,
        source: domovoi_core::ports::UsageSource::Reported,
        cost_source: None,
        cache_read_tokens: 0,
        cache_write_tokens: 0,
    };
    assert_eq!(cost_micros(None, &usage), None);
    assert_eq!(cost_micros(Some(&PRICE), &usage), Some(6000));

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "content": [{"type": "text", "text": "ok"}],
            "stop_reason": "end_turn",
            "usage": {"input_tokens": 1000, "output_tokens": 200}
        })))
        .mount(&server)
        .await;
    let unpriced = build(&anthropic(&server.uri()), None).unwrap();
    assert_eq!(
        unpriced.complete(ask("x")).await.unwrap().usage.cost_micros,
        None
    );
    let mut priced = anthropic(&server.uri());
    priced.price = Some(PRICE);
    let priced = build(&priced, None).unwrap();
    assert_eq!(
        priced.complete(ask("x")).await.unwrap().usage.cost_micros,
        Some(6000)
    );

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 1000, "completion_tokens": 200}
        })))
        .mount(&server)
        .await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(PRICE);
    let response = build(&settings, None)
        .unwrap()
        .complete(ask("x"))
        .await
        .unwrap();
    assert_eq!(response.usage.cost_micros, Some(6000));
}

/// An OpenAI-compatible server answering one turn with `usage`.
async fn openai_answering(usage: serde_json::Value) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}],
            "usage": usage
        })))
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn a_cost_the_provider_reports_wins_over_every_price() {
    let server =
        openai_answering(json!({"prompt_tokens": 1000, "completion_tokens": 200, "cost": 0.0042}))
            .await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(PRICE);
    let usage = build(&settings, None)
        .unwrap()
        .complete(ask("x"))
        .await
        .unwrap()
        .usage;
    assert_eq!(
        (usage.cost_micros, usage.cost_source),
        (Some(4_200), Some(CostSource::Reported)),
        "OpenRouter's usage.cost is the bill, not the admin's price"
    );
}

#[tokio::test]
async fn a_price_list_prices_a_model_before_the_admins_price() {
    let server = openai_answering(json!({"prompt_tokens": 1000, "completion_tokens": 200})).await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(PRICE);
    settings.prices = PriceBook::with_lists(PriceLists {
        public: BTreeMap::from([(
            "llama3".to_owned(),
            Price {
                input_per_mtok_usd: 1.0,
                output_per_mtok_usd: 5.0,
                cache_read_per_mtok_usd: None,
                cache_write_per_mtok_usd: None,
            },
        )]),
        ..PriceLists::default()
    });
    let provider = build(&settings, None).unwrap();
    assert!(provider.prices_usage());
    let usage = provider.complete(ask("x")).await.unwrap().usage;
    assert_eq!(
        (usage.cost_micros, usage.cost_source),
        (Some(2_000), Some(CostSource::PublicList))
    );

    settings.prices = PriceBook::default();
    let usage = build(&settings, None)
        .unwrap()
        .complete(ask("x"))
        .await
        .unwrap()
        .usage;
    assert_eq!(
        (usage.cost_micros, usage.cost_source),
        (Some(6_000), Some(CostSource::Manual)),
        "the admin's price is the fallback when no list knows the model"
    );
}

const CACHED: Price = Price {
    input_per_mtok_usd: 3.0,
    output_per_mtok_usd: 15.0,
    cache_read_per_mtok_usd: Some(0.3),
    cache_write_per_mtok_usd: Some(3.75),
};

#[test]
fn cached_prompt_tokens_are_charged_at_their_own_prices() {
    let usage = Usage {
        input_tokens: 1_000,
        output_tokens: 100,
        cache_read_tokens: 600,
        cache_write_tokens: 200,
        ..Usage::default()
    };
    // 200 fresh at $3, 600 read at $0.30, 200 written at $3.75, 100 out at $15 per million.
    assert_eq!(
        cost_micros(Some(&CACHED), &usage),
        Some(600 + 180 + 750 + 1_500)
    );
    assert_eq!(
        cost_micros(Some(&PRICE), &usage),
        Some(3_000 + 1_500),
        "without cache prices, cached tokens cost what fresh input costs"
    );
}

#[tokio::test]
async fn anthropic_cache_tokens_are_added_to_the_prompt_and_priced_apart() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "content": [{"type": "text", "text": "ok"}],
            "stop_reason": "end_turn",
            "usage": {"input_tokens": 200, "output_tokens": 100,
                      "cache_read_input_tokens": 600, "cache_creation_input_tokens": 200}
        })))
        .mount(&server)
        .await;
    let mut settings = anthropic(&server.uri());
    settings.price = Some(CACHED);
    let usage = build(&settings, None)
        .unwrap()
        .complete(ask("x"))
        .await
        .unwrap()
        .usage;
    assert_eq!(
        (
            usage.input_tokens,
            usage.cache_read_tokens,
            usage.cache_write_tokens
        ),
        (1_000, 600, 200),
        "Anthropic counts cached tokens apart from input_tokens"
    );
    assert_eq!(usage.cost_micros, Some(3_030));
}

#[tokio::test]
async fn openai_cached_tokens_are_part_of_the_prompt_and_priced_apart() {
    let server = openai_answering(json!({
        "prompt_tokens": 1_000, "completion_tokens": 100,
        "prompt_tokens_details": {"cached_tokens": 600, "cache_write_tokens": 200}
    }))
    .await;
    let mut settings = openai(&server.uri(), false);
    settings.price = Some(CACHED);
    let usage = build(&settings, None)
        .unwrap()
        .complete(ask("x"))
        .await
        .unwrap()
        .usage;
    assert_eq!(
        (
            usage.input_tokens,
            usage.cache_read_tokens,
            usage.cache_write_tokens
        ),
        (1_000, 600, 200)
    );
    assert_eq!(usage.cost_micros, Some(3_030));
}

#[tokio::test]
async fn a_litellm_proxy_cost_header_is_the_calls_cost() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("x-litellm-response-cost", "0.0125")
                .set_body_json(json!({
                    "choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}],
                    "usage": {"prompt_tokens": 1000, "completion_tokens": 200}
                })),
        )
        .mount(&server)
        .await;
    let usage = build(&openai(&server.uri(), false), None)
        .unwrap()
        .complete(ask("x"))
        .await
        .unwrap()
        .usage;
    assert_eq!(
        (usage.cost_micros, usage.cost_source),
        (Some(12_500), Some(CostSource::Reported))
    );
}
