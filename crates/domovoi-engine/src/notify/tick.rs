//! Time-driven notifications: reminders and releasing the held queue. Pure.

use std::fmt::Write;

use domovoi_core::{HeldItem, Incident, IncidentId, IncidentStatus, NotifyState, Severity};
use jiff::Timestamp;

use super::joining::{JoinedSummary, summarize};
use super::plan::NotifyAction;
use super::quiet::in_quiet_hours;
use super::settings::NotifySettings;
use super::text::human;

/// What a tick delivers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TickPlan {
    /// Reminders, in order.
    pub actions: Vec<NotifyAction>,
    /// Incidents whose notification state changed, with the new state.
    pub states: Vec<(IncidentId, NotifyState)>,
    /// The single "while you were away" message, when quiet hours just ended.
    pub release: Option<String>,
    /// The summaries of hosts whose first minutes are over, one per host.
    pub joined: Vec<JoinedBatch>,
}

/// One host's summary and the states of the incidents it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedBatch {
    /// What to say.
    pub summary: JoinedSummary,
    /// Each covered incident with its state once the summary is out: no longer held, marked
    /// as summarized.
    pub states: Vec<(IncidentId, NotifyState)>,
    /// How long past its release time the batch is. A summary that still cannot be
    /// delivered after [`GIVE_UP_AFTER`] is replaced by a card per incident.
    pub overdue: bool,
}

/// How long a summary that cannot be delivered is retried before each finding gets a card.
pub const GIVE_UP_AFTER: jiff::SignedDuration = jiff::SignedDuration::from_mins(10);

fn reminder_every(incident: &Incident, settings: &NotifySettings) -> Option<jiff::SignedDuration> {
    match incident.severity() {
        Severity::Critical => Some(settings.remind_critical),
        Severity::Warning => Some(settings.remind_warning),
        Severity::Info => None,
    }
}

/// Reminders for open incidents and, outside quiet hours, the release of everything held.
///
/// `items` are the active and held incidents with their notification state.
#[must_use]
pub fn tick(
    items: &[(Incident, NotifyState)],
    settings: &NotifySettings,
    now: Timestamp,
) -> TickPlan {
    let quiet = in_quiet_hours(now, settings);
    let mut out = TickPlan::default();
    let mut held = Vec::new();
    let mut joined: Vec<(IncidentId, HeldItem, NotifyState)> = Vec::new();
    // A host whose summary is due takes every finding held for it, so one that confirmed a
    // moment after the window still goes out in the same message.
    let due_hosts: std::collections::BTreeSet<&str> = items
        .iter()
        .filter_map(|(_, state)| state.held.as_ref())
        .filter(|item| item.release_at.is_some_and(|at| now >= at))
        .filter_map(|item| item.group.as_deref())
        .collect();
    for (incident, state) in items {
        if let Some(item) = &state.held {
            if let Some(release_at) = item.release_at {
                let host_due = item
                    .group
                    .as_deref()
                    .is_some_and(|host| due_hosts.contains(host));
                if !quiet && (now >= release_at || host_due) {
                    let mut released = state.clone();
                    released.held = None;
                    released.summarized = true;
                    joined.push((incident.id(), item.clone(), released));
                }
                continue;
            }
            if !quiet {
                held.push(item.clone());
                let mut released = state.clone();
                released.held = None;
                out.states.push((incident.id(), released));
            }
            continue;
        }
        // A finding that went out only in a join summary or a quiet-hours release has no
        // card but was told: it gets a reminder card like any other open incident.
        let told_without_card =
            state.messages.is_empty() && (state.summarized || state.first_alert_at.is_some());
        // An incident that follows its cause is reminded of through the cause.
        if incident.status() != IncidentStatus::Open
            || incident.follows().is_some()
            || (state.messages.is_empty() && !told_without_card)
        {
            continue;
        }
        let Some(every) = reminder_every(incident, settings) else {
            continue;
        };
        if quiet && incident.severity() < Severity::Critical {
            continue;
        }
        let Some(since) = state.last_reminder_at.or(state.first_alert_at) else {
            continue;
        };
        if now.duration_since(since) < every {
            continue;
        }
        let age = human(now.duration_since(incident.opened_at()));
        let mut reminded = state.clone();
        if told_without_card {
            reminded.summarized = false;
            out.actions.push(NotifyAction::PostCard {
                incident: incident.id(),
            });
        } else {
            out.actions.push(NotifyAction::ThreadReply {
                incident: incident.id(),
                text: format!("Still ongoing ({age}): {}", incident.title()),
            });
        }
        reminded.last_reminder_at = Some(now);
        out.states.push((incident.id(), reminded));
    }
    out.joined = join_batches(joined, now);
    if !held.is_empty() {
        held.sort_by_key(|item| item.held_at);
        let mut text = format!(
            "While you were away: {} alert{}\n",
            held.len(),
            if held.len() == 1 { "" } else { "s" }
        );
        for item in &held {
            let resolved = if item.resolved { " (resolved)" } else { "" };
            _ = writeln!(text, "- {}{resolved}", item.line);
        }
        out.release = Some(text);
    }
    out
}

/// Groups the findings whose time has come into one batch per host.
fn join_batches(
    joined: Vec<(IncidentId, HeldItem, NotifyState)>,
    now: Timestamp,
) -> Vec<JoinedBatch> {
    let states: Vec<(IncidentId, NotifyState)> =
        joined.iter().map(|(id, _, s)| (*id, s.clone())).collect();
    let overdue = |item: &HeldItem| {
        item.release_at
            .and_then(|at| at.checked_add(GIVE_UP_AFTER).ok())
            .is_some_and(|limit| now >= limit)
    };
    let late: std::collections::BTreeSet<IncidentId> = joined
        .iter()
        .filter(|(_, item, _)| overdue(item))
        .map(|(id, _, _)| *id)
        .collect();
    let held: Vec<(IncidentId, HeldItem)> =
        joined.into_iter().map(|(id, item, _)| (id, item)).collect();
    summarize(held)
        .into_iter()
        .map(|summary: JoinedSummary| {
            let ids: Vec<IncidentId> = summary.findings.iter().map(|f| f.incident).collect();
            JoinedBatch {
                overdue: ids.iter().any(|id| late.contains(id)),
                states: states
                    .iter()
                    .filter(|(id, _)| ids.contains(id))
                    .cloned()
                    .collect(),
                summary,
            }
        })
        .collect()
}
