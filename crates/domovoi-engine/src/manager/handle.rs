//! The handle everyone else uses to reach the incident manager.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;
use domovoi_core::ports::{IngestError, SignalSink};
use std::collections::BTreeMap;

use crate::triage::ToolUse;
use domovoi_core::{ExecutionId, IncidentId, Signal, TriageOutcome, UserId, Verdict};
use jiff::Timestamp;
use tokio::sync::{mpsc, oneshot};

use super::command::{Command, CommandError, OwnerAnswerRef};
use super::flaps::{FlapLog, Flapping};

/// Commands that may wait for the manager before senders wait too.
pub const COMMAND_QUEUE: usize = 1024;

/// A command and where its result goes.
pub(crate) struct Envelope {
    pub(crate) command: Command,
    pub(crate) reply: Option<oneshot::Sender<Result<(), CommandError>>>,
}

/// Sends commands to the incident manager. Cheap to clone. The manager stops once every
/// handle is dropped.
#[derive(Debug, Clone)]
pub struct ManagerHandle {
    pub(crate) tx: mpsc::Sender<Envelope>,
    pub(crate) flaps: Arc<AtomicU64>,
    pub(crate) flap_log: Arc<FlapLog>,
    pub(crate) write_conflicts: Arc<AtomicU64>,
}

impl std::fmt::Debug for Envelope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Envelope")
            .field("command", &self.command)
            .finish_non_exhaustive()
    }
}

impl ManagerHandle {
    /// Sends `command` and waits for it to be stored and published.
    pub async fn send(&self, command: Command) -> Result<(), CommandError> {
        let (reply, result) = oneshot::channel();
        let envelope = Envelope {
            command,
            reply: Some(reply),
        };
        self.tx
            .send(envelope)
            .await
            .map_err(|_| CommandError::Unavailable)?;
        result.await.map_err(|_| CommandError::Unavailable)?
    }

    /// Correlates `signals`, in order.
    pub async fn ingest(&self, signals: Vec<Signal>) -> Result<(), CommandError> {
        self.send(Command::Ingest(signals)).await
    }

    /// Records that `by` acknowledged `incident`.
    pub async fn ack(&self, incident: IncidentId, by: UserId) -> Result<(), CommandError> {
        self.send(Command::Ack { incident, by }).await
    }

    /// Mutes `incident` until `until`, on behalf of `by`.
    pub async fn mute(
        &self,
        incident: IncidentId,
        until: Timestamp,
        by: UserId,
    ) -> Result<(), CommandError> {
        self.send(Command::Mute {
            incident,
            until,
            by,
        })
        .await
    }

    /// Makes `incident` follow the cause triage proposed, as `by` confirmed; `relation` is
    /// the owner's relation the confirmation stored, if any.
    pub async fn confirm_link(
        &self,
        incident: IncidentId,
        by: UserId,
        relation: Option<domovoi_core::RelationId>,
    ) -> Result<(), CommandError> {
        self.send(Command::ConfirmLink {
            incident,
            by,
            relation,
        })
        .await
    }

    /// Unlinks `incident` from its cause, or turns down the proposed one, as `by` said.
    pub async fn unlink(&self, incident: IncidentId, by: UserId) -> Result<(), CommandError> {
        self.send(Command::Unlink { incident, by }).await
    }

    /// Lifts the mute on `incident`.
    pub async fn unmute(&self, incident: IncidentId) -> Result<(), CommandError> {
        self.send(Command::Unmute { incident }).await
    }

    /// Closes `incident` as a known condition on behalf of `by`, with `reason` in its
    /// timeline.
    pub async fn dismiss(
        &self,
        incident: IncidentId,
        by: UserId,
        reason: String,
    ) -> Result<(), CommandError> {
        self.send(Command::Dismiss {
            incident,
            by,
            reason,
        })
        .await
    }

    /// Closes the security incident `incident` because `by` answered "yes, this was me" to
    /// the investigation's question: [`ManagerHandle::dismiss`] with the answer on the timeline.
    pub async fn confirm_by_owner(
        &self,
        incident: IncidentId,
        by: UserId,
        reason: String,
        answer: OwnerAnswerRef,
    ) -> Result<(), CommandError> {
        self.send(Command::ConfirmByOwner {
            incident,
            by,
            reason,
            answer,
        })
        .await
    }

    /// Records that `by` answered "no, I didn't do this" about the security incident
    /// `incident`. The incident stays as it is.
    pub async fn deny_by_owner(
        &self,
        incident: IncidentId,
        by: UserId,
        answer: OwnerAnswerRef,
    ) -> Result<(), CommandError> {
        self.send(Command::DenyByOwner {
            incident,
            by,
            answer,
        })
        .await
    }

    /// Records that `by` looked at `incident`, found on its host's first scan, and decided
    /// it is a real problem.
    pub async fn review_first_scan(
        &self,
        incident: IncidentId,
        by: UserId,
    ) -> Result<(), CommandError> {
        self.send(Command::ReviewFirstScan { incident, by }).await
    }

    /// Expires mutes and resolves quiet incidents now; the ticker does this on its own.
    pub async fn tick(&self) -> Result<(), CommandError> {
        self.send(Command::Tick).await
    }

    /// Stores a triage outcome on `incident` and publishes `TriageCompleted`.
    pub async fn attach_triage(
        &self,
        incident: IncidentId,
        outcome: TriageOutcome,
        tokens: BTreeMap<ExecutionId, String>,
    ) -> Result<(), CommandError> {
        self.send(Command::AttachTriage {
            incident,
            outcome,
            tokens,
            seen_until: None,
        })
        .await
    }

    /// [`Self::attach_triage`] for a run that read the incident at `seen_until`.
    pub async fn attach_triage_seen(
        &self,
        incident: IncidentId,
        outcome: TriageOutcome,
        tokens: BTreeMap<ExecutionId, String>,
        seen_until: Timestamp,
    ) -> Result<(), CommandError> {
        self.send(Command::AttachTriage {
            incident,
            outcome,
            tokens,
            seen_until: Some(seen_until),
        })
        .await
    }

    /// Sets `incident`'s verdict.
    pub async fn set_verdict(
        &self,
        incident: IncidentId,
        verdict: Verdict,
    ) -> Result<(), CommandError> {
        self.send(Command::SetVerdict { incident, verdict }).await
    }

    /// Withdraws a stored `EXPECTED` verdict no person gave from a security incident.
    pub async fn recap_security_verdict(&self, incident: IncidentId) -> Result<(), CommandError> {
        self.send(Command::RecapSecurityVerdict { incident }).await
    }

    /// Adds a follow-up question and its answer to `incident`'s timeline. `asked_at` and
    /// `generation` are what the request saw when it started; if a clear landed while
    /// the model was running, the answer is dropped instead of recorded.
    pub async fn record_follow_up(
        &self,
        incident: IncidentId,
        asked_by: UserId,
        question: String,
        answer: String,
        asked_at: Timestamp,
        generation: u32,
    ) -> Result<(), CommandError> {
        self.send(Command::RecordFollowUp {
            incident,
            asked_by,
            question,
            answer,
            asked_at,
            generation,
        })
        .await
    }

    /// Adds the read tools a run called to `incident`'s timeline.
    pub async fn record_tool_use(
        &self,
        incident: IncidentId,
        during: String,
        tools: Vec<ToolUse>,
    ) -> Result<(), CommandError> {
        self.send(Command::RecordToolUse {
            incident,
            during,
            tools,
        })
        .await
    }

    /// Drops the follow-up questions and answers of `incident` from the conversation the
    /// model sees. Works on resolved incidents too.
    pub async fn clear_follow_ups(
        &self,
        incident: IncidentId,
        by: UserId,
    ) -> Result<(), CommandError> {
        self.send(Command::ClearFollowUps { incident, by }).await
    }

    /// Whether the manager's task is still receiving commands. A closed queue means the
    /// task ended, so commands sent now would be refused.
    #[must_use]
    pub fn is_alive(&self) -> bool {
        !self.tx.is_closed()
    }

    /// Pending incidents dropped before confirmation since the manager started.
    #[must_use]
    pub fn flaps(&self) -> u64 {
        self.flaps.load(Ordering::Relaxed)
    }

    /// Conditions that opened and cleared before confirming three or more times in the last
    /// day, as of `now`.
    #[must_use]
    pub fn flapping(&self, now: Timestamp) -> Vec<Flapping> {
        self.flap_log.flapping(now)
    }

    /// Version conflicts the manager retried since it started.
    #[must_use]
    pub fn write_conflicts(&self) -> u64 {
        self.write_conflicts.load(Ordering::Relaxed)
    }
}

#[async_trait]
impl SignalSink for ManagerHandle {
    /// Queues the batch and waits until it is stored. A full queue is `Unavailable`, so
    /// agents spool rather than block.
    async fn submit(&self, signals: Vec<Signal>) -> Result<(), IngestError> {
        let (reply, result) = oneshot::channel();
        let envelope = Envelope {
            command: Command::Ingest(signals),
            reply: Some(reply),
        };
        self.tx.try_send(envelope).map_err(|err| match err {
            mpsc::error::TrySendError::Full(_) => {
                IngestError::Unavailable("the incident manager is busy".to_owned())
            }
            mpsc::error::TrySendError::Closed(_) => {
                IngestError::Unavailable("the incident manager is not running".to_owned())
            }
        })?;
        match result.await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(err @ (CommandError::Store(_) | CommandError::Unavailable))) => {
                Err(IngestError::Unavailable(err.to_string()))
            }
            Ok(Err(err)) => Err(IngestError::Rejected(err.to_string())),
            Err(_) => Err(IngestError::Unavailable(
                "the incident manager stopped".to_owned(),
            )),
        }
    }
}
