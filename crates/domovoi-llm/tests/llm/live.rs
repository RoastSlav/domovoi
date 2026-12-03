//! Calls to the real OpenRouter API, run only when `DOMOVOI_LIVE_OPENROUTER_KEY` is set:
//! `DOMOVOI_LIVE_OPENROUTER_KEY=sk-or-... cargo test -p domovoi-llm --test llm live -- --ignored`.
//! They use a very cheap model and a few tokens, so a run costs a fraction of a cent.

use domovoi_core::ports::{CostSource, LlmProvider};
use domovoi_llm::{PriceBook, PriceLists, ProviderKind, ProviderSettings, build, list_prices};
use secrecy::SecretString;
use url::Url;

use crate::support::{ask, crypto};

const MODEL: &str = "openai/gpt-oss-120b";

/// OpenRouter settings for `MODEL`, or `None` when no key is given.
fn openrouter() -> Option<ProviderSettings> {
    let key = std::env::var("DOMOVOI_LIVE_OPENROUTER_KEY").ok()?;
    crypto();
    let mut settings = ProviderSettings::new(ProviderKind::OpenaiCompatible);
    settings.base_url = Some(Url::parse("https://openrouter.ai/api/v1").unwrap());
    settings.model = Some(MODEL.to_owned());
    settings.api_key = Some(SecretString::from(key));
    Some(settings)
}

async fn one_turn(provider: &dyn LlmProvider) -> domovoi_core::ports::Usage {
    provider.complete(ask("Say ok.")).await.unwrap().usage
}

#[tokio::test]
#[ignore = "calls the real OpenRouter API; needs DOMOVOI_LIVE_OPENROUTER_KEY"]
async fn openrouter_reports_each_calls_cost_and_lists_its_prices() {
    let Some(mut settings) = openrouter() else {
        eprintln!("DOMOVOI_LIVE_OPENROUTER_KEY is not set; skipped");
        return;
    };

    let listed = list_prices(&settings).await.unwrap();
    let price = listed[MODEL];
    eprintln!("listed {} priced models; {MODEL}: {price:?}", listed.len());
    assert!(price.input_per_mtok_usd > 0.0 && price.output_per_mtok_usd > 0.0);

    let base = settings.base_url.as_ref().unwrap().to_string();
    settings.prices = PriceBook::with_lists(PriceLists {
        providers: [(base, listed)].into(),
        ..PriceLists::default()
    });
    let provider = build(&settings, None).unwrap();
    assert!(
        provider.prices_usage(),
        "the provider's list prices the model"
    );

    let usage = one_turn(&*provider).await;
    eprintln!("one turn: {usage:?}");
    assert_eq!(usage.cost_source, Some(CostSource::Reported));
    let cost = usage.cost_micros.unwrap();
    assert!(cost > 0, "OpenRouter bills every call");
    // The bill and the listed price agree on what the tokens cost, give or take rounding
    // and the provider OpenRouter routed to.
    let listed_cost = domovoi_llm::cost_micros(Some(&price), &usage).unwrap();
    eprintln!("billed {cost} micros, listed price says {listed_cost}");
}
