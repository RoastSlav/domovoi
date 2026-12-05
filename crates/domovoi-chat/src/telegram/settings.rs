//! What the Telegram gateway needs besides its token.

use url::Url;

/// Where the Bot API lives unless told otherwise.
pub const DEFAULT_API_BASE: &str = "https://api.telegram.org";

/// The chat incidents go to, and the web UI cards link to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramSettings {
    /// The chat cards are posted in: a positive id for a private chat, a negative one for a
    /// group or supergroup.
    pub chat_id: i64,
    /// The hub's public web address. Card titles link to `/incidents/<id>` under it, and
    /// destructive actions link to it for approval.
    pub web_base: Url,
    /// The Bot API address; `None` means [`DEFAULT_API_BASE`]. Only tests set it.
    pub api_base: Option<Url>,
}

impl TelegramSettings {
    /// Settings for `chat_id` using the real Bot API.
    #[must_use]
    pub fn new(chat_id: i64, web_base: Url) -> Self {
        Self {
            chat_id,
            web_base,
            api_base: None,
        }
    }

    /// The web page of `incident`.
    #[must_use]
    pub fn incident_url(&self, incident: domovoi_core::IncidentId) -> String {
        format!(
            "{}/incidents/{incident}",
            self.web_base.as_str().trim_end_matches('/')
        )
    }

    /// The incident a card's title link points at, if it is one of ours.
    #[must_use]
    pub fn incident_of_url(&self, url: &str) -> Option<domovoi_core::IncidentId> {
        let base = format!(
            "{}/incidents/",
            self.web_base.as_str().trim_end_matches('/')
        );
        url.strip_prefix(&base)?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incident_links_round_trip() {
        let settings =
            TelegramSettings::new(-1001, Url::parse("https://domovoi.example.net/").unwrap());
        let incident = domovoi_core::IncidentId::new();
        let url = settings.incident_url(incident);
        assert_eq!(
            url,
            format!("https://domovoi.example.net/incidents/{incident}")
        );
        assert_eq!(settings.incident_of_url(&url), Some(incident));
        assert_eq!(
            settings.incident_of_url("https://elsewhere.example/incidents/x"),
            None
        );
    }

    #[test]
    fn the_default_api_is_telegrams() {
        let settings = TelegramSettings::new(1, Url::parse("https://h.example").unwrap());
        assert_eq!(settings.api_base, None);
        assert!(DEFAULT_API_BASE.starts_with("https://api.telegram.org"));
    }
}
