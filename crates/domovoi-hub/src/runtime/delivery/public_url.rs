//! The one-time finding about an unset web address: cards and summaries link to it.

use std::sync::atomic::Ordering;

use domovoi_core::ports::{AdvisoryRepo, StoreError};
use domovoi_core::{Advisory, AdvisoryKind};
use domovoi_engine::advisories::advisory_id;

use super::Delivery;

impl Delivery {
    /// On the first delivery after the hub starts, raises an advisory when someone is notified
    /// but the web address is not set (links in cards then point at `127.0.0.1`), and clears
    /// it when the address is set. It runs once per start, so a person who dismissed it is
    /// not asked again until the hub restarts.
    pub(super) async fn note_public_url(&self) {
        if self.url_checked.swap(true, Ordering::Relaxed) {
            return;
        }
        let id = advisory_id(AdvisoryKind::PublicUrlUnset, None, "");
        let now = self.clock.now();
        if self.config.web.public_url.is_some() {
            match self.store.resolve(id, now).await {
                Ok(()) | Err(StoreError::NotFound) => {}
                Err(err) => tracing::warn!(%err, "could not clear the public URL finding"),
            }
            return;
        }
        if self.notifiers.is_empty() && self.gateways.is_empty() {
            return;
        }
        let advisory = Advisory {
            id,
            kind: AdvisoryKind::PublicUrlUnset,
            host: None,
            title: "public_url is not set: links in cards point at 127.0.0.1".to_owned(),
            detail: "Cards and summaries link to the web UI at 127.0.0.1, which only this machine \
                     can open. Set the web address in Settings, or DOMOVOI_WEB__PUBLIC_URL."
                .to_owned(),
            created_at: now,
            resolved_at: None,
        };
        if let Err(err) = self.store.upsert(&advisory).await {
            tracing::warn!(%err, "could not record the public URL finding");
        }
    }
}
