//! One in-memory store implementing every repository port.

mod accounts;
mod admission;
mod audit;
mod audit_inspect;
mod containment;
mod conversations;
mod experience;
mod health;
mod helper_trust;
mod hosts;
mod incidents;
mod install;
mod knowledge;
mod knowledge_apply;
mod knowledge_read;
mod notify;
mod operations;
mod permit;
mod policy;
mod triage;
mod uow;
mod uow_apply;
mod uow_conversations;
mod uow_install;
mod uow_operations;
mod uow_queue;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Mutex, MutexGuard};

use domovoi_core::ports::{
    AdmissionPurpose, AggregateRef, AuditEvent, CallOutcome, CostSource, EffectRecord,
    EnrollmentToken, IncidentTimelineEntry, JournalEntry, Page, Paged, StoreError, UsageSource,
};
use domovoi_core::{
    AckRule, AckRuleId, Advisory, AdvisoryId, AgentId, AgentIdentity, AgentReport, BaselineEntry,
    DigestFact, ExecutionRecord, Fingerprint, Host, HostId, Incident, IncidentId,
    MaintenanceWindow, Note, NoteId, Operation, OperationId, Session, Signal, SignalId, StepEdge,
    StepId, StepRecord, TriageReport, User, UserId,
};
use jiff::Timestamp;
use serde_json::Value;

use crate::lock;

/// One stored model call, as the in-memory usage repository keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageRow {
    /// Provider id.
    pub provider: String,
    /// Configured model name, when known.
    pub model: Option<String>,
    /// How the call ended.
    pub outcome: CallOutcome,
    /// Prompt tokens.
    pub tokens_in: u64,
    /// Generated tokens.
    pub tokens_out: u64,
    /// Cost in millionths of a dollar; `None` when the price is unknown.
    pub cost_micros: Option<u64>,
    /// Whether the response's usage was reported, estimated or unknown; `None` for a call
    /// that produced no response.
    pub usage_source: Option<UsageSource>,
    /// Where the cost came from, when it is known.
    pub cost_source: Option<CostSource>,
    /// Of `tokens_in`, those read from the prompt cache.
    pub cache_read: u64,
    /// Of `tokens_in`, those written to the prompt cache.
    pub cache_write: u64,
    /// How long the call took, in milliseconds.
    pub latency_ms: u64,
    /// When the call started.
    pub at: Timestamp,
}

#[derive(Default, Clone)]
struct State {
    hosts: BTreeMap<HostId, Host>,
    host_icons: BTreeMap<HostId, domovoi_core::HostIcon>,
    agents: BTreeMap<AgentId, AgentIdentity>,
    reports: BTreeMap<AgentId, AgentReport>,
    tokens: BTreeMap<[u8; 32], EnrollmentToken>,
    /// Hashes of tokens that were used, so the log can tell used from unknown.
    used_tokens: std::collections::BTreeSet<[u8; 32]>,
    signals: BTreeMap<SignalId, (Signal, Option<IncidentId>)>,
    incidents: BTreeMap<IncidentId, Incident>,
    timeline: BTreeMap<IncidentId, Vec<IncidentTimelineEntry>>,
    audit: Vec<AuditEvent>,
    notes: BTreeMap<NoteId, Note>,
    /// Package artifacts, install jobs, targets and host inventories.
    install: install::InstallState,
    /// Helper key pins, latest attestation outcomes and high-water marks.
    helper: helper_trust::HelperState,
    /// The pause switch, circuit-breaker resets and unknown-outcome resolutions.
    permit: permit::PermitState,
    /// Containment blocks.
    containment: containment::ContainmentState,
    versions: BTreeMap<AggregateRef, u64>,
    journal: Vec<JournalEntry>,
    /// The last journal `seq` handed out; unlike `journal.len()` it survives pruning.
    journal_seq: u64,
    /// The highest `seq` that pruning deleted.
    journal_floor: u64,
    effects: BTreeMap<domovoi_core::EffectId, EffectRecord>,
    /// Effect ids in insertion order; `effects` keeps lookup by id.
    effect_order: Vec<domovoi_core::EffectId>,
    baselines: Vec<BaselineEntry>,
    ack_rules: BTreeMap<AckRuleId, AckRule>,
    windows: Vec<MaintenanceWindow>,
    advisories: BTreeMap<AdvisoryId, Advisory>,
    facts: Vec<DigestFact>,
    /// Knowledge facts, relations, entities and path confirmations.
    knowledge: knowledge_apply::KnowledgeState,
    triage_cache: BTreeMap<(Fingerprint, [u8; 32]), (TriageReport, Timestamp)>,
    usage: Vec<UsageRow>,
    admissions: Vec<(AdmissionPurpose, Timestamp)>,
    settings: BTreeMap<String, Value>,
    users: BTreeMap<UserId, User>,
    sessions: BTreeMap<[u8; 32], Session>,
    notify: BTreeMap<IncidentId, (domovoi_core::NotifyState, Timestamp)>,
    operations: BTreeMap<OperationId, Operation>,
    /// Operator conversations.
    conversations: BTreeMap<domovoi_core::ConversationId, domovoi_core::conversation::Conversation>,
    /// Operator messages by id.
    messages: BTreeMap<domovoi_core::MessageId, domovoi_core::conversation::Message>,
    /// Each operation's steps in ordinal order.
    op_steps: BTreeMap<OperationId, Vec<StepRecord>>,
    /// Each operation's edges in insertion order.
    op_edges: BTreeMap<OperationId, Vec<StepEdge>>,
    /// Execution rows by Execution step, with their versions.
    executions: BTreeMap<StepId, (ExecutionRecord, u64)>,
    op_incidents: BTreeMap<OperationId, BTreeSet<IncidentId>>,
    /// Resolution summary revisions and outcome words per operation.
    summaries: BTreeMap<OperationId, experience::SummaryState>,
    /// Every policy version, draft and published, with its rules in ordinal order.
    policy_versions: Vec<(
        domovoi_core::policy_store::PolicyVersionRecord,
        Vec<domovoi_core::policy_store::StoredRule>,
    )>,
    /// Acknowledgements per published version.
    policy_acks:
        BTreeMap<domovoi_core::PolicyVersionId, Vec<domovoi_core::policy_store::AckRecord>>,
    /// Decision rows by execution.
    shadow: BTreeMap<domovoi_core::ExecutionId, domovoi_core::policy_store::ShadowRecord>,
    /// The recorder's bookkeeping.
    shadow_state: domovoi_core::policy_store::ShadowState,
}

/// An in-memory implementation of every repository port in `domovoi_core::ports`.
///
/// It follows the documented semantics of each port, so the contract suites in
/// [`contracts`](crate::contracts) pass against it. [`fail_next`](Self::fail_next) makes the
/// next call fail, for testing error paths.
///
/// The audit log here is a plain list: it does not compute the hash chain that the SQLite store
/// writes, and it has no `verify_audit`.
#[derive(Default)]
pub struct InMemoryStore {
    state: Mutex<State>,
    /// The committed journal head that `wait_after` subscribers watch.
    head: Head,
    failures: Mutex<VecDeque<StoreError>>,
    /// How long an incident listing or note search takes before it answers.
    delay: Mutex<Option<std::time::Duration>>,
}

/// The watch channel behind [`InMemoryStore`]'s journal head.
struct Head(tokio::sync::watch::Sender<u64>);

impl Default for Head {
    fn default() -> Self {
        Self(tokio::sync::watch::channel(0).0)
    }
}

impl InMemoryStore {
    /// Deletes journal rows up to `seq` and raises the floor, as `Store::prune_journal_through`
    /// does. Returns how many rows were deleted.
    pub fn prune_journal_through(&self, seq: u64) -> u64 {
        let mut state = lock(&self.state);
        let before = state.journal.len();
        state.journal.retain(|entry| entry.seq > seq);
        let deleted = (before - state.journal.len()) as u64;
        state.journal_floor = state.journal_floor.max(seq);
        state.journal_seq = state.journal_seq.max(state.journal_floor);
        let head = state.journal_seq;
        drop(state);
        self.head.0.send_modify(|h| *h = (*h).max(head));
        deleted
    }

    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes incident listings and note searches take `delay` before answering, so a test
    /// can put them past a run deadline without a real sleep.
    #[must_use]
    pub fn with_delay(self, delay: std::time::Duration) -> Self {
        *lock(&self.delay) = Some(delay);
        self
    }

    /// Waits the configured delay, if any. The guard is dropped before the wait.
    async fn pause(&self) {
        let delay = *lock(&self.delay);
        if let Some(delay) = delay {
            tokio::time::sleep(delay).await;
        }
    }

    /// Makes the next repository call, whatever it is, fail with `error` without changing
    /// anything.
    pub fn fail_next(&self, error: StoreError) {
        lock(&self.failures).push_back(error);
    }

    /// Every stored model call, oldest first.
    #[must_use]
    pub fn usage_rows(&self) -> Vec<UsageRow> {
        lock(&self.state).usage.clone()
    }

    /// Takes the next injected failure or locks the state.
    fn begin(&self) -> Result<MutexGuard<'_, State>, StoreError> {
        if let Some(error) = lock(&self.failures).pop_front() {
            return Err(error);
        }
        Ok(lock(&self.state))
    }

    /// The incident each stored reference names: timeline entries per incident, signal links per
    /// incident, and the incidents that exist.
    ///
    /// Test-only support for the crash invariants. The repository ports read a timeline and its
    /// signal links only for an incident that exists, so a reference left behind by a vanished
    /// incident is invisible through them and has to be read here.
    pub(crate) fn integrity_refs(
        &self,
    ) -> (
        BTreeMap<IncidentId, usize>,
        BTreeMap<IncidentId, usize>,
        BTreeSet<IncidentId>,
    ) {
        let state = lock(&self.state);
        let timeline = state
            .timeline
            .iter()
            .filter(|(_, entries)| !entries.is_empty())
            .map(|(incident, entries)| (*incident, entries.len()))
            .collect();
        let mut links = BTreeMap::new();
        for (_, incident) in state.signals.values() {
            if let Some(incident) = incident {
                *links.entry(*incident).or_insert(0) += 1;
            }
        }
        (timeline, links, state.incidents.keys().copied().collect())
    }

    /// Appends a timeline entry for an incident that may not exist, so the crash invariants'
    /// orphan check can be exercised. [`IncidentRepo::append_event`] refuses this.
    #[cfg(test)]
    pub(crate) fn insert_dangling_timeline(&self, entry: &IncidentTimelineEntry) {
        lock(&self.state)
            .timeline
            .entry(entry.incident)
            .or_default()
            .push(entry.clone());
    }
}

/// Sort key for paged listings: time in nanoseconds (or a sequence number), then id.
type Key = (i128, String);

fn encode_cursor(key: &Key) -> String {
    format!("{}:{}", key.0, key.1)
}

fn decode_cursor(cursor: &str) -> Result<Key, StoreError> {
    let (time, id) = cursor
        .split_once(':')
        .ok_or_else(|| StoreError::Backend("invalid cursor".to_owned()))?;
    let time = time
        .parse()
        .map_err(|_| StoreError::Backend("invalid cursor".to_owned()))?;
    Ok((time, id.to_owned()))
}

/// Pages `items` newest first by key, with a keyset cursor.
fn paginate<T>(mut items: Vec<(Key, T)>, page: &Page) -> Result<Paged<T>, StoreError> {
    items.sort_by(|a, b| b.0.cmp(&a.0));
    let after = page.cursor.as_deref().map(decode_cursor).transpose()?;
    let limit = page.effective_limit();
    let mut rest: Vec<(Key, T)> = items
        .into_iter()
        .filter(|(key, _)| after.as_ref().is_none_or(|cursor| key < cursor))
        .collect();
    let more = rest.len() > limit;
    rest.truncate(limit);
    let next_cursor = if more {
        rest.last().map(|(key, _)| encode_cursor(key))
    } else {
        None
    };
    Ok(Paged {
        items: rest.into_iter().map(|(_, item)| item).collect(),
        next_cursor,
    })
}

/// Lowercased runs of letters and digits, the way the SQLite FTS5 tokenizer splits text.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// How many of `haystack`'s words match `query`'s words, or `None` unless every query word
/// is present. An empty query matches nothing.
fn word_score(query: &[String], haystack: &[String]) -> Option<usize> {
    if query.is_empty() {
        return None;
    }
    let mut score = 0;
    for word in query {
        let hits = haystack.iter().filter(|w| *w == word).count();
        if hits == 0 {
            return None;
        }
        score += hits;
    }
    Some(score)
}

fn conflict(what: &str) -> StoreError {
    StoreError::Conflict(what.to_owned())
}

fn limit(limit: u16) -> usize {
    Page::first(limit).effective_limit()
}

/// The stored version of an aggregate; a row written before versions existed is 1.
pub(in crate::repos) fn version(state: &State, aggregate: &AggregateRef) -> u64 {
    state.versions.get(aggregate).copied().unwrap_or(1)
}

/// Stores a new version for an aggregate.
pub(in crate::repos) fn set_version(state: &mut State, aggregate: AggregateRef, next: u64) {
    state.versions.insert(aggregate, next);
}

/// Raises an aggregate's version by one and returns the new value.
pub(in crate::repos) fn bump_version(state: &mut State, aggregate: AggregateRef) -> u64 {
    let next = version(state, &aggregate).saturating_add(1);
    set_version(state, aggregate, next);
    next
}
