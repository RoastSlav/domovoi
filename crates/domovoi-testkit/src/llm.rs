//! A language model that plays back a script.

use std::collections::VecDeque;
use std::sync::Mutex;

use async_trait::async_trait;
use domovoi_core::ports::{
    AnswerSink, LlmError, LlmProvider, LlmRequest, LlmResponse, Part, StopReason, Usage,
};
use tokio::sync::Semaphore;

use crate::lock;

/// One queued answer, with the fragments `complete_streaming` hands to a sink for it.
type Scripted = (Result<LlmResponse, LlmError>, Option<Vec<String>>);

/// An [`LlmProvider`] that answers from a queue and records every request.
///
/// When the queue is empty it returns `LlmError::Unavailable("script exhausted")`.
/// [`hold`](Self::hold) can make the next response wait, so a test can run on while a
/// request is inside the provider, and [`wait_for_request`](Self::wait_for_request)
/// waits until one has actually arrived.
#[derive(Debug)]
pub struct ScriptedLlm {
    id: String,
    model: Option<String>,
    supports_tools: bool,
    prices: bool,
    script: Mutex<VecDeque<(Scripted, bool)>>,
    requests: Mutex<Vec<LlmRequest>>,
    /// Permits a [`complete`] must hold before taking its scripted response.
    gate: Semaphore,
    /// One permit fired per received request, for [`wait_for_request`].
    arrived: Semaphore,
}

impl ScriptedLlm {
    /// An empty script for provider `scripted` that supports tools.
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: "scripted".to_owned(),
            model: None,
            supports_tools: true,
            prices: true,
            script: Mutex::new(VecDeque::new()),
            requests: Mutex::new(Vec::new()),
            gate: Semaphore::new(1024),
            arrived: Semaphore::new(0),
        }
    }

    /// Makes the provider report that it does not support tools.
    #[must_use]
    pub fn without_tools(mut self) -> Self {
        self.supports_tools = false;
        self
    }

    /// Gives the provider a model name, as a configured adapter reports.
    #[must_use]
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Makes the provider report that it cannot price its turns, as an adapter without a
    /// configured price does.
    #[must_use]
    pub fn without_price(mut self) -> Self {
        self.prices = false;
        self
    }

    /// Queues a response.
    pub fn push_ok(&self, response: LlmResponse) {
        lock(&self.script).push_back(((Ok(response), None), false));
    }

    /// Queues a final text answer with zero usage.
    pub fn push_text(&self, text: impl Into<String>) {
        self.push_ok(LlmResponse {
            parts: vec![Part::Text(text.into())],
            stop: StopReason::EndTurn,
            usage: Usage::default(),
        });
    }

    /// Queues a final text answer that `complete_streaming` hands to the sink as
    /// `fragments`, in order, while the turn runs. The answer text is their concatenation.
    pub fn push_streamed(&self, fragments: &[&str]) {
        let response = LlmResponse {
            parts: vec![Part::Text(fragments.concat())],
            stop: StopReason::EndTurn,
            usage: Usage::default(),
        };
        let pieces = fragments.iter().map(|f| (*f).to_owned()).collect();
        lock(&self.script).push_back(((Ok(response), Some(pieces)), false));
    }

    /// Queues a turn cut off at its output allowance, as a model that keeps writing does: it
    /// stops at `MaxTokens` and reports writing exactly the `max_output_tokens` its request
    /// allowed.
    pub fn push_cut_off(&self, parts: Vec<Part>) {
        let response = LlmResponse {
            parts,
            stop: StopReason::MaxTokens,
            usage: Usage::default(),
        };
        lock(&self.script).push_back(((Ok(response), None), true));
    }

    /// Queues an error.
    pub fn push_err(&self, error: LlmError) {
        lock(&self.script).push_back(((Err(error), None), false));
    }

    /// Every request received so far, oldest first.
    #[must_use]
    pub fn requests(&self) -> Vec<LlmRequest> {
        lock(&self.requests).clone()
    }

    /// How many scripted answers are left.
    #[must_use]
    pub fn remaining(&self) -> usize {
        lock(&self.script).len()
    }

    /// Takes the next scripted response only after [`release`](Self::release) hands
    /// the permits back, so a test can work on while the request is already inside
    /// the provider. Call it before spawning the request, with at most one request
    /// blocked at a time.
    pub fn hold(&self) {
        self.gate.forget_permits(self.gate.available_permits());
    }

    /// Hands `n` permits back, letting up to `n` blocked requests take their response.
    pub fn release(&self, n: usize) {
        self.gate.add_permits(n);
    }

    /// Waits until the provider has received the next request. When this returns the
    /// request is already recorded in [`requests`](Self::requests) and its provider is
    /// holding it, which also proves anything the caller read before the call, such as
    /// a conversation snapshot, happened before the response could arrive. One wait
    /// consumes one arrival signal.
    pub async fn wait_for_request(&self) {
        let permit = self.arrived.acquire().await;
        match permit {
            Ok(held) => held.forget(),
            Err(_closed) => {}
        }
    }
}

impl Default for ScriptedLlm {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl LlmProvider for ScriptedLlm {
    fn id(&self) -> &str {
        &self.id
    }

    fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    fn supports_tools(&self) -> bool {
        self.supports_tools
    }

    fn prices_usage(&self) -> bool {
        self.prices
    }

    async fn complete_streaming(
        &self,
        req: LlmRequest,
        sink: &dyn AnswerSink,
    ) -> Result<LlmResponse, LlmError> {
        let (result, fragments) = self.next(req).await;
        let response = result?;
        // A streamed entry hands out its fragments; any other falls back to the whole text
        // once, like the default.
        match fragments {
            Some(fragments) => fragments.iter().for_each(|fragment| sink.text(fragment)),
            None => response.parts.iter().for_each(|part| {
                if let Part::Text(text) = part {
                    sink.text(text);
                }
            }),
        }
        Ok(response)
    }

    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse, LlmError> {
        self.next(req).await.0
    }
}

impl ScriptedLlm {
    /// Records the request, waits for the gate and takes the next scripted entry.
    async fn next(&self, req: LlmRequest) -> Scripted {
        let allowed = req.max_output_tokens;
        lock(&self.requests).push(req);
        // The request counts as received before the gate is taken, so a test can
        // `wait_for_request` even while [`hold`](Self::hold) blocks the response.
        self.arrived.add_permits(1);
        match self.gate.acquire().await {
            Ok(_held) => {}
            Err(_closed) => {}
        }
        let Some(((mut result, fragments), writes_allowance)) = lock(&self.script).pop_front()
        else {
            return (
                Err(LlmError::Unavailable("script exhausted".to_owned())),
                None,
            );
        };
        if writes_allowance && let Ok(response) = &mut result {
            response.usage.output_tokens = allowed;
        }
        (result, fragments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(system: &str) -> LlmRequest {
        LlmRequest {
            system: system.to_owned(),
            messages: Vec::new(),
            tools: Vec::new(),
            max_output_tokens: 100,
        }
    }

    #[tokio::test]
    async fn scripted_llm_returns_in_order_and_records_requests() {
        let llm = ScriptedLlm::new();
        llm.push_text("first");
        llm.push_err(LlmError::Auth);
        llm.push_text("third");

        let first = llm.complete(request("a")).await.unwrap();
        assert_eq!(first.parts, vec![Part::Text("first".to_owned())]);
        assert_eq!(llm.complete(request("b")).await, Err(LlmError::Auth));
        let third = llm.complete(request("c")).await.unwrap();
        assert_eq!(third.parts, vec![Part::Text("third".to_owned())]);

        let systems: Vec<String> = llm.requests().into_iter().map(|r| r.system).collect();
        assert_eq!(systems, ["a", "b", "c"]);
        assert_eq!(llm.remaining(), 0);
    }

    #[tokio::test]
    async fn a_cut_off_turn_reports_writing_its_whole_allowance() {
        let llm = ScriptedLlm::new();
        llm.push_cut_off(Vec::new());
        let cut = llm.complete(request("a")).await.unwrap();
        assert_eq!(cut.stop, StopReason::MaxTokens);
        assert_eq!(cut.usage.output_tokens, 100);
    }

    #[tokio::test]
    async fn scripted_llm_errors_when_exhausted() {
        let llm = ScriptedLlm::new();
        assert_eq!(
            llm.complete(request("a")).await,
            Err(LlmError::Unavailable("script exhausted".to_owned()))
        );
        assert_eq!(llm.requests().len(), 1);
    }
}
