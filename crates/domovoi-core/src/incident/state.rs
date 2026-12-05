//! Incident data: status, policy and the incident record itself.

use std::collections::{BTreeMap, BTreeSet};

use jiff::{SignedDuration, Timestamp};

use super::link::{Link, LinkProposal};
use crate::fingerprint::Fingerprint;
use crate::history::EntityHistory;
use crate::id::{HostId, IncidentId};
use crate::severity::Severity;
use crate::signal::{CheckKey, Signal, SourceKind, TargetKey};
use crate::verdict::Verdict;

/// Where an incident is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IncidentStatus {
    /// Firing but not yet confirmed by enough consecutive signals.
    Pending,
    /// Confirmed and unhandled.
    Open,
    /// A human has seen it.
    Acked,
    /// Silenced until the given time.
    Muted {
        /// When the mute ends.
        until: Timestamp,
    },
    /// The condition cleared.
    Resolved,
}

impl IncidentStatus {
    /// Every status name, as [`IncidentStatus::name`] gives them.
    pub const NAMES: [&'static str; 5] = ["pending", "open", "acked", "muted", "resolved"];

    /// The status without its details, as stored and filtered: `pending`, `open`, `acked`,
    /// `muted` or `resolved`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Open => "open",
            Self::Acked => "acked",
            Self::Muted { .. } => "muted",
            Self::Resolved => "resolved",
        }
    }
}

/// Tunable behaviour of the incident state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IncidentPolicy {
    /// Consecutive firing signals needed to confirm a normal-class incident.
    pub confirm_runs: u8,
    /// How long after resolving the same fingerprint reopens the incident instead of starting a new one.
    pub reopen_window: SignedDuration,
    /// Resolve incidents that stop firing for this long; `None` means only an explicit resolve ends them.
    pub ttl: Option<SignedDuration>,
}

impl Default for IncidentPolicy {
    fn default() -> Self {
        Self {
            confirm_runs: 2,
            reopen_window: SignedDuration::from_hours(6),
            ttl: None,
        }
    }
}

/// One tracked problem on one host.
///
/// State fields are read through getters. Only [`Incident::new_pending`] and
/// [`apply`](super::apply) change an incident, so every status change goes through the
/// state machine.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Incident {
    pub(super) id: IncidentId,
    pub(super) fingerprint: Fingerprint,
    pub(super) host: HostId,
    pub(super) check: CheckKey,
    pub(super) target: Option<TargetKey>,
    pub(super) title: String,
    pub(super) status: IncidentStatus,
    pub(super) severity: Severity,
    pub(super) verdict: Option<Verdict>,
    pub(super) opened_at: Timestamp,
    pub(super) confirmed_at: Option<Timestamp>,
    pub(super) resolved_at: Option<Timestamp>,
    pub(super) last_firing_at: Timestamp,
    pub(super) firing_streak: u8,
    pub(super) occurrences: u32,
    pub(super) history: EntityHistory,
    /// Where the first signal came from; `None` for incidents stored before this was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) source: Option<SourceKind>,
    /// Fingerprints grouped into this incident, the primary one included, and whether
    /// each is still firing. Empty for an incident with a single fingerprint.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) members: BTreeMap<Fingerprint, bool>,
    /// Whether the first signal was seen while its host was still being scanned for the first
    /// time, so a person has to decide whether it is a problem.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) first_scan: bool,
    /// When a fingerprint last joined this incident as a new member. With `opened_at` it
    /// says whether the burst of problems the incident gathers is still going on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) last_grouped_at: Option<Timestamp>,
    /// Members that joined but have not fired often enough yet to count, with the firings
    /// seen. Until they do they keep nothing open and nobody is told about them, as a problem
    /// of its own would stay pending.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) unconfirmed: BTreeMap<Fingerprint, u8>,
    /// Which check and target each member is, for [`Self::subjects`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) member_targets: BTreeMap<Fingerprint, (CheckKey, Option<TargetKey>)>,
    /// The incident this one follows; see [`Self::parent_link`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) parent_link: Option<Link>,
    /// A link triage proposed that waits for the owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) proposal: Option<LinkProposal>,
    /// Parents this incident was unlinked from in this episode, never linked again until it
    /// reopens.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) unlinked: BTreeSet<IncidentId>,
    /// Whether triage was skipped because the incident followed its parent from the start.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) untriaged: bool,
}

impl Incident {
    /// Builds the initial pending incident for the first firing `signal`.
    ///
    /// The incident starts with a zero streak and zero occurrences. The caller then applies
    /// the same signal as an [`IncidentEvent::Firing`](super::IncidentEvent::Firing) so the
    /// first firing is counted once and `Immediate` signals open at once.
    #[must_use]
    pub fn new_pending(signal: &Signal, now: Timestamp) -> Self {
        Self {
            id: IncidentId::new(),
            fingerprint: signal.fingerprint(),
            host: signal.host(),
            check: signal.check().clone(),
            target: signal.target().cloned(),
            title: signal.summary().to_owned(),
            status: IncidentStatus::Pending,
            severity: signal.severity(),
            verdict: None,
            opened_at: now,
            confirmed_at: None,
            resolved_at: None,
            last_firing_at: signal.observed_at(),
            firing_streak: 0,
            occurrences: 0,
            history: EntityHistory::new(),
            source: Some(signal.source().clone()),
            members: BTreeMap::new(),
            first_scan: crate::first_scan::is_first_scan(signal.evidence()),
            last_grouped_at: None,
            unconfirmed: BTreeMap::new(),
            member_targets: BTreeMap::new(),
            parent_link: None,
            proposal: None,
            unlinked: BTreeSet::new(),
            untriaged: false,
        }
    }

    /// Whether this incident was found on its host's first scan and needs a person's review.
    #[must_use]
    pub fn first_scan(&self) -> bool {
        self.first_scan
    }

    /// Replaces the generated id, for rehydrating stored incidents and fixed test ids.
    #[must_use]
    pub fn with_id(mut self, id: IncidentId) -> Self {
        self.id = id;
        self
    }

    /// Groups another fingerprint into this incident, firing or not. The primary
    /// fingerprint becomes a member too, firing unless the incident is resolved.
    pub fn relate(&mut self, fingerprint: Fingerprint, firing: bool) {
        if self.members.is_empty() {
            let primary_firing = self.status != IncidentStatus::Resolved;
            self.members.insert(self.fingerprint, primary_firing);
        }
        self.members.insert(fingerprint, firing);
    }

    /// When the newest member joined, or when the incident opened if none has: the last time
    /// it gathered a new problem.
    #[must_use]
    pub fn last_gathered_at(&self) -> Timestamp {
        self.last_grouped_at.unwrap_or(self.opened_at)
    }

    /// Notes that a new member joined at `at`; see [`Self::last_gathered_at`].
    pub fn note_grouped(&mut self, at: Timestamp) {
        self.last_grouped_at = Some(self.last_gathered_at().max(at));
    }

    /// Groups `fingerprint` in as a member that does not count yet, having fired once.
    pub fn relate_unconfirmed(&mut self, fingerprint: Fingerprint) {
        self.relate(fingerprint, false);
        self.unconfirmed.insert(fingerprint, 1);
    }

    /// Whether `fingerprint` is a member that does not count yet.
    #[must_use]
    pub fn is_unconfirmed(&self, fingerprint: &Fingerprint) -> bool {
        self.unconfirmed.contains_key(fingerprint)
    }

    /// Counts another firing of the unconfirmed member `fingerprint` and returns whether it
    /// now has `runs` and counts; it is then an ordinary member.
    pub fn count_unconfirmed(&mut self, fingerprint: Fingerprint, runs: u8) -> bool {
        let Some(seen) = self.unconfirmed.get_mut(&fingerprint) else {
            return false;
        };
        *seen = seen.saturating_add(1);
        if *seen < runs {
            return false;
        }
        self.unconfirmed.remove(&fingerprint);
        true
    }

    /// Makes the unconfirmed member `fingerprint` an ordinary member at once, however few
    /// firings it had: an immediate signal counts on its own.
    pub fn confirm_member(&mut self, fingerprint: &Fingerprint) {
        self.unconfirmed.remove(fingerprint);
    }

    /// Takes the unconfirmed member `fingerprint` out again: it cleared before it counted.
    pub fn drop_unconfirmed(&mut self, fingerprint: &Fingerprint) {
        if self.unconfirmed.remove(fingerprint).is_some() {
            self.members.remove(fingerprint);
            self.member_targets.remove(fingerprint);
        }
    }

    /// Records whether the member `fingerprint` is firing, and returns whether any member
    /// still is. For an incident with a single fingerprint this is just `firing`.
    pub fn mark_member(&mut self, fingerprint: Fingerprint, firing: bool) -> bool {
        if self.members.is_empty() {
            return firing;
        }
        if let Some(state) = self.members.get_mut(&fingerprint) {
            *state = firing;
        }
        self.members.values().any(|f| *f)
    }

    /// Whether `fingerprint` is this incident's own or one grouped into it.
    #[must_use]
    pub fn is_member(&self, fingerprint: &Fingerprint) -> bool {
        self.fingerprint == *fingerprint || self.members.contains_key(fingerprint)
    }

    /// The fingerprints grouped into this incident besides its own.
    pub fn related(&self) -> impl Iterator<Item = &Fingerprint> {
        self.members
            .keys()
            .filter(move |fp| **fp != self.fingerprint)
    }

    /// Where the first signal came from, when known.
    #[must_use]
    pub fn source(&self) -> Option<&SourceKind> {
        self.source.as_ref()
    }

    /// Sets the triage verdict. Triage output does not change the incident status.
    pub fn set_verdict(&mut self, verdict: Option<Verdict>) {
        self.verdict = verdict;
    }

    /// Unique id.
    #[must_use]
    pub fn id(&self) -> IncidentId {
        self.id
    }

    /// Identity of the problem: host, check and target.
    #[must_use]
    pub fn fingerprint(&self) -> Fingerprint {
        self.fingerprint
    }

    /// The affected host.
    #[must_use]
    pub fn host(&self) -> HostId {
        self.host
    }

    /// The check that fires.
    #[must_use]
    pub fn check(&self) -> &CheckKey {
        &self.check
    }

    /// What the check looks at.
    #[must_use]
    pub fn target(&self) -> Option<&TargetKey> {
        self.target.as_ref()
    }

    /// Short title taken from the first signal summary.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Current status.
    #[must_use]
    pub fn status(&self) -> IncidentStatus {
        self.status
    }

    /// Highest severity seen while firing.
    #[must_use]
    pub fn severity(&self) -> Severity {
        self.severity
    }

    /// Triage verdict, if any.
    #[must_use]
    pub fn verdict(&self) -> Option<Verdict> {
        self.verdict
    }

    /// When the first signal arrived.
    #[must_use]
    pub fn opened_at(&self) -> Timestamp {
        self.opened_at
    }

    /// When the incident was confirmed.
    #[must_use]
    pub fn confirmed_at(&self) -> Option<Timestamp> {
        self.confirmed_at
    }

    /// When the incident last resolved; `Some` exactly while resolved.
    #[must_use]
    pub fn resolved_at(&self) -> Option<Timestamp> {
        self.resolved_at
    }

    /// When a firing signal last arrived.
    #[must_use]
    pub fn last_firing_at(&self) -> Timestamp {
        self.last_firing_at
    }

    /// Consecutive firing signals while pending.
    #[must_use]
    pub fn firing_streak(&self) -> u8 {
        self.firing_streak
    }

    /// Firing signals folded into this incident.
    #[must_use]
    pub fn occurrences(&self) -> u32 {
        self.occurrences
    }

    /// Recorded values of the tracked measurement.
    #[must_use]
    pub fn history(&self) -> &EntityHistory {
        &self.history
    }
}
