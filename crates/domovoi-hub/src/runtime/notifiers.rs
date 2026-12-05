//! The notifiers of `[notifiers.<name>]`: JSON webhooks and Matrix rooms.

use std::sync::Arc;

use domovoi_config::hub::HubConfig;
use domovoi_core::ports::{Clock, Notifier};

use super::RuntimeError;

/// One notifier per enabled `[notifiers.<name>]`, called `webhook:<name>` or
/// `matrix:<name>`.
pub(super) fn enabled(
    config: &HubConfig,
    clock: &Arc<dyn Clock>,
) -> Result<Vec<Arc<dyn Notifier>>, RuntimeError> {
    let mut built: Vec<Arc<dyn Notifier>> = Vec::new();
    for (name, notifier) in config.notifiers.iter().filter(|(_, n)| n.enabled) {
        built.push(notifier_for(config, name, notifier, clock)?);
    }
    Ok(built)
}

/// The notifier for one `[notifiers.<name>]`, enabled or not.
pub(crate) fn notifier_for(
    config: &HubConfig,
    name: &str,
    notifier: &domovoi_config::hub::NotifierConfig,
    clock: &Arc<dyn Clock>,
) -> Result<Arc<dyn Notifier>, RuntimeError> {
    use domovoi_config::hub::NotifierKind;
    match notifier.kind {
        NotifierKind::Webhook => Ok(Arc::new(json_notifier(config, name, notifier, clock)?)),
        NotifierKind::Matrix => Ok(Arc::new(matrix_notifier(config, name, notifier)?)),
    }
}

/// The notifier `matrix:<name>` for one Matrix `[notifiers.<name>]`.
fn matrix_notifier(
    config: &HubConfig,
    name: &str,
    notifier: &domovoi_config::hub::NotifierConfig,
) -> Result<domovoi_chat::matrix::MatrixNotifier, RuntimeError> {
    use domovoi_chat::matrix::{MatrixNotifier, MatrixSettings};

    let missing = |key: &str| RuntimeError::Chat(format!("notifiers.{name}.{key} is required"));
    let settings = MatrixSettings {
        homeserver: notifier
            .homeserver
            .clone()
            .ok_or_else(|| missing("homeserver"))?,
        access_token: notifier
            .access_token
            .as_ref()
            .map(|token| token.value().clone())
            .ok_or_else(|| missing("access_token"))?,
        room_id: notifier.room_id.clone().ok_or_else(|| missing("room_id"))?,
        timeout: std::time::Duration::from_secs(
            notifier.timeout.as_signed().as_secs().unsigned_abs(),
        ),
        min_severity: notifier.min_severity.map(|s| s.severity()),
        allow_http: notifier.allow_http,
        public_url: config.web.public_url.clone(),
    };
    MatrixNotifier::new(format!("matrix:{name}"), settings)
        .map_err(|err| RuntimeError::Chat(format!("notifiers.{name}: {err}")))
}

/// The notifier `webhook:<name>` for one webhook `[notifiers.<name>]`.
fn json_notifier(
    config: &HubConfig,
    name: &str,
    notifier: &domovoi_config::hub::NotifierConfig,
    clock: &Arc<dyn Clock>,
) -> Result<domovoi_chat::webhook::JsonWebhookNotifier, RuntimeError> {
    use domovoi_chat::webhook::{JsonWebhookNotifier, WebhookAuth, WebhookSettings};
    use domovoi_config::hub::NotifierAuth;

    let key = || {
        notifier
            .secret
            .as_ref()
            .map(|secret| secret.value().clone())
            .ok_or_else(|| RuntimeError::Chat(format!("notifiers.{name}.secret is required")))
    };
    let auth = match notifier.auth {
        NotifierAuth::None => WebhookAuth::None,
        NotifierAuth::Bearer => WebhookAuth::Bearer(key()?),
        NotifierAuth::Hmac => WebhookAuth::Hmac(key()?),
    };
    let url = notifier
        .url
        .as_ref()
        .ok_or_else(|| RuntimeError::Chat(format!("notifiers.{name}.url is required")))?;
    let settings = WebhookSettings {
        url: url.value().clone(),
        auth,
        timeout: std::time::Duration::from_secs(
            notifier.timeout.as_signed().as_secs().unsigned_abs(),
        ),
        min_severity: notifier.min_severity.map(|s| s.severity()),
        allow_http: notifier.allow_http,
        hub_name: config.hub.name.clone(),
        public_url: config.web.public_url.clone(),
    };
    JsonWebhookNotifier::new(format!("webhook:{name}"), settings, clock.clone())
        .map_err(|err| RuntimeError::Chat(format!("notifiers.{name}.url: {err}")))
}
