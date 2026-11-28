//! Hub side of a host's join summary: when an incident belongs to a host that has just
//! enrolled, and how its summary is sent.

use domovoi_core::ports::{HostRepo, OutboundMessage};
use domovoi_engine::events::{DomainEvent, EventKind};
use jiff::{SignedDuration, Timestamp};
use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};

use domovoi_engine::notify::{CONFIRM_SLACK, JoinedSummary, Joining, LATE_GATHER, NotifyAction};

use super::Delivery;

/// The first release time logged for each host, so a window is announced once.
static ANNOUNCED: LazyLock<Mutex<BTreeMap<String, Timestamp>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));

/// Whether a hold of `host` that is released at `release_at` opens a window nobody has been told
/// about yet. Every finding of one window is released between the window's end and
/// [`CONFIRM_SLACK`] plus [`LATE_GATHER`] after it, and a late finding's release time differs
/// from the others', so the host and the exact time cannot be the key.
pub(super) fn opens_window(
    seen: &mut BTreeMap<String, Timestamp>,
    host: &str,
    release_at: Timestamp,
) -> bool {
    let span = CONFIRM_SLACK
        .checked_add(LATE_GATHER)
        .unwrap_or(SignedDuration::MAX);
    let same_window = seen
        .get(host)
        .is_some_and(|first| first.checked_add(span).is_ok_and(|end| release_at < end));
    if !same_window {
        seen.insert(host.to_owned(), release_at);
    }
    !same_window
}

impl Delivery {
    /// Logs, once per host and window, that a host's first findings are being held.
    pub(in crate::runtime) fn announce_holds(&self, actions: &[NotifyAction]) {
        for action in actions {
            let NotifyAction::Hold { item, .. } = action else {
                continue;
            };
            let (Some(host), Some(until)) = (item.group.as_deref(), item.release_at) else {
                continue;
            };
            let fresh = opens_window(
                &mut ANNOUNCED
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
                host,
                until,
            );
            if fresh {
                tracing::info!(
                    host,
                    release_at = %until,
                    first = %item.line,
                    "holding the first findings of {host} for 10 minutes: they go out as one summary, critical ones are sent at once"
                );
            }
        }
    }

    /// The join window of the incident's host, when this event opens or reopens an incident
    /// of a host whose agent enrolled within it and someone is there to read a summary.
    pub(in crate::runtime) async fn joining(&self, event: &DomainEvent) -> Option<Joining> {
        if !event.notify
            || self.notifiers.is_empty()
            || !matches!(
                event.kind,
                EventKind::IncidentOpened | EventKind::IncidentReopened
            )
        {
            return None;
        }
        let id = event.incident.host();
        let host = self.store.get_host(id).await.ok()??;
        let agent = self.store.live_agent(id).await.ok()??;
        Some(Joining::since(host.name.to_string(), agent.enrolled_at))
    }

    /// The line that tells what the hub accepted as known conditions for `host_name` when it
    /// joined: its listeners and the containers that were already there. `None` when there
    /// are none, or the hub cannot tell.
    async fn accepted_line(&self, host_name: &str) -> Option<String> {
        let name = domovoi_core::HostName::parse(host_name).ok()?;
        let host = self.store.get_host_by_name(&name).await.ok()??;
        let rules = crate::services::first_scan::known_conditions(&*self.store, host.id)
            .await
            .ok()?;
        let listeners = rules
            .iter()
            .filter(|rule| rule.check.as_str() == "security.new_port")
            .count();
        let containers = rules.len() - listeners;
        if rules.is_empty() {
            return None;
        }
        Some(format!(
            "Accepted as known conditions, to review with the rest: {listeners} listener{} and {containers} container{}.\n",
            if listeners == 1 { "" } else { "s" },
            if containers == 1 { "" } else { "s" },
        ))
    }

    /// Sends one host's summary through every notifier; how many accepted it.
    pub(in crate::runtime) async fn send_join_summary(&self, summary: &JoinedSummary) -> usize {
        let web = self.config.web.public_url.as_ref().map(ToString::to_string);
        let mut markdown = summary.render(web.as_deref());
        if let Some(line) = self.accepted_line(&summary.host).await {
            markdown.push_str(&line);
        }
        self.send_all(OutboundMessage {
            title: summary.title(),
            markdown,
            severity: Some(summary.severity()),
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn the_hold_of_a_window_is_logged_once_however_late_the_findings_confirm() {
        let mut seen = BTreeMap::new();
        let end = at("2026-11-28T12:10:00Z");
        assert!(
            opens_window(&mut seen, "kuker", end),
            "the first hold is announced"
        );
        for minutes in [0, 1, 3, 9, 15] {
            let late = end.checked_add(SignedDuration::from_mins(minutes)).unwrap();
            assert!(
                !opens_window(&mut seen, "kuker", late),
                "a hold released {minutes} min after the window end is the same window"
            );
        }
        assert!(
            opens_window(&mut seen, "nas", end),
            "another host has its own window"
        );
        let next = end.checked_add(SignedDuration::from_hours(2)).unwrap();
        assert!(
            opens_window(&mut seen, "kuker", next),
            "a host that enrolled again hours later is announced again"
        );
    }
}
