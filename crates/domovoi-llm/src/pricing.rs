//! What each model costs, from the strongest source that knows it.
//!
//! A call that reports its own cost needs none of this. For the rest, a [`PriceBook`] holds
//! the prices the hub found: each OpenAI-compatible server's own model list (OpenRouter puts
//! a price on every model) and the public LiteLLM price list. An adapter looks its model up
//! there at call time, so a model switched at runtime is priced too, and falls back to the
//! price an admin set for the provider.

use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError, RwLock};

use domovoi_core::ports::{CostSource, LlmError};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::http;
use crate::settings::{Price, ProviderKind};

/// Where the hub downloads the public price list: LiteLLM's, kept up to date by its
/// community and covering the Anthropic and OpenAI APIs, which publish no prices of their own.
pub const PUBLIC_PRICES_URL: &str =
    "https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json";

/// A price and where it came from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceTag {
    /// Dollars per million tokens in and out.
    pub price: Price,
    /// The source that knew it.
    pub source: CostSource,
}

/// Every price list the hub found, as kept between restarts.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PriceLists {
    /// Each OpenAI-compatible server's own prices, by its base URL, then by model id.
    #[serde(default)]
    pub providers: BTreeMap<String, BTreeMap<String, Price>>,
    /// The public list, by model name as LiteLLM spells it.
    #[serde(default)]
    pub public: BTreeMap<String, Price>,
}

/// The price lists one hub shares between its adapters, its refresh job and its API. Cloning
/// shares the same lists.
#[derive(Debug, Clone, Default)]
pub struct PriceBook {
    lists: Arc<RwLock<PriceLists>>,
}

impl PriceBook {
    /// A book holding `lists`, such as the ones saved by the previous run.
    #[must_use]
    pub fn with_lists(lists: PriceLists) -> Self {
        Self {
            lists: Arc::new(RwLock::new(lists)),
        }
    }

    /// A copy of every list, to save or show.
    #[must_use]
    pub fn lists(&self) -> PriceLists {
        self.lists
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Replaces every list at once.
    pub fn replace(&self, lists: PriceLists) {
        *self.lists.write().unwrap_or_else(PoisonError::into_inner) = lists;
    }

    /// The price of `model` from the strongest list that knows it: the server's own list
    /// at `base_url`, then the public list.
    #[must_use]
    pub fn find(
        &self,
        kind: ProviderKind,
        base_url: Option<&str>,
        model: &str,
    ) -> Option<PriceTag> {
        let lists = self.lists.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(price) = base_url
            .and_then(|base| lists.providers.get(base))
            .and_then(|models| models.get(model))
        {
            return Some(PriceTag {
                price: *price,
                source: CostSource::ProviderList,
            });
        }
        public_names(kind, base_url, model)
            .iter()
            .find_map(|name| lists.public.get(name))
            .map(|price| PriceTag {
                price: *price,
                source: CostSource::PublicList,
            })
    }
}

/// The names LiteLLM may list `model` under, most specific first. OpenRouter models are
/// listed as `openrouter/<id>`; other ids may carry a vendor prefix LiteLLM leaves out.
fn public_names(kind: ProviderKind, base_url: Option<&str>, model: &str) -> Vec<String> {
    let model = model.trim().to_ascii_lowercase();
    let mut names = Vec::new();
    if base_url.is_some_and(|base| base.contains("openrouter.ai")) {
        names.push(format!("openrouter/{model}"));
    }
    if kind == ProviderKind::Anthropic {
        names.push(format!("anthropic/{model}"));
    }
    names.push(model.clone());
    if let Some((_, bare)) = model.rsplit_once('/') {
        names.push(bare.to_owned());
    }
    names
}

/// What one adapter needs to price its turns: the shared book, where it sends requests,
/// its model, and the admin's price as the last resort.
#[derive(Debug, Clone)]
pub(crate) struct Pricing {
    book: PriceBook,
    kind: ProviderKind,
    base_url: Option<String>,
    model: Option<String>,
    manual: Option<Price>,
}

impl Pricing {
    /// Pricing from `manual` alone, until a book is attached.
    pub(crate) fn new(
        kind: ProviderKind,
        base_url: Option<String>,
        model: Option<String>,
        manual: Option<Price>,
    ) -> Self {
        Self {
            book: PriceBook::default(),
            kind,
            base_url,
            model,
            manual,
        }
    }

    /// The same pricing, looking models up in `book` first.
    pub(crate) fn with_book(mut self, book: PriceBook) -> Self {
        self.book = book;
        self
    }

    /// The price to charge a turn now, if any source knows one.
    pub(crate) fn current(&self) -> Option<PriceTag> {
        self.model
            .as_deref()
            .and_then(|model| self.book.find(self.kind, self.base_url.as_deref(), model))
            .or_else(|| {
                self.manual.map(|price| PriceTag {
                    price,
                    source: CostSource::Manual,
                })
            })
    }
}

/// A per-token dollar amount, as a JSON string or number, in dollars per million tokens.
/// Negative amounts mark routers whose price depends on the model they pick, so they are
/// no price at all.
fn per_mtok(value: Option<&Value>) -> Option<f64> {
    let per_token = match value? {
        Value::String(text) => text.trim().parse::<f64>().ok()?,
        Value::Number(number) => number.as_f64()?,
        _ => return None,
    };
    (per_token.is_finite() && per_token >= 0.0).then_some(per_token * 1_000_000.0)
}

/// The prices in a server's model list, by model id, in the shapes gateways use, all in
/// dollars per token:
///
/// - OpenRouter: `pricing.prompt`, `pricing.completion`, `pricing.input_cache_read`,
///   `pricing.input_cache_write`;
/// - Vercel AI Gateway: `pricing.input`, `pricing.output` and the same cache keys;
/// - Requesty: `input_price`, `output_price`, `cached_price` (reads), `caching_price` (writes).
///
/// Models without both an input and an output price are left out, as is any server whose
/// list has no prices.
#[must_use]
pub fn parse_provider_list(models: &Value) -> BTreeMap<String, Price> {
    let Some(data) = models.get("data").and_then(Value::as_array) else {
        return BTreeMap::new();
    };
    data.iter()
        .filter_map(|model| {
            let id = model.get("id")?.as_str()?;
            Some((id.to_owned(), listed_price(model)?))
        })
        .collect()
}

/// One model's price in any of the shapes [`parse_provider_list`] reads.
fn listed_price(model: &Value) -> Option<Price> {
    if let Some(pricing) = model.get("pricing").filter(|p| p.is_object()) {
        let input = per_mtok(pricing.get("prompt")).or_else(|| per_mtok(pricing.get("input")));
        let output =
            per_mtok(pricing.get("completion")).or_else(|| per_mtok(pricing.get("output")));
        return Some(Price {
            input_per_mtok_usd: input?,
            output_per_mtok_usd: output?,
            cache_read_per_mtok_usd: per_mtok(pricing.get("input_cache_read")),
            cache_write_per_mtok_usd: per_mtok(pricing.get("input_cache_write")),
        });
    }
    Some(Price {
        input_per_mtok_usd: per_mtok(model.get("input_price"))?,
        output_per_mtok_usd: per_mtok(model.get("output_price"))?,
        cache_read_per_mtok_usd: per_mtok(model.get("cached_price")),
        cache_write_per_mtok_usd: per_mtok(model.get("caching_price")),
    })
}

/// The chat models in LiteLLM's price list, by lowercase name, with cache prices from
/// `cache_read_input_token_cost` and `cache_creation_input_token_cost`. Entries for embeddings,
/// images and audio, and the list's own example entry, are left out.
#[must_use]
pub fn parse_public_list(list: &Value) -> BTreeMap<String, Price> {
    let Some(entries) = list.as_object() else {
        return BTreeMap::new();
    };
    entries
        .iter()
        .filter(|(name, _)| name.as_str() != "sample_spec")
        .filter(|(_, entry)| {
            entry
                .get("mode")
                .and_then(Value::as_str)
                .is_none_or(|mode| matches!(mode, "chat" | "responses" | "completion"))
        })
        .filter_map(|(name, entry)| {
            Some((
                name.to_ascii_lowercase(),
                Price {
                    input_per_mtok_usd: per_mtok(entry.get("input_cost_per_token"))?,
                    output_per_mtok_usd: per_mtok(entry.get("output_cost_per_token"))?,
                    cache_read_per_mtok_usd: per_mtok(entry.get("cache_read_input_token_cost")),
                    cache_write_per_mtok_usd: per_mtok(
                        entry.get("cache_creation_input_token_cost"),
                    ),
                },
            ))
        })
        .collect()
}

/// Downloads the public price list from `url` and reads its chat models.
pub async fn fetch_public_list(url: &str) -> Result<BTreeMap<String, Price>, LlmError> {
    let client = http::client(crate::DEFAULT_TIMEOUT)
        .map_err(|err| LlmError::Unavailable(err.to_string()))?;
    let list: Value = http::send(client.get(url), None).await?;
    Ok(parse_public_list(&list))
}

#[cfg(test)]
mod tests;
