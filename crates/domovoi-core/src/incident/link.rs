//! Links between incidents: an incident that follows the open incident that caused it, and
//! the link triage proposes before the owner decides.

use jiff::Timestamp;

use super::state::Incident;
use crate::id::{IncidentId, RelationId};
use crate::knowledge::{RelationKind, SubjectRef};
use crate::signal::Signal;
use crate::triage::is_security_check;

/// Why an incident follows its parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LinkVia {
    /// A relation the owner approved says the incident's subject needs the parent's.
    Relation {
        /// The relation.
        relation: RelationId,
    },
    /// The owner confirmed a proposed link that stands for this episode only.
    Owner,
}

/// The incident this one follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Link {
    /// The incident that caused this one.
    pub parent: IncidentId,
    /// Why.
    pub via: LinkVia,
    /// When the link was made.
    pub at: Timestamp,
    /// When the parent was first seen resolved or gone while this incident still fired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_gone_at: Option<Timestamp>,
}

/// Which way a proposed link points, seen from the incident triage looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkDirection {
    /// The other incident caused this one.
    CausedBy,
    /// This incident caused the other one.
    Causing,
}

/// A link triage proposed and nobody has decided yet. It is kept on the incident that would
/// follow, whichever incident triage looked at.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LinkProposal {
    /// The incident that would be the parent.
    pub parent: IncidentId,
    /// The lasting relation proposed with it, if any: confirming the link makes it the
    /// owner's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relation: Option<ProposedEdge>,
    /// Triage's one sentence on why.
    pub why: String,
    /// When it was proposed.
    pub at: Timestamp,
}

/// A relation proposed between two subjects, not yet stored as the owner's.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProposedEdge {
    /// The subject that needs the other.
    pub from: SubjectRef,
    /// How.
    pub kind: RelationKind,
    /// The subject it needs.
    pub to: SubjectRef,
}

impl Incident {
    /// The incident this one follows, if it is linked.
    #[must_use]
    pub fn parent_link(&self) -> Option<&Link> {
        self.parent_link.as_ref()
    }

    /// The parent this incident follows, if it is linked.
    #[must_use]
    pub fn follows(&self) -> Option<IncidentId> {
        self.parent_link.map(|link| link.parent)
    }

    /// Whether this incident may follow `parent`: never itself, never a security incident,
    /// never a parent it was unlinked from in this episode, and not while it follows another.
    #[must_use]
    pub fn may_follow(&self, parent: IncidentId) -> bool {
        parent != self.id
            && self.parent_link.is_none()
            && !is_security_check(&self.check)
            && !self.unlinked.contains(&parent)
    }

    /// Makes this incident follow `parent`, and returns whether it does now; see
    /// [`Self::may_follow`]. A proposal for the same parent is settled by it.
    pub fn follow(&mut self, parent: IncidentId, via: LinkVia, at: Timestamp) -> bool {
        if !self.may_follow(parent) {
            return false;
        }
        self.parent_link = Some(Link {
            parent,
            via,
            at,
            parent_gone_at: None,
        });
        if self.proposal.as_ref().is_some_and(|p| p.parent == parent) {
            self.proposal = None;
        }
        true
    }

    /// Notes that the parent is no longer active, and returns when that was first noted.
    pub fn note_parent_gone(&mut self, at: Timestamp) -> Option<Timestamp> {
        let link = self.parent_link.as_mut()?;
        Some(*link.parent_gone_at.get_or_insert(at))
    }

    /// Ends the link, if any, and remembers the parent so the pair is not linked again in
    /// this episode.
    pub fn end_link(&mut self) -> Option<Link> {
        let link = self.parent_link.take()?;
        self.unlinked.insert(link.parent);
        Some(link)
    }

    /// The link triage proposed, if one waits for the owner.
    #[must_use]
    pub fn proposal(&self) -> Option<&LinkProposal> {
        self.proposal.as_ref()
    }

    /// Keeps `proposal` for the owner, and returns whether it was kept: only an incident that
    /// may follow its parent gets one, and a newer proposal replaces an older one.
    pub fn propose(&mut self, proposal: LinkProposal) -> bool {
        if !self.may_follow(proposal.parent) {
            return false;
        }
        self.proposal = Some(proposal);
        true
    }

    /// Turns the proposal down: it is dropped and its parent is not linked again in this
    /// episode.
    pub fn refuse_proposal(&mut self) -> Option<LinkProposal> {
        let proposal = self.proposal.take()?;
        self.unlinked.insert(proposal.parent);
        Some(proposal)
    }

    /// Whether triage was skipped because the incident followed its parent from the start.
    #[must_use]
    pub fn untriaged(&self) -> bool {
        self.untriaged
    }

    /// Records whether triage was skipped because the incident follows its parent.
    pub fn set_untriaged(&mut self, untriaged: bool) {
        self.untriaged = untriaged;
    }

    /// Starts a new episode for links: a reopened incident may follow anything again.
    pub(super) fn forget_links(&mut self) {
        self.parent_link = None;
        self.proposal = None;
        self.unlinked.clear();
        self.untriaged = false;
    }

    /// Remembers which check and target the member `signal` is, so the member's subject can
    /// be found later; a fingerprint alone does not say.
    pub fn describe_member(&mut self, signal: &Signal) {
        let fingerprint = signal.fingerprint();
        if fingerprint != self.fingerprint {
            self.member_targets.insert(
                fingerprint,
                (signal.check().clone(), signal.target().cloned()),
            );
        }
    }
}
