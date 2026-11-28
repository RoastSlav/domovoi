//! A host's first minutes: what it finds while it settles in goes out as one summary.
//!
//! A host that connects for the first time (or after a re-enroll) finds a burst of things
//! that were already true: a full disk, swap in use, a service that was down. One card and
//! one thread each would bury the channel. So non-critical findings in the first
//! [`JOIN_WINDOW`] are held and, when it ends, sent as one message per host; a critical
//! finding is never held. Pure.

use std::fmt::Write;

use domovoi_core::{HeldItem, IncidentId, Severity};
use jiff::{SignedDuration, Timestamp};

/// How long after it enrolled a host's non-critical findings are gathered.
pub const JOIN_WINDOW: SignedDuration = SignedDuration::from_mins(10);

/// How long after the window ends a finding that was first seen inside it may still join:
/// an incident opens only after `confirm_runs` runs of its check, which with a five minute
/// check interval is later than the window.
pub const CONFIRM_SLACK: SignedDuration = SignedDuration::from_mins(15);

/// How long a finding that confirmed after the window waits for others of its host.
pub const LATE_GATHER: SignedDuration = SignedDuration::from_mins(1);

/// The most findings a summary lists; the rest are counted.
const MAX_LISTED: usize = 20;

/// A host that is still settling in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joining {
    /// The host's name, for the summary.
    pub host: String,
    /// When the window ends.
    pub until: Timestamp,
}

impl Joining {
    /// The window of a host whose agent enrolled at `enrolled_at`.
    #[must_use]
    pub fn since(host: String, enrolled_at: Timestamp) -> Self {
        Self {
            host,
            until: enrolled_at.checked_add(JOIN_WINDOW).unwrap_or(enrolled_at),
        }
    }

    /// Whether findings at `now` are still gathered.
    #[must_use]
    pub fn is_open(&self, now: Timestamp) -> bool {
        now < self.until
    }

    /// Whether a finding first seen at `first_seen` and confirmed at `now` belongs in the
    /// summary: it was first seen inside the window, and confirmed inside it or within
    /// [`CONFIRM_SLACK`] after.
    #[must_use]
    pub fn holds(&self, first_seen: Timestamp, now: Timestamp) -> bool {
        first_seen < self.until && now < self.until.checked_add(CONFIRM_SLACK).unwrap_or(self.until)
    }

    /// When a finding confirmed at `now` is released: with the window, or for a late one
    /// [`LATE_GATHER`] from now, so findings that confirm together go out together.
    #[must_use]
    pub fn release_at(&self, now: Timestamp) -> Timestamp {
        if now < self.until {
            self.until
        } else {
            now.checked_add(LATE_GATHER).unwrap_or(now)
        }
    }
}

/// One finding of a summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedFinding {
    /// The incident it belongs to.
    pub incident: IncidentId,
    /// What was held for it.
    pub item: HeldItem,
}

/// The findings of one host's first minutes, worst first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedSummary {
    /// The host's name.
    pub host: String,
    /// The findings, most severe first, then oldest first.
    pub findings: Vec<JoinedFinding>,
}

impl JoinedSummary {
    /// The headline, such as `qa-root joined: 5 findings to review`.
    #[must_use]
    pub fn title(&self) -> String {
        let n = self.findings.len();
        format!(
            "{} joined: {n} finding{} to review",
            self.host,
            if n == 1 { "" } else { "s" }
        )
    }

    /// The worst severity among the findings.
    #[must_use]
    pub fn severity(&self) -> Severity {
        self.findings
            .iter()
            .map(|f| f.item.severity)
            .max()
            .unwrap_or(Severity::Info)
    }

    /// The message body: one line per finding, worst first, each with its incident page when
    /// the hub has a public address (the card buttons live there).
    #[must_use]
    pub fn render(&self, web_url: Option<&str>) -> String {
        let (late, early): (Vec<&JoinedFinding>, Vec<&JoinedFinding>) =
            self.findings.iter().partition(|f| f.item.late);
        let mut text = if early.is_empty() {
            format!(
                "{} found these after its first minutes. Critical findings were sent when they happened.\n",
                self.host
            )
        } else {
            format!(
                "What {} found in its first minutes. Critical findings were sent when they happened.\n",
                self.host
            )
        };
        if let Some(base) = web_url {
            _ = writeln!(
                text,
                "Decide about each one on the review page: {}/hosts/{}/review",
                base.trim_end_matches('/'),
                self.host
            );
        }
        let mut budget = MAX_LISTED;
        budget -= list_findings(&mut text, &early, web_url, budget);
        if !early.is_empty() && !late.is_empty() {
            text.push_str("Found later, after its first minutes:\n");
        }
        list_findings(&mut text, &late, web_url, budget);
        if self.findings.len() > MAX_LISTED {
            _ = writeln!(
                text,
                "- and {} more on the Incidents page",
                self.findings.len() - MAX_LISTED
            );
        }
        text
    }
}

/// Appends one line per finding, at most `budget` of them, and returns how many it wrote.
fn list_findings(
    text: &mut String,
    findings: &[&JoinedFinding],
    web_url: Option<&str>,
    budget: usize,
) -> usize {
    let mut written = 0;
    for finding in findings.iter().take(budget) {
        let resolved = if finding.item.resolved {
            " (resolved)"
        } else {
            ""
        };
        _ = write!(text, "- {}{resolved}", finding.item.line);
        if let Some(base) = web_url {
            _ = write!(
                text,
                " ({}/incidents/{})",
                base.trim_end_matches('/'),
                finding.incident
            );
        }
        text.push('\n');
        written += 1;
    }
    written
}

/// Groups held findings by host name into summaries, the host with the worst finding first.
#[must_use]
pub fn summarize(held: Vec<(IncidentId, HeldItem)>) -> Vec<JoinedSummary> {
    let mut summaries: Vec<JoinedSummary> = Vec::new();
    for (incident, item) in held {
        let Some(host) = item.group.clone() else {
            continue;
        };
        let finding = JoinedFinding { incident, item };
        match summaries.iter_mut().find(|s| s.host == host) {
            Some(summary) => summary.findings.push(finding),
            None => summaries.push(JoinedSummary {
                host,
                findings: vec![finding],
            }),
        }
    }
    for summary in &mut summaries {
        summary
            .findings
            .sort_by_key(|f| (std::cmp::Reverse(f.item.severity), f.item.held_at));
    }
    summaries.sort_by(|a, b| {
        b.severity()
            .cmp(&a.severity())
            .then_with(|| a.host.cmp(&b.host))
    });
    summaries
}
