//! A link triage proposed: checked against the host's open incidents, then kept on the
//! incident that would follow until the owner decides. Nothing in a report is acted on
//! unchecked (INV-9).

use std::sync::Arc;

use domovoi_core::knowledge::SubjectRef;
use domovoi_core::ports::IncidentTimelineEntry;
use domovoi_core::{
    Incident, IncidentStatus, LinkDirection, LinkProposal, ProposedEdge, ProposedLink,
};
use jiff::Timestamp;
use serde_json::json;

use super::decide::{Decision, State, Write};
use crate::events::{DomainEvent, EventKind};
use crate::links::{LINKING, PROPOSED_KIND};

/// The fewest characters from the end of its id a report may name another incident by.
const SHORTEST_ID: usize = 8;

/// The unit's or container's name of `subject`.
fn name_of(subject: &SubjectRef) -> Option<&str> {
    match subject {
        SubjectRef::Unit { name, .. } | SubjectRef::Container { name, .. } => Some(name),
        SubjectRef::Host(_) | SubjectRef::Entity(_) => None,
    }
}

/// The one active incident on `triaged`'s host, other than it, whose id ends with `token`
/// (the whole id ends with itself).
fn other<'a>(state: &'a State, triaged: &Incident, token: &str) -> Option<&'a Arc<Incident>> {
    let token = token.trim().trim_start_matches('[').trim_end_matches(']');
    let token = token.to_ascii_lowercase();
    if token.len() < SHORTEST_ID {
        return None;
    }
    let mut found = state.active.iter().filter(|i| {
        i.id() != triaged.id() && i.host() == triaged.host() && i.id().to_string().ends_with(&token)
    });
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// The proposed relation as one between the two incidents' subjects, if it names one of each.
fn edge(link: &ProposedLink, child: &Incident, parent: &Incident) -> Option<ProposedEdge> {
    let relation = link.relation.as_ref()?;
    if !LINKING.contains(&relation.kind) {
        return None;
    }
    let pick = |incident: &Incident, name: &str| {
        incident
            .subjects()
            .into_iter()
            .find(|s| name_of(s) == Some(name.trim()))
    };
    Some(ProposedEdge {
        from: pick(child, &relation.from)?,
        kind: relation.kind,
        to: pick(parent, &relation.to)?,
    })
}

/// Why `link` is not offered, or the incident that would follow with the proposal for it.
fn check(
    state: &State,
    triaged: &Incident,
    link: &ProposedLink,
    now: Timestamp,
) -> Result<(Incident, LinkProposal, String), &'static str> {
    let other = other(state, triaged, &link.incident).ok_or("names no open incident here")?;
    let (child, parent) = match link.direction {
        LinkDirection::CausedBy => (triaged.clone(), Incident::clone(other)),
        LinkDirection::Causing => (Incident::clone(other), triaged.clone()),
    };
    if parent.status() == IncidentStatus::Resolved {
        return Err("its cause has resolved");
    }
    if child.follows().is_some() {
        return Err("it already follows an incident");
    }
    let edge = edge(link, &child, &parent);
    if let Some(edge) = &edge {
        let same = |from: &SubjectRef, to: &SubjectRef| *from == edge.from && *to == edge.to;
        if state.relations.iter().any(|r| {
            r.kind == edge.kind
                && r.from
                    .as_ref()
                    .zip(r.to.as_ref())
                    .is_some_and(|(f, t)| same(f, t))
        }) {
            return Err("the owner's relation links them already");
        }
        if state.refused.contains(edge) {
            return Err("the owner turned this relation down");
        }
    }
    let proposal = LinkProposal {
        parent: parent.id(),
        relation: edge,
        why: link
            .why
            .chars()
            .take(domovoi_core::triage::LINK_WHY_MAX_CHARS)
            .collect(),
        at: now,
    };
    if !child.may_follow(parent.id()) {
        return Err("it may not follow that incident");
    }
    Ok((child, proposal, parent.title().to_owned()))
}

/// Keeps the link `triaged`'s report proposes, if it holds up: the incident that would follow
/// gets the proposal, a timeline line and a [`EventKind::LinkProposed`]. When that incident is
/// `triaged` itself, `triaged` is updated in place.
pub(super) fn propose(
    state: &State,
    triaged: &mut Incident,
    link: &ProposedLink,
    now: Timestamp,
    out: &mut Decision,
) {
    let (mut child, proposal, parent_title) = match check(state, triaged, link, now) {
        Ok(found) => found,
        Err(why) => {
            tracing::debug!(incident = %triaged.id(), why, "proposed link not offered");
            return;
        }
    };
    if child.id() == triaged.id() {
        child = triaged.clone();
    }
    let parent = proposal.parent;
    let why = proposal.why.clone();
    if !child.propose(proposal) {
        return;
    }
    out.writes.push(Write::UpdateIncident(child.clone()));
    out.writes.push(Write::Timeline(IncidentTimelineEntry {
        incident: child.id(),
        at: now,
        kind: PROPOSED_KIND.to_owned(),
        summary: format!("probably caused by {parent_title}"),
        detail: json!({ "parent": parent, "title": parent_title, "why": why }),
    }));
    out.events.push(DomainEvent::new(
        EventKind::LinkProposed {
            parent,
            parent_title,
            why,
        },
        &child,
        true,
    ));
    if child.id() == triaged.id() {
        *triaged = child;
    }
}
