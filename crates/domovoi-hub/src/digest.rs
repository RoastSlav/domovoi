//! Shared digest assembly for the API, chat commands and the scheduler.

use std::sync::Arc;

use domovoi_config::HubConfig;
use domovoi_core::HostDigest;
use domovoi_core::ports::{
    AdvisoryRepo, Clock, HostRepo, IncidentFilter, IncidentRepo, MetricSampleRepo, Page, StoreError,
};
use domovoi_engine::digest::{DigestInputs, build_digest};
use jiff::SignedDuration;

/// Days of facts before today that trends are computed from.
pub(crate) const HISTORY_DAYS: i64 = 14;

/// The repositories and configuration used to render a digest.
pub(crate) struct DigestDeps {
    pub(crate) config: Arc<HubConfig>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) hosts: Arc<dyn HostRepo>,
    pub(crate) facts: Arc<dyn MetricSampleRepo>,
    pub(crate) incidents: Arc<dyn IncidentRepo>,
    pub(crate) advisories: Arc<dyn AdvisoryRepo>,
}

/// A rendered digest and the local date it covers.
pub(crate) struct RenderedDigest {
    pub(crate) date: String,
    pub(crate) markdown: String,
    /// The per-host parts the Markdown is made from.
    pub(crate) hosts: Vec<HostDigest>,
}

/// Why a digest could not be assembled.
#[derive(Debug, thiserror::Error)]
pub(crate) enum DigestError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("could not find the start of the local digest day: {0}")]
    DayStart(String),
}

pub(crate) async fn build(deps: &DigestDeps) -> Result<RenderedDigest, DigestError> {
    let tz = deps.config.hub.timezone.zone().clone();
    let now = deps.clock.now();
    let date = now.to_zoned_datetime(tz.clone()).date();
    let start = date
        .to_zoned_datetime(tz.clone())
        .map_err(|err| DigestError::DayStart(err.to_string()))?
        .timestamp();
    let history_start = start
        .checked_sub(SignedDuration::from_hours(24 * HISTORY_DAYS))
        .unwrap_or(start);
    let hosts = deps.hosts.list_hosts().await?;
    let mut facts_today = Vec::new();
    let mut facts_history = Vec::new();
    for host in &hosts {
        facts_today.extend(deps.facts.list(host.id, start, now).await?);
        facts_history.extend(deps.facts.list(host.id, history_start, start).await?);
    }
    let active = IncidentFilter {
        active: Some(true),
        ..IncidentFilter::default()
    };
    let open_incidents = deps
        .incidents
        .list(&active, &Page::first(Page::MAX_LIMIT))
        .await?
        .items;
    let advisories = deps.advisories.list_open().await?;
    let digest = build_digest(&DigestInputs {
        date,
        hosts: &hosts,
        facts_today: &facts_today,
        facts_history: &facts_history,
        open_incidents: &open_incidents,
        advisories: &advisories,
        tz: &tz,
        now,
    });
    let mut markdown = domovoi_engine::render::digest(&digest);
    markdown.push_str(&unreviewed_section(deps, &hosts, now).await?);
    Ok(RenderedDigest {
        date: date.to_string(),
        markdown,
        hosts: digest.hosts,
    })
}

/// The findings of a host's first scan that have waited more than a day for a decision, one
/// line per host, so a finding nobody looked at comes back in every digest until somebody
/// does. Empty when there are none.
async fn unreviewed_section(
    deps: &DigestDeps,
    hosts: &[domovoi_core::Host],
    now: jiff::Timestamp,
) -> Result<String, StoreError> {
    let web = deps
        .config
        .web
        .public_url
        .as_ref()
        .map(|url| url.to_string().trim_end_matches('/').to_owned());
    let mut lines = String::new();
    for host in hosts {
        let overdue = crate::services::first_scan::overdue(&*deps.incidents, host.id, now).await?;
        if overdue.is_empty() {
            continue;
        }
        let titles: Vec<&str> = overdue
            .iter()
            .take(5)
            .map(|finding| finding.incident.title())
            .collect();
        let more = overdue.len().saturating_sub(titles.len());
        let link = web
            .as_ref()
            .map(|base| format!(" ({base}/hosts/{}/review)", host.name))
            .unwrap_or_default();
        let many = overdue.len() != 1;
        lines.push_str(&format!(
            "- {}: {} finding{} from its first scan still need{} your review{link}: {}{}\n",
            host.name,
            overdue.len(),
            if many { "s" } else { "" },
            if many { "" } else { "s" },
            titles.join("; "),
            if more > 0 {
                format!("; and {more} more")
            } else {
                String::new()
            },
        ));
    }
    if lines.is_empty() {
        return Ok(lines);
    }
    Ok(format!(
        "\n## Waiting for your review since the first scan\n{lines}"
    ))
}
