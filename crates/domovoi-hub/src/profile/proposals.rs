//! Knowledge proposals from the host profiles: once a day, each host whose profile changed
//! since its last review is described to the model with what `docker inspect` records about
//! its containers, and the roles and dependencies it proposes are recorded as inferred
//! knowledge for the owner to accept or turn down on the knowledge page.
//!
//! Every read is a read tool and every write is an inferred fact or relation: nothing here
//! changes a machine, and nothing is trusted until the owner makes it theirs.

use std::collections::BTreeSet;

use domovoi_core::knowledge::{
    FactSource, KnowledgeStatus, Predicate, Relation, RelationKind, SubjectRef,
};
use domovoi_core::ports::{FactFilter, Page, RelationFilter};
use domovoi_core::{Actor, Host, HostId, ReadToolCall, SYSTEM_KNOWLEDGE};
use domovoi_engine::knowledge::suggest::{
    Claim, Inventory, Known, Neighbour, Seen, Suggestion, normalized, parse_inspect, parse_services,
};
use domovoi_engine::knowledge::{FactDraft, KnowledgeService, RelationDraft};
use domovoi_engine::triage::TriageHandle;
use jiff::{SignedDuration, Timestamp};
use serde_json::json;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use super::{HostProfile, ProfileDeps, collect, stored};
use crate::runtime::every::every;

/// How often hosts are looked at.
pub const PERIOD: SignedDuration = SignedDuration::from_hours(24);

/// How long after the hub starts the first look waits, so profiles are collected first.
pub const FIRST_DELAY: SignedDuration = SignedDuration::from_mins(15);

/// A host whose profile did not change is reviewed again after this long anyway.
pub const REVIEW_AGAIN_AFTER: SignedDuration = SignedDuration::from_hours(24 * 7);

/// The most containers of one host inspected and described.
pub const MAX_CONTAINERS: usize = 80;

/// After this many inspect calls in a row fail, the rest of the host's containers are not asked.
pub const MAX_FAILED_INSPECTS: usize = 3;

/// The settings key remembering when `host` was last reviewed, and from which profile.
fn reviewed_key(host: HostId) -> String {
    format!("host.{host}.proposals_reviewed")
}

/// Starts the daily review until `shutdown`. A failed host is logged and the next one goes on.
pub fn spawn(
    deps: ProfileDeps,
    triage: TriageHandle,
    shutdown: CancellationToken,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let start = deps.clock.now();
        let first = start.checked_add(FIRST_DELAY).unwrap_or(start);
        tokio::select! {
            () = deps.clock.sleep_until(first) => {}
            () = shutdown.cancelled() => return,
        }
        let clock = deps.clock.clone();
        every(clock, PERIOD, shutdown, move || {
            let deps = deps.clone();
            let triage = triage.clone();
            async move { review_all(&deps, &triage).await }
        })
        .await;
    })
}

/// Reviews every host that is due, one after another.
pub async fn review_all(deps: &ProfileDeps, triage: &TriageHandle) {
    let Some(knowledge) = deps.knowledge.clone() else {
        return;
    };
    let hosts = match deps.hosts.list_hosts().await {
        Ok(hosts) => hosts,
        Err(err) => {
            tracing::warn!(%err, "could not list the hosts to propose knowledge for");
            return;
        }
    };
    let mut profiles: Vec<(Host, HostProfile)> = Vec::new();
    for host in hosts {
        if let Ok(Some(profile)) = stored(deps, host.id).await {
            profiles.push((host, profile));
        }
    }
    for (host, profile) in &profiles {
        if !due(deps, host.id, profile).await {
            continue;
        }
        match review_host(deps, triage, &knowledge, host, profile, &profiles).await {
            Ok(recorded) => {
                tracing::info!(host = %host.name, recorded, "knowledge proposals reviewed");
                remember(deps, host.id, profile).await;
            }
            Err(err) => tracing::warn!(host = %host.name, %err, "could not propose knowledge"),
        }
    }
}

/// Whether `host` needs a review: its profile changed since the last one, or that was long ago.
async fn due(deps: &ProfileDeps, host: HostId, profile: &HostProfile) -> bool {
    let Ok(Some(last)) = deps.settings.get(&reviewed_key(host)).await else {
        return true;
    };
    let field = |name: &str| {
        last.get(name)
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<Timestamp>().ok())
    };
    let (Some(profile_at), Some(at)) = (field("profile"), field("at")) else {
        return true;
    };
    let again = at.checked_add(REVIEW_AGAIN_AFTER).unwrap_or(at);
    profile_at != profile.collected_at || deps.clock.now() >= again
}

async fn remember(deps: &ProfileDeps, host: HostId, profile: &HostProfile) {
    let value = json!({
        "profile": profile.collected_at.to_string(),
        "at": deps.clock.now().to_string(),
    });
    if let Err(err) = deps.settings.set(&reviewed_key(host), &value).await {
        tracing::warn!(%err, %host, "could not remember the knowledge review");
    }
}

/// The containers of `profile`, without what `docker inspect` says.
fn seen_of(profile: &HostProfile) -> Vec<Seen> {
    profile
        .containers
        .iter()
        .take(MAX_CONTAINERS)
        .map(|c| Seen {
            name: c.name.clone(),
            image: c.image.clone(),
            detail: None,
        })
        .collect()
}

/// Reviews one host and records what the model proposes; returns how many were recorded.
async fn review_host(
    deps: &ProfileDeps,
    triage: &TriageHandle,
    knowledge: &KnowledgeService,
    host: &Host,
    profile: &HostProfile,
    all: &[(Host, HostProfile)],
) -> Result<usize, String> {
    let mut containers = seen_of(profile);
    let mut failures = 0;
    for seen in &mut containers {
        // An agent that is gone fails every call after its deadline: stop asking it.
        if failures >= MAX_FAILED_INSPECTS {
            break;
        }
        let call = ReadToolCall::DockerInspect {
            container: seen.name.clone(),
        };
        seen.detail = match collect::ask(deps, host.id, call).await {
            Ok(text) => {
                failures = 0;
                parse_inspect(&text)
            }
            Err(_) => {
                failures += 1;
                None
            }
        };
    }
    // An agent older than the services tool refuses it: the review goes on without them.
    let services = collect::ask(deps, host.id, ReadToolCall::Services)
        .await
        .map(|text| parse_services(&text))
        .unwrap_or_default();
    let inventory = Inventory {
        host: host.id,
        host_name: host.name.as_str().to_owned(),
        containers,
        services,
        listeners: profile.listeners.clone(),
        neighbours: all
            .iter()
            .filter(|(other, _)| other.id != host.id)
            .map(|(other, p)| Neighbour {
                host: other.id,
                name: other.name.as_str().to_owned(),
                containers: seen_of(p),
            })
            .collect(),
    };
    let known = known(knowledge, &inventory).await?;
    let proposals = triage
        .review_knowledge(&inventory, &known)
        .await
        .map_err(|err| err.to_string())?;
    let mut recorded = 0;
    for proposal in proposals {
        match record(knowledge, proposal, deps.clock.now()).await {
            Ok(()) => recorded += 1,
            Err(err) => tracing::warn!(host = %host.name, %err, "could not record a proposal"),
        }
    }
    Ok(recorded)
}

/// A fact draft of `predicate` about `subject`, inferred now.
fn inferred_fact(
    subject: SubjectRef,
    predicate: Predicate,
    text: String,
    now: Timestamp,
) -> FactDraft {
    FactDraft {
        subject,
        predicate,
        value: json!(text),
        source: FactSource::Inferred,
        observed_at: Some(now),
        valid_until: None,
        evidence: None,
    }
}

/// A relation draft of `kind` from `from` to `to`, inferred now.
fn inferred_link(
    from: SubjectRef,
    kind: RelationKind,
    to: SubjectRef,
    now: Timestamp,
) -> RelationDraft {
    RelationDraft {
        from,
        kind,
        to,
        source: FactSource::Inferred,
        observed_at: Some(now),
        evidence: None,
    }
}

/// Writes one proposal as inferred knowledge.
async fn record(
    knowledge: &KnowledgeService,
    proposal: Suggestion,
    now: Timestamp,
) -> Result<(), String> {
    let actor = Actor::System(SYSTEM_KNOWLEDGE.to_owned());
    let subject = proposal.subject;
    let written = match proposal.claim {
        Claim::Role(role) => {
            let draft = inferred_fact(subject, Predicate::Role, role, now);
            knowledge.record(draft, &actor).await.map(|_| ())
        }
        Claim::DataLocation(place) => {
            let draft = inferred_fact(subject, Predicate::DataLocation, place, now);
            knowledge.record(draft, &actor).await.map(|_| ())
        }
        Claim::DependsOn(to) => {
            let draft = inferred_link(subject, RelationKind::DependsOn, to, now);
            knowledge.record_relation(draft, &actor).await.map(|_| ())
        }
        Claim::RoutesTo(to) => {
            let draft = inferred_link(subject, RelationKind::RoutesTo, to, now);
            knowledge.record_relation(draft, &actor).await.map(|_| ())
        }
    };
    written.map_err(|err| err.to_string())
}

/// Whether `source` is the owner speaking.
fn owners(source: FactSource) -> bool {
    matches!(source, FactSource::User | FactSource::Imported)
}

/// Every stored status but superseded: live claims and the ones the owner turned down.
fn live_or_refused() -> Vec<KnowledgeStatus> {
    vec![
        KnowledgeStatus::Current,
        KnowledgeStatus::Stale,
        KnowledgeStatus::Disputed,
        KnowledgeStatus::Retracted,
    ]
}

/// What the knowledge store already settles about the host: live roles, data locations and
/// links, the ones the owner turned down, and the owner's own, shown to the model as settled.
async fn known(knowledge: &KnowledgeService, inventory: &Inventory) -> Result<Known, String> {
    let mut known = Known::default();
    for predicate in [Predicate::Role, Predicate::DataLocation] {
        let filter = FactFilter {
            host: Some(inventory.host),
            predicate: Some(predicate),
            statuses: Some(live_or_refused()),
            ..FactFilter::default()
        };
        let facts = knowledge
            .facts(&filter, &Page::first(Page::MAX_LIMIT))
            .await
            .map_err(|err| err.to_string())?;
        for fact in facts.items {
            let Some(text) = fact.value.as_ref().and_then(|v| v.as_str()) else {
                continue;
            };
            let claim = if predicate == Predicate::Role {
                Claim::Role(text.to_owned())
            } else {
                Claim::DataLocation(text.to_owned())
            };
            let said = Suggestion {
                subject: fact.subject.clone(),
                claim,
            };
            if fact.status == KnowledgeStatus::Retracted {
                known.refused.insert(normalized(&said));
                continue;
            }
            if owners(fact.source) {
                if predicate == Predicate::Role {
                    known.owner_roles.insert(fact.subject.clone());
                }
                known.owner_said.insert(said.clone());
            }
            known.held.insert(normalized(&said));
        }
    }
    let on_host: BTreeSet<HostId> = BTreeSet::from([inventory.host]);
    for kind in [RelationKind::DependsOn, RelationKind::RoutesTo] {
        let filter = RelationFilter {
            kind: Some(kind),
            include_retracted: true,
            ..RelationFilter::default()
        };
        let relations = knowledge
            .relations(&filter, &Page::first(Page::MAX_LIMIT))
            .await
            .map_err(|err| err.to_string())?;
        for relation in relations.items {
            add_relation(&mut known, &relation, &on_host);
        }
    }
    Ok(known)
}

fn add_relation(known: &mut Known, relation: &Relation, hosts: &BTreeSet<HostId>) {
    let (Some(from), Some(to)) = (&relation.from, &relation.to) else {
        return;
    };
    if !from.host().is_some_and(|h| hosts.contains(&h)) {
        return;
    }
    let claim = match relation.kind {
        RelationKind::DependsOn => Claim::DependsOn(to.clone()),
        RelationKind::RoutesTo => Claim::RoutesTo(to.clone()),
        _ => return,
    };
    let said = Suggestion {
        subject: from.clone(),
        claim,
    };
    if relation.status == KnowledgeStatus::Retracted {
        known.refused.insert(said);
        return;
    }
    if owners(relation.source) {
        known.owner_said.insert(said.clone());
    }
    known.held.insert(said);
}

#[cfg(test)]
mod tests {
    use domovoi_core::knowledge::SubjectRef;
    use uuid::Uuid;

    use super::*;

    #[test]
    fn a_turned_down_dependency_is_refused_and_another_hosts_is_ignored() {
        let host = HostId::from_uuid(Uuid::from_u128(1));
        let other = HostId::from_uuid(Uuid::from_u128(2));
        let container = |h: HostId, name: &str| SubjectRef::Container {
            host: h,
            name: name.to_owned(),
        };
        let relation = |from: SubjectRef, status: KnowledgeStatus| Relation {
            id: domovoi_core::RelationId::new(),
            from: Some(from),
            kind: RelationKind::DependsOn,
            to: Some(container(host, "db")),
            source: FactSource::Inferred,
            status,
            observed_at: Timestamp::UNIX_EPOCH,
            evidence: None,
            actor: Actor::System(SYSTEM_KNOWLEDGE.to_owned()),
            created_at: Timestamp::UNIX_EPOCH,
            retracted_at: None,
            retracted_by: None,
            content_purged_at: None,
        };
        let hosts = BTreeSet::from([host]);
        let mut known = Known::default();
        add_relation(
            &mut known,
            &relation(container(host, "app"), KnowledgeStatus::Retracted),
            &hosts,
        );
        add_relation(
            &mut known,
            &relation(container(other, "app"), KnowledgeStatus::Current),
            &hosts,
        );
        let refused = Suggestion {
            subject: container(host, "app"),
            claim: Claim::DependsOn(container(host, "db")),
        };
        assert!(known.refused.contains(&refused));
        assert!(known.held.is_empty());
        assert!(!known.admits(&refused));
    }
}
