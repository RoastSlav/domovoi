//! What a check is, what it may touch and what it reports.

mod limits;
mod report;
mod settings;

#[cfg(feature = "host")]
mod registry;

use async_trait::async_trait;
use domovoi_core::ports::{Clock, FsError, HostFs, PrivilegedReads, ProcessError, ProcessExecutor};
use domovoi_core::{CheckKey, FirstScanClass, HostId, SignalClass};
use jiff::SignedDuration;

use crate::commands::{CommandError, Commands};

pub use limits::{MAX_INTERVAL_SECONDS, min_interval_seconds, validate_override};
pub use report::{CheckReport, Observation, number_fact, round2, text_fact};
pub use settings::{CheckSettings, CheckState};

#[cfg(feature = "host")]
pub use registry::{HostDeps, Registry};

/// Longest a single check run may take before [`run_bounded`] gives up on it.
pub const RUN_LIMIT: SignedDuration = SignedDuration::from_secs(20);

/// Why a check run produced no report.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CheckError {
    /// A host file could not be read.
    #[error("reading {path}: {source}")]
    Fs {
        /// The host path.
        path: String,
        /// What went wrong.
        source: FsError,
    },
    /// A command template could not be built.
    #[error(transparent)]
    Command(#[from] CommandError),
    /// The executor could not run a command.
    #[error("running {program}: {source}")]
    Process {
        /// The program.
        program: String,
        /// What went wrong.
        source: ProcessError,
    },
    /// The journal this check watches could not be read, so nothing it looks for is being
    /// seen; the text says why. Never treated as a quiet journal.
    #[error("the journal could not be read: {0}")]
    JournalUnreadable(String),
    /// A privileged read through the helper failed; the text says why.
    #[error("reading through the helper: {0}")]
    Helper(String),
    /// The container runtime could not be read.
    #[error("reading containers: {0}")]
    Container(String),
    /// A command's output could not be understood.
    #[error("parsing {what}: {reason}")]
    Parse {
        /// What was being parsed.
        what: &'static str,
        /// What was wrong with it.
        reason: String,
    },
    /// `[checks.<key>]` settings are invalid for this check.
    #[error("invalid settings: {0}")]
    Settings(String),
    /// The run took longer than [`RUN_LIMIT`].
    #[error("check did not finish within {}s", RUN_LIMIT.as_secs())]
    Timeout,
}

impl CheckError {
    /// Whether the check cannot run here because a tool it needs is missing or unusable,
    /// rather than because something went wrong.
    #[must_use]
    pub fn is_unavailable(&self) -> bool {
        matches!(self, Self::Command(err) if err.is_unavailable())
    }

    /// A read failure at `path`.
    #[must_use]
    pub fn fs(path: &str, source: FsError) -> Self {
        Self::Fs {
            path: path.to_owned(),
            source,
        }
    }
}

/// Everything a check may use while it runs.
pub struct CheckContext<'a> {
    /// The host being checked.
    pub host: HostId,
    /// Read-only access to the host's files.
    pub fs: &'a dyn HostFs,
    /// Runs template-built commands; the only way a check reaches a process.
    pub exec: &'a dyn ProcessExecutor,
    /// Resolved command programs.
    pub commands: &'a Commands,
    /// The current time.
    pub clock: &'a dyn Clock,
    /// This check's `[checks.<key>]` settings.
    pub settings: &'a CheckSettings,
    /// Reads that need the helper (SMART). `None` runs the check's own commands.
    pub privileged: Option<&'a dyn PrivilegedReads>,
    /// This check's persistent state (cursors, previous boot id, ...), saved by the agent.
    pub state: &'a mut CheckState,
}

/// One built-in check.
///
/// A check never panics, reads through [`CheckContext::fs`], runs commands only through
/// [`CheckContext::exec`] with specs from [`crate::commands`], and keeps memory bounded:
/// command output is capped and files are read whole only when they are small.
#[async_trait]
pub trait Check: Send + Sync {
    /// The check's key, such as `disk.free`.
    fn key(&self) -> CheckKey;
    /// How often it runs unless settings override it.
    fn default_cadence(&self) -> SignedDuration;
    /// The class of its observations unless an observation overrides it.
    fn class(&self) -> SignalClass;
    /// How its findings are treated when a host is scanned for the first time: a known
    /// condition of the machine, history, or a real finding a person reviews. Every check
    /// states this, so a new check cannot be added without deciding.
    fn first_scan_class(&self) -> FirstScanClass;
    /// Whether the incident this check opens closes by itself when a later run no longer
    /// reports the target. A state check (a disk that is full, a unit that failed) does. An
    /// event check (a new listener, a login, a kernel error, a reboot) reports a thing that
    /// happened once, so a quiet run is no recovery: it returns `false` and the incident
    /// stays open until a person acknowledges, dismisses or resolves it.
    fn resolves_itself(&self) -> bool {
        true
    }
    /// Runs once. The scheduler calls this through [`run_bounded`].
    async fn run(&self, ctx: &mut CheckContext<'_>) -> Result<CheckReport, CheckError>;
}

/// Runs `check` once, giving up with [`CheckError::Timeout`] after [`RUN_LIMIT`] as
/// measured by `ctx.clock`.
pub async fn run_bounded(
    check: &dyn Check,
    ctx: &mut CheckContext<'_>,
) -> Result<CheckReport, CheckError> {
    let clock = ctx.clock;
    let now = clock.now();
    let deadline = now.checked_add(RUN_LIMIT).unwrap_or(now);
    tokio::select! {
        result = check.run(ctx) => result,
        () = clock.sleep_until(deadline) => Err(CheckError::Timeout),
    }
}

/// Parses a built-in check key.
#[cfg(any(feature = "host", feature = "net"))]
pub(crate) fn key(name: &str) -> Result<CheckKey, domovoi_core::ValidationError> {
    CheckKey::parse(name)
}

/// A target key, or `None` (with a log line) when `name` is not a valid one.
#[cfg(any(feature = "host", feature = "net"))]
pub(crate) fn target(name: &str) -> Option<domovoi_core::TargetKey> {
    let parsed = domovoi_core::TargetKey::parse(name);
    if parsed.is_err() {
        tracing::warn!(target_name = name, "skipping a target with an invalid name");
    }
    parsed.ok()
}

/// Runs `spec` through the executor, as a check error naming the program on failure.
#[cfg(feature = "host")]
pub(crate) async fn run_command(
    ctx: &CheckContext<'_>,
    spec: domovoi_core::ports::ProcessSpec,
) -> Result<domovoi_core::ports::ProcessOutput, CheckError> {
    let program = spec.program.clone();
    ctx.exec
        .run(spec)
        .await
        .map_err(|source| CheckError::Process { program, source })
}

/// A count as integer evidence, saturating at `i64::MAX`.
#[cfg(feature = "host")]
pub(crate) fn int(value: u64) -> domovoi_core::EvidenceValue {
    domovoi_core::EvidenceValue::Int(i64::try_from(value).unwrap_or(i64::MAX))
}
