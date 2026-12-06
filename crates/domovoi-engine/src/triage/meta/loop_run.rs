//! The bounded conversation with one provider over the meta-tools.

use domovoi_core::ports::{LlmError, LlmMessage, Part, Role, RunLimit, ToolPhase};
use serde_json::Value;

use super::dispatch::{Handled, State, handle};
use super::finish::{Carrier, accept, asked};
use super::record;
use super::{Ctx, EvidenceRecord, ExperienceAccess, LoopOutput, LoopScope, offered_tools};
use crate::triage::agent::{self, BUDGET_EXHAUSTED, ToolUse, text_of};
use crate::triage::budget::RunBudget;
use crate::triage::chain::AttemptError;
use crate::triage::report::parse_report;

/// What the model is told to do after an answer that could not be used.
const HOW_TO_ANSWER: &str = "Reply with only the JSON object described in your instructions.";

/// What the model is told after a `finish` whose report did not validate.
const FINISH_AGAIN: &str = "Your answer could not be used: call finish again with a valid report.";

/// The answer when the model used every read it was given and wrote nothing. It says why and
/// where the limit is, so the person is not left with an empty message.
const NO_ANSWER_IN_BUDGET: &str = "I used all the reads one question may make (at most 12, and no more than Tool calls per run under Settings, Models and triage) and did not reach an answer. Ask again with a narrower question.";

/// The reply when the model ran out of its output tokens after it had read things: what was
/// read is kept and said, and nothing is made up. `used` is the reads of the conversation.
fn partial_answer(used: &[ToolUse]) -> String {
    let mut names: Vec<&str> = used
        .iter()
        .filter(|call| !call.refused)
        .map(|call| call.tool.as_str())
        .collect();
    names.dedup();
    format!(
        "The model ran out of its output token budget before it wrote an answer. These reads ran: {}. \
         I did not check anything else. Ask again with a narrower question, or raise 'Total tokens per \
         run' under Settings, Models and triage.",
        names.join(", ")
    )
}

fn tool_calls(parts: &[Part]) -> Vec<(String, String, Value)> {
    parts
        .iter()
        .filter_map(|p| match p {
            Part::ToolCall { id, name, input } => Some((id.clone(), name.clone(), input.clone())),
            _ => None,
        })
        .collect()
}

/// Whether reading has to end before the next turn, and which limit ends it. Checked after
/// the deadline: first the token room (another reading turn at the provider's current start
/// allowance must still leave the answer reserve), then the tool calls. The limit is
/// recorded on `run`.
fn reading_ends(ctx: &Ctx<'_>, state: &State<'_>, run: &mut RunBudget) -> Option<RunLimit> {
    let start = run.start(ctx.shared, ctx.provider.as_ref());
    let limit = if !run.room_to_read(start) {
        RunLimit::OutputTokens
    } else if state.calls_used >= state.max_calls(ctx.shared.settings.budget.max_tool_calls) {
        RunLimit::ToolCalls
    } else {
        return None;
    };
    run.end_reading(limit);
    Some(limit)
}

/// Spends the run's one repair, or ends the attempt when it is already spent.
fn repair(repairs_left: &mut u8, why: &str) -> Result<(), AttemptError> {
    if *repairs_left == 0 {
        return Err(AttemptError::Invalid(format!(
            "the model gave no usable report: {why}"
        )));
    }
    *repairs_left -= 1;
    Ok(())
}

/// What to tell the model when a report repeats itself or puts a command where a person reads
/// a reason: one sentence naming each problem, or `None` when the report is fine.
fn field_complaint(report: &domovoi_core::TriageReport) -> Option<String> {
    let problems = report.field_problems();
    (!problems.is_empty()).then(|| {
        format!(
            "{}. Say why in cause and what to do in next_step, and do not repeat the summary; \
             put commands in manual_steps, what you ruled out in details (not a second copy of \
             the summary), and the observations the cause rests on in evidence",
            problems.join("; ")
        )
    })
}

/// Runs one provider's investigation until it delivers a report or asks a question.
///
/// Every meta-tool call but `finish` counts against the run's tool-call budget. Once it is
/// spent, or another reading turn would eat into the output tokens kept for the answer, the
/// model is told to answer and further calls are refused. A text answer is read as
/// a report (an implicit `finish`). An unusable answer or `finish` gets one repair per
/// attempt. Every parsed read is pushed onto `evidence` as it happens, so reads made before a
/// failure stay recorded.
pub(crate) async fn investigate(
    ctx: &Ctx<'_>,
    scope: &LoopScope,
    messages: &mut Vec<LlmMessage>,
    used: &mut Vec<ToolUse>,
    evidence: &mut Vec<EvidenceRecord>,
    run: &mut RunBudget,
) -> Result<LoopOutput, AttemptError> {
    let shared = ctx.shared;
    let offered = ctx.provider.supports_tools();
    let specs = if offered {
        offered_tools(scope.tools)
    } else {
        Vec::new()
    };
    let mut state = State::investigation(scope);
    let mut repairs_left: u8 = 1;
    loop {
        let response = agent::ask(
            shared,
            ctx.provider,
            ctx.system,
            messages,
            specs.clone(),
            run,
        )
        .await?;
        messages.push(LlmMessage {
            role: Role::Assistant,
            parts: response.parts.clone(),
        });
        let calls = tool_calls(&response.parts);
        let text = text_of(&response.parts);
        if calls.is_empty() || !offered {
            match parse_report(&text) {
                Ok(report) => {
                    if repairs_left > 0
                        && let Some(why) = field_complaint(&report)
                    {
                        repairs_left -= 1;
                        messages.push(LlmMessage {
                            role: Role::User,
                            parts: vec![Part::Text(format!(
                                "Your report was not accepted: {why}. {HOW_TO_ANSWER}"
                            ))],
                        });
                        continue;
                    }
                    return Ok(accept(ctx, state, report, Carrier::Text).await);
                }
                Err(why) => {
                    let why = shared.deps.redactor.redact(&why);
                    repair(&mut repairs_left, &why)?;
                    messages.push(LlmMessage {
                        role: Role::User,
                        parts: vec![Part::Text(format!(
                            "Your answer could not be used: {why}. {HOW_TO_ANSWER}"
                        ))],
                    });
                    continue;
                }
            }
        }
        let told_before = state.told;
        let mut results = Vec::with_capacity(calls.len() + 1);
        for (id, name, input) in calls {
            // Calls stop at the run deadline, not only at their own timeout: a batch of
            // individually quick calls must not run past the run's time.
            if shared.deps.clock.now() >= run.deadline() {
                return Err(run.deadline_error().into());
            }
            let handled = handle(
                ctx,
                &mut state,
                &name,
                input,
                used,
                evidence,
                run.deadline(),
            )
            .await;
            let result = match handled {
                Handled::Result(result) => result,
                Handled::Finish(report) => {
                    if repairs_left > 0
                        && let Some(why) = field_complaint(&report)
                    {
                        repairs_left -= 1;
                        crate::triage::tools::ToolResult {
                            content: format!("finish rejected: {why}. {FINISH_AGAIN}"),
                            is_error: true,
                        }
                    } else {
                        // Calls after `finish` in the same response are ignored.
                        return Ok(accept(ctx, state, *report, Carrier::Finish).await);
                    }
                }
                Handled::Asked(question, confirm) => return Ok(asked(state, question, confirm)),
                Handled::FinishRejected(why) => {
                    repair(&mut repairs_left, &why)?;
                    crate::triage::tools::ToolResult {
                        content: format!("finish rejected: {why}. {FINISH_AGAIN}"),
                        is_error: true,
                    }
                }
            };
            results.push(Part::ToolResult {
                id,
                content: result.content,
                is_error: result.is_error,
            });
        }
        if shared.deps.clock.now() >= run.deadline() {
            return Err(run.deadline_error().into());
        }
        if told_before {
            // The model was told to answer and called tools instead. Its text is read as the
            // answer, and the one repair is spent when it is not a report.
            match parse_report(&text) {
                Ok(report) => {
                    if repairs_left > 0
                        && let Some(why) = field_complaint(&report)
                    {
                        repairs_left -= 1;
                        results.push(Part::Text(format!(
                            "Your report was not accepted: {why}. {HOW_TO_ANSWER}"
                        )));
                    } else {
                        return Ok(accept(ctx, state, report, Carrier::Text).await);
                    }
                }
                Err(why) => {
                    let why = shared.deps.redactor.redact(&why);
                    repair(&mut repairs_left, &why)?;
                    results.push(Part::Text(format!(
                        "Your answer could not be used: {why}. {HOW_TO_ANSWER}"
                    )));
                }
            }
        }
        if !state.told && reading_ends(ctx, &state, run).is_some() {
            state.told = true;
        }
        if state.told && !told_before {
            results.push(Part::Text(BUDGET_EXHAUSTED.to_owned()));
        }
        messages.push(LlmMessage {
            role: Role::User,
            parts: results,
        });
    }
}

/// Continues `messages` with the read-only tools until the model answers without tool
/// calls, and returns that answer's text. Once the tool-call budget is spent the model is
/// told to answer, and the next response's text is the answer whatever it holds. Every call
/// the model makes while it may still call tools is pushed onto `used`.
pub(crate) async fn converse_read(
    ctx: &Ctx<'_>,
    messages: &mut Vec<LlmMessage>,
    used: &mut Vec<ToolUse>,
    evidence: &mut Vec<EvidenceRecord>,
    run: &mut RunBudget,
) -> Result<String, LlmError> {
    let shared = ctx.shared;
    let mut state = State::read_only(ExperienceAccess::host(ctx.scope.host, None));
    let specs = if ctx.provider.supports_tools() {
        offered_tools(state.tools)
    } else {
        Vec::new()
    };
    // Reads in a conversation are not stored as evidence steps: there is no operation. The
    // caller keeps them to check what the answer states.
    loop {
        let response = match agent::ask(
            shared,
            ctx.provider,
            ctx.system,
            messages,
            specs.clone(),
            run,
        )
        .await
        {
            Ok(response) => response,
            // The reads already made are not thrown away with the failed turn.
            Err(LlmError::BudgetSpent {
                limit: RunLimit::OutputTokens,
                ..
            }) if !used.is_empty() => {
                return Ok(partial_answer(used));
            }
            Err(err) => return Err(err),
        };
        messages.push(LlmMessage {
            role: Role::Assistant,
            parts: response.parts.clone(),
        });
        let calls = tool_calls(&response.parts);
        if calls.is_empty() || state.told || specs.is_empty() {
            let text = text_of(&response.parts);
            if text.trim().is_empty() && !calls.is_empty() {
                return Ok(NO_ANSWER_IN_BUDGET.to_owned());
            }
            return Ok(text);
        }
        let mut results = Vec::with_capacity(calls.len() + 1);
        for (id, name, input) in calls {
            if shared.deps.clock.now() >= run.deadline() {
                return Err(run.deadline_error());
            }
            let before = used.len();
            if let Some(sink) = run.sink() {
                // Announced under the name it will be recorded under (the read a
                // `request_evidence` names), so its finish closes this same row.
                let announced = record::recorded(&name, &input, ctx.skills, false, false);
                sink.tool(&announced.tool, ToolPhase::Started, false);
            }
            let handled = handle(
                ctx,
                &mut state,
                &name,
                input,
                used,
                evidence,
                run.deadline(),
            )
            .await;
            if let Some(sink) = run.sink() {
                // The call as it was recorded: the closed name the engine matched, not the
                // model's text.
                match used.get(before..).and_then(<[ToolUse]>::last) {
                    Some(call) => {
                        sink.tool(&call.tool, ToolPhase::Finished, call.failed || call.refused)
                    }
                    None => sink.tool(&name, ToolPhase::Finished, true),
                }
            }
            // `finish` and `ask_user` are never offered here, so they never get this far.
            let Handled::Result(result) = handled else {
                continue;
            };
            results.push(Part::ToolResult {
                id,
                content: result.content,
                is_error: result.is_error,
            });
        }
        if shared.deps.clock.now() >= run.deadline() {
            return Err(run.deadline_error());
        }
        if state.told || reading_ends(ctx, &state, run).is_some() {
            results.push(Part::Text(BUDGET_EXHAUSTED.to_owned()));
            state.told = true;
        }
        messages.push(LlmMessage {
            role: Role::User,
            parts: results,
        });
    }
}
