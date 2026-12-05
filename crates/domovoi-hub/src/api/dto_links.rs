//! The links of one incident: the cause it follows or triage proposed, and the incidents
//! that follow it.

use domovoi_core::knowledge::{RelationKind, SubjectRef};
use domovoi_core::ports::IncidentTimelineEntry;
use domovoi_core::{Incident, LinkVia, ProposedEdge};
use domovoi_engine::links::{affected_incidents, follows_title, proposed_title};
use serde::Serialize;
use utoipa::ToSchema;

/// Another incident, named.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct LinkedIncidentDto {
    /// Its id.
    pub id: String,
    /// Its title.
    pub title: String,
}

/// The cause triage proposed, for the owner to confirm or turn down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ProposedCauseDto {
    /// The incident that would be the cause.
    pub incident: LinkedIncidentDto,
    /// Why triage thinks so, in one sentence.
    pub why: String,
    /// The lasting relation confirming would keep, in words ("plexmediaserver.service needs
    /// nvidia-cdi-refresh.service"), if triage proposed one.
    pub relation: Option<String>,
}

/// How one incident is linked to others.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct IncidentLinksDto {
    /// The cause this incident follows: it speaks for both.
    pub follows: Option<LinkedIncidentDto>,
    /// True when the owner's relation made the link, so undoing it may also remove that
    /// relation.
    pub by_relation: bool,
    /// The cause triage proposed, while the owner has not decided.
    pub proposed: Option<ProposedCauseDto>,
    /// The incidents that follow this one, oldest first.
    pub affected: Vec<LinkedIncidentDto>,
}

/// A subject as a person reads it: links stay on one host, so a unit or a container is its
/// name.
fn named(subject: &SubjectRef) -> String {
    match subject {
        SubjectRef::Unit { name, .. } | SubjectRef::Container { name, .. } => name.clone(),
        other => other.to_string(),
    }
}

/// The relation in the words the Knowledge page uses for it.
fn words(edge: &ProposedEdge) -> String {
    let verb = match edge.kind {
        RelationKind::DependsOn => "needs".to_owned(),
        RelationKind::RunsOn => "runs on".to_owned(),
        RelationKind::StoresOn => "stores data on".to_owned(),
        other => serde_json::to_value(other)
            .ok()
            .and_then(|v| v.as_str().map(|s| s.replace('_', " ")))
            .unwrap_or_default(),
    };
    format!("{} {verb} {}", named(&edge.from), named(&edge.to))
}

impl IncidentLinksDto {
    /// The links of `incident`, named from the timeline of its current episode.
    #[must_use]
    pub fn of(incident: &Incident, entries: &[IncidentTimelineEntry]) -> Self {
        let named = |id: String, title: Option<String>| LinkedIncidentDto {
            title: title.unwrap_or_else(|| "another incident".to_owned()),
            id,
        };
        Self {
            follows: incident
                .follows()
                .map(|id| named(id.to_string(), follows_title(incident, entries))),
            by_relation: matches!(
                incident.parent_link().map(|l| l.via),
                Some(LinkVia::Relation { .. })
            ),
            proposed: incident.proposal().map(|p| ProposedCauseDto {
                incident: named(p.parent.to_string(), proposed_title(incident, entries)),
                why: p.why.clone(),
                relation: p.relation.as_ref().map(words),
            }),
            affected: affected_incidents(entries)
                .into_iter()
                .map(|(id, title)| LinkedIncidentDto { id, title })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use domovoi_core::knowledge::{RelationKind, SubjectRef};
    use domovoi_core::{HostId, ProposedEdge};

    use super::words;

    #[test]
    fn a_relation_reads_as_the_knowledge_page_says_it() {
        let host = HostId::new();
        let unit = |name: &str| SubjectRef::Unit {
            host,
            name: name.to_owned(),
        };
        let edge = ProposedEdge {
            from: unit("plexmediaserver.service"),
            kind: RelationKind::DependsOn,
            to: unit("nvidia-cdi-refresh.service"),
        };
        assert_eq!(
            words(&edge),
            "plexmediaserver.service needs nvidia-cdi-refresh.service"
        );
    }
}
