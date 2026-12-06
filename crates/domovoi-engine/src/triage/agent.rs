//! One model request that must end in a complete answer, and the read-only conversation
//! that follow-up questions and chat hold with one provider.

use std::sync::Arc;

use domovoi_core::SkillSummary;
use domovoi_core::ports::{
    LlmCapability, LlmError, LlmMessage, LlmProvider, LlmRequest, LlmResponse, Part, StopReason,
    ToolSpec,
};

use super::budget::{MAX_OUTPUT_ALLOWANCE, RunBudget, grown_allowance};
use super::{Shared, meta, tools};

pub(crate) use super::complete::complete;

/// Sent once the budget is spent, with the last tool results.
pub const BUDGET_EXHAUSTED: &str = "Budget exhausted. Reply now with the JSON report.";

/// What a tool call gets once no calls are left.
pub const NO_CALLS_LEFT: &str = "error: the tool-call budget is spent; answer now";

/// The fixed context of one conversation: its system prompt, the tools' scope and the
/// skills offered.
pub(crate) struct Brief<'a> {
    pub(crate) system: &'a str,
    pub(crate) scope: tools::Scope,
    pub(crate) skills: &'a [SkillSummary],
}

/// One tool call the model made.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ToolUse {
    /// A read tool (what a `request_evidence` call named), or a meta-tool name, validated
    /// against the closed sets; anything else is `unknown tool`.
    pub tool: String,
    /// For `run_read_skill`, the skill, only when the host catalogues it.
    pub skill: Option<String>,
    /// Whether the call was run and failed.
    pub failed: bool,
    /// The call was not run because the tool-call budget was spent.
    pub refused: bool,
    /// The model-supplied name or target, cut short, that matched nothing.
    pub raw: Option<String>,
    /// What the call asked for (its arguments), redacted and cut short.
    pub detail: Option<String>,
    /// Why a failed or refused call gave nothing, redacted and cut short.
    pub reason: Option<String>,
}

/// The text parts of `parts`, joined.
pub(crate) fn text_of(parts: &[Part]) -> String {
    parts
        .iter()
        .filter_map(|p| match p {
            Part::Text(t) => Some(t.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The failure for a turn that ran out of output room. Reaching this always means the
/// effective allowance hit the supported maximum, so raising the setting is not offered.
fn exhausted() -> LlmError {
    LlmError::Unavailable(format!(
        "the model ran out of the supported maximum of {MAX_OUTPUT_ALLOWANCE} output tokens \
         before finishing its answer; [triage] per_run.output_tokens cannot raise it further"
    ))
}

/// One model request that must end in a complete answer.
///
/// This is the only place an answer is accepted. A turn that ends at its output allowance is
/// incomplete whatever it holds: nothing generated is returned, no tool call in it runs and
/// no message is added to `messages`. The turn is asked again with a larger allowance, within
/// [`MAX_OUTPUT_ALLOWANCE`], the run's remaining budget and its deadline. A provider that
/// refuses streamed usage is retried once, which the adapter answers as a whole response
/// carrying usage.
///
/// Each request reserves its allowance from `run` first and is settled on what it wrote; a
/// run with nothing left ends with [`LlmError::BudgetSpent`] before anything is sent.
pub(crate) async fn ask(
    shared: &Shared,
    provider: &Arc<dyn LlmProvider>,
    system: &str,
    messages: &[LlmMessage],
    tools: Vec<ToolSpec>,
    run: &mut RunBudget,
) -> Result<LlmResponse, LlmError> {
    let mut wanted = run.start(shared, provider.as_ref());
    let mut usage_retried = false;
    loop {
        let reservation = run.reserve_or_fail(wanted)?;
        let allowance = reservation.tokens();
        let req = LlmRequest {
            system: system.to_owned(),
            messages: messages.to_vec(),
            tools: tools.clone(),
            max_output_tokens: allowance,
        };
        // Each request is a new attempt: whatever was streamed before it was discarded.
        let sink = run.sink().cloned();
        if let Some(sink) = &sink {
            sink.attempt_started();
        }
        let answered = complete(shared, provider, req, run.deadline(), sink.as_deref()).await;
        match answered {
            Ok(response) => {
                // A cut-off turn is charged what it wrote like any other.
                run.settle(reservation, &response.usage);
                if response.stop != StopReason::MaxTokens {
                    return Ok(response);
                }
                let Some(larger) = grown_allowance(allowance) else {
                    return Err(exhausted());
                };
                tracing::info!(
                    provider = provider.id(),
                    from = allowance,
                    to = larger,
                    "the model ran out of output room; retrying the turn with more",
                );
                shared.learned_output.raise(provider.as_ref(), larger);
                wanted = larger;
            }
            Err(LlmError::CapabilityRejected {
                capability: LlmCapability::StreamUsage,
                ..
            }) if !usage_retried => {
                // The adapter has stopped asking for streamed usage and will answer with a
                // whole response instead. Nothing was generated, so the reservation goes back.
                usage_retried = true;
                run.refund(reservation);
            }
            Err(
                err @ LlmError::CapabilityRejected {
                    capability: LlmCapability::Tools,
                    ..
                },
            ) => {
                // A definite refusal before anything was generated. The caller rebuilds the
                // attempt without tools, and that rebuild must have the allowance back.
                run.refund(reservation);
                return Err(err);
            }
            Err(err) => {
                // Whatever the provider generated before it failed is unknown.
                run.spend(reservation);
                return Err(err);
            }
        }
    }
}

/// Continues `messages` with `provider` until the model answers without tool calls, and
/// returns that answer's text. The model is offered the read-only meta-tools
/// (`list_capabilities`, `describe_capability`, `request_evidence`), answered through
/// [`super::meta`] within the run budget; once it is spent the model is told to answer and
/// further calls are not run. Every call the model makes while it may still call tools is
/// pushed onto `used`, and what each host read came to onto `reads`; calls in the response after it was told to answer are ignored.
///
/// Answers come from [`ask`], so an incomplete turn is never accepted, kept or acted on.
pub(crate) async fn converse(
    shared: &Shared,
    provider: &Arc<dyn LlmProvider>,
    brief: Brief<'_>,
    messages: &mut Vec<LlmMessage>,
    used: &mut Vec<ToolUse>,
    reads: &mut Vec<meta::EvidenceRecord>,
    run: &mut RunBudget,
) -> Result<String, LlmError> {
    let ctx = meta::Ctx {
        shared,
        provider,
        system: brief.system,
        scope: brief.scope,
        skills: brief.skills,
    };
    meta::converse_read(&ctx, messages, used, reads, run).await
}
