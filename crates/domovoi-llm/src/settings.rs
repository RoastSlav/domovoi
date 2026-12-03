//! What a provider needs to be built, independent of how it was configured.

use domovoi_core::ports::Usage;
use jiff::SignedDuration;
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::cli::CliPreset;
use crate::pricing::PriceBook;

/// How long the model may stay silent when the caller sets nothing else.
pub const DEFAULT_TIMEOUT: SignedDuration = SignedDuration::from_secs(120);

/// Which adapter talks to the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    /// The Anthropic Messages API.
    Anthropic,
    /// Any server speaking the OpenAI Chat Completions API (Ollama, LM Studio, OpenRouter).
    OpenaiCompatible,
    /// A local coding-agent CLI run in print mode.
    Cli,
}

/// Everything [`build`](crate::build) needs for one provider. The hub fills it from
/// `hub.toml`; the API key stays a [`SecretString`] and prints as redacted.
#[derive(Debug, Clone)]
pub struct ProviderSettings {
    /// Which adapter to build.
    pub kind: ProviderKind,
    /// Model name; required for the HTTP adapters.
    pub model: Option<String>,
    /// API base URL; required for `OpenaiCompatible`, optional for `Anthropic`.
    pub base_url: Option<Url>,
    /// API key; required for `Anthropic`, optional for `OpenaiCompatible`.
    pub api_key: Option<SecretString>,
    /// How to run the CLI; required for `Cli`.
    pub cli: Option<CliPreset>,
    /// The admin's price, used when no price list knows the model and the call reports no
    /// cost of its own.
    pub price: Option<Price>,
    /// The price lists found for this hub, looked up before `price`.
    pub prices: PriceBook,
    /// Longest an HTTP provider may stay silent (the clock restarts with every streamed
    /// chunk), or the total time a CLI run may take.
    pub timeout: SignedDuration,
}

impl ProviderSettings {
    /// Settings for `kind` with nothing else set and the default timeout.
    #[must_use]
    pub fn new(kind: ProviderKind) -> Self {
        Self {
            kind,
            model: None,
            base_url: None,
            api_key: None,
            cli: None,
            price: None,
            prices: PriceBook::default(),
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

/// What a provider charges, in US dollars per million tokens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Price {
    /// Dollars per million input tokens.
    pub input_per_mtok_usd: f64,
    /// Dollars per million output tokens.
    pub output_per_mtok_usd: f64,
    /// Dollars per million prompt tokens read from the provider's cache; the input price
    /// when unknown.
    #[serde(default)]
    pub cache_read_per_mtok_usd: Option<f64>,
    /// Dollars per million prompt tokens written to the provider's cache; the input price
    /// when unknown.
    #[serde(default)]
    pub cache_write_per_mtok_usd: Option<f64>,
}

impl Price {
    /// A price for fresh input and output only, with cached tokens at the input price.
    #[must_use]
    pub fn new(input_per_mtok_usd: f64, output_per_mtok_usd: f64) -> Self {
        Self {
            input_per_mtok_usd,
            output_per_mtok_usd,
            cache_read_per_mtok_usd: None,
            cache_write_per_mtok_usd: None,
        }
    }
}

/// The cost of `usage` in millionths of a dollar, or `None` without a price.
///
/// A dollar per million tokens is exactly one micro-dollar per token, so the price is the
/// per-token cost in micros. Fresh prompt tokens, cache reads, cache writes and output are
/// each charged at their own price; a cache price the provider does not list is the input
/// price.
#[must_use]
pub fn cost_micros(price: Option<&Price>, usage: &Usage) -> Option<u64> {
    let price = price?;
    let read = usage.cache_read_tokens.min(usage.input_tokens);
    let write = usage.cache_write_tokens.min(usage.input_tokens - read);
    let fresh = usage.input_tokens - read - write;
    let input = price.input_per_mtok_usd;
    let micros = f64::from(fresh) * input
        + f64::from(read) * price.cache_read_per_mtok_usd.unwrap_or(input)
        + f64::from(write) * price.cache_write_per_mtok_usd.unwrap_or(input)
        + f64::from(usage.output_tokens) * price.output_per_mtok_usd;
    if !micros.is_finite() || micros < 0.0 {
        return None;
    }
    // `as` saturates, and a cost beyond u64 is not a real bill.
    Some(micros.round() as u64)
}
