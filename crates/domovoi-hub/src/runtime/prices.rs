//! Finding what the configured models cost, and keeping those prices fresh.
//!
//! The book is filled from each OpenAI-compatible server's own model list (OpenRouter prices
//! every model) and from the public LiteLLM list, saved between restarts and refreshed once
//! a day. Adapters look their model up in it at call time; a cost the call reports itself
//! comes first and the admin's price last.

use std::sync::Arc;

use domovoi_config::hub::HubConfig;
use domovoi_core::ports::{Clock, CostSource, SettingsRepo};
use domovoi_llm::{PriceBook, PriceLists, PriceTag, ProviderKind, ProviderSettings};
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use super::every::every;

/// The settings key the lists are saved under.
const PRICES_KEY: &str = "price_lists";

/// How often the lists are fetched again.
const REFRESH: SignedDuration = SignedDuration::from_hours(24);

/// The lists as saved, with when they were fetched.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Saved {
    fetched_at: Option<Timestamp>,
    lists: PriceLists,
}

/// One configured model and what it costs now.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelPrice {
    /// `primary` or `secondary`.
    pub slot: &'static str,
    /// The model name, or `None` for a CLI that picks its own.
    pub model: Option<String>,
    /// The price a turn is charged, and its source; `None` when nothing knows it.
    pub price: Option<PriceTag>,
}

/// The hub's price book with the configuration it is refreshed for. Cloning shares the book.
#[derive(Clone)]
pub struct PriceWatch {
    book: PriceBook,
    store: Arc<dyn SettingsRepo>,
    /// Each configured model, by slot, fallback models included.
    models: Vec<(&'static str, ProviderSettings)>,
    /// Whether the public list may be downloaded.
    public: bool,
    /// Where the public list is downloaded from.
    public_url: String,
}

impl PriceWatch {
    /// A watch over `config`'s models with an empty book.
    pub fn new(config: &HubConfig, store: Arc<dyn SettingsRepo>) -> Self {
        let slots = [
            ("primary", config.llm.primary.as_ref()),
            ("secondary", config.llm.secondary.as_ref()),
        ];
        let models = slots
            .into_iter()
            .filter_map(|(slot, provider)| provider.map(|provider| (slot, provider)))
            .flat_map(|(slot, provider)| {
                let base = super::settings::provider(provider);
                let fallbacks = provider.fallback_models.iter().map(move |model| {
                    let mut settings = base.clone();
                    settings.model = Some(model.clone());
                    (slot, settings)
                });
                std::iter::once((slot, super::settings::provider(provider))).chain(fallbacks)
            })
            .collect();
        Self {
            book: PriceBook::default(),
            store,
            models,
            public: config.llm.public_prices,
            public_url: domovoi_llm::PUBLIC_PRICES_URL.to_owned(),
        }
    }

    /// A watch over `config`'s models, holding the lists the previous run saved.
    pub async fn load(config: &HubConfig, store: Arc<dyn SettingsRepo>) -> Self {
        let watch = Self::new(config, store);
        watch.book.replace(watch.saved().await.lists);
        watch
    }

    /// The same watch downloading the public list from `url`, for tests.
    #[must_use]
    pub fn with_public_url(mut self, url: &str) -> Self {
        self.public_url = url.to_owned();
        self
    }

    /// The book adapters price their turns from.
    pub fn book(&self) -> PriceBook {
        self.book.clone()
    }

    /// What each configured model costs now: its price list entry, else the admin's price.
    pub fn current(&self) -> Vec<ModelPrice> {
        self.models
            .iter()
            .map(|(slot, settings)| ModelPrice {
                slot,
                model: settings.model.clone(),
                price: settings
                    .model
                    .as_deref()
                    .and_then(|model| {
                        self.book
                            .find(settings.kind, base(settings).as_deref(), model)
                    })
                    .or_else(|| {
                        settings.price.map(|price| PriceTag {
                            price,
                            source: CostSource::Manual,
                        })
                    }),
            })
            .collect()
    }

    /// Whether the public list is downloaded.
    pub fn public(&self) -> bool {
        self.public
    }

    /// Fetches every list again. A list that cannot be fetched keeps its last copy, so an
    /// offline hub goes on pricing with what it had.
    pub async fn refresh(&self, now: Timestamp) {
        let previous = self.book.lists();
        let mut lists = PriceLists::default();
        for (_, settings) in &self.models {
            let Some(base) = base(settings) else { continue };
            if settings.kind != ProviderKind::OpenaiCompatible
                || lists.providers.contains_key(&base)
            {
                continue;
            }
            match domovoi_llm::list_prices(settings).await {
                Ok(found) if !found.is_empty() => {
                    lists.providers.insert(base, found);
                }
                Ok(_) => {}
                Err(err) => {
                    tracing::debug!(%err, "could not read the provider's prices");
                    if let Some(kept) = previous.providers.get(&base) {
                        lists.providers.insert(base, kept.clone());
                    }
                }
            }
        }
        if self.public {
            lists.public = match domovoi_llm::fetch_public_list(&self.public_url).await {
                Ok(found) if !found.is_empty() => found,
                Ok(_) => previous.public,
                Err(err) => {
                    tracing::debug!(%err, "could not download the public price list");
                    previous.public
                }
            };
        }
        self.book.replace(lists.clone());
        let saved = Saved {
            fetched_at: Some(now),
            lists,
        };
        if let Ok(value) = serde_json::to_value(&saved)
            && let Err(err) = self.store.set(PRICES_KEY, &value).await
        {
            tracing::warn!(%err, "could not save the price lists");
        }
    }

    /// Refreshes once a day while the hub runs, and at once when the saved lists are a day
    /// old or miss a configured server or the public list. `None` when no model is set.
    pub(crate) fn spawn(
        self,
        clock: Arc<dyn Clock>,
        shutdown: CancellationToken,
    ) -> Option<JoinHandle<()>> {
        if self.models.is_empty() {
            return None;
        }
        Some(tokio::spawn(async move {
            let saved = self.saved().await;
            let missing = self.models.iter().any(|(_, settings)| {
                settings.kind == ProviderKind::OpenaiCompatible
                    && base(settings).is_some_and(|base| !saved.lists.providers.contains_key(&base))
            }) || (self.public && saved.lists.public.is_empty());
            if let Some(due) = saved.fetched_at.and_then(|at| at.checked_add(REFRESH).ok())
                && !missing
            {
                tokio::select! {
                    () = shutdown.cancelled() => return,
                    () = clock.sleep_until(due) => {}
                }
            }
            let tick = clock.clone();
            every(clock, REFRESH, shutdown, move || {
                let watch = self.clone();
                let now = tick.now();
                async move { watch.refresh(now).await }
            })
            .await;
        }))
    }

    /// The lists the previous run saved; empty when there are none or they do not read.
    async fn saved(&self) -> Saved {
        match self.store.get(PRICES_KEY).await {
            Ok(Some(value)) => serde_json::from_value(value)
                .map_err(|err| tracing::debug!(%err, "could not read the saved price lists"))
                .unwrap_or_default(),
            Ok(None) => Saved::default(),
            Err(err) => {
                tracing::debug!(%err, "could not load the saved price lists");
                Saved::default()
            }
        }
    }
}

/// The key a server's list is kept under: its base URL as the adapter spells it.
fn base(settings: &ProviderSettings) -> Option<String> {
    settings.base_url.as_ref().map(ToString::to_string)
}
