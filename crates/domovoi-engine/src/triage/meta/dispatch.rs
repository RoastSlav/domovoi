//! One meta-tool call: parsed, checked against what is offered and the budgets, then run.

use domovoi_core::meta::{MetaArgError, MetaTool, MetaToolCall, PlanInput, PlanStepInput, ToolSet};
use domovoi_core::{ReadTool, TriageReport};
use jiff::Timestamp;
use serde_json::{Value, json};

use super::ledger::{ReadLedger, RepeatGuard};
use super::{
    Ctx, EvidenceRecord, ExperienceAccess, LoopScope, MAX_QUESTIONS_PER_OPERATION, capabilities,
    evidence, experience, record,
};
use crate::plan::{PlanScope, PlanValidator, PlannedStep};
use crate::triage::agent::{NO_CALLS_LEFT, ToolUse};
use crate::triage::tools::{ToolResult, finish};

/// Why the confirmation form is refused outside a security event.
const CONFIRM_REFUSED: &str =
    "error: the confirmation form is only for security events; ask a plain question";

/// Longest question put to the person who runs the server, in characters.
const QUESTION_CHARS: usize = 500;

/// One refusal the loop logged, kept to work out which were never corrected.
pub(super) struct Logged {
    /// The "Proposals not offered" line.
    pub(super) line: String,
    /// The capability the model named.
    pub(super) contract: String,
    /// Whether the step already exists, so it is not lost.
    pub(super) duplicate: bool,
    /// How many steps were staged once the call that refused it was done: only a step staged
    /// after that, in a later call, corrects it.
    pub(super) staged_after: usize,
}

/// What one conversation's calls have used and staged so far. Every provider attempt starts
/// with a fresh one.
pub(crate) struct State<'a> {
    pub(super) tools: ToolSet,
    pub(super) plan: Option<&'a PlanScope>,
    pub(super) calls_used: u16,
    /// A cap on reads that is lower than the run budget's, for conversations with the operator.
    pub(super) call_cap: Option<u16>,
    pub(super) told: bool,
    pub(super) staged: Vec<PlannedStep>,
    pub(super) refusals: Vec<Logged>,
    pub(super) evidence_left: Option<u32>,
    pub(super) questions_asked: u32,
    /// Whether the incident is a security event: the confirmation form may be used.
    pub(super) security: bool,
    pub(super) ledger: ReadLedger,
    pub(super) repeats: RepeatGuard,
    pub(super) experience: ExperienceAccess,
}

/// The most reads one question to the operator may make, whatever `Tool calls per run` allows
/// for triage. A question is answered in a few reads; more is a loop.
pub(crate) const OPERATOR_MAX_TOOL_CALLS: u16 = 12;

impl<'a> State<'a> {
    /// The reads this conversation may make: the run budget's, lowered by the operator cap.
    pub(super) fn max_calls(&self, budget: u16) -> u16 {
        self.call_cap.map_or(budget, |cap| cap.min(budget))
    }

    /// The state of an investigation in `scope`.
    pub(super) fn investigation(scope: &'a LoopScope) -> Self {
        Self {
            tools: scope.tools,
            plan: Some(&scope.plan),
            calls_used: 0,
            call_cap: None,
            told: false,
            staged: Vec::new(),
            refusals: Vec::new(),
            evidence_left: scope.evidence_left,
            questions_asked: scope.questions_asked,
            security: scope.security,
            ledger: ReadLedger::new(),
            repeats: RepeatGuard::default(),
            experience: scope.experience,
        }
    }

    /// The state of a follow-up or chat: look, never suggest.
    pub(super) fn read_only(experience: ExperienceAccess) -> Self {
        Self {
            tools: ToolSet::Read,
            plan: None,
            calls_used: 0,
            call_cap: Some(OPERATOR_MAX_TOOL_CALLS),
            told: false,
            staged: Vec::new(),
            refusals: Vec::new(),
            evidence_left: None,
            questions_asked: 0,
            security: false,
            ledger: ReadLedger::new(),
            repeats: RepeatGuard::default(),
            experience,
        }
    }
}

/// What a call came to.
pub(super) enum Handled {
    /// A result to hand back to the model.
    Result(ToolResult),
    /// A valid `finish`.
    Finish(Box<TriageReport>),
    /// A `finish` whose report did not validate, with why.
    FinishRejected(String),
    /// An accepted question, and whether it uses the confirmation form.
    Asked(String, bool),
}

fn error(ctx: &Ctx<'_>, text: &str) -> ToolResult {
    finish(&ctx.shared.deps, text, true)
}

/// Handles one call to `name` with `input`, records it in `used` and every parsed read in
/// `records`, and says what it came to.
pub(super) async fn handle(
    ctx: &Ctx<'_>,
    state: &mut State<'_>,
    name: &str,
    input: Value,
    used: &mut Vec<ToolUse>,
    records: &mut Vec<EvidenceRecord>,
    deadline: Timestamp,
) -> Handled {
    let tool = MetaTool::from_name(name);
    if tool.is_some_and(|tool| !state.tools.offers(tool)) {
        let mut recorded = record::unknown(name, false);
        recorded.reason = Some("this tool is not offered here".to_owned());
        used.push(recorded);
        return Handled::Result(error(ctx, &format!("error: unknown tool `{name}`")));
    }
    let call = match MetaToolCall::from_json(name, input.clone()) {
        Ok(call) => call,
        Err(err) => {
            if tool == Some(MetaTool::Finish) {
                used.push(record::recorded(name, &input, ctx.skills, true, false));
                return Handled::FinishRejected(ctx.shared.deps.redactor.redact(&err.to_string()));
            }
            let mut text = match &err {
                // A read's own argument error reads exactly as it always did.
                MetaArgError::InvalidArgs { tool, reason }
                    if *tool == MetaTool::RequestEvidence.name() =>
                {
                    format!("error: {reason}")
                }
                other => format!("error: {other}"),
            };
            if matches!(err, MetaArgError::UnknownTool(_)) && ReadTool::from_name(name).is_some() {
                text.push_str(&format!("\nuse request_evidence with tool \"{name}\""));
            }
            let result = error(ctx, &text);
            let mut recorded = record::recorded(name, &input, ctx.skills, true, false);
            recorded.detail =
                record::detail(name, &input, |text| ctx.shared.deps.redactor.redact(text));
            recorded.reason = Some(record::reason(&result.content));
            used.push(recorded);
            return Handled::Result(result);
        }
    };
    let call = match call {
        MetaToolCall::Finish(report) => {
            // `finish` is the answer, not a read: it is recorded but never charged.
            used.push(record::recorded(name, &input, ctx.skills, false, false));
            return Handled::Finish(report);
        }
        other => other,
    };
    let max = state.max_calls(ctx.shared.settings.budget.max_tool_calls);
    if state.told || state.calls_used >= max {
        let mut recorded = record::recorded(name, &input, ctx.skills, false, true);
        recorded.reason = Some(record::reason(NO_CALLS_LEFT));
        used.push(recorded);
        if let MetaToolCall::RequestEvidence(read) = call {
            records.push(evidence::refused(read, evidence::CALLS_SPENT));
        }
        return Handled::Result(ToolResult {
            content: NO_CALLS_LEFT.to_owned(),
            is_error: true,
        });
    }
    state.calls_used += 1;
    let (result, asked) = match call {
        MetaToolCall::ListCapabilities {
            effect,
            include_unavailable,
        } => (
            capabilities::list(ctx, effect, include_unavailable).await,
            None,
        ),
        MetaToolCall::DescribeCapability { contract } => {
            (capabilities::describe(ctx, &contract).await, None)
        }
        MetaToolCall::RequestEvidence(read) => (
            evidence::request(ctx, state, read, deadline, records).await,
            None,
        ),
        MetaToolCall::SearchExperience { query } => (
            experience::search(ctx, state.experience, &query, deadline).await,
            None,
        ),
        MetaToolCall::ProposePlan(plan) => (propose(ctx, state, &plan).await, None),
        MetaToolCall::AskUser { question, confirm } => ask(ctx, state, &question, confirm),
        MetaToolCall::Finish(report) => return Handled::Finish(report),
    };
    let mut recorded = record::recorded(name, &input, ctx.skills, result.is_error, false);
    recorded.detail = record::detail(name, &input, |text| ctx.shared.deps.redactor.redact(text));
    if result.is_error {
        recorded.reason = Some(record::reason(&result.content));
    }
    used.push(recorded);
    match asked {
        Some((question, confirm)) => Handled::Asked(question, confirm),
        None => Handled::Result(result),
    }
}

/// Why `ask_user` is refused, or `None` when the question may be asked: only before any step
/// is staged and while the operation has questions left.
fn question_refusal(staged: usize, asked: u32) -> Option<&'static str> {
    if staged > 0 {
        return Some("error: you already proposed steps; call finish");
    }
    (asked >= MAX_QUESTIONS_PER_OPERATION)
        .then_some("error: you have asked enough; finish with what you know")
}

/// `ask_user`: accepted only before any step is staged and while questions remain.
///
/// The confirmation form (`confirm`) is for security events only: the person's pick is what
/// lets them call such an event expected, so anywhere else it is refused.
fn ask(
    ctx: &Ctx<'_>,
    state: &State<'_>,
    question: &str,
    confirm: bool,
) -> (ToolResult, Option<(String, bool)>) {
    if let Some(why) = question_refusal(state.staged.len(), state.questions_asked) {
        return (error(ctx, why), None);
    }
    if confirm && !state.security {
        return (error(ctx, CONFIRM_REFUSED), None);
    }
    let text: String = ctx
        .shared
        .deps
        .redactor
        .redact(question)
        .chars()
        .take(QUESTION_CHARS)
        .collect();
    (
        ToolResult {
            content: "The question was put to the person who runs the server.".to_owned(),
            is_error: false,
        },
        Some((text, confirm)),
    )
}

/// Validates `input` against the plan scope and the steps staged so far, stages what passes
/// and logs what does not.
pub(super) async fn validate(ctx: &Ctx<'_>, state: &mut State<'_>, input: &PlanInput) -> Value {
    let deps = &ctx.shared.deps;
    let Some(scope) = state.plan else {
        return json!({"accepted": [], "refused": []});
    };
    let validator = PlanValidator {
        registry: deps.capabilities.as_ref(),
        resolver: deps.resolver.as_ref(),
        hosts: deps.hosts.as_ref(),
        redactor: deps.redactor.as_ref(),
    };
    let verdict = validator.validate(scope, &state.staged, input).await;
    let staged_after = state.staged.len() + verdict.accepted.len();
    let mut accepted = Vec::new();
    for (index, step) in verdict.accepted.iter().enumerate() {
        let host = match deps.hosts.get_host(step.host).await {
            Ok(Some(found)) => found.name.to_string(),
            _ => step.host.to_string(),
        };
        let mut entry =
            json!({"index": index, "contract": step.contract.to_string(), "host": host});
        if let Some(note) = &step.note {
            entry["note"] = json!(deps.redactor.redact(note));
        }
        accepted.push(entry);
    }
    let mut refused = Vec::new();
    for refusal in &verdict.refused {
        let mut entry = json!({
            "index": refusal.index,
            "contract": refusal.contract,
            "code": refusal.code.as_str(),
            "message": refusal.message,
        });
        if let Some(hint) = &refusal.hint {
            entry["hint"] = json!(hint);
        }
        refused.push(entry);
        state.refusals.push(Logged {
            line: deps.redactor.redact(&refusal.dropped_line()),
            contract: input.steps.get(refusal.index).map_or_else(
                || refusal.contract.clone(),
                |step: &PlanStepInput| step.contract.clone(),
            ),
            duplicate: refusal.code.is_duplicate(),
            staged_after,
        });
    }
    // Accepted steps' indexes are positions in the call, not in `accepted`.
    let positions: Vec<usize> = (0..input.steps.len())
        .filter(|i| !verdict.refused.iter().any(|r| r.index == *i))
        .collect();
    for (entry, position) in accepted.iter_mut().zip(positions) {
        entry["index"] = json!(position);
    }
    state.staged.extend(verdict.accepted);
    json!({"accepted": accepted, "refused": refused})
}

/// `propose_plan`: validates and stages; the result lists every accepted and refused step.
async fn propose(ctx: &Ctx<'_>, state: &mut State<'_>, input: &PlanInput) -> ToolResult {
    let mut verdict = validate(ctx, state, input).await;
    let nothing = verdict["accepted"].as_array().is_none_or(Vec::is_empty);
    let something_refused = verdict["refused"].as_array().is_some_and(|r| !r.is_empty());
    verdict["note"] = json!(
        "Accepted steps are suggestions. A person approves or ignores them; nothing has run."
    );
    finish(
        &ctx.shared.deps,
        &verdict.to_string(),
        nothing && something_refused,
    )
}

/// The capability a contract text names, the `skill.` prefix ignored, for matching a refusal
/// with a later staged step.
pub(super) fn family_name(contract: &str) -> &str {
    contract.strip_prefix("skill.").unwrap_or(contract)
}

#[cfg(test)]
mod tests {
    use super::{MAX_QUESTIONS_PER_OPERATION, question_refusal};

    #[test]
    fn ask_user_is_refused_after_a_staged_step_and_after_two_questions() {
        assert_eq!(question_refusal(0, 0), None, "the first question is asked");
        assert_eq!(question_refusal(0, 1), None, "so is the second");
        assert_eq!(
            question_refusal(1, 0),
            Some("error: you already proposed steps; call finish")
        );
        assert_eq!(
            question_refusal(0, MAX_QUESTIONS_PER_OPERATION),
            Some("error: you have asked enough; finish with what you know")
        );
    }
}
