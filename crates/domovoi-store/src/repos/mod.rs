//! One implementation per repository port, all on [`crate::Store`].

mod accounts;
mod admission;
mod audit;
mod containment;
mod conversations;
mod conversations_rows;
mod hosts;
mod incidents;
mod incidents_batch;
mod incidents_list;
mod install;
mod knowledge;
mod notes;
mod notifier_events;
mod notify;
mod operations;
mod operations_load;
mod operations_rows;
mod permit;
mod policy;
mod signals;
mod triage;

pub use notes::SNIPPET_CHARS;

pub(crate) use incidents::{
    DiscardOutcome, discard_pending_incident, insert_incident, insert_incident_event,
    update_incident,
};
pub(crate) use knowledge::apply_admin;
pub(crate) use notes::{insert_note, update_note};
pub(crate) use signals::insert_signal_and_link;
