//! The one writer task of the operation aggregate. Every change to an operation arrives as a
//! command on a bounded queue and is applied one at a time: load a fresh snapshot, decide,
//! commit (state, journal, audit and effects together). Because nothing else writes
//! operation state, a decision is never made over a view somebody else has since changed.
//!
//! [`process`] is the only place [`OperationCommand::Dispatch`] is matched.

mod announce;
mod commands;
mod commit;
mod conclude;
mod create;
mod dispatch;
mod edit;
mod execution;
mod shared;
mod summary;
mod support;
#[cfg(test)]
mod tests;
mod token;

use std::sync::Arc;

use domovoi_core::OperationId;
use tokio::sync::mpsc;

pub(crate) use commands::{Conclusion, DispatchAnswer, Held, OperationCommand, Reply, TurnEnd};
pub(crate) use commit::queue_reconcile;
use dispatch::reconcile_host;
pub(crate) use summary::queue_resolution;

use commit::{Applied, Change, Edit, apply, finish_held};
use execution::system;

use super::decide::{EffectSpec, OperationEvent};
use super::error::OperationError;

pub(crate) use shared::{OpShared, queue};

/// Applies commands one at a time until shutdown closes the queue or every handle is
/// dropped, then applies what is still queued.
pub(crate) async fn run(shared: Arc<OpShared>, mut rx: mpsc::Receiver<OperationCommand>) {
    let shutdown = shared.deps.shutdown.clone();
    loop {
        let command = tokio::select! {
            () = shutdown.cancelled() => break,
            command = rx.recv() => match command {
                Some(command) => command,
                None => break,
            },
        };
        process(&shared, command).await;
    }
    while let Ok(command) = rx.try_recv() {
        process(&shared, command).await;
    }
}

/// Applies `change`, answers its caller, and admits queued operations when a slot freed up.
async fn answer(shared: &OpShared, change: Change, reply: Reply<()>) {
    let result = apply(shared, change).await;
    let freed = matches!(
        &result,
        Ok(Applied {
            became_terminal: true,
            ..
        })
    );
    if let Err(err) = &result {
        tracing::debug!(%err, "an operation command was refused");
    }
    let _ = reply.send(result.map(|_| ()));
    if freed {
        admit_queued(shared).await;
    }
}

/// A change for `operation` made by the service itself.
fn by_system(operation: OperationId, event: OperationEvent) -> Change {
    Change::new(operation, system(), event)
}

/// A change for `operation` with a held effect.
fn held_change(held: Held, operation: OperationId, event: OperationEvent) -> Change {
    let mut change = by_system(operation, event);
    change.held = Some(held);
    change
}

/// Applies one command and answers its caller, whatever the outcome was. A slot is held only
/// by an operation that is working, so any command may have freed one (an operation that
/// began to wait for a person, an agent or a timer); the queue is looked at after each.
pub(crate) async fn process(shared: &OpShared, command: OperationCommand) {
    process_one(shared, command).await;
    admit_queued(shared).await;
}

async fn process_one(shared: &OpShared, command: OperationCommand) {
    match command {
        OperationCommand::Create { seed, reply } => {
            let result = create::create(shared, *seed).await;
            if let Err(err) = &result {
                tracing::debug!(%err, "an operation could not be created");
            }
            let _ = reply.send(result);
            admit_queued(shared).await;
        }
        OperationCommand::Propose {
            operation,
            steps,
            edges,
            actor,
            reply,
        } => {
            let event = OperationEvent::Propose { steps, edges };
            answer(shared, Change::new(operation, actor, event), reply).await;
        }
        OperationCommand::ProposeExecution {
            operation,
            proposal,
            actor,
            reply,
        } => {
            let event = OperationEvent::ProposeExecution(*proposal);
            answer(shared, Change::new(operation, actor, event), reply).await;
        }
        OperationCommand::Authorize {
            operation,
            step,
            authorization,
            binding,
            provenance,
            chat_token,
            reply,
        } => {
            let change = execution::authorize(
                operation,
                step,
                authorization,
                binding,
                provenance,
                chat_token,
            );
            answer(shared, change, reply).await;
        }
        OperationCommand::AuthorizeByPolicy {
            held,
            operation,
            step,
            authorization,
            decision,
            reply,
        } => {
            let change =
                execution::authorize_by_policy(held, operation, step, authorization, decision);
            answer(shared, change, reply).await;
        }
        OperationCommand::RotateToken {
            operation,
            step,
            hash,
            reply,
        } => {
            let result = token::rotate(shared, operation, step, hash).await;
            let _ = reply.send(result);
        }
        OperationCommand::Deny {
            operation,
            step,
            approval,
            chat_token,
            reply,
        } => {
            let change = execution::deny(operation, step, &approval, chat_token);
            answer(shared, change, reply).await;
        }
        OperationCommand::Answer {
            operation,
            question,
            note,
            actor,
            reply,
        } => {
            let event = OperationEvent::Answer { question, note };
            answer(shared, Change::new(operation, actor, event), reply).await;
        }
        OperationCommand::StepStarted {
            operation,
            step,
            actor,
            reply,
        } => {
            let event = OperationEvent::StepStarted { step };
            answer(shared, Change::new(operation, actor, event), reply).await;
        }
        OperationCommand::StepFinished {
            operation,
            step,
            outcome,
            summary,
            reason,
            output,
            usage,
            actor,
            reply,
        } => {
            let redact = |text: String| shared.deps.redactor.redact(&text);
            let event = OperationEvent::StepFinished {
                step,
                outcome,
                summary: summary.map(redact),
                reason: reason.map(redact),
                output: output.map(redact),
                usage,
            };
            answer(shared, Change::new(operation, actor, event), reply).await;
        }
        OperationCommand::Cancel {
            operation,
            actor,
            reason,
            reply,
        } => {
            let reason = shared.deps.redactor.redact(&reason);
            let event = OperationEvent::Cancel { reason };
            answer(shared, Change::new(operation, actor, event), reply).await;
        }
        OperationCommand::Pause {
            operation,
            actor,
            reply,
        } => {
            let event = OperationEvent::Pause {
                reason: domovoi_core::PauseReason::Manual,
            };
            answer(shared, Change::new(operation, actor, event), reply).await;
        }
        OperationCommand::Resume {
            operation,
            actor,
            extend,
            reply,
        } => {
            let event = OperationEvent::Resume { extend };
            answer(shared, Change::new(operation, actor, event), reply).await;
        }
        OperationCommand::Finish {
            operation,
            outcome,
            summary,
            reply,
        } => {
            let summary = shared.deps.redactor.redact(&summary);
            let event = OperationEvent::Finish { outcome, summary };
            answer(shared, by_system(operation, event), reply).await;
        }
        OperationCommand::ReconcileHost { host, reply } => {
            reconcile_host(shared, host).await;
            let _ = reply.send(());
        }
        OperationCommand::StartStep {
            held,
            operation,
            step,
            reply,
        } => {
            let event = OperationEvent::StepStarted { step };
            let mut change = by_system(operation, event);
            change.fence = Some(held);
            answer(shared, change, reply).await;
        }
        OperationCommand::FinishStep {
            held,
            operation,
            step,
            outcome,
            summary,
            reason,
            output,
            reply,
        } => {
            let redact = |text: String| shared.deps.redactor.redact(&text);
            let event = OperationEvent::StepFinished {
                step,
                outcome,
                summary: summary.map(redact),
                reason: reason.map(redact),
                output: output.map(redact),
                usage: None,
            };
            answer(shared, held_change(held, operation, event), reply).await;
        }
        OperationCommand::Defer {
            held,
            operation,
            step,
            successor,
            waiting,
            reply,
        } => {
            let result = defer(shared, held, operation, step, *successor, waiting).await;
            let _ = reply.send(result);
        }
        OperationCommand::Dispatch {
            held,
            operation,
            step,
            plan,
            session,
            epoch,
            reply,
        } => {
            let request = dispatch::Request {
                held,
                operation,
                step,
                plan,
                session,
                epoch,
            };
            let result = dispatch::dispatch(shared, request).await;
            if let Err(err) = &result {
                tracing::debug!(%err, "a dispatch was refused");
            }
            let _ = reply.send(result);
        }
        OperationCommand::Settle {
            held,
            operation,
            step,
            outcome,
            reason,
            output,
            verify_after,
            reply,
        } => {
            let settled = execution::Settled {
                held,
                operation,
                step,
                outcome,
                reason,
                output,
                verify_after,
            };
            answer(shared, execution::settle(shared, settled), reply).await;
        }
        OperationCommand::Verified {
            held,
            operation,
            step,
            passed,
            summary,
            reply,
        } => {
            let summary = shared.deps.redactor.redact(&summary);
            let event = OperationEvent::Verified {
                step,
                passed,
                summary,
            };
            answer(shared, held_change(held, operation, event), reply).await;
        }
        OperationCommand::Expire {
            held,
            operation,
            step,
            reply,
        } => {
            let event = OperationEvent::ExecutionExpired { step };
            answer(shared, held_change(held, operation, event), reply).await;
        }
        OperationCommand::Tick {
            held,
            operation,
            reply,
        } => {
            answer(
                shared,
                held_change(held, operation, OperationEvent::Tick),
                reply,
            )
            .await;
        }
        OperationCommand::Conclude {
            held,
            operation,
            step,
            successors,
            reply,
        } => conclude::run(shared, held, operation, step, successors, reply).await,
        OperationCommand::FinishTurn { end, reply } => {
            conclude::run_turn(shared, *end, reply).await
        }
        OperationCommand::WriteResolution {
            operation,
            revisions,
            held,
            reply,
        } => summary::write_resolution(shared, operation, revisions, held, reply).await,
        OperationCommand::EditSummary {
            operation,
            edit,
            actor,
            reply,
        } => summary::edit(shared, operation, edit, actor, reply).await,
        OperationCommand::FinishEffect { held, reply } => {
            let result = finish_held_effect(shared, held).await;
            let _ = reply.send(result);
        }
    }
}

/// Finishes the held effect and creates its successor in one commit; with `waiting` the
/// operation also records that it now waits for the step's agent.
async fn defer(
    shared: &OpShared,
    held: Held,
    operation: OperationId,
    step: Option<domovoi_core::StepId>,
    successor: EffectSpec,
    waiting: bool,
) -> Result<(), OperationError> {
    let (true, Some(step)) = (waiting, step) else {
        return finish_held(shared, held, operation, Some(successor)).await;
    };
    let mut change = held_change(held, operation, OperationEvent::WaitingForAgent { step });
    change.edit = Edit::Waiting(step);
    change
        .effects
        .push(commit::without_held_key(shared, held, successor).await?);
    apply(shared, change).await.map(|_| ())
}

/// Completes a held effect that has nothing left to do. An effect is addressed to an
/// operation, so a stale claim changes nothing.
async fn finish_held_effect(shared: &OpShared, held: Held) -> Result<(), OperationError> {
    let record = shared
        .deps
        .effect_read
        .effect(held.effect)
        .await
        .map_err(|err| OperationError::Store(err.to_string()))?;
    let Some(record) = record else {
        return Err(OperationError::StaleEffect);
    };
    let operation = record
        .aggregate
        .id
        .parse()
        .map_err(|_| OperationError::Store("an effect names no operation".to_owned()))?;
    finish_held(shared, held, operation, None).await
}

/// The statuses that hold one of the `max_running` slots: an operation doing work, or one a
/// person paused (resuming it must always find its slot). One that waits for a person, an
/// approval, an agent or a timer (a parked retry can wait for 55 minutes) does no work and
/// holds no slot, so it cannot starve the queue.
const ACTIVE: [&str; 2] = ["running", "paused"];

/// Starts queued operations, oldest first, while a slot is free. Runs inside the writer (or
/// before it starts), never through its queue.
pub(crate) async fn admit_queued(shared: &OpShared) {
    let operations = &shared.deps.operations;
    let held = match operations
        .with_status(&ACTIVE, shared.settings.max_running)
        .await
    {
        Ok(active) => active.len(),
        Err(err) => {
            tracing::warn!(%err, "could not count the running operations");
            return;
        }
    };
    let free = usize::from(shared.settings.max_running).saturating_sub(held);
    let Ok(free) = u16::try_from(free) else {
        return;
    };
    if free == 0 {
        return;
    }
    let queued = match operations.with_status(&["queued"], free).await {
        Ok(queued) => queued,
        Err(err) => {
            tracing::warn!(%err, "could not list the queued operations");
            return;
        }
    };
    for operation in queued {
        let change = by_system(operation.id, OperationEvent::Admit);
        if let Err(err) = apply(shared, change).await {
            tracing::debug!(%err, operation = %operation.id, "a queued operation was not admitted");
        }
    }
}
