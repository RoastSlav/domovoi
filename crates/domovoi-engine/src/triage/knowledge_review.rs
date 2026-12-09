//! The model's review of knowledge proposals about one host: one request with no tools,
//! through the same admission, provider chain, budget and usage records as a question.
//! The answer is only data: it becomes proposals the owner decides on (INV-9).

use std::sync::Arc;

use async_trait::async_trait;
use domovoi_core::ports::{LlmMessage, LlmProvider, Part, Role};

use super::admission::{Purpose, Refusal, admit, unpriced_text};
use super::chain::{Attempt, AttemptError, ChainState, run_chain};
use super::followup::provider_failure;
use super::{Shared, TriageError, agent};
use crate::knowledge::suggest::{
    Inventory, Known, SYSTEM_PROMPT, Suggestion, hints, parse_answer, prompt,
};

/// One provider's try: the inventory in, checked proposals out.
struct ReviewAttempt<'a> {
    shared: &'a Shared,
    inventory: &'a Inventory,
    text: &'a str,
}

#[async_trait]
impl Attempt for ReviewAttempt<'_> {
    type Output = Vec<Suggestion>;

    async fn attempt(
        &self,
        provider: &Arc<dyn LlmProvider>,
        state: &mut ChainState,
    ) -> Result<Vec<Suggestion>, AttemptError> {
        let messages = [LlmMessage {
            role: Role::User,
            parts: vec![Part::Text(self.text.to_owned())],
        }];
        let response = agent::ask(
            self.shared,
            provider,
            SYSTEM_PROMPT,
            &messages,
            Vec::new(),
            &mut state.run,
        )
        .await?;
        let answer = self
            .shared
            .deps
            .redactor
            .redact(&agent::text_of(&response.parts));
        parse_answer(self.inventory, &answer).map_err(AttemptError::Invalid)
    }
}

fn refused(shared: &Shared, refusal: Refusal) -> TriageError {
    match refusal {
        Refusal::BudgetSpent => TriageError::BudgetSpent,
        Refusal::Unpriced { provider } => TriageError::Provider(unpriced_text(&provider)),
        Refusal::Hourly { retry_at } => TriageError::Busy {
            retry_at,
            zone: shared.deps.zone.clone(),
        },
        Refusal::Unverifiable => TriageError::AdmissionUnavailable,
        Refusal::ModelDown { until, .. } => TriageError::Busy {
            retry_at: Some(until),
            zone: shared.deps.zone.clone(),
        },
    }
}

/// The proposals the model makes about `inventory`, given the links Docker records and what
/// `known` already settles, each new and allowed by `known`. Waits for a free answer slot,
/// then passes admission as a question, so it never takes the runs kept for incidents.
pub(crate) async fn review(
    shared: &Shared,
    inventory: &Inventory,
    known: &Known,
) -> Result<Vec<Suggestion>, TriageError> {
    let _permit = shared
        .questions
        .acquire()
        .await
        .map_err(|_| TriageError::Busy {
            retry_at: None,
            zone: shared.deps.zone.clone(),
        })?;
    admit(shared, Purpose::Question)
        .await
        .map_err(|refusal| refused(shared, refusal))?;
    let recorded = hints(inventory);
    let text = shared
        .deps
        .redactor
        .redact(&prompt(inventory, &recorded, known));
    let attempt = ReviewAttempt {
        shared,
        inventory,
        text: &text,
    };
    let mut state = ChainState::new(shared);
    let mut proposals = run_chain(shared, &mut state, &attempt)
        .await
        .map_err(|reasons| provider_failure(shared.deps.redactor.as_ref(), &reasons))?;
    // What Docker records is certain: kept even when the model left it out.
    proposals.extend(recorded);
    proposals.sort();
    proposals.dedup();
    proposals.retain(|p| known.admits(p));
    Ok(proposals)
}
