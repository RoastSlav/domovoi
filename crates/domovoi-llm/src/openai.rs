//! OpenAI-compatible Chat Completions: OpenAI, Ollama, LM Studio, OpenRouter and others.

use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use domovoi_core::ports::{
    AnswerSink, LlmCapability, LlmError, LlmMessage, LlmProvider, LlmRequest, LlmResponse, Part,
    Role, StopReason,
};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

use crate::error::{LlmBuildError, excerpt};
use crate::http::{self, Reply};
use crate::openai_refusal::refused_capability;
use crate::openai_stream;
use crate::pricing::{PriceBook, PriceTag, Pricing};
use crate::settings::{Price, ProviderKind};
use crate::usage;

/// A provider speaking the Chat Completions API. Local servers may need no key.
#[derive(Debug)]
pub struct OpenAiCompatible {
    client: reqwest::Client,
    url: String,
    model: String,
    api_key: Option<SecretString>,
    pricing: Pricing,
    /// Whether the server accepts `stream_options`. Some compatible servers reject it with
    /// a 400; once one does, streaming is dropped as well, because a streamed answer then
    /// arrives without usage totals. Non-streamed answers usually carry them.
    stream_options: AtomicBool,
    /// Whether answers are requested as a stream. Turned off with `stream_options`, so a
    /// server that cannot report usage in a stream is asked for a whole answer instead.
    streaming: AtomicBool,
    /// Whether the server accepts `tools`. Cleared when one rejects them, so the caller
    /// stops offering tools and gathers their output itself.
    tools: AtomicBool,
}

/// What one outgoing request actually carried, decided when its body was built. A rejection
/// is reported only when this request asked for the refused capability, even if another
/// request already withdrew it from the shared state.
#[derive(Debug, Clone, Copy)]
struct Included {
    tools: bool,
    stream_usage: bool,
}

impl OpenAiCompatible {
    /// A provider for `model` at `base_url`, for example `http://localhost:11434/v1`.
    pub fn new(
        base_url: &Url,
        model: String,
        api_key: Option<SecretString>,
        price: Option<Price>,
        timeout: jiff::SignedDuration,
    ) -> Result<Self, LlmBuildError> {
        let pricing = Pricing::new(
            ProviderKind::OpenaiCompatible,
            Some(base_url.to_string()),
            Some(model.clone()),
            price,
        );
        Ok(Self {
            client: http::client(timeout)?,
            url: http::endpoint(base_url, "chat/completions"),
            model,
            api_key,
            pricing,
            stream_options: AtomicBool::new(true),
            streaming: AtomicBool::new(true),
            tools: AtomicBool::new(true),
        })
    }

    /// The same provider, pricing its turns from `book` before the admin's price.
    #[must_use]
    pub fn with_prices(mut self, book: PriceBook) -> Self {
        self.pricing = self.pricing.with_book(book);
        self
    }

    /// Sends one prepared body and assembles its answer, streamed or whole.
    async fn send(
        &self,
        body: Value,
        secret: Option<&SecretString>,
        sink: Option<&dyn AnswerSink>,
    ) -> Result<(WireResponse, bool), LlmError> {
        let mut request = self.client.post(&self.url).json(&body);
        if let Some(key) = secret {
            request = request.bearer_auth(key.expose_secret());
        }
        let (reply, headers) =
            http::send_streaming_with_headers::<WireResponse>(request, secret).await?;
        // A LiteLLM proxy puts the call's cost in dollars in a header rather than the body.
        let header_cost = headers
            .get(LITELLM_COST_HEADER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<f64>().ok());
        let (mut response, streamed) = match reply {
            Reply::Whole(response) => (response, false),
            Reply::Stream(mut events) => (
                openai_stream::assemble(&mut events, secret, sink).await?,
                true,
            ),
        };
        response.header_cost = header_cost;
        Ok((response, streamed))
    }

    /// The request body, with the optional fields this server has not refused.
    fn body(&self, req: &LlmRequest) -> Value {
        let mut body = request_body(&self.model, req);
        let streaming = self.streaming.load(Ordering::Relaxed);
        body["stream"] = Value::Bool(streaming);
        if streaming && self.stream_options.load(Ordering::Relaxed) {
            body["stream_options"] = json!({ "include_usage": true });
        }
        if (req.tools.is_empty() || !self.tools.load(Ordering::Relaxed))
            && let Some(fields) = body.as_object_mut()
        {
            fields.remove("tools");
        }
        body
    }

    /// What `body` actually carries, for telling whether a refusal is about this request.
    fn included(body: &Value) -> Included {
        Included {
            tools: body.get("tools").is_some(),
            stream_usage: body.get("stream_options").is_some(),
        }
    }

    /// Turns a specific capability refusal into the typed signal the engine acts on, after
    /// latching the capability off. The evidence is the request's own body, not the atomic
    /// transition: concurrent requests that both sent the field both report the refusal.
    /// Anything else is returned unchanged: an invalid model, a context window overflow or
    /// a bad tool schema is a plain error.
    fn refuse(&self, err: LlmError, included: Included) -> LlmError {
        let Some(capability) = refused_capability(&err) else {
            return err;
        };
        let carried = match capability {
            LlmCapability::Tools => included.tools,
            LlmCapability::StreamUsage => included.stream_usage,
        };
        if !carried {
            // This request already left the field out: the error is about something else.
            return err;
        }
        match capability {
            LlmCapability::Tools => {
                self.tools.store(false, Ordering::Relaxed);
            }
            LlmCapability::StreamUsage => {
                // Without streamed usage totals, ask for a whole answer: those usually
                // carry usage, so missing metadata does not hide what the turn cost.
                self.stream_options.store(false, Ordering::Relaxed);
                self.streaming.store(false, Ordering::Relaxed);
            }
        }
        tracing::warn!(
            capability = %capability,
            "the provider refused a capability; requests will leave it out",
        );
        LlmError::CapabilityRejected {
            capability,
            detail: err.to_string(),
        }
    }
}

#[async_trait]
impl LlmProvider for OpenAiCompatible {
    fn id(&self) -> &str {
        "openai_compatible"
    }

    fn model(&self) -> Option<&str> {
        Some(self.model.as_ref())
    }

    fn supports_tools(&self) -> bool {
        self.tools.load(Ordering::Relaxed)
    }

    fn prices_usage(&self) -> bool {
        self.pricing.current().is_some()
    }

    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse, LlmError> {
        self.turn(req, None).await
    }

    async fn complete_streaming(
        &self,
        req: LlmRequest,
        sink: &dyn AnswerSink,
    ) -> Result<LlmResponse, LlmError> {
        self.turn(req, Some(sink)).await
    }
}

impl OpenAiCompatible {
    /// One turn; text is forwarded to `sink` while it streams in.
    async fn turn(
        &self,
        req: LlmRequest,
        sink: Option<&dyn AnswerSink>,
    ) -> Result<LlmResponse, LlmError> {
        tracing::debug!(model = %self.model, messages = req.messages.len(), "openai turn");
        let secret = self.api_key.as_ref();
        let body = self.body(&req);
        let included = Self::included(&body);
        let (response, streamed) = match self.send(body, secret, sink).await {
            Ok(sent) => sent,
            Err(err) => return Err(self.refuse(err, included)),
        };
        let response = into_response(
            response,
            &req,
            self.pricing.current().as_ref(),
            self.api_key.as_ref(),
        )?;
        if let (Some(sink), false) = (sink, streamed) {
            crate::anthropic::emit_text(&response, sink);
        }
        Ok(response)
    }
}

/// The JSON body for `req`, exposed for request-shape tests.
#[must_use]
pub fn request_body(model: &str, req: &LlmRequest) -> Value {
    let mut messages = Vec::new();
    if !req.system.is_empty() {
        messages.push(json!({ "role": "system", "content": req.system }));
    }
    for message in &req.messages {
        push_message(&mut messages, message);
    }
    let mut body = json!({
        "model": model,
        "max_tokens": req.max_output_tokens,
        "messages": messages,
    });
    if !req.tools.is_empty() {
        body["tools"] = req
            .tools
            .iter()
            .map(|t| {
                json!({
                    "type": "function",
                    "function": {
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.input_schema,
                    }
                })
            })
            .collect();
    }
    body
}

/// Adds `message` as Chat Completions messages. Tool results become `tool` messages, placed
/// first so they directly follow the assistant message that asked for them.
fn push_message(out: &mut Vec<Value>, message: &LlmMessage) {
    let text: Vec<&str> = message
        .parts
        .iter()
        .filter_map(|p| match p {
            Part::Text(t) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    let text = (!text.is_empty()).then(|| text.join("\n\n"));
    match message.role {
        Role::User => {
            for part in &message.parts {
                if let Part::ToolResult {
                    id,
                    content,
                    is_error,
                } = part
                {
                    let content = if *is_error {
                        format!("error: {content}")
                    } else {
                        content.clone()
                    };
                    out.push(json!({ "role": "tool", "tool_call_id": id, "content": content }));
                }
            }
            if let Some(text) = text {
                out.push(json!({ "role": "user", "content": text }));
            }
        }
        Role::Assistant => {
            let calls: Vec<Value> = message
                .parts
                .iter()
                .filter_map(|p| match p {
                    Part::ToolCall { id, name, input } => Some(json!({
                        "id": id,
                        "type": "function",
                        "function": { "name": name, "arguments": input.to_string() },
                    })),
                    _ => None,
                })
                .collect();
            let mut assistant = json!({ "role": "assistant", "content": text });
            if !calls.is_empty() {
                assistant["tool_calls"] = Value::Array(calls);
            }
            out.push(assistant);
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct WireResponse {
    pub(crate) choices: Vec<WireChoice>,
    #[serde(default)]
    pub(crate) usage: Option<WireUsage>,
    /// Reasoning streamed beside the answer, when the provider exposes it.
    #[serde(skip)]
    pub(crate) reasoning: String,
    /// What the call cost in dollars, from a response header rather than the body.
    #[serde(skip)]
    pub(crate) header_cost: Option<f64>,
}

/// The header a LiteLLM proxy reports the call's cost in, in dollars.
const LITELLM_COST_HEADER: &str = "x-litellm-response-cost";

#[derive(Deserialize)]
pub(crate) struct WireChoice {
    pub(crate) message: WireMessage,
    pub(crate) finish_reason: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct WireMessage {
    #[serde(default)]
    pub(crate) content: Option<String>,
    #[serde(default)]
    pub(crate) tool_calls: Vec<WireToolCall>,
    /// Reasoning a whole answer exposes beside its content.
    #[serde(default)]
    pub(crate) reasoning: Option<String>,
    /// The same field under the name some servers use.
    #[serde(default)]
    pub(crate) reasoning_content: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct WireToolCall {
    pub(crate) id: String,
    pub(crate) function: WireFunction,
}

#[derive(Deserialize)]
pub(crate) struct WireFunction {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) arguments: String,
}

#[derive(Deserialize, Default)]
pub(crate) struct WireUsage {
    /// Present when the server reported the prompt total; an explicit zero is reported.
    #[serde(default)]
    pub(crate) prompt_tokens: Option<u32>,
    /// Present when the server reported the generated total; an explicit zero is reported.
    #[serde(default)]
    pub(crate) completion_tokens: Option<u32>,
    /// What the call cost in dollars, when the server bills per call and says so, as
    /// OpenRouter and Requesty do.
    #[serde(default)]
    pub(crate) cost: Option<f64>,
    /// How the prompt splits into cached and fresh tokens.
    #[serde(default)]
    pub(crate) prompt_tokens_details: Option<WirePromptDetails>,
}

/// The cached part of a prompt. Both counts are already inside `prompt_tokens`.
#[derive(Deserialize, Default, Clone, Copy)]
pub(crate) struct WirePromptDetails {
    /// Prompt tokens read from the cache.
    #[serde(default)]
    pub(crate) cached_tokens: Option<u32>,
    /// Prompt tokens written to the cache, where the provider bills them apart.
    #[serde(default)]
    pub(crate) cache_write_tokens: Option<u32>,
}

fn into_response(
    response: WireResponse,
    req: &LlmRequest,
    price: Option<&PriceTag>,
    secret: Option<&SecretString>,
) -> Result<LlmResponse, LlmError> {
    let choice = response
        .choices
        .into_iter()
        .next()
        .ok_or_else(|| LlmError::InvalidResponse("the response has no choices".to_owned()))?;
    let mut parts = Vec::new();
    if let Some(text) = choice.message.content.filter(|t| !t.is_empty()) {
        parts.push(Part::Text(text));
    }
    for call in choice.message.tool_calls {
        let arguments = if call.function.arguments.trim().is_empty() {
            "{}"
        } else {
            call.function.arguments.as_str()
        };
        let input: Value = serde_json::from_str(arguments).map_err(|e| {
            LlmError::InvalidResponse(format!(
                "tool call {} has invalid JSON arguments ({e}): {}",
                excerpt(&call.function.name, secret),
                excerpt(arguments, secret)
            ))
        })?;
        parts.push(Part::ToolCall {
            id: call.id,
            name: call.function.name,
            input,
        });
    }
    let stop = match choice.finish_reason.as_deref() {
        Some("stop") | None => StopReason::EndTurn,
        Some("tool_calls" | "function_call") => StopReason::ToolUse,
        Some("length") => StopReason::MaxTokens,
        Some(other) => StopReason::Other(other.to_owned()),
    };
    // Reasoning a model spent but did not show is still output. The stream gathers it in
    // `response.reasoning`; a whole answer carries it on the message.
    let mut reasoning = response.reasoning;
    if let Some(text) = choice.message.reasoning {
        reasoning.push_str(&text);
    }
    if let Some(text) = choice.message.reasoning_content {
        reasoning.push_str(&text);
    }
    // A server that reports no usage must not look free: infer the tokens from the request,
    // the visible answer and the reasoning, and price the estimate when the provider has a
    // price. A complete reported total already includes reasoning tokens and takes
    // precedence; a partial one keeps the reported half and estimates only the other.
    let answer = usage::Answer {
        parts: &parts,
        reasoning: &reasoning,
        stop: &stop,
        allowance: req.max_output_tokens,
        redacted_thinking: false,
    };
    let reported_cost = response
        .usage
        .as_ref()
        .and_then(|reported| reported.cost)
        .or(response.header_cost);
    let cache = response
        .usage
        .as_ref()
        .and_then(|reported| reported.prompt_tokens_details)
        .unwrap_or_default();
    let usage = match response.usage {
        Some(reported) => match (reported.prompt_tokens, reported.completion_tokens) {
            (Some(input), Some(output)) => usage::reported(input, output, price),
            (input, output) => usage::partial_or_estimated(
                input,
                output,
                usage::request_tokens(req),
                &answer,
                price,
            ),
        },
        None => usage::estimated_answer(usage::request_tokens(req), &answer, price),
    };
    let usage = usage::with_cache(
        usage,
        cache.cached_tokens.unwrap_or(0),
        cache.cache_write_tokens.unwrap_or(0),
        false,
        price,
    );
    let usage = usage::with_reported_cost(usage, reported_cost);
    Ok(LlmResponse { parts, stop, usage })
}
