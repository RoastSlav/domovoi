//! Chat commands: `/status`, `/incidents`, `/mute <incident> <1h|4h|24h>` and `/digest`,
//! answered through the same services as the API.

use domovoi_chat::discord::ids::short_id;
use domovoi_core::OutboundMessageId;
use domovoi_core::ports::{IncidentFilter, MessageKind, OutboundMessage, Page};
use domovoi_core::{Host, Incident, IncidentId};
use jiff::SignedDuration;
use serde_json::json;

use super::{Accepted, Actor, InteractionAuthorizer};

/// The most incidents `/incidents` lists.
pub const LIST_MAX: usize = 10;

/// What `/mute` accepts.
fn mute_duration(text: &str) -> Option<SignedDuration> {
    match text {
        "1h" => Some(SignedDuration::from_hours(1)),
        "4h" => Some(SignedDuration::from_hours(4)),
        "24h" => Some(SignedDuration::from_hours(24)),
        _ => None,
    }
}

const TRY_AGAIN: &str = "Something went wrong; try again";

impl InteractionAuthorizer {
    async fn active(&self) -> Result<Vec<Incident>, String> {
        let filter = IncidentFilter {
            active: Some(true),
            ..IncidentFilter::default()
        };
        self.chat
            .incidents
            .list(&filter, &Page::first(Page::MAX_LIMIT))
            .await
            .map(|page| page.items)
            .map_err(|_| TRY_AGAIN.to_owned())
    }

    fn incident_url(&self, incident: IncidentId) -> String {
        let base = self
            .chat
            .public_url
            .as_str()
            .trim_end_matches('/')
            .to_owned();
        format!("{base}/incidents/{incident}")
    }

    pub(super) async fn command(
        &self,
        name: &str,
        args: &[String],
        actor: &Actor<'_>,
    ) -> Result<Accepted, String> {
        let subject = format!("command:{name}");
        match name {
            "status" => self.status(subject, args).await,
            "incidents" => self.incidents(subject).await,
            "mute" => self.mute(actor, args).await,
            "digest" => self.digest(subject).await,
            _ => Err(format!("Unknown command /{name}")),
        }
    }

    /// `/status`, or only the host named in the first argument when `/status <host>`
    /// asks about one machine; its profile summary is appended to that host's line.
    async fn status(&self, subject: String, args: &[String]) -> Result<Accepted, String> {
        let all = self
            .chat
            .hosts
            .list_hosts()
            .await
            .map_err(|_| TRY_AGAIN.to_owned())?;
        if all.is_empty() {
            return Ok(Accepted::new("status", subject, "No hosts yet."));
        }
        let wanted = args.first().map(|name| name.trim().to_lowercase());
        let listed: Vec<Host> = match wanted.as_ref() {
            None => all,
            Some(name) => {
                let found = all
                    .iter()
                    .filter(|host| host.name.to_string().to_lowercase() == name.as_str())
                    .cloned()
                    .collect::<Vec<Host>>();
                if found.is_empty() {
                    let names = all
                        .iter()
                        .map(|known| format!("{}", known.name))
                        .collect::<Vec<String>>()
                        .join(", ");
                    return Err(format!("No host {}; the hosts are {}", name, names));
                }
                found
            }
        };
        let mut lines = Vec::with_capacity(listed.len());
        for host in &listed {
            let dto = self
                .services
                .hosts
                .status(host)
                .await
                .map_err(|_| TRY_AGAIN.to_owned())?;
            let agent = match (dto.connected, &dto.version) {
                (true, Some(v)) => format!("connected, agent {v}"),
                (true, None) => "connected".to_owned(),
                (false, _) => "offline".to_owned(),
            };
            let open = match dto.open_incidents {
                0 => "no open incidents".to_owned(),
                1 => "1 open incident".to_owned(),
                n => format!("{n} open incidents"),
            };
            let extra = match wanted.as_ref() {
                None => String::new(),
                Some(name) => {
                    let summary = self
                        .services
                        .briefing
                        .profile_summary(host)
                        .await
                        .map_err(|_| TRY_AGAIN.to_owned())?;
                    if summary.is_empty() {
                        format!(" No profile yet for {name}.")
                    } else {
                        format!("\n{summary}")
                    }
                }
            };
            lines.push(format!("• **{}**: {agent}, {open}{extra}", dto.name));
        }
        Ok(Accepted::new("status", subject, lines.join("\n")))
    }

    async fn incidents(&self, subject: String) -> Result<Accepted, String> {
        let active = self.active().await?;
        if active.is_empty() {
            return Ok(Accepted::new("incidents", subject, "No open incidents."));
        }
        let mut lines: Vec<String> = active
            .iter()
            .take(LIST_MAX)
            .map(|i| {
                format!(
                    "• `{}` {} {} — <{}>",
                    short_id(i.id()),
                    i.severity().to_string().to_uppercase(),
                    i.title(),
                    self.incident_url(i.id())
                )
            })
            .collect();
        if active.len() > LIST_MAX {
            lines.push(format!(
                "…and {} more in the web UI.",
                active.len() - LIST_MAX
            ));
        }
        Ok(Accepted::new("incidents", subject, lines.join("\n")))
    }

    async fn mute(&self, actor: &Actor<'_>, args: &[String]) -> Result<Accepted, String> {
        let [short, duration] = args else {
            return Err("Use /mute incident:<id> duration:<1h|4h|24h>".to_owned());
        };
        let duration = mute_duration(duration).ok_or("The duration must be 1h, 4h or 24h")?;
        let wanted = short.trim().to_ascii_lowercase();
        let matches: Vec<IncidentId> = self
            .active()
            .await?
            .iter()
            .map(Incident::id)
            .filter(|id| short_id(*id) == wanted || id.to_string() == wanted)
            .collect();
        let incident = match matches.as_slice() {
            [one] => *one,
            [] => return Err(format!("No open incident {wanted}")),
            _ => {
                return Err(format!(
                    "{wanted} matches several incidents; use the full id"
                ));
            }
        };
        let now = self.chat.clock.now();
        let until = now.checked_add(duration).unwrap_or(now);
        self.services
            .incidents
            .mute(&actor.caller(), incident, until)
            .await
            .map_err(|e| e.person_text())?;
        Ok(Accepted::new(
            "mute",
            format!("incident:{incident}"),
            format!("Muted {wanted} for {}", args[1]),
        )
        .with_detail(json!({ "minutes": duration.as_mins() })))
    }

    async fn digest(&self, subject: String) -> Result<Accepted, String> {
        let notifier = self
            .chat
            .notifier
            .clone()
            .ok_or("No chat is configured to send the digest to")?;
        let digest = self
            .services
            .briefing
            .digest()
            .await
            .map_err(|_| TRY_AGAIN.to_owned())?;
        let message = OutboundMessage::new(
            MessageKind::Digest,
            OutboundMessageId::new(),
            format!("Daily digest for {}", digest.date),
            digest.markdown,
            None,
        );
        notifier.send(&message).await.map_err(|err| {
            tracing::warn!(%err, "could not send the digest");
            "Could not send the digest to the chat; try again later.".to_owned()
        })?;
        Ok(Accepted::new("digest", subject, "Digest sent"))
    }
}
