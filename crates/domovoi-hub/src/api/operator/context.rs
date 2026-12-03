//! What the model is told about the world for one question: the hosts, the active incidents,
//! the chosen host's latest facts and, when attached, a read-only summary of an operation.

use std::collections::{BTreeMap, BTreeSet};

use domovoi_core::conversation::{Conversation, ConversationScope, ref_key};
use domovoi_core::ports::{IncidentFilter, OperationFilter, Page};
use domovoi_core::{DigestFact, FactValue, Host, Incident};
use domovoi_engine::conversations::ChatContext;
use jiff::SignedDuration;

use crate::api::ApiState;
use crate::api::dto::IncidentSummary;
use crate::api::error::ApiError;
use crate::api::hosts::{FACT_WINDOW, host_dto};

/// The most active incidents the overview lists.
const OVERVIEW_INCIDENTS: u16 = 20;

/// The longest operation goal the overview carries, in characters.
const GOAL_CHARS: usize = 300;

/// The most recent operations the overview lists.
const OVERVIEW_OPERATIONS: u16 = 10;

/// The most operations listed under one incident, newest first.
const LINKED_OPERATIONS: usize = 3;

/// The longest goal a listed recent operation carries, in characters.
const LISTED_GOAL_CHARS: usize = 120;

/// The overview text and the refs it shows, which are the only ones an answer may cite.
struct Overview {
    text: String,
    citable: BTreeSet<String>,
    operations_of: BTreeMap<String, Vec<String>>,
}

impl Overview {
    /// The ` [kind:id]` tag after a listed thing, noted as citable.
    fn cite(&mut self, kind: &str, id: &impl std::fmt::Display) -> String {
        let key = ref_key(kind, id);
        self.citable.insert(key.clone());
        format!(" [{key}]")
    }
}

/// The context for a question in `conversation`.
///
/// A host that is offline, or gone, gets no tools: the model answers from the overview, the
/// same as for "all hosts". The scope itself never changes.
pub(crate) async fn chat_context(
    state: &ApiState,
    conversation: &Conversation,
) -> Result<ChatContext, ApiError> {
    let host = match conversation.scope {
        ConversationScope::Host(id) => state.deps.hosts.get_host(id).await?,
        ConversationScope::Global => None,
    };
    // An offline host has no agent to ask, so the model gets the hub's overview and no
    // tools, the same as "All hosts", rather than tools whose calls would all fail.
    let tool_host = match &host {
        Some(host) if host_dto(state, host).await?.connected => Some(host.id),
        _ => None,
    };
    let mut overview = overview(state, host.as_ref()).await?;
    if let Some(id) = conversation.operation {
        operation_section(state, id, &mut overview).await?;
    }
    Ok(ChatContext {
        overview: overview.text,
        tool_host,
        citable: overview.citable,
        operations_of: overview.operations_of,
    })
}

/// Adds the "Attached operation" section, or nothing when the operation is gone.
async fn operation_section(
    state: &ApiState,
    id: domovoi_core::OperationId,
    overview: &mut Overview,
) -> Result<(), ApiError> {
    let Some(operation) = state.deps.operation_repo.get(id).await? else {
        return Ok(());
    };
    let operation = operation.value;
    let goal: String = operation.goal.chars().take(GOAL_CHARS).collect();
    let tag = overview.cite("operation", &operation.id);
    let mut text = format!(
        "\nAttached operation{tag} (read-only summary):\n- goal: {goal}\n- status: {}\n",
        words(operation.status.name())
    );
    for subject in &operation.pinned {
        let target = subject
            .target
            .as_ref()
            .map_or(String::new(), |target| format!(" on {target}"));
        text.push_str(&format!(
            "- pinned: {} {}{target}\n",
            subject.host, subject.check
        ));
    }
    overview.text.push_str(&text);
    Ok(())
}

/// The text the model is given about the hosts: one line per host with its agent and open
/// incidents, the newest active incidents, and for a chosen host its latest digest facts
/// from the last day.
async fn overview(state: &ApiState, chosen: Option<&Host>) -> Result<Overview, ApiError> {
    let hosts = state.deps.hosts.list_hosts().await?;
    let mut overview = Overview {
        text: String::from("Hosts:\n"),
        citable: BTreeSet::new(),
        operations_of: BTreeMap::new(),
    };
    for host in &hosts {
        let dto = host_dto(state, host).await?;
        let agent = match (
            dto.connected,
            dto.version.as_deref(),
            dto.connected_since.as_deref(),
        ) {
            (true, Some(version), Some(since)) => {
                format!("connected since {since}, agent {version}")
            }
            (true, Some(version), None) => format!("connected, agent {version}"),
            _ => match dto.last_seen.as_deref() {
                Some(last_seen) => format!("offline, last seen {last_seen}"),
                None => "offline, never seen".to_owned(),
            },
        };
        let tag = overview.cite("host", &host.id);
        overview.text.push_str(&format!(
            "- {} ({}){tag}: {agent}, {} open incidents\n",
            dto.name, dto.kind, dto.open_incidents
        ));
    }
    let filter = IncidentFilter {
        active: Some(true),
        ..IncidentFilter::default()
    };
    let page = Page {
        cursor: None,
        limit: OVERVIEW_INCIDENTS,
    };
    let active = state.deps.incidents.list(&filter, &page).await?;
    if !active.items.is_empty() {
        overview
            .text
            .push_str("\nActive incidents, newest first:\n");
        for incident in &active.items {
            let tag = overview.cite("incident", &incident.id());
            let line = incident_line(incident, &hosts, &tag);
            overview.text.push_str(&line);
            // Its operations, so "does it have operations?" is answered from the overview.
            let operations = state
                .deps
                .operation_repo
                .for_incident(incident.id())
                .await?;
            let incident_key = ref_key("incident", &incident.id());
            for operation in operations.iter().take(LINKED_OPERATIONS) {
                let tag = overview.cite("operation", &operation.id);
                overview
                    .operations_of
                    .entry(incident_key.clone())
                    .or_default()
                    .push(ref_key("operation", &operation.id));
                let goal: String = operation.goal.chars().take(LISTED_GOAL_CHARS).collect();
                overview.text.push_str(&format!(
                    "  - its operation: {} {}{tag}: {goal}\n",
                    words(operation.kind.as_str()),
                    words(operation.status.name())
                ));
            }
            if operations.is_empty() {
                overview.text.push_str("  - no operation yet\n");
            }
        }
    }
    let page = Page {
        cursor: None,
        limit: OVERVIEW_OPERATIONS,
    };
    let filter = OperationFilter {
        host: chosen.map(|host| host.id),
        ..OperationFilter::default()
    };
    let recent = state.deps.operation_repo.list(&filter, &page).await?;
    if !recent.items.is_empty() {
        overview
            .text
            .push_str("\nRecent operations, newest first:\n");
        for operation in &recent.items {
            let tag = overview.cite("operation", &operation.id);
            let goal: String = operation.goal.chars().take(LISTED_GOAL_CHARS).collect();
            overview.text.push_str(&format!(
                "- {} {}{tag}: {goal}, created {}\n",
                words(operation.kind.as_str()),
                words(operation.status.name()),
                operation.created_at
            ));
        }
    }
    if let Some(host) = chosen {
        let now = state.deps.clock.now();
        let since = now.checked_sub(FACT_WINDOW).unwrap_or(now);
        // `until` is exclusive; include facts observed right now.
        let until = now.checked_add(SignedDuration::from_secs(1)).unwrap_or(now);
        let facts = state.deps.facts.list(host.id, since, until).await?;
        let lines = fact_lines(&facts);
        if !lines.is_empty() {
            overview
                .text
                .push_str(&format!("\nFacts from the last day on {}:\n", host.name));
            overview.text.push_str(&lines);
        }
    }
    Ok(overview)
}

/// One line for an active incident in the overview.
fn incident_line(incident: &Incident, hosts: &[Host], tag: &str) -> String {
    let summary = IncidentSummary::from(incident);
    let host = hosts
        .iter()
        .find(|host| host.id.to_string() == summary.host_id)
        .map_or(summary.host_id.clone(), |host| host.name.to_string());
    let target = summary
        .target
        .as_deref()
        .map_or(String::new(), |target| format!(" on {target}"));
    let verdict = summary
        .verdict
        .as_deref()
        .map_or(String::new(), |verdict| format!(", verdict {verdict}"));
    format!(
        "- [{host}] {}{target}{tag}: {} ({}{verdict}), last fired {}\n",
        summary.check, summary.title, summary.status, summary.last_firing_at
    )
}

/// The latest value of each fact, one per line, sorted by key.
fn fact_lines(facts: &[DigestFact]) -> String {
    let mut latest: BTreeMap<&str, &DigestFact> = BTreeMap::new();
    for fact in facts {
        latest.insert(fact.key.as_str(), fact);
    }
    let mut text = String::new();
    for fact in latest.values() {
        let value = match &fact.value {
            FactValue::Text(text) => text.clone(),
            FactValue::Number(n) => ((n * 100.0).round() / 100.0).to_string(),
        };
        let unit = fact
            .unit
            .as_deref()
            .map_or(String::new(), |unit| format!(" {unit}"));
        text.push_str(&format!(
            "- {}: {value}{unit} (observed {})\n",
            fact.label, fact.observed_at
        ));
    }
    text
}

/// A stored name in plain words for the model, such as "waiting for approval", so it never
/// copies a raw name such as `waiting_approval` into an answer.
fn words(name: &str) -> String {
    match name {
        "waiting_approval" => "waiting for approval".to_owned(),
        "waiting_user" => "waiting for the owner".to_owned(),
        "waiting_agent" => "waiting for the agent".to_owned(),
        "waiting_timer" => "waiting for a timer".to_owned(),
        other => other.replace('_', " "),
    }
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn stored_names_read_as_plain_words() {
        assert_eq!(words("waiting_approval"), "waiting for approval");
        assert_eq!(words("follow_up"), "follow up");
        assert_eq!(words("succeeded"), "succeeded");
    }
}
