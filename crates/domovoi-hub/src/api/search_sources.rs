//! Where search candidates come from: one function per kind, each turning stored records
//! into a [`Doc`] for the ranking and the hit to return if it ranks. Recent records are read
//! whole so a half-typed word finds them; the stores' own full-text searches add older
//! records by whole words. Knowledge and configuration live in `search_sources_more`.

use std::collections::{BTreeMap, BTreeSet};

use domovoi_core::experience::{ExperienceQuery, ExperienceScope, ResolutionSummary};
use domovoi_core::knowledge::Fact;
use domovoi_core::ports::{IncidentFilter, OperationFilter, Page};
use domovoi_core::{Host, HostId, Incident, IncidentStatus, Operation, OperationStatus, Severity};
use jiff::Timestamp;

use super::dto_search::SearchHitDto;
use super::error::ApiError;
use super::search_rank::Doc;
use super::{ApiState, MAX_PAGE};

/// How many store full-text hits each kind adds.
pub(super) const STORE_HITS: u16 = 50;

/// What every source needs to know about the search.
pub(super) struct Context {
    /// The search text as typed.
    pub text: String,
    /// The one host searched, if the search was narrowed to one.
    pub host: Option<Host>,
    /// Every host's name by id.
    pub names: BTreeMap<HostId, String>,
    /// Now.
    pub now: Timestamp,
}

impl Context {
    pub(super) fn name(&self, host: HostId) -> String {
        self.names.get(&host).cloned().unwrap_or_default()
    }

    pub(super) fn host_id(&self) -> Option<HostId> {
        self.host.as_ref().map(|h| h.id)
    }
}

/// One candidate: what the ranking reads and what the answer shows.
pub(super) struct Found {
    /// The ranking's view.
    pub doc: Doc,
    /// The hit, without its score and marks yet.
    pub hit: SearchHitDto,
    /// A fact to read with its version once it is among the returned hits.
    pub fact: Option<Fact>,
    /// Candidates with the same key are repeats of one another (an incident that comes back
    /// every week); later ones rank lower.
    pub repeat_key: Option<String>,
}

pub(super) fn hit(kind: &str, id: String, title: &str) -> SearchHitDto {
    SearchHitDto {
        kind: kind.to_owned(),
        id,
        title: title.to_owned(),
        detail: None,
        snippet: None,
        title_marks: Vec::new(),
        snippet_marks: Vec::new(),
        host: None,
        state: None,
        at: None,
        version: None,
        fact: None,
        rule: None,
        score: 0.0,
    }
}

fn store(context: &'static str) -> impl FnOnce(domovoi_core::ports::StoreError) -> ApiError {
    move |err| ApiError::internal(context, err)
}

pub(super) fn page() -> Page {
    Page {
        cursor: None,
        limit: MAX_PAGE,
    }
}

/// Hosts: by name, labels and kind; online and offline are state words.
pub(super) async fn hosts(state: &ApiState, ctx: &Context) -> Result<Vec<Found>, ApiError> {
    let hosts = match &ctx.host {
        Some(host) => vec![host.clone()],
        None => state.deps.hosts.list_hosts().await?,
    };
    let mut out = Vec::with_capacity(hosts.len());
    for host in hosts {
        let status = state.services().hosts.status(&host).await?;
        let online = if status.connected {
            "online"
        } else {
            "offline"
        };
        let labels: Vec<String> = host
            .labels
            .iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect();
        let mut found = hit("host", host.name.to_string(), host.name.as_str());
        found.state = Some(online.to_owned());
        found.at = status.last_seen;
        found.detail = (status.open_incidents > 0).then(|| match status.open_incidents {
            1 => "1 open incident".to_owned(),
            n => format!("{n} open incidents"),
        });
        let prior = match (status.connected, status.open_incidents) {
            (false, _) => 0.5,
            (true, 0) => 0.3,
            (true, _) => 0.45,
        };
        out.push(Found {
            doc: Doc {
                kind: "host",
                title: host.name.to_string(),
                keys: labels.join(" "),
                context: format!("host server machine {online} {:?}", status.kind).to_lowercase(),
                prior,
                ..Doc::default()
            },
            hit: found,
            fact: None,
            repeat_key: None,
        });
    }
    Ok(out)
}

fn severity_word(severity: Severity) -> &'static str {
    match severity {
        Severity::Info => "info",
        Severity::Warning => "warning",
        Severity::Critical => "critical",
    }
}

fn incident(ctx: &Context, incident: &Incident, store_hit: bool) -> Found {
    let status = incident.status();
    let host = ctx.name(incident.host());
    let severity = severity_word(incident.severity());
    let prior = match (&status, incident.severity()) {
        (IncidentStatus::Open, Severity::Critical) => 1.0,
        (IncidentStatus::Open, _) => 0.7,
        (IncidentStatus::Pending | IncidentStatus::Acked, _) => 0.4,
        (IncidentStatus::Muted { .. }, _) => 0.1,
        (IncidentStatus::Resolved, _) => 0.0,
    };
    let active = !matches!(status, IncidentStatus::Resolved);
    let mut found = hit("incident", incident.id().to_string(), incident.title());
    found.host = Some(host.clone());
    found.state = Some(status.name().to_owned());
    found.at = Some(incident.last_firing_at());
    found.detail = Some(severity.to_owned());
    let target = incident
        .target()
        .map(ToString::to_string)
        .unwrap_or_default();
    Found {
        doc: Doc {
            kind: "incident",
            title: incident.title().to_owned(),
            keys: format!("{} {target}", incident.check()),
            context: format!(
                "{host} incident alert problem {} {severity} {}",
                status.name(),
                if active { "active" } else { "" }
            ),
            at: Some(incident.last_firing_at()),
            half_life_days: Some(3.0),
            prior,
            store_hit,
            ..Doc::default()
        },
        hit: found,
        fact: None,
        repeat_key: Some(format!(
            "{}|{}",
            incident.host(),
            incident.title().to_lowercase()
        )),
    }
}

/// Incidents: the newest and every active one read whole, older ones by the store's search.
pub(super) async fn incidents(state: &ApiState, ctx: &Context) -> Result<Vec<Found>, ApiError> {
    let repo = &state.deps.incidents;
    let host = ctx.host_id();
    let recent = repo
        .list(
            &IncidentFilter {
                host,
                ..IncidentFilter::default()
            },
            &page(),
        )
        .await?;
    let active = repo
        .list(
            &IncidentFilter {
                host,
                active: Some(true),
                ..IncidentFilter::default()
            },
            &page(),
        )
        .await?;
    let older = repo.search(&ctx.text, host, STORE_HITS).await?;
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (item, store_hit) in recent
        .items
        .iter()
        .chain(&active.items)
        .map(|i| (i, false))
        .chain(older.iter().map(|i| (i, true)))
    {
        if seen.insert(item.id()) {
            out.push(incident(ctx, item, store_hit));
        }
    }
    Ok(out)
}

fn operation_prior(status: &OperationStatus) -> f64 {
    match status {
        OperationStatus::WaitingApproval | OperationStatus::WaitingUser => 1.0,
        OperationStatus::Running | OperationStatus::Queued | OperationStatus::WaitingAgent => 0.6,
        OperationStatus::WaitingTimer | OperationStatus::Paused { .. } => 0.4,
        OperationStatus::Failed | OperationStatus::Escalated => 0.2,
        OperationStatus::Succeeded => 0.0,
        OperationStatus::Cancelled => -0.2,
    }
}

fn narrative(summary: &ResolutionSummary) -> String {
    [&summary.problem, &summary.cause, &summary.fix]
        .into_iter()
        .flatten()
        .map(|field| field.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Operations: the newest read whole, finished ones also by their story through the store.
pub(super) async fn operations(state: &ApiState, ctx: &Context) -> Result<Vec<Found>, ApiError> {
    let filter = OperationFilter {
        host: ctx.host_id(),
        ..OperationFilter::default()
    };
    let recent = state.deps.operation_repo.list(&filter, &page()).await?;
    let scope = ctx
        .host_id()
        .map_or(ExperienceScope::Global, ExperienceScope::Host);
    let stories = state
        .deps
        .experience
        .search(&ExperienceQuery {
            scope,
            text: ctx.text.clone(),
            limit: STORE_HITS,
            exclude: None,
        })
        .await
        .map_err(store("searching past operations"))?;
    let story: BTreeMap<_, _> = stories
        .iter()
        .map(|s| (s.summary.operation, &s.summary))
        .collect();
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for op in &recent.items {
        seen.insert(op.id);
        out.push(operation(ctx, op, story.get(&op.id).copied()));
    }
    for summary in stories
        .iter()
        .map(|s| &s.summary)
        .filter(|s| !seen.contains(&s.operation))
    {
        let mut found = hit("operation", summary.operation.to_string(), &summary.goal);
        let host = summary.hosts.first().map(|h| ctx.name(*h));
        found.host.clone_from(&host);
        let repeat_key = Some(format!(
            "{}|{}",
            host.clone().unwrap_or_default(),
            summary.goal.to_lowercase()
        ));
        found.state = Some(format!("{:?}", summary.outcome).to_lowercase());
        found.at = Some(summary.ended_at);
        out.push(Found {
            doc: Doc {
                kind: "operation",
                title: summary.goal.clone(),
                context: format!("{} operation finished", host.unwrap_or_default()),
                body: narrative(summary),
                at: Some(summary.ended_at),
                half_life_days: Some(7.0),
                store_hit: true,
                ..Doc::default()
            },
            hit: found,
            fact: None,
            repeat_key,
        });
    }
    Ok(out)
}

fn operation(ctx: &Context, op: &Operation, story: Option<&ResolutionSummary>) -> Found {
    let hosts: BTreeSet<String> = op.pinned.iter().map(|p| ctx.name(p.host)).collect();
    let checks: Vec<String> = op.pinned.iter().map(|p| p.check.to_string()).collect();
    let status = op.status.name();
    let mut found = hit("operation", op.id.to_string(), &op.goal);
    found.host = hosts.iter().next().cloned();
    let repeat_key = Some(format!(
        "{}|{}",
        found.host.clone().unwrap_or_default(),
        op.goal.to_lowercase()
    ));
    found.state = Some(status.to_owned());
    found.at = Some(op.updated_at);
    Found {
        doc: Doc {
            kind: "operation",
            title: op.goal.clone(),
            keys: checks.join(" "),
            context: format!(
                "{} operation investigation {}",
                hosts.into_iter().collect::<Vec<_>>().join(" "),
                status.replace('_', " ")
            ),
            body: story.map(narrative).unwrap_or_default(),
            at: Some(op.updated_at),
            half_life_days: Some(7.0),
            prior: operation_prior(&op.status),
            store_hit: story.is_some(),
        },
        hit: found,
        fact: None,
        repeat_key,
    }
}
