//! Model discovery through the provider's HTTP API.

use std::collections::{BTreeMap, BTreeSet};

use domovoi_core::ports::LlmError;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde_json::Value;

use crate::anthropic::{API_VERSION, DEFAULT_BASE_URL};
use crate::http;
use crate::pricing::parse_provider_list;
use crate::settings::{Price, ProviderKind, ProviderSettings};

#[derive(Deserialize)]
struct WireModels {
    data: Vec<WireModel>,
}

#[derive(Deserialize)]
struct WireModel {
    id: String,
}

/// The request for the provider's model list. CLI providers have no model-list API.
fn models_request(settings: &ProviderSettings) -> Result<reqwest::RequestBuilder, LlmError> {
    let client =
        http::client(settings.timeout).map_err(|e| LlmError::Unavailable(e.to_string()))?;
    let key = settings.api_key.as_ref();
    Ok(match settings.kind {
        ProviderKind::Anthropic => {
            let base = settings
                .base_url
                .as_ref()
                .map_or_else(|| DEFAULT_BASE_URL.to_owned(), ToString::to_string);
            let url = format!("{}/v1/models", base.trim_end_matches('/'));
            client
                .get(url)
                .header("x-api-key", required_key(key)?.expose_secret())
                .header("anthropic-version", API_VERSION)
        }
        ProviderKind::OpenaiCompatible => {
            let base = settings
                .base_url
                .as_ref()
                .ok_or_else(|| LlmError::Unavailable("a base URL is required".to_owned()))?;
            let mut request = client.get(http::endpoint(base, "models"));
            if let Some(key) = key {
                request = request.bearer_auth(key.expose_secret());
            }
            request
        }
        ProviderKind::Cli => {
            return Err(LlmError::Unavailable(
                "CLI providers do not have a model-list API".to_owned(),
            ));
        }
    })
}

/// Lists model IDs available to the configured API key, sorted and deduplicated.
/// CLI providers have no model-list API.
pub async fn list_models(settings: &ProviderSettings) -> Result<Vec<String>, LlmError> {
    let request = models_request(settings)?;
    let response: WireModels = http::send(request, settings.api_key.as_ref()).await?;
    Ok(response
        .data
        .into_iter()
        .map(|model| model.id)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect())
}

fn required_key(key: Option<&SecretString>) -> Result<&SecretString, LlmError> {
    key.ok_or_else(|| LlmError::Unavailable("an API key is required".to_owned()))
}

/// The prices the provider's model list carries, by model id, in dollars per million
/// tokens. Empty for a server whose list has no prices; OpenRouter prices every model.
pub async fn list_prices(settings: &ProviderSettings) -> Result<BTreeMap<String, Price>, LlmError> {
    let request = models_request(settings)?;
    let models: Value = http::send(request, settings.api_key.as_ref()).await?;
    Ok(parse_provider_list(&models))
}
