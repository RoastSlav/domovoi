//! Hub side of a host's join summary: when an incident belongs to a host that has just
//! enrolled, and how its summary is sent.

use domovoi_core::OutboundMessageId;
use domovoi_core::ports::{HostRepo, MessageKind, OutboundMessage};
use domovoi_engine::events::{DomainEvent, EventKind};
use jiff::{SignedDuration, Timestamp};
use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};

use domovoi_engine::notify::{CONFIRM_SLACK, JoinedSummary, Joining, LATE_GATHER, NotifyAction};

use super::{Accepted, Delivery};

/// For each host, the first release time logged and how many findings its window holds, so a
/// window is announced once and later findings only add a short line.
static ANNOUNCED: LazyLock<Mutex<BTreeMap<String, (Timestamp, u32)>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));

/// What one hold means for the log.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum HoldNote {
    /// It opens a window nobody has been told about yet.
    Opens,
    /// It joins a window already announced, which now holds `held` findings.
    Adds {
        /// How many findings the window holds, this one included.
        held: u32,
    },
}

/// Says whether a hold of `host` that is released at `release_at` opens a window nobody has
/// been told about yet, or joins one. Every finding of one window is released between the
/// window's end and [`CONFIRM_SLACK`] plus [`LATE_GATHER`] after it, and a late finding's
/// release time differs from the others', so the host and the exact time cannot be the key.
pub(super) fn note_hold(
    seen: &mut BTreeMap<String, (Timestamp, u32)>,
    host: &str,
    release_at: Timestamp,
) -> HoldNote {
    let span = CONFIRM_SLACK
        .checked_add(LATE_GATHER)
        .unwrap_or(SignedDuration::MAX);
    if let Some((first, held)) = seen.get_mut(host)
        && first.checked_add(span).is_ok_and(|end| release_at < end)
    {
        *held += 1;
        return HoldNote::Adds { held: *held };
    }
    seen.insert(host.to_owned(), (release_at, 1));
    HoldNote::Opens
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
            let note = note_hold(
                &mut ANNOUNCED
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
                host,
                until,
            );
            match note {
                HoldNote::Opens => tracing::info!(
                    host,
                    release_at = %until,
                    first = %item.line,
                    "holding the first findings of {host} for 10 minutes: they go out as one summary, critical ones are sent at once"
                ),
                HoldNote::Adds { held } => tracing::info!(
                    host,
                    held,
                    finding = %item.line,
                    "added 1 more to the first findings held for {host}: {held} so far"
                ),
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
    pub(in crate::runtime) async fn send_join_summary(&self, summary: &JoinedSummary) -> Accepted {
        let web = self.config.web.public_url.as_ref().map(ToString::to_string);
        let mut markdown = summary.render(web.as_deref());
        if let Some(line) = self.accepted_line(&summary.host).await {
            markdown.push_str(&line);
        }
        self.send_counted(OutboundMessage::new(
            MessageKind::JoinSummary,
            OutboundMessageId::new(),
            summary.title(),
            markdown,
            Some(summary.severity()),
        ))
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
        assert_eq!(
            note_hold(&mut seen, "kuker", end),
            HoldNote::Opens,
            "the first hold is announced"
        );
        for (n, minutes) in [0, 1, 3, 9, 15].into_iter().enumerate() {
            let late = end.checked_add(SignedDuration::from_mins(minutes)).unwrap();
            assert_eq!(
                note_hold(&mut seen, "kuker", late),
                HoldNote::Adds {
                    held: u32::try_from(n).unwrap() + 2
                },
                "a hold released {minutes} min after the window end is the same window"
            );
        }
        assert_eq!(
            note_hold(&mut seen, "nas", end),
            HoldNote::Opens,
            "another host has its own window"
        );
        let next = end.checked_add(SignedDuration::from_hours(2)).unwrap();
        assert_eq!(
            note_hold(&mut seen, "kuker", next),
            HoldNote::Opens,
            "a host that enrolled again hours later is announced again"
        );
    }
}
