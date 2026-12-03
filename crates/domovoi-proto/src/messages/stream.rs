//! Liveness, data the agent streams to the hub, settings pushes and errors.

use domovoi_core::{DigestFact, Signal, SkillSummary};
use jiff::Timestamp;

use super::handshake::{
    AgentSettings, HelperIdentity, HelperStatus, PackageSkillState, SkillRunnerStatus,
};
use crate::bytes::{Base64Bytes, Nonce, PublicKey, Sha256Bytes, Signature};

/// A liveness probe. Either side may send it; the other replies `pong` with
/// `reply_to` set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ping {
    /// The sender's clock when sent.
    pub at: Timestamp,
}

/// The reply to `ping`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pong {
    /// The replier's clock when sent.
    pub at: Timestamp,
}

/// A batch of signals from the agent's checks or relayed local webhooks.
///
/// `batch_seq` increases by one per batch for the agent's lifetime, including batches
/// replayed from its spool after a reconnect. The hub acknowledges with `signals_ack`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Signals {
    /// This batch's sequence number.
    pub batch_seq: u64,
    /// The signals.
    pub signals: Vec<Signal>,
}

/// The hub has stored every batch up to and including `up_to_seq`; the agent may drop
/// them from its spool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SignalsAck {
    /// The highest batch stored.
    pub up_to_seq: u64,
}

/// Facts for the daily digest, sent by the agent after collecting them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DigestFacts {
    /// The facts.
    pub facts: Vec<DigestFact>,
    /// Keys a check used to report and no longer does (its target is gone). The hub shows
    /// them as "no longer reported" instead of as current. Absent from older agents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub retired: Vec<String>,
}

/// New hub-managed settings, applied by the agent immediately.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ConfigUpdate {
    /// The complete settings; they replace the previous ones.
    pub config: AgentSettings,
}

/// A structured error, as a reply to a request or on its own. Either side may send it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ErrorMessage {
    /// A stable machine-readable code, such as `invalid_payload`.
    pub code: String,
    /// A short explanation, free of secrets.
    pub message: String,
}

/// The reply to a frame whose kind the receiver does not know.
///
/// The field is carried as `type`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Unsupported {
    /// The kind that was not understood.
    #[serde(rename = "type")]
    pub type_name: String,
}

/// Runtime changes the agent reports after `welcome`.
///
/// The hub answers nothing and records the values for the session; they replace what `welcome`
/// and `hello` reported.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentStatus {
    /// What the agent knows about the helper now.
    pub helper_status: HelperStatus,
    /// The helper's public key when a helper is present.
    #[serde(default)]
    pub helper_identity: Option<HelperIdentity>,
    /// What the agent knows about the skill runner now.
    pub skill_runner_status: SkillRunnerStatus,
    /// Whether the agent's effective uid is 0.
    pub runs_as_root: bool,
    /// Whether the agent runs inside a container.
    #[serde(default)]
    pub in_container: bool,
    /// Hash of the unattended ceiling. `None` until it exists.
    #[serde(default)]
    pub ceiling_hash: Option<Sha256Bytes>,
    /// A short description of the unattended ceiling. `None` until it exists.
    #[serde(default)]
    pub ceiling_summary: Option<String>,
    /// What the firewall self-test is doing now. `None` when the agent cannot say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firewall_selftest: Option<domovoi_core::containment::FirewallSelftestState>,
}

/// A hub challenge for a signed safety report from the helper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AttestSafety {
    /// Base64 of exactly 32 random bytes, hub -> agent.
    pub nonce: Nonce,
}

/// The helper's signed answer to [`AttestSafety`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SafetyAttestation {
    /// Base64 of exactly 32 raw bytes; same type and length rule as `helper_identity`.
    pub public_key: PublicKey,
    /// Base64 of the report bytes defined by the helper attestation contract, at most 64 KiB.
    pub report: Base64Bytes,
    /// Base64 of exactly 64 bytes.
    pub signature: Signature,
}

/// The skills of the host changed while the session stays open: a package was installed,
/// enabled, disabled or removed. Each field replaces what `hello` said.
///
/// The hub answers nothing. A hub that does not know this kind replies `unsupported`, and
/// the agent then connects again so that `hello` tells it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SkillsUpdate {
    /// The skills the agent has now, as in `hello.skills`.
    pub skills: Vec<SkillSummary>,
    /// Every skill of a stored package, on or off, as in `hello.package_skills`.
    #[serde(default)]
    pub package_skills: Vec<PackageSkillState>,
    /// The capability catalogue's hash now, as in `hello.catalog_hash`.
    #[serde(default)]
    pub catalog_hash: Option<Sha256Bytes>,
}
