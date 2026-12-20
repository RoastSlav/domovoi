//! Domain types, state machines and ports (traits) for Domovoi.
//!
//! This crate is pure: no I/O, no async runtime, no adapters. Everything else
//! in the workspace depends on it. See `ARCHITECTURE.md` §5 (domain model) and
//! §6 (ports).

pub mod ack;
pub mod action;
pub mod actor;
pub mod addr;
pub mod advisory;
pub mod attest;
pub mod audit_chain;
pub mod baseline;
pub mod blind;
pub mod capability;
pub mod card;
pub mod clock_text;
pub mod container_env;
pub mod containment;
pub mod context;
pub mod conversation;
pub mod digest;
pub mod error;
pub mod experience;
pub mod fingerprint;
pub mod first_scan;
pub mod helper;
pub mod history;
pub mod host;
pub mod host_icon;
pub mod id;
pub mod identity;
pub mod incident;
pub mod install;
pub mod interaction;
pub mod isolation;
pub mod knowledge;
pub mod listener;
pub mod log_gate;
pub mod log_text;
pub mod meta;
mod newtype;
pub mod note;
pub mod notify;
pub mod operation;
pub mod package;
pub mod policy_store;
pub mod ports;
mod scalar_de;
pub mod severity;
mod sha256;
pub mod signal;
pub mod skill;
pub mod skill_runner;
pub mod triage;
pub mod unit;
pub mod user;
pub mod verdict;
mod wire_enum;

pub use ack::{
    AckRule, EvidencePredicate, MATCHED_RULE_KEY, MaintenanceWindow, TargetPattern,
    is_expected_history_check,
};
pub use action::{
    ApprovalChannel, ApprovalProvenance, Authorization, AuthorizationKind, CapabilityPlan,
    HumanApproval, ImplHash, JournalEpoch, PackagePlan, PermitError, PlanBinding, PlanContract,
    PlanError, PlanHash, PlanTarget, PolicyPermit, PolicyPermitParts, Principal, job_plan_hash,
};
pub use actor::{
    Actor, ActorParseError, SYSTEM_ACTIONS, SYSTEM_AUDIT, SYSTEM_INCIDENTS, SYSTEM_KNOWLEDGE,
    SYSTEM_OPERATIONS, SYSTEM_OPERATOR, SYSTEM_PROFILE,
};
pub use addr::{canonical_cidr, in_cidr, valid_cidr};
pub use advisory::{Advisory, AdvisoryKind};
pub use baseline::{BaselineEntry, BaselineKind, Criticality};
pub use blind::{BLIND_REASON_KEY, BLIND_TARGET, BlindNotice, blind_notice};
pub use capability::{
    Availability, AvailabilityEntry, CapabilityContract, CatalogSnapshot, ContractId, EffectClass,
    ResolvedTarget, TargetError, TargetKind, TargetQuery,
};
pub use card::{Card, CardBadge, CardButton, CardPlan};
pub use digest::{Digest, DigestFact, FactValue, HostDigest, Trend};
pub use error::{TransitionError, ValidationError};
pub use fingerprint::Fingerprint;
pub use first_scan::{
    FIRST_RUN_KEY, FIRST_SCAN_KEY, FirstScanClass, first_scan_class, is_first_run, is_first_scan,
    is_unreviewed_first_run, stamp_first_scan,
};
pub use history::EntityHistory;
pub use host::{
    AgentIdentity, AgentReport, AuthenticatedReport, Host, HostKind, HostName, KeyFingerprint,
    ProtocolParseError, REPORT_REFRESH, ReportOutcome, ReportedProtocol, host_target_text,
    profile_text_key,
};
pub use host_icon::{HostIcon, IconHint};
pub use id::{
    AckRuleId, AdvisoryId, AgentId, AgentSessionId, ConversationId, EffectId, EntityId,
    ExecutionId, FactRecordId, HostId, IncidentId, InstallJobId, InstallTargetId, MessageId,
    NoteId, OperationId, OutboundMessageId, PackageArtifactId, PolicyVersionId, RelationId,
    RequestId, SignalId, StepId, TurnId, UserId,
};
pub use incident::{
    Incident, IncidentChange, IncidentEvent, IncidentGroup, IncidentPolicy, IncidentStatus, Link,
    LinkDirection, LinkProposal, LinkVia, ProposedEdge, apply, subject_of,
};
pub use install::{
    ArtifactGuard, ArtifactSource, CapabilityHandoff, HostPackage, InstallJob, InstallKind,
    InstallTarget, ObservedBy, PackageArtifact, PackageCall, PackageDispatch, PackageOutputs,
    StoredAuthorization, TargetFailure, TargetGuard, TargetStatus, TransferAnswer, TransferFrame,
    TransferKind,
};
pub use interaction::{Interaction, InteractionKind, InteractionReply};
pub use meta::{MetaTool, ToolSet};
pub use note::Note;
pub use notify::{ChatRefs, HeldItem, NotifyState};
pub use operation::{
    AnswerChoice, BudgetKind, BudgetLimits, BudgetUsed, Budgets, EdgeError, EdgeKind,
    ExecutionApproval, ExecutionError, ExecutionIntent, ExecutionParts, ExecutionRecord,
    ExecutionState, FinishOutcome, Operation, OperationKind, OperationSnapshot, OperationStatus,
    OperationTrace, PauseReason, PinnedSubject, RetryOf, Step, StepEdge, StepIntent, StepKind,
    StepOutcome, StepProgress, StepRecord, StepUsage, StoredPermit, TRACE_SCHEMA_VERSION,
    TraceEdge, TraceOperation, TraceRef, TraceStep, WaitKind, build_trace, check_edge,
};
pub use severity::Severity;
pub use sha256::ScriptDigest;
pub use signal::{
    CheckKey, Evidence, EvidenceValue, SIGNAL_COALESCE_WINDOW, Signal, SignalClass, SignalStatus,
    SourceKind, TargetKey,
};
pub use skill::{
    AgentRead, ArgError, HostNeed, ManifestError, ManifestHash, ParamKind, ParamName, ParamSpec,
    RevertSpec, Risk, SkillManifest, SkillName, SkillSummary, ValidatedArgs, VerifySpec,
};
pub use triage::{
    ActionProposal, EvidenceRef, ProposedLink, ProposedRelation, ReadTool, ReadToolCall,
    ToolArgError, TriageBudget, TriageOutcome, TriageReport,
};
pub use user::{Session, User};
pub use verdict::Verdict;
