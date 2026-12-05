//! Which open incident another one follows, by the relations the owner approved: an
//! incident about a subject that needs another subject follows the open incident about it.
//! Pure: the manager runs it after every decision.

use std::sync::Arc;

use domovoi_core::knowledge::{FactSource, KnowledgeStatus, Relation, RelationKind};
use domovoi_core::ports::IncidentTimelineEntry;
use domovoi_core::{Incident, IncidentId, IncidentStatus, RelationId};

/// The kinds of relation that say one subject cannot work without the other.
pub const LINKING: [RelationKind; 3] = [
    RelationKind::DependsOn,
    RelationKind::RunsOn,
    RelationKind::StoresOn,
];

/// Whether `relation` may link incidents: the owner's, not retracted, of a linking kind. A
/// stale one still counts: the owner's word does not expire.
#[must_use]
pub fn links_incidents(relation: &Relation) -> bool {
    relation.source == FactSource::User
        && relation.status != KnowledgeStatus::Retracted
        && LINKING.contains(&relation.kind)
        && relation.from.is_some()
        && relation.to.is_some()
}

/// Whether `incident` is confirmed, and so may be followed.
#[must_use]
pub fn confirmed(incident: &Incident) -> bool {
    matches!(
        incident.status(),
        IncidentStatus::Open | IncidentStatus::Acked | IncidentStatus::Muted { .. }
    )
}

/// Whether `parent` already follows `child`, directly or through other incidents, so linking
/// `child` to it would close a circle.
fn follows_through(parent: &Incident, child: IncidentId, active: &[Arc<Incident>]) -> bool {
    let mut next = parent.follows();
    for _ in 0..=active.len() {
        let Some(id) = next else {
            return false;
        };
        if id == child {
            return true;
        }
        next = active
            .iter()
            .find(|i| i.id() == id)
            .and_then(|i| i.follows());
    }
    true
}

/// The open incident `child` should follow and the relation that says so, if any: the
/// oldest confirmed incident about a subject one of `child`'s subjects needs.
#[must_use]
pub fn parent_for(
    child: &Incident,
    active: &[Arc<Incident>],
    relations: &[Relation],
) -> Option<(IncidentId, RelationId)> {
    if child.follows().is_some() {
        return None;
    }
    let needs = child.subjects();
    if needs.is_empty() {
        return None;
    }
    active
        .iter()
        .filter(|parent| confirmed(parent) && child.may_follow(parent.id()))
        .filter(|parent| !follows_through(parent, child.id(), active))
        .filter_map(|parent| {
            let theirs = parent.subjects();
            relations
                .iter()
                .filter(|r| links_incidents(r))
                .find(|r| {
                    r.from.as_ref().is_some_and(|from| needs.contains(from))
                        && r.to.as_ref().is_some_and(|to| theirs.contains(to))
                })
                .map(|r| (parent, r.id))
        })
        .min_by_key(|(parent, _)| (parent.opened_at(), parent.id()))
        .map(|(parent, relation)| (parent.id(), relation))
}

/// The timeline kind written on an incident when it starts to follow its parent.
pub const LINKED_KIND: &str = "incident.linked";
/// The timeline kind written on a parent when another incident starts to follow it.
pub const AFFECTS_KIND: &str = "incident.affects";
/// The timeline kind written on an incident when triage proposes the incident it follows.
pub const PROPOSED_KIND: &str = "incident.link_proposed";
/// The timeline kind written on a parent when a child stopped following it.
pub const UNAFFECTED_KIND: &str = "incident.unaffected";

fn text(entry: &IncidentTimelineEntry, key: &str) -> Option<String> {
    entry.detail.get(key)?.as_str().map(str::to_owned)
}

/// The title of the parent `incident` follows, from its timeline, if it follows one.
#[must_use]
pub fn follows_title(incident: &Incident, entries: &[IncidentTimelineEntry]) -> Option<String> {
    incident.follows()?;
    entries
        .iter()
        .rev()
        .find(|e| e.kind == LINKED_KIND)
        .and_then(|e| text(e, "title"))
}

/// The titles of the incidents that follow this one, oldest first, without those that stopped.
#[must_use]
pub fn affected(entries: &[IncidentTimelineEntry]) -> Vec<String> {
    affected_incidents(entries)
        .into_iter()
        .map(|(_, title)| title)
        .collect()
}

/// The ids and titles of the incidents that follow this one, oldest first, without those
/// that stopped.
#[must_use]
pub fn affected_incidents(entries: &[IncidentTimelineEntry]) -> Vec<(String, String)> {
    let mut children: Vec<(String, String)> = Vec::new();
    for entry in entries {
        let Some(child) = text(entry, "child") else {
            continue;
        };
        if entry.kind == AFFECTS_KIND {
            if let Some(title) = text(entry, "title") {
                children.retain(|(id, _)| *id != child);
                children.push((child, title));
            }
        } else if entry.kind == UNAFFECTED_KIND {
            children.retain(|(id, _)| *id != child);
        }
    }
    children
}

/// The title of the incident triage proposed `incident` follows, while the owner has not
/// decided.
#[must_use]
pub fn proposed_title(incident: &Incident, entries: &[IncidentTimelineEntry]) -> Option<String> {
    let parent = incident.proposal()?.parent.to_string();
    entries
        .iter()
        .rev()
        .filter(|e| e.kind == PROPOSED_KIND)
        .find(|e| text(e, "parent").as_deref() == Some(parent.as_str()))
        .and_then(|e| text(e, "title"))
}
