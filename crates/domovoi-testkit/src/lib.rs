//! Test support for Domovoi.
//!
//! In-memory implementations of every `domovoi-core` port, a fake clock,
//! scripted LLM responses, a recording chat gateway and fixture loaders. Only
//! ever used as a dev-dependency (ARCHITECTURE.md R5).
//!
//! The [`contracts`] module holds one suite per repository port. Each suite exercises the
//! behaviour documented on the port, so the same suite proves both the in-memory fake here
//! and the SQLite adapter correct.

pub mod approvals;
pub mod build;
pub mod capability;
pub mod chat;
pub mod clock;
pub mod contain;
pub mod context;
pub mod contracts;
pub mod coverage;
pub mod crash;
pub mod docker_read;
pub mod fs;
pub mod helper_attest;
pub mod host_inspect;
pub mod link;
pub mod live;
pub mod llm;
pub mod log_capture;
pub mod logs;
pub mod package;
pub mod package_files;
pub mod privileged_reads;
pub mod process;
pub mod redact;
pub mod repos;
pub mod target;
pub mod unit;

pub use build::BuildError;
pub use capability::FakeCapabilityRegistry;
pub use chat::{GatewayCall, RecordingGateway, RecordingNotifier};
pub use clock::FakeClock;
pub use contain::FakeContainRelay;
pub use context::FakeContextSource;
pub use contracts::ContractError;
pub use coverage::FakeCoverage;
pub use docker_read::{DockerReadCall, DockerReadScript, FakeDockerReadApi};
pub use fs::FixtureHostFs;
pub use host_inspect::{FakeHostInspect, InspectCall};
pub use link::{FakeAgentLink, RecordingReconciler, RecordingSignalSink};
pub use live::RecordingLive;
pub use llm::ScriptedLlm;
pub use logs::CannedLogSource;
pub use package::{BuiltPackage, PackageFixture};
pub use package_files::FakePackageFiles;
pub use privileged_reads::{FakePrivilegedReads, PrivilegedCall, PrivilegedScript};
pub use process::{FakeProcessExecutor, ScriptedProcessExecutor};
pub use redact::ListRedactor;
pub use repos::{InMemoryStore, UsageRow};
pub use target::FakeTargetResolver;
pub use unit::{FakeUnitRelay, identity_outputs};

/// The ring crypto provider tests install or build TLS configs from.
///
/// rustls 0.23.48 deprecates `rustls::crypto::ring::default_provider` because ring has no
/// post-quantum key exchange. We keep ring for now: moving to aws-lc-rs adds a C toolchain
/// to every target and is a separate decision. This is the one place that names the
/// deprecated function.
#[must_use]
#[allow(deprecated)]
pub fn ring_provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Locks `mutex`, recovering the data if a panicking test poisoned it.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
