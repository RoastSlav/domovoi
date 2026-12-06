//! A triage run is charged the output its turns wrote, stops reading in time to answer
//! within its limits, and a spent run budget is a budget result, not a model outage.

use domovoi_core::ports::{
    AdvisoryRepo, LlmError, LlmRequest, LlmResponse, OperationRepo, Part, ToolOutput,
};
use domovoi_core::{Incident, OperationKind, OperationStatus, TriageBudget, TriageOutcome};
use domovoi_engine::EventKind;
use domovoi_engine::triage::{BUDGET_EXHAUSTED, DEGRADED_AFTER, TriageSettings};
use jiff::SignedDuration;
use serde_json::json;
use tokio::task::yield_now;

use crate::harness::{Setup, World, read_calls, report, world, wrote};
use crate::parity::another;

/// Triage settings with the given per-turn allowance, tool calls and total.
fn limits(per_turn: u32, tool_calls: u16, total: u32) -> TriageSettings {
    TriageSettings {
        per_hour_runs: 100,
        budget: TriageBudget {
            max_tool_calls: tool_calls,
            max_seconds: 90,
            max_output_tokens: per_turn,
            max_total_output_tokens: total,
        },
        ..TriageSettings::default()
    }
}

async fn world_with(settings: TriageSettings) -> World {
    world(Setup {
        settings,
        ..Setup::default()
    })
    .await
}

/// A turn that reads one host overview and reports writing `tokens`.
fn reading(id: &str, tokens: u32) -> LlmResponse {
    wrote(read_calls(&[(id, "host_overview", json!({}))]), tokens)
}

/// Whether `request` ends by telling the model to answer now.
fn tells_to_answer(request: &LlmRequest) -> bool {
    request
        .messages
        .last()
        .and_then(|message| message.parts.last())
        .is_some_and(|part| matches!(part, Part::Text(text) if text == BUDGET_EXHAUSTED))
}

/// Queues the two cut-off turns that spend a 4,000-token run of 2,000-token turns.
fn spend_the_run(w: &World) {
    w.primary.push_cut_off(Vec::new());
    w.primary.push_cut_off(Vec::new());
}

async fn settle() {
    for _ in 0..500 {
        yield_now().await;
    }
}

async fn investigations(w: &World, incident: &Incident) -> Vec<domovoi_core::Operation> {
    OperationRepo::for_incident(&*w.store, incident.id())
        .await
        .unwrap()
        .into_iter()
        .filter(|op| op.kind == OperationKind::Investigate)
        .collect()
}

#[tokio::test]
async fn investigation_that_keeps_calling_tools_answers_within_the_total() {
    // At 8,000 a turn the answer reserve is 48,000, so reading stops once less than 56,000
    // is left: after the fourth turn of 8,000.
    let w = world_with(limits(8000, 15, 82_000)).await;
    for n in 0..4 {
        w.primary.push_ok(reading(&format!("c{n}"), 8000));
    }
    w.primary.push_text(report());

    let outcome = w.run().await;
    assert!(matches!(outcome, TriageOutcome::Report(_)), "{outcome:?}");
    let requests = w.primary.requests();
    assert_eq!(requests.len(), 5, "four reading turns and the answer");
    assert!(
        tells_to_answer(&requests[4]),
        "the last turn is told to reply now"
    );
    assert!(
        requests[..4].iter().all(|r| !tells_to_answer(r)),
        "reading was not cut short before the reserve was reached"
    );
}

#[tokio::test]
async fn total_smaller_than_the_reserve_still_gets_one_answering_turn() {
    let w = world_with(limits(2000, 15, 10_000)).await;
    w.primary.push_ok(reading("c1", 500));
    w.primary.push_text(report());

    let outcome = w.run().await;
    assert!(matches!(outcome, TriageOutcome::Report(_)), "{outcome:?}");
    let requests = w.primary.requests();
    assert_eq!(requests.len(), 2);
    assert!(tells_to_answer(&requests[1]));
}

#[tokio::test]
async fn run_shaped_like_the_2026_12_06_failure_ends_with_a_report() {
    // Defaults: 2,000 a turn, 15 tool calls, 82,000 in total. The first turn has to grow
    // to 8,000, so every later turn starts there; each writes 1,000 to 4,000 tokens and
    // calls a tool, also after it is told to answer, with its report as text.
    let settings = limits(2000, 15, 82_000);
    assert_eq!(
        settings.budget.max_total_output_tokens,
        TriageSettings::default().budget.max_total_output_tokens
    );
    let w = world_with(settings).await;
    w.primary.push_cut_off(Vec::new());
    let written = [3000, 1000, 4000, 2500, 3500, 1500, 4000, 2000, 3000, 4000];
    for (n, tokens) in written.iter().cycle().take(20).enumerate() {
        let mut turn = reading(&format!("c{n}"), *tokens);
        turn.parts.insert(0, Part::Text(report()));
        w.primary.push_ok(turn);
    }

    let outcome = w.run().await;
    assert!(matches!(outcome, TriageOutcome::Report(_)), "{outcome:?}");
    let requests = w.primary.requests();
    assert_eq!(requests[1].max_output_tokens, 8000, "the turn grew");
    assert!(
        requests[2..].iter().all(|r| r.max_output_tokens == 8000),
        "later turns start at the learned allowance"
    );
    let told = requests
        .iter()
        .position(tells_to_answer)
        .expect("the model was told to answer");
    assert_eq!(told + 1, requests.len(), "the next answer is accepted");
    assert!(
        told <= 16,
        "reading ended before the tool calls ran out: {told}"
    );
}

#[tokio::test]
async fn report_that_does_not_fit_the_reserve_ends_as_budget_spent() {
    let w = world_with(limits(2000, 15, 4000)).await;
    spend_the_run(&w);

    let outcome = w.run().await;
    assert!(
        matches!(&outcome, TriageOutcome::Failed { reason } if reason.contains("output token budget")),
        "{outcome:?}"
    );
    let asked: Vec<u32> = w
        .primary
        .requests()
        .iter()
        .map(|r| r.max_output_tokens)
        .collect();
    assert_eq!(
        asked,
        [2000, 2000],
        "the growth retry gets only what is left"
    );
    let ops = investigations(&w, &w.incident).await;
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].status, OperationStatus::Failed);
    assert!(
        ops[0]
            .end_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("output token budget")),
        "{:?}",
        ops[0].end_reason
    );
}

#[tokio::test]
async fn budget_spent_stops_the_fallback_chain() {
    let w = world(Setup {
        settings: limits(2000, 15, 4000),
        secondary: true,
        ..Setup::default()
    })
    .await;
    spend_the_run(&w);
    w.secondary.push_text(report());

    let outcome = w.run().await;
    assert!(
        matches!(&outcome, TriageOutcome::Failed { reason } if reason.contains("output token budget")),
        "{outcome:?}"
    );
    assert!(
        w.secondary.requests().is_empty(),
        "the fallback faces the same limit and is not asked"
    );
}

#[tokio::test]
async fn budget_spent_does_not_open_the_breaker_or_degraded_notice() {
    let mut w = world_with(limits(2000, 15, 4000)).await;
    for n in 0..DEGRADED_AFTER {
        // Once the first run grew its turn, a turn starts at the 4,000 left and one cut-off
        // spends the run.
        w.primary.push_cut_off(Vec::new());
        if n == 0 {
            w.primary.push_cut_off(Vec::new());
        }
        let other = another(&w, &format!("svc{n}")).await;
        assert!(matches!(
            w.run_on(&other).await,
            TriageOutcome::Failed { .. }
        ));
    }
    assert!(
        AdvisoryRepo::list_open(&*w.store).await.unwrap().is_empty(),
        "no notice that the model is unreachable"
    );
    assert!(
        !w.drain()
            .iter()
            .any(|e| matches!(e.kind, EventKind::TriageDegraded { .. })),
        "no degraded event"
    );
    // The breaker is closed: the next run is a real attempt.
    let before = w.primary.requests().len();
    w.primary.push_text(report());
    let got = w.run().await;
    assert!(matches!(got, TriageOutcome::Report(_)), "{got:?}");
    assert_eq!(w.primary.requests().len(), before + 1);
}

#[tokio::test]
async fn budget_spent_investigation_is_not_parked_or_recovered() {
    let w = world_with(limits(2000, 15, 4000)).await;
    spend_the_run(&w);
    assert!(matches!(w.run().await, TriageOutcome::Failed { .. }));
    let asked = w.primary.requests().len();

    // A failed turn would retry after its delay; a spent budget does not.
    w.clock.advance(SignedDuration::from_mins(61));
    settle().await;
    assert_eq!(w.primary.requests().len(), asked, "no retry was parked");

    // An outage opens the breaker; the last investigation it failed ends failed.
    let mut outage = Vec::new();
    for n in 0..DEGRADED_AFTER {
        w.primary
            .push_err(LlmError::InvalidResponse("down".to_owned()));
        let other = another(&w, &format!("svc{n}")).await;
        assert!(matches!(
            w.run_on(&other).await,
            TriageOutcome::Failed { .. }
        ));
        outage.push(other);
    }
    assert_eq!(AdvisoryRepo::list_open(&*w.store).await.unwrap().len(), 1);

    // The model answers again: the recoverer starts the outage's failed investigations
    // again, but not the one that spent its budget.
    w.clock.advance(SignedDuration::from_mins(61));
    for _ in 0..20 {
        w.primary.push_text(report());
    }
    let fresh = another(&w, "fresh").await;
    assert!(matches!(w.run_on(&fresh).await, TriageOutcome::Report(_)));
    w.drive(200, 5).await;

    let last = outage.last().expect("an outage incident");
    assert!(
        investigations(&w, last).await.len() >= 2,
        "the recoverer ran and restarted the outage failure"
    );
    let ours = investigations(&w, &w.incident).await;
    assert_eq!(ours.len(), 1, "the spent investigation was not restarted");
    assert_eq!(ours[0].status, OperationStatus::Failed);
}

#[tokio::test]
async fn run_deadline_is_budget_spent_but_a_call_timeout_is_a_provider_failure() {
    let w = world_with(limits(2000, 15, 82_000)).await;
    let clock = w.clock.clone();
    w.link.on_tool(move |_, _| {
        clock.advance(SignedDuration::from_secs(100));
        Ok(ToolOutput {
            text: "ok".to_owned(),
            truncated: false,
        })
    });
    for n in 0..DEGRADED_AFTER {
        w.primary.push_ok(reading("c1", 100));
        let other = another(&w, &format!("slow{n}")).await;
        let outcome = w.run_on(&other).await;
        assert!(
            matches!(&outcome, TriageOutcome::Failed { reason } if reason.contains("run deadline")),
            "{outcome:?}"
        );
    }
    assert!(
        AdvisoryRepo::list_open(&*w.store).await.unwrap().is_empty(),
        "a passed run deadline is not an outage"
    );

    for n in 0..DEGRADED_AFTER {
        w.primary.push_err(LlmError::Timeout {
            after: SignedDuration::from_secs(30),
        });
        let other = another(&w, &format!("timeout{n}")).await;
        assert!(matches!(
            w.run_on(&other).await,
            TriageOutcome::Failed { .. }
        ));
    }
    assert_eq!(
        AdvisoryRepo::list_open(&*w.store).await.unwrap().len(),
        1,
        "a provider that times out is a model failure"
    );
}

#[tokio::test]
async fn tool_call_limit_still_asks_for_the_answer() {
    let w = world_with(limits(2000, 2, 82_000)).await;
    w.primary.push_ok(reading("c1", 100));
    w.primary.push_ok(reading("c2", 100));
    w.primary.push_text(report());

    let outcome = w.run().await;
    assert!(matches!(outcome, TriageOutcome::Report(_)), "{outcome:?}");
    let requests = w.primary.requests();
    assert_eq!(requests.len(), 3);
    assert!(!tells_to_answer(&requests[1]));
    assert!(
        tells_to_answer(&requests[2]),
        "the spent tool calls tell the model to answer"
    );
}
