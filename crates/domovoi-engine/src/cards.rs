//! Building the card for an incident. Pure.
//!
//! A card works without triage (INV-11): with no report it shows the severity, the
//! incident title and the latest signal's evidence. At most three waiting steps are
//! listed oldest first, with what each will do. Destructive steps, and steps whose
//! arguments are too long to show, never get an approve button; they get a link to the
//! web UI instead (INV-6).

use domovoi_core::clock_text::clock_in;
use domovoi_core::triage::OWNER_CONFIRMED;
use std::collections::BTreeMap;

use domovoi_core::ports::IncidentTimelineEntry;
use domovoi_core::{
    BLIND_REASON_KEY, Card, CardBadge, CardButton, CardPlan, EvidenceValue, ExecutionId, HostName,
    Incident, IncidentStatus, Risk, Signal, TriageReport, blind_notice,
};
use jiff::Timestamp;

/// Longest headline, in characters.
pub const HEADLINE_MAX_CHARS: usize = 120;
/// Longest line that says why: a cut reason would lose the part that says what to do.
const REASON_MAX_CHARS: usize = 400;
/// Most bullets on a card.
pub const MAX_BULLETS: usize = domovoi_core::card::MAX_BULLETS;
/// Most waiting steps a card lists and offers buttons for.
pub const MAX_PLANS: usize = domovoi_core::card::MAX_PLANS;

/// What the card needs from outside the incident.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardLinks {
    /// The web UI's public URL, for links.
    pub web_url: Option<String>,
    /// The single-use chat token minted for each waiting step, keyed by its execution. The
    /// store keeps only its hash, so the caller that minted it passes it here. A step without
    /// a token gets a web link instead of approve and deny buttons.
    pub tokens: BTreeMap<ExecutionId, String>,
    /// Execution steps waiting for approval.
    pub steps: Vec<WaitingStep>,
    /// Security events the report has not seen.
    pub uncovered: Option<Uncovered>,
    /// When the triage report the card quotes was written. The report's headline and next
    /// step are frozen at that moment while the fields beside them are refreshed, so a card
    /// shows the time when the incident has changed since or is resolved.
    pub report_at: Option<Timestamp>,
    /// Whether the incident materially changed after that report (see
    /// [`domovoi_core::triage::changed_since_report`]). Seeing the same condition again is
    /// not a change.
    pub changed: bool,
    /// The zone the card names times in: the hub's `hub.timezone`.
    pub zone: jiff::tz::TimeZone,
    /// What each problem that joined the incident said, oldest first (see [`grouped`]).
    pub grouped: Vec<String>,
    /// The title of the incident this one follows (see [`crate::links::follows_title`]).
    pub follows: Option<String>,
    /// The titles of the incidents that follow this one (see [`crate::links::affected`]).
    pub affected: Vec<String>,
    /// The title of the incident triage proposed this one follows (see
    /// [`crate::links::proposed_title`]).
    pub proposed: Option<String>,
}

impl CardLinks {
    /// These links with what the incident's current episode of the timeline says: when its
    /// report was written, which problems joined it, which incident it follows and which
    /// follow it.
    #[must_use]
    pub fn of_episode(mut self, incident: &Incident, current: &[IncidentTimelineEntry]) -> Self {
        self.report_at = report_time(current);
        self.changed = domovoi_core::triage::changed_since_report(incident.check(), current);
        self.grouped = grouped(current);
        self.follows = crate::links::follows_title(incident, current);
        self.affected = crate::links::affected(current);
        self.proposed = crate::links::proposed_title(incident, current);
        self
    }
}

impl Default for CardLinks {
    fn default() -> Self {
        Self {
            web_url: None,
            tokens: BTreeMap::new(),
            steps: Vec::new(),
            uncovered: None,
            report_at: None,
            changed: false,
            zone: jiff::tz::TimeZone::UTC,
            grouped: Vec::new(),
            follows: None,
            affected: Vec::new(),
            proposed: None,
        }
    }
}

/// The timeline kind of a problem joining an incident.
const GROUPED_KIND: &str = "incident.grouped";

/// What each problem that joined the incident said, oldest first, from the current episode of
/// its timeline. A listener's twin, which is the same problem, is not one of them.
#[must_use]
pub fn grouped(entries: &[IncidentTimelineEntry]) -> Vec<String> {
    entries
        .iter()
        .filter(|e| e.kind == GROUPED_KIND)
        .filter_map(|e| e.detail.get("summary")?.as_str().map(str::to_owned))
        .collect()
}

/// Most joined problems a card names; the rest are counted.
const GROUPED_NAMED: usize = 3;

/// The card line naming the problems that joined the incident.
fn grouped_bullet(grouped: &[String]) -> Option<String> {
    named_bullet("Together with", grouped)
}

/// A card line naming the first few of `grouped` after `label`, counting the rest.
fn named_bullet(label: &str, grouped: &[String]) -> Option<String> {
    if grouped.is_empty() {
        return None;
    }
    let named: Vec<&str> = grouped
        .iter()
        .take(GROUPED_NAMED)
        .map(String::as_str)
        .collect();
    let more = match grouped.len().saturating_sub(GROUPED_NAMED) {
        0 => String::new(),
        n => format!(" (+{n} more)"),
    };
    Some(clip(
        &format!("{label}: {}{more}", named.join("; ")),
        REASON_MAX_CHARS,
    ))
}

/// When the newest triage report among `entries` (the current episode of the timeline) was
/// written.
#[must_use]
pub fn report_time(entries: &[IncidentTimelineEntry]) -> Option<Timestamp> {
    entries
        .iter()
        .rev()
        .find(|e| matches!(e.kind.as_str(), "triage.report" | "triage.cached"))
        .map(|e| e.at)
}

/// A line of a report (its headline or its next step) quoted as of when it was written:
/// untouched while the report speaks for the incident, otherwise prefixed with the time it was
/// written and marked superseded. The one place that decides it: the incident page, chat
/// cards and digests all read the card. The model's words stay; they are only dated.
fn dated(text: &str, resolved: bool, links: &CardLinks, report: &TriageReport) -> String {
    // A report rewritten from the owner's "yes" already tells that it is settled.
    let Some(at) = links
        .report_at
        .filter(|_| !report.details.starts_with(OWNER_CONFIRMED))
    else {
        return text.to_owned();
    };
    let since = if resolved {
        "now resolved"
    } else if links.changed || links.uncovered.is_some() {
        "since updated"
    } else {
        return text.to_owned();
    };
    format!(
        "As of {}, superseded ({since}): {text}",
        clock_in(at, &links.zone)
    )
}

/// Security events that came after the report a card shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uncovered {
    /// How many.
    pub events: u32,
    /// The newest one, as its timeline line says it.
    pub latest: String,
}

impl Uncovered {
    /// The summary of `entries`, oldest first, as [`uncovered_events`] gives them; `None`
    /// when there are none.
    ///
    /// [`uncovered_events`]: domovoi_core::triage::uncovered_events
    #[must_use]
    pub fn of(entries: &[&IncidentTimelineEntry]) -> Option<Self> {
        entries.last().map(|newest| Self {
            events: u32::try_from(entries.len()).unwrap_or(u32::MAX),
            latest: newest.summary.clone(),
        })
    }

    fn bullet(&self) -> String {
        let events = match self.events {
            1 => "1 later security event".to_owned(),
            n => format!("{n} later security events"),
        };
        format!(
            "Not covered by this verdict: {events}, latest: {}",
            self.latest
        )
    }
}

/// How many of an incident's newest signals a card needs: one, except for a blind check,
/// whose newest signal may be the recovery that gives no reason.
#[must_use]
pub fn signals_for_card(incident: &Incident) -> u16 {
    if incident.is_monitoring_blind() {
        20
    } else {
        1
    }
}

/// The signal a card takes its evidence from, out of the newest ones, newest first.
#[must_use]
pub fn card_signal<'a>(incident: &Incident, signals: &'a [Signal]) -> Option<&'a Signal> {
    signals
        .iter()
        .find(|signal| {
            !incident.is_monitoring_blind() || signal.evidence().get(BLIND_REASON_KEY).is_some()
        })
        .or_else(|| signals.first())
}

/// One Execution step waiting for approval, as the card needs it. Built from the stored
/// record only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingStep {
    /// The execution, which is also the step id.
    pub execution: ExecutionId,
    /// The skill name.
    pub skill: String,
    /// The host it runs on.
    pub host: HostName,
    /// The risk stored when the step was proposed; `None` when unknown.
    pub risk: Option<Risk>,
    /// The arguments, sorted by name.
    pub args: Vec<(String, String)>,
    /// The first characters of the v2 plan hash, for display.
    pub plan_short: String,
    /// The first 3 bytes of the v2 plan hash as 6 hex characters, for the approve button.
    pub plan_prefix: String,
    /// When the approval window closes.
    pub expires_at: Timestamp,
    /// When the step was proposed.
    pub created_at: Timestamp,
}

/// What a step will do, from the stored record. An unknown risk is shown as the most
/// dangerous one.
fn step_plan(step: &WaitingStep) -> CardPlan {
    CardPlan {
        execution: step.execution,
        skill: step.skill.clone(),
        host: step.host.clone(),
        risk: step.risk.unwrap_or(Risk::Destructive),
        args: step.args.clone(),
        plan_short: step.plan_short.clone(),
        expires_at: step.expires_at,
    }
}

/// Whether a step may carry chat buttons: its risk is read or write and its arguments fit on
/// the card. Everything else is approved in the web UI (INV-6).
#[must_use]
pub fn step_offers_chat(step: &WaitingStep) -> bool {
    matches!(step.risk, Some(Risk::Read | Risk::Write)) && step_plan(step).args_text().is_some()
}

/// `text` cut to at most `max` characters, ending in "…" when cut.
#[must_use]
pub fn clip(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", kept.trim_end())
}

/// An evidence value as shown on a card.
#[must_use]
pub fn evidence_text(value: &EvidenceValue) -> String {
    match value {
        EvidenceValue::Text(text) => text.clone(),
        EvidenceValue::Int(n) => n.to_string(),
        EvidenceValue::Float(f) => {
            let rounded = (f * 100.0).round() / 100.0;
            rounded.to_string()
        }
        EvidenceValue::Bool(b) => b.to_string(),
    }
}

fn bullets(report: Option<&TriageReport>, latest: Option<&Signal>) -> Vec<String> {
    match (report, latest) {
        (Some(report), _) if !report.evidence.is_empty() => report
            .evidence
            .iter()
            .take(MAX_BULLETS)
            .map(|e| clip(&format!("{}: {}", e.label, e.value), HEADLINE_MAX_CHARS))
            .collect(),
        (_, Some(signal)) => signal
            .evidence()
            .iter()
            .take(MAX_BULLETS)
            .map(|(key, value)| {
                clip(
                    &format!("{key}: {}", evidence_text(value)),
                    HEADLINE_MAX_CHARS,
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The waiting steps a card may show, oldest first, at most [`MAX_PLANS`]. The store returns
/// newest first, so the order is restored from the creation time and the id.
fn waiting(steps: &[WaitingStep]) -> Vec<&WaitingStep> {
    let mut all: Vec<&WaitingStep> = steps.iter().collect();
    all.sort_by_key(|step| (step.created_at, step.execution));
    all.truncate(MAX_PLANS);
    all
}

/// The plan lines and buttons for the waiting `links.steps`.
///
/// Approve and deny carry the first hex characters of the plan hash so a press is bound to
/// the plan it showed. A step whose arguments would not fit on the card, a destructive or
/// unknown-risk one and one without a chat token get a web link instead, where every
/// argument is visible.
fn waiting_plans_and_buttons(links: &CardLinks) -> (Vec<CardPlan>, Vec<CardButton>) {
    let mut plans = Vec::new();
    let mut buttons = Vec::new();
    for step in waiting(&links.steps) {
        let plan = step_plan(step);
        match links.tokens.get(&plan.execution) {
            Some(token) if step_offers_chat(step) => {
                buttons.push(CardButton::Approve {
                    execution: plan.execution,
                    token: token.clone(),
                    plan_prefix: Some(step.plan_prefix.clone()),
                });
                buttons.push(CardButton::Deny {
                    execution: plan.execution,
                    token: token.clone(),
                });
            }
            _ => buttons.push(CardButton::OpenInWeb {
                execution: plan.execution,
            }),
        }
        plans.push(plan);
    }
    (plans, buttons)
}

fn details(report: Option<&TriageReport>) -> Option<String> {
    // Each section once: a cause or details that restates an earlier one is left out.
    let parts = report?.distinct_sections();
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

/// The card for `incident` on `host`, with the triage `report` if there is one, buttons for
/// its waiting steps, and evidence from the `latest` signal when there is no report.
#[must_use]
pub fn build_card(
    incident: &Incident,
    report: Option<&TriageReport>,
    host: &HostName,
    links: &CardLinks,
    latest: Option<&Signal>,
) -> Card {
    let resolved = incident.status() == IncidentStatus::Resolved;
    // A blind check says why and how to fix it itself; a report cannot add to that.
    let blind = blind_notice(incident, host, latest);
    let report = report.filter(|_| blind.is_none());
    let badge = match report.map(|r| r.verdict).or(incident.verdict()) {
        Some(verdict) => CardBadge::Verdict(verdict),
        None => CardBadge::Severity(incident.severity()),
    };
    let headline = clip(
        &report.map_or_else(
            || incident.title().to_owned(),
            |r| dated(&r.headline, resolved, links, r),
        ),
        HEADLINE_MAX_CHARS,
    );
    let status = match incident.status() {
        IncidentStatus::Acked => Some("Acknowledged".to_owned()),
        IncidentStatus::Muted { until } => {
            Some(format!("Muted until {}", clock_in(until, &links.zone)))
        }
        _ => None,
    };
    let mut buttons = Vec::new();
    if !resolved {
        // A button for what was already done would only answer "not possible".
        if status.is_none() {
            buttons.push(CardButton::Ack);
        }
        if matches!(incident.status(), IncidentStatus::Muted { .. }) {
            buttons.push(CardButton::Unmute);
        } else {
            buttons.push(CardButton::Mute1h);
        }
    }
    if !resolved {
        if incident.proposal().is_some() {
            buttons.push(CardButton::ConfirmLink);
            buttons.push(CardButton::NotRelated);
        } else if incident.follows().is_some() {
            buttons.push(CardButton::NotRelated);
        }
    }
    buttons.push(CardButton::Details);
    let (plans, waiting_buttons) = waiting_plans_and_buttons(links);
    buttons.extend(waiting_buttons);
    Card {
        incident: incident.id(),
        host: host.clone(),
        badge,
        headline,
        bullets: match &blind {
            Some(notice) => vec![clip(&format!("Why: {}", notice.why), REASON_MAX_CHARS)],
            None => {
                let mut bullets = bullets(report, latest);
                if let Some(affected) = named_bullet("Also affected", &links.affected) {
                    bullets.insert(0, affected);
                }
                if let Some(together) = grouped_bullet(&links.grouped) {
                    bullets.insert(0, together);
                }
                if let Some(parent) = &links.proposed {
                    let line = format!("Probably caused by: {parent} (confirm or say not related)");
                    bullets.insert(0, clip(&line, REASON_MAX_CHARS));
                }
                if let Some(parent) = &links.follows {
                    bullets.insert(0, clip(&format!("Follows: {parent}"), REASON_MAX_CHARS));
                }
                if let Some(found) = links.uncovered.as_ref().filter(|_| report.is_some()) {
                    bullets.insert(0, clip(&found.bullet(), REASON_MAX_CHARS));
                }
                bullets.truncate(MAX_BULLETS);
                bullets
            }
        },
        next_step: match blind {
            Some(notice) => Some(notice.fix),
            None => report.and_then(|r| {
                let step = r.next_step.trim();
                (!step.is_empty()).then(|| dated(step, resolved, links, r))
            }),
        },
        buttons,
        plans,
        details: details(report),
        resolved,
        status,
    }
}
