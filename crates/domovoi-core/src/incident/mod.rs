//! Incidents and the pure state machine that moves them between statuses.

mod group;
mod link;
mod state;
mod subjects;
mod transition;

pub use group::IncidentGroup;
pub use link::{Link, LinkDirection, LinkProposal, LinkVia, ProposedEdge};
pub use state::{Incident, IncidentPolicy, IncidentStatus};
pub use subjects::subject_of;
pub use transition::{IncidentChange, IncidentEvent, apply};
