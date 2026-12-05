//! What a person's answer to an investigation's question decides about a security event.
//!
//! A model never calls a security event expected. A person can: when the investigation asks
//! "was this you?" with the confirmation form and the person picks an answer, the hub records
//! it on the incident's timeline, and the report shown afterwards is rewritten from that
//! record, not from the model's words. "Yes" counts only together with the dismissal it
//! caused, so it carries the same authorization and audit as dismissing.

use jiff::Timestamp;
use serde_json::{Value, json};

use crate::operation::AnswerChoice;
use crate::ports::IncidentTimelineEntry;
use crate::signal::CheckKey;
use crate::verdict::Verdict;

use super::report::{HEADLINE_MAX_CHARS, TriageReport};
use super::security::{current_episode, is_security_check};

/// The timeline kind of a person's answer to a confirmation question.
pub const OWNER_ANSWERED_KIND: &str = "owner.answered";

/// Opens `details` of a report rewritten after the owner said they made the change.
pub const OWNER_CONFIRMED: &str = "The owner confirmed in the investigation that they made \
this change.";

/// Opens `details` of a report rewritten after the owner said they did not make the change.
pub const OWNER_DENIED: &str = "The owner said in the investigation that they did not make \
this change.";

const NOT_ACCEPTED: &str = "The model's own text, not accepted:";

/// A person's answer to a confirmation question, as the timeline records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerAnswer {
    /// What they picked.
    pub choice: AnswerChoice,
    /// When they answered.
    pub at: Timestamp,
}

/// The `detail` of an [`OWNER_ANSWERED_KIND`] entry.
#[must_use]
pub fn answer_detail(
    choice: AnswerChoice,
    by: &str,
    operation: &str,
    question: &str,
    note: Option<&str>,
) -> Value {
    json!({
        "choice": choice.name(),
        "by": by,
        "operation": operation,
        "question": question,
        "note": note,
    })
}

/// The newest answer in the incident's current episode, with the position of its entry. A
/// "yes" counts only when the same episode holds the dismissal that came with it.
#[must_use]
pub fn owner_answer(
    check: &CheckKey,
    entries: &[IncidentTimelineEntry],
) -> Option<(usize, OwnerAnswer)> {
    if !is_security_check(check) {
        return None;
    }
    let episode = current_episode(check, entries);
    let offset = entries.len() - episode.len();
    let (index, entry) = episode
        .iter()
        .enumerate()
        .rev()
        .find(|(_, entry)| entry.kind == OWNER_ANSWERED_KIND)?;
    let choice = match entry.detail["choice"].as_str()? {
        "yes" => AnswerChoice::Yes,
        "no" => AnswerChoice::No,
        _ => return None,
    };
    let dismissed = episode.iter().any(|entry| entry.kind == "human.dismissed");
    if choice == AnswerChoice::Yes && !dismissed {
        return None;
    }
    Some((
        offset + index,
        OwnerAnswer {
            choice,
            at: entry.at,
        },
    ))
}

impl TriageReport {
    /// Rewrites a security report from a person's answer. "Yes" makes it `EXPECTED` with the
    /// cause "You confirmed you made this change" and no next step; "No" keeps it at
    /// `ACTION_NEEDED` or above and points to the credentials and the way in. The model's own
    /// text stays in `details`. Returns whether it changed anything.
    pub fn apply_owner_answer(&mut self, answer: &OwnerAnswer, title: &str) -> bool {
        let (marker, verdict) = match answer.choice {
            AnswerChoice::Yes => (OWNER_CONFIRMED, Verdict::Expected),
            AnswerChoice::No => (OWNER_DENIED, Verdict::ActionNeeded),
        };
        // A report already rewritten keeps its details; only its wording is brought up to date
        // (an earlier build wrote the time as an ISO string and repeated the cause in the summary).
        let rewritten = self.details.starts_with(marker);
        let earlier = self.details.trim();
        let kept = if rewritten {
            String::new()
        } else if earlier.contains(NOT_ACCEPTED) {
            earlier.to_owned()
        } else {
            let mut text = format!(
                "{NOT_ACCEPTED}\nheadline: {}\nsummary: {}\ncause: {}\nnext step: {}",
                self.headline, self.summary, self.cause, self.next_step
            );
            for step in &self.manual_steps {
                text.push_str("\nby hand: ");
                text.push_str(step);
            }
            if !earlier.is_empty() {
                text.push_str("\n\n");
                text.push_str(earlier);
            }
            text
        };
        if !rewritten {
            self.details = format!("{marker}\n\n{kept}");
        }
        // Stored times are UTC; the page shows them in the viewer's zone, as it does the headline's.
        let when = crate::clock_text::clock_in(answer.at, &jiff::tz::TimeZone::UTC);
        let (prefix, cause, next_step) = match answer.choice {
            AnswerChoice::Yes => (
                "Expected: ",
                format!("You confirmed you made this change ({when})."),
                "Nothing to do.".to_owned(),
            ),
            AnswerChoice::No => (
                "Not you: ",
                format!("You said you did not make this change ({when})."),
                "Change the affected credentials and close the way in.".to_owned(),
            ),
        };
        let headline: String = format!("{prefix}{title}")
            .chars()
            .take(HEADLINE_MAX_CHARS)
            .collect();
        // The cause is its own field; a summary that repeated it would be flagged as a repeat.
        let summary = format!("A security event was recorded: {title}.");
        if rewritten
            && self.verdict == verdict
            && self.headline == headline
            && self.summary == summary
            && self.cause == cause
            && self.next_step == next_step
        {
            return false;
        }
        self.verdict = verdict;
        self.headline = headline;
        self.summary = summary;
        self.cause = cause;
        self.next_step = next_step;
        self.manual_steps.clear();
        self.proposals.clear();
        true
    }
}
