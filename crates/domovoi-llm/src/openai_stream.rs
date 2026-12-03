//! Assembling a Chat Completions event stream into the one response `complete` returns.

use std::collections::BTreeMap;

use domovoi_core::ports::{AnswerSink, LlmError};
use secrecy::SecretString;
use serde::Deserialize;
use serde_json::Value;

use crate::error::excerpt;
use crate::openai::{WireChoice, WireFunction, WireMessage, WireResponse, WireToolCall, WireUsage};
use crate::sse::Events;

#[derive(Deserialize)]
struct Chunk {
    #[serde(default)]
    choices: Vec<ChunkChoice>,
    #[serde(default)]
    usage: Option<WireUsage>,
    #[serde(default)]
    error: Option<Value>,
}

#[derive(Deserialize)]
struct ChunkChoice {
    #[serde(default)]
    delta: Delta,
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(Deserialize, Default)]
struct Delta {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    tool_calls: Vec<DeltaCall>,
    /// Reasoning tokens a reasoning model streams beside (or instead of) the answer.
    #[serde(default)]
    reasoning: Option<String>,
    /// The same field under the name some servers use.
    #[serde(default)]
    reasoning_content: Option<String>,
}

#[derive(Deserialize)]
struct DeltaCall {
    #[serde(default)]
    index: usize,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    function: Option<DeltaFunction>,
}

#[derive(Deserialize)]
struct DeltaFunction {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
}

/// One tool call as its pieces arrive.
#[derive(Default)]
struct Partial {
    id: String,
    name: String,
    arguments: String,
}

/// Reads `events` to the end and returns what the model said. A stream that stops before
/// a finish reason or `[DONE]` was cut off and is an error.
///
/// Every answer-text fragment is also handed to `sink`, in order; reasoning never is.
pub(crate) async fn assemble(
    events: &mut Events,
    secret: Option<&SecretString>,
    sink: Option<&dyn AnswerSink>,
) -> Result<WireResponse, LlmError> {
    let mut content = String::new();
    let mut reasoning = String::new();
    let mut calls: BTreeMap<usize, Partial> = BTreeMap::new();
    let mut finish_reason = None;
    let mut usage = None;
    let mut complete = false;
    while let Some(data) = events.next_data(secret).await? {
        if data.trim() == "[DONE]" {
            complete = true;
            break;
        }
        let chunk: Chunk = serde_json::from_str(&data)
            .map_err(|e| LlmError::InvalidResponse(format!("{e}: {}", excerpt(&data, secret))))?;
        if let Some(error) = chunk.error {
            return Err(LlmError::Unavailable(format!(
                "the stream reported an error: {}",
                excerpt(&error.to_string(), secret)
            )));
        }
        // Usage may arrive in several chunks, each carrying different fields. Merge them:
        // an earlier reported value is never discarded by a later partial one, and an
        // explicit zero stays reported.
        if let Some(chunk_usage) = chunk.usage {
            let merged = usage.get_or_insert_with(WireUsage::default);
            if chunk_usage.prompt_tokens.is_some() {
                merged.prompt_tokens = chunk_usage.prompt_tokens;
            }
            if chunk_usage.completion_tokens.is_some() {
                merged.completion_tokens = chunk_usage.completion_tokens;
            }
            if chunk_usage.cost.is_some() {
                merged.cost = chunk_usage.cost;
            }
            if chunk_usage.prompt_tokens_details.is_some() {
                merged.prompt_tokens_details = chunk_usage.prompt_tokens_details;
            }
        }
        for choice in chunk.choices {
            if let Some(text) = choice.delta.content {
                if let Some(sink) = sink {
                    sink.text(&text);
                }
                content.push_str(&text);
            }
            if let Some(text) = choice.delta.reasoning {
                reasoning.push_str(&text);
            }
            if let Some(text) = choice.delta.reasoning_content {
                reasoning.push_str(&text);
            }
            for call in choice.delta.tool_calls {
                add_call(&mut calls, call);
            }
            if choice.finish_reason.is_some() {
                finish_reason = choice.finish_reason;
                complete = true;
            }
        }
    }
    if !complete {
        return Err(LlmError::Unavailable(
            "the stream ended before the model finished".to_owned(),
        ));
    }
    Ok(WireResponse {
        choices: vec![WireChoice {
            message: WireMessage {
                content: (!content.is_empty()).then_some(content),
                tool_calls: calls
                    .into_values()
                    .map(|call| WireToolCall {
                        id: call.id,
                        function: WireFunction {
                            name: call.name,
                            arguments: call.arguments,
                        },
                    })
                    .collect(),
                reasoning: None,
                reasoning_content: None,
            },
            finish_reason,
        }],
        usage,
        header_cost: None,
        reasoning,
    })
}

/// Adds a fragment to its call. Some servers omit `index`, so a fragment that names a
/// different id than the call at its index starts a new call.
fn add_call(calls: &mut BTreeMap<usize, Partial>, fragment: DeltaCall) {
    let mut index = fragment.index;
    if let (Some(id), Some(existing)) = (&fragment.id, calls.get(&index))
        && !existing.id.is_empty()
        && existing.id != *id
    {
        index = calls.keys().next_back().map_or(0, |last| last + 1);
    }
    let call = calls.entry(index).or_default();
    if let Some(id) = fragment.id {
        call.id = id;
    }
    if let Some(function) = fragment.function {
        if let Some(name) = function.name {
            call.name.push_str(&name);
        }
        if let Some(arguments) = function.arguments {
            call.arguments.push_str(&arguments);
        }
    }
}
