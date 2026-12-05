//! The pass after every decision that links incidents by the owner's relations, and ends the
//! links whose parent is gone while the child still fires.

use std::sync::Arc;

use domovoi_core::{Incident, IncidentId, IncidentStatus, LinkVia, RelationId, UserId};
use jiff::SignedDuration;
use serde_json::json;

use super::command::CommandError;
use super::decide::{Builder, Write};
use crate::events::EventKind;
use crate::links::{AFFECTS_KIND, LINKED_KIND, UNAFFECTED_KIND, confirmed, parent_for};
use crate::suppress::in_maintenance;

/// How long a child may keep firing after its parent resolved before it speaks for itself:
/// the two usually clear a check run or two apart.
pub const LINK_GRACE: SignedDuration = SignedDuration::from_mins(5);

impl Builder<'_> {
    /// Ends the links whose parent is gone, then links what the owner's relations link.
    pub(super) fn link_pass(&mut self) {
        self.end_orphaned_links();
        if !self.state.relations.is_empty() {
            self.link_by_relations();
        }
    }

    fn position(&self, id: IncidentId) -> Option<usize> {
        self.state.active.iter().position(|i| i.id() == id)
    }

    fn notify_for_host(&self, incident: &Incident) -> bool {
        !in_maintenance(incident.host(), &self.state.windows, self.now)
    }

    /// Whether `id` was announced in this decision, so nobody has seen its card yet.
    fn announced_now(&self, id: IncidentId) -> bool {
        self.out.events.iter().any(|e| {
            e.incident.id() == id
                && matches!(
                    e.kind,
                    EventKind::IncidentOpened | EventKind::IncidentReopened
                )
        })
    }

    /// Makes this decision's events for `child` carry it as linked, and drops the triage it
    /// asked for: its parent's triage covers it.
    fn quiet_events_of(&mut self, child: &Incident) {
        self.out.events.retain(|e| {
            !(e.incident.id() == child.id() && matches!(e.kind, EventKind::TriageRequested))
        });
        for event in &mut self.out.events {
            if event.incident.id() == child.id() {
                event.incident = child.clone();
            }
        }
    }

    fn title_of(&self, id: IncidentId) -> Option<String> {
        self.state
            .active
            .iter()
            .map(|i| &**i)
            .chain(self.state.resolved.values())
            .find(|i| i.id() == id)
            .map(|i| i.title().to_owned())
    }

    fn link_by_relations(&mut self) {
        let ids: Vec<IncidentId> = self.state.active.iter().map(|i| i.id()).collect();
        for id in ids {
            let Some(pos) = self.position(id) else {
                continue;
            };
            let found = parent_for(
                &self.state.active[pos],
                &self.state.active,
                &self.state.relations,
            );
            if let Some((parent, relation)) = found {
                self.attach_child(pos, parent, LinkVia::Relation { relation });
            }
        }
    }

    /// Makes the incident at `pos` follow `parent`, and returns whether it does now.
    fn attach_child(&mut self, pos: usize, parent: IncidentId, via: LinkVia) -> bool {
        let mut child = Incident::clone(&self.state.active[pos]);
        // A child nobody has been told about yet never gets a card or a triage of its own.
        let fresh = child.status() == IncidentStatus::Pending || self.announced_now(child.id());
        if !child.follow(parent, via, self.now) {
            return false;
        }
        let relation = match via {
            LinkVia::Relation { relation } => Some(relation),
            LinkVia::Owner => None,
        };
        if fresh {
            child.set_untriaged(true);
            self.quiet_events_of(&child);
        }
        let parent_title = self.title_of(parent).unwrap_or_default();
        self.out.writes.push(Write::UpdateIncident(child.clone()));
        self.timeline(
            &child,
            LINKED_KIND,
            format!("follows {parent_title}"),
            json!({ "parent": parent, "title": parent_title, "relation": relation, "via": via }),
        );
        if let Some(parent) = self
            .position(parent)
            .map(|p| Arc::clone(&self.state.active[p]))
        {
            self.timeline(
                &parent,
                AFFECTS_KIND,
                format!("also affected: {}", child.title()),
                json!({ "child": child.id(), "title": child.title(), "relation": relation }),
            );
            let notify = self.notify_for_host(&parent);
            let kind = EventKind::IncidentAffects {
                child: child.id(),
                child_title: child.title().to_owned(),
            };
            self.event(kind, &parent, notify);
        }
        let notify = self.notify_for_host(&child);
        let kind = EventKind::IncidentLinked {
            parent,
            parent_title,
            relation,
        };
        self.event(kind, &child, notify);
        self.state.active[pos] = Arc::new(child);
        true
    }

    /// The owner confirmed the link triage proposed for `id`.
    pub(super) fn confirm_link(
        &mut self,
        id: IncidentId,
        by: UserId,
        relation: Option<RelationId>,
    ) -> Result<(), CommandError> {
        let pos = self.position(id).ok_or(CommandError::UnknownIncident(id))?;
        let parent = self.state.active[pos]
            .proposal()
            .map(|p| p.parent)
            .ok_or_else(|| {
                CommandError::NotAllowed("Nothing is waiting to be confirmed.".to_owned())
            })?;
        if self.position(parent).is_none() {
            return Err(CommandError::NotAllowed(
                "Its cause has resolved; there is nothing to follow.".to_owned(),
            ));
        }
        let via = relation.map_or(LinkVia::Owner, |relation| LinkVia::Relation { relation });
        if !self.attach_child(pos, parent, via) {
            return Err(CommandError::NotAllowed(
                "This incident cannot follow that one.".to_owned(),
            ));
        }
        let child = Arc::clone(&self.state.active[pos]);
        self.timeline(
            &child,
            "human.action",
            format!("link confirmed by user:{by}"),
            serde_json::Value::Null,
        );
        Ok(())
    }

    /// The owner unlinked `id` from its cause, or turned down the proposed one.
    pub(super) fn unlink(&mut self, id: IncidentId, by: UserId) -> Result<(), CommandError> {
        let pos = self.position(id).ok_or(CommandError::UnknownIncident(id))?;
        let mut child = Incident::clone(&self.state.active[pos]);
        let (parent, proposal) = if let Some(link) = child.end_link() {
            (link.parent, false)
        } else if let Some(proposal) = child.refuse_proposal() {
            (proposal.parent, true)
        } else {
            return Err(CommandError::NotAllowed(
                "This incident does not follow another one.".to_owned(),
            ));
        };
        let untriaged = child.untriaged();
        child.set_untriaged(false);
        self.out.writes.push(Write::UpdateIncident(child.clone()));
        let what = if proposal {
            "proposed link turned down"
        } else {
            "unlinked"
        };
        self.timeline(
            &child,
            "human.action",
            format!("{what} by user:{by}"),
            json!({ "parent": parent }),
        );
        if !proposal {
            let shared = self
                .position(parent)
                .map(|p| Arc::clone(&self.state.active[p]));
            if let Some(parent) = shared {
                self.timeline(
                    &parent,
                    UNAFFECTED_KIND,
                    format!("not caused by this: {}", child.title()),
                    json!({ "child": child.id() }),
                );
                self.event(
                    EventKind::IncidentUnaffected { child: child.id() },
                    &parent,
                    true,
                );
            }
        }
        self.event(
            EventKind::IncidentUnlinked { parent, proposal },
            &child,
            true,
        );
        if untriaged && confirmed(&child) {
            self.request_triage(&child, true);
        }
        self.state.active[pos] = Arc::new(child);
        Ok(())
    }

    /// Ends the links of children whose parent is no longer active, once they kept firing
    /// for [`LINK_GRACE`] after it went.
    fn end_orphaned_links(&mut self) {
        for pos in 0..self.state.active.len() {
            let Some(parent) = self.state.active[pos].follows() else {
                continue;
            };
            if self.position(parent).is_some() {
                continue;
            }
            let mut child = Incident::clone(&self.state.active[pos]);
            let gone_at = child.note_parent_gone(self.now).unwrap_or(self.now);
            if self.now.duration_since(gone_at) < LINK_GRACE {
                if self.state.active[pos].parent_link() != child.parent_link() {
                    self.out.writes.push(Write::UpdateIncident(child.clone()));
                    self.state.active[pos] = Arc::new(child);
                }
                continue;
            }
            child.end_link();
            let untriaged = child.untriaged();
            child.set_untriaged(false);
            let parent_title = self
                .title_of(parent)
                .unwrap_or_else(|| "its cause".to_owned());
            self.out.writes.push(Write::UpdateIncident(child.clone()));
            if let Some(gone) = self
                .state
                .resolved
                .values()
                .find(|i| i.id() == parent)
                .cloned()
            {
                self.timeline(
                    &gone,
                    UNAFFECTED_KIND,
                    format!("no longer only a symptom: {}", child.title()),
                    json!({ "child": child.id() }),
                );
            }
            self.timeline(
                &child,
                "incident.unlinked",
                format!("still failing after {parent_title} resolved"),
                json!({ "parent": parent }),
            );
            let notify = self.notify_for_host(&child);
            let kind = EventKind::IncidentOutlivedCause {
                parent,
                parent_title,
            };
            self.event(kind, &child, notify);
            if untriaged && confirmed(&child) {
                self.request_triage(&child, notify);
            }
            self.state.active[pos] = Arc::new(child);
        }
    }
}
