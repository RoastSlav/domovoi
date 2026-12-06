//! The steps of one triage run: caps, the repeat cache and the provider chain. Also tracks
//! consecutive failures.

use domovoi_core::clock_text::clock_in;
use std::sync::Arc;

use async_trait::async_trait;
use domovoi_core::meta::PlanStepInput;
use domovoi_core::ports::{LlmError, LlmMessage, LlmProvider, Part, Role, RunLimit};
use domovoi_core::triage::{is_security_check, neutral_question, question_asserts_a_claim};
use domovoi_core::{Incident, IncidentId, ReadToolCall, SkillSummary, TriageReport};
use jiff::{SignedDuration, Timestamp};

use super::admission::{ADMISSION_RETRY, Purpose, Refusal, admit, breaker, unpriced_text};
use super::agent::ToolUse;
use super::attribution;
pub(crate) use super::breaker::{Limits, failed, limits, succeeded};
use super::cache::evidence_digest;
use super::chain::{Attempt, AttemptError, ChainState, run_chain};
use super::meta::{self, EvidenceRecord, LoopEnd, LoopOutput, LoopScope, meta_prompt};
use super::report::{guard_security_verdict, redact_report};
use super::{SYSTEM_PROMPT, Shared, tools};

/// What the gates before a model call decided.
pub(crate) enum Prepared {
    /// A report for the same fingerprint and evidence exists, and the resolved incident it
    /// came from.
    Cached {
        /// The earlier report.
        report: TriageReport,
        /// The incident it was made for.
        from: IncidentId,
    },
    /// Admission refused the run.
    Refused(Refusal),
    /// The run may go ahead; its start is recorded.
    Admitted,
}

/// The digest of the evidence a report for `incident` would rest on: the incident and its
/// latest signal. Equal digests mean the repeat cache may answer.
pub(crate) async fn digest(shared: &Shared, incident: &Incident) -> [u8; 32] {
    let latest = shared
        .deps
        .signals
        .list_for_incident(incident.id(), 1)
        .await
        .ok()
        .and_then(|s| s.into_iter().next());
    evidence_digest(incident, latest.as_ref())
}

/// Runs the repeat cache and the admission gate, in that order: an answer that costs no
/// model call must not take a run of the hour or read the monthly budget. With `fresh`, and
/// for every security check, the cache is skipped.
pub(crate) async fn prepare(
    shared: &Shared,
    incident: &Incident,
    fresh: bool,
    probe: bool,
) -> Prepared {
    // A security event is triaged on its own evidence, never answered from another one.
    if !fresh && !is_security_check(incident.check()) {
        let digest = digest(shared, incident).await;
        if let Some((report, from)) = cached(shared, incident, &digest).await {
            return Prepared::Cached { report, from };
        }
    }
    // A person who asked for triage gets one real attempt even while the breaker is open.
    if !probe && let Some(refusal) = breaker(shared, shared.deps.clock.now()) {
        return Prepared::Refused(refusal);
    }
    match admit(shared, Purpose::Triage).await {
        Ok(()) => Prepared::Admitted,
        Err(refusal) => Prepared::Refused(refusal),
    }
}

/// The sentence a skipped run shows and the time a retry is worth trying, if any.
pub(crate) fn refusal_text(shared: &Shared, refusal: &Refusal) -> (String, Option<Timestamp>) {
    match refusal {
        Refusal::BudgetSpent => ("the monthly triage budget is spent".to_owned(), None),
        Refusal::Unpriced { provider } => (unpriced_text(provider), None),
        Refusal::Hourly { retry_at: Some(at) } => (
            format!(
                "the limit of {} triage runs per hour is reached; it tries again from {}",
                shared.settings.per_hour_runs,
                clock_in(*at, &shared.deps.zone),
            ),
            Some(*at),
        ),
        Refusal::Hourly { retry_at: None } => (
            format!(
                "the limit of {} triage runs per hour is reached",
                shared.settings.per_hour_runs,
            ),
            None,
        ),
        // The alert is already out, so the run ends as skipped and is retried once the
        // limits are readable again.
        Refusal::ModelDown {
            since,
            until,
            cause,
        } => (
            format!(
                "the model has been unreachable since {} ({cause}); it tries again from {}",
                clock_in(*since, &shared.deps.zone),
                clock_in(*until, &shared.deps.zone),
            ),
            Some(*until),
        ),
        Refusal::Unverifiable => (
            "the model limits could not be checked, so triage did not run; it tries again \
             shortly"
                .to_owned(),
            shared.deps.clock.now().checked_add(ADMISSION_RETRY).ok(),
        ),
    }
}

/// How a successful model run ended.
pub(crate) enum GeneratedEnd {
    /// The redacted report, its proposals the validated plan steps.
    Report(TriageReport),
    /// The redacted question the model asked, and whether the person picks "yes" or "no".
    Asked(String, bool),
}

/// What one model run produced.
pub(crate) struct Generated {
    /// The redacted end of the run, or the redacted reason every provider failed.
    pub(crate) result: Result<GeneratedEnd, String>,
    /// The tool calls the run made.
    pub(crate) tool_use: Vec<ToolUse>,
    /// What the successful responses used.
    pub(crate) usage: super::budget::RunUsage,
    /// Every parsed read the run made, also when it failed.
    pub(crate) evidence: Vec<EvidenceRecord>,
    /// The staged plan steps as the model wrote them, at most three.
    pub(crate) plan: Vec<PlanStepInput>,
    /// The "Proposals not offered" lines, redacted.
    pub(crate) dropped: Vec<String>,
    /// True when the run failed because no provider could be reached.
    pub(crate) unreachable: bool,
    /// Set when the run failed because it reached one of its own limits before it had an
    /// answer: a budget result, not a model failure.
    pub(crate) budget_spent: Option<RunLimit>,
    /// The model's question about a security event that was replaced by a neutral one, redacted.
    pub(crate) refused_question: Option<String>,
}

/// Runs the provider chain over `bundle` under the run's budgets, within `scope`, and
/// redacts the answer.
pub(crate) async fn generate(
    shared: &Shared,
    incident: &Incident,
    skills: &[SkillSummary],
    bundle: &str,
    scope: LoopScope,
) -> Generated {
    let deps = &shared.deps;
    let mut state = ChainState::new(shared);
    let attempt = InvestigateAttempt {
        shared,
        incident,
        skills,
        bundle,
        scope: &scope,
    };
    let mut plan = Vec::new();
    let mut dropped = Vec::new();
    let mut refused_question = None;
    let result = match run_chain(shared, &mut state, &attempt).await {
        Ok(output) => {
            plan = output.plan.into_iter().map(|step| step.input).collect();
            dropped = output.dropped;
            match output.end {
                LoopEnd::Report(mut report) => {
                    redact_report(deps.redactor.as_ref(), &mut report);
                    // The record is the system's finding, never the model's: a line the
                    // model wrote is removed, and only a record found here is added.
                    report.clear_recorded_action();
                    if let Some(line) = attribution::recorded_action(shared, incident).await {
                        report.record_action(&line);
                    }
                    let model_verdict = report.verdict;
                    if guard_security_verdict(
                        incident.check(),
                        incident.title(),
                        &mut report,
                        &state.used,
                    ) {
                        super::refusal_log::log_refusal(incident.id(), model_verdict, &report);
                    }
                    Ok(GeneratedEnd::Report(report))
                }
                LoopEnd::Asked(question, confirm) => {
                    let (question, refused) = guard_question(shared, incident, question).await;
                    refused_question = refused;
                    let confirm = confirm && is_security_check(incident.check());
                    Ok(GeneratedEnd::Asked(question, confirm))
                }
            }
        }
        Err(reasons) => Err(deps.redactor.redact(&reasons.join("; "))),
    };
    let run = &state.run;
    tracing::debug!(
        incident = %incident.id(),
        charged = run.charged(),
        total = run.total(),
        answer_reserve = run.answer_reserve(),
        ending = ?run.ending(),
        "triage run budget",
    );
    Generated {
        result,
        tool_use: state.used,
        usage: run.usage(),
        evidence: state.evidence,
        plan,
        dropped,
        unreachable: state.unreachable,
        budget_spent: state.spent,
        refused_question,
    }
}

/// What a person is asked about a security event. A question that asserts a benign cause,
/// blames Domovoi without a record that supports it (`recorded`), or proposes weaker
/// authentication is not put to the person: it is replaced by a neutral question written in
/// code, and the model's question is returned second, to be logged and kept with the turn.
/// Questions about other checks pass unchanged.
pub(crate) fn refuse_question(
    check: &domovoi_core::CheckKey,
    title: &str,
    question: String,
    recorded: bool,
) -> (String, Option<String>) {
    if !is_security_check(check) || !question_asserts_a_claim(&question, recorded) {
        return (question, None);
    }
    (neutral_question(title), Some(question))
}

/// [`refuse_question`] for `incident`, with the record lookup and the log line.
async fn guard_question(
    shared: &Shared,
    incident: &Incident,
    question: String,
) -> (String, Option<String>) {
    let recorded = attribution::recorded_action(shared, incident)
        .await
        .is_some();
    let (question, refused) =
        refuse_question(incident.check(), incident.title(), question, recorded);
    if let Some(refused) = &refused {
        tracing::warn!(
            incident = %incident.id(),
            refused = %refused,
            "a model's question about a security event asserted a cause or proposed weaker \
             authentication; a neutral question is asked instead"
        );
    }
    (shared.deps.redactor.redact(&question), refused)
}

/// One investigation run over the provider chain: the incident, the context bundle and the
/// loop's scope.
struct InvestigateAttempt<'a> {
    shared: &'a Shared,
    incident: &'a Incident,
    skills: &'a [SkillSummary],
    bundle: &'a str,
    scope: &'a LoopScope,
}

/// A cached report for the same fingerprint and evidence, and the resolved incident it
/// came from.
async fn cached(
    shared: &Shared,
    incident: &Incident,
    digest: &[u8; 32],
) -> Option<(TriageReport, IncidentId)> {
    let deps = &shared.deps;
    let now = deps.clock.now();
    let since = now
        .checked_sub(SignedDuration::from_hours(
            24 * i64::from(shared.settings.cache_days),
        ))
        .unwrap_or(now);
    let fingerprint = incident.fingerprint();
    let report = deps.cache.get(&fingerprint, digest, since).await.ok()??;
    let from = deps
        .incidents
        .find_recent_resolved_by_fingerprint(&fingerprint, since)
        .await
        .ok()??;
    (from.id() != incident.id()).then(|| (report, from.id()))
}

/// The primary, then each fallback provider in order whenever the provider before it failed
/// for any reason, including an unusable answer. Tool calls from every attempt end up in `used`.
/// How a provider is named in failure text: its id, plus its model when it has one.
pub(crate) fn provider_name(provider: &Arc<dyn LlmProvider>) -> String {
    match provider.model() {
        Some(model) => format!("{} model {}", provider.id(), model),
        None => provider.id().to_owned(),
    }
}

/// The first user message: the bundle and, for providers without tools, the prefetched
/// tool output. Every prefetched call is pushed onto `used`. A prefetch stops at the run
/// deadline instead of extending it.
async fn opening(
    shared: &Shared,
    provider: &Arc<dyn LlmProvider>,
    incident: &Incident,
    bundle: &str,
    used: &mut Vec<ToolUse>,
    run: &super::budget::RunBudget,
) -> Result<String, LlmError> {
    let mut text = format!("Triage this incident.\n\n{bundle}");
    if !provider.supports_tools() {
        text.push_str("\n\n## Tool output gathered for you\n");
        let scope = tools::Scope::of(incident);
        for call in tools::prefetch(incident) {
            if shared.deps.clock.now() >= run.deadline() {
                return Err(run.deadline_error());
            }
            let name = call.tool().name();
            let skill = match &call {
                ReadToolCall::RunReadSkill { skill, .. } => Some(skill.to_string()),
                _ => None,
            };
            let result = tools::run(&shared.deps, scope, call, run.deadline()).await;
            used.push(ToolUse {
                tool: name.to_owned(),
                skill,
                failed: result.is_error,
                refused: false,
                raw: None,
                detail: None,
                reason: None,
            });
            text.push_str(&format!("\n### {name}\n\n{}\n", result.content));
        }
        if shared.deps.clock.now() >= run.deadline() {
            return Err(run.deadline_error());
        }
        text.push_str("\nYou cannot call tools. Reply with the JSON report only.");
    }
    Ok(text)
}

#[async_trait]
impl Attempt for InvestigateAttempt<'_> {
    type Output = LoopOutput;

    /// One provider's run: the opening, then the investigation loop. A provider that calls
    /// tools gets the meta-tools and their prompt; one that does not gets the prefetched
    /// reads and the text prompt, and its answer is read as a report.
    async fn attempt(
        &self,
        provider: &Arc<dyn LlmProvider>,
        state: &mut ChainState,
    ) -> Result<LoopOutput, AttemptError> {
        let shared = self.shared;
        let first = opening(
            shared,
            provider,
            self.incident,
            self.bundle,
            &mut state.used,
            &state.run,
        )
        .await?;
        let mut messages = vec![LlmMessage {
            role: Role::User,
            parts: vec![Part::Text(first)],
        }];
        let system = if provider.supports_tools() {
            meta_prompt(self.scope.tools)
        } else {
            SYSTEM_PROMPT.to_owned()
        };
        let ctx = meta::Ctx {
            shared,
            provider,
            system: &system,
            scope: tools::Scope::of(self.incident),
            skills: self.skills,
        };
        meta::investigate(
            &ctx,
            self.scope,
            &mut messages,
            &mut state.used,
            &mut state.evidence,
            &mut state.run,
        )
        .await
    }
}
