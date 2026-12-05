//! The helper's operation groups.

use serde::{Deserialize, Serialize};

/// A named set of operations the helper may serve, as written in `helper.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HelperGroup {
    /// Read-only Docker queries.
    #[serde(rename = "docker.read")]
    DockerRead,
    /// Docker changes.
    #[serde(rename = "docker.write")]
    DockerWrite,
    /// Read-only systemd queries.
    #[serde(rename = "systemd.read")]
    SystemdRead,
    /// systemd changes.
    #[serde(rename = "systemd.write")]
    SystemdWrite,
    /// Firewall changes.
    #[serde(rename = "nft")]
    Nft,
    /// SMART disk reads.
    #[serde(rename = "smart.read")]
    SmartRead,
    /// Kernel log reads.
    #[serde(rename = "kernel.read")]
    KernelRead,
    /// Network state reads.
    #[serde(rename = "net.read")]
    NetRead,
    /// Sizing the directories under three fixed roots.
    #[serde(rename = "disk.read")]
    DiskRead,
    /// Signing a safety attestation.
    #[serde(rename = "safety.attest")]
    SafetyAttest,
}

impl HelperGroup {
    /// Every group.
    pub const ALL: &'static [Self] = &[
        Self::DockerRead,
        Self::DockerWrite,
        Self::SystemdRead,
        Self::SystemdWrite,
        Self::Nft,
        Self::SmartRead,
        Self::KernelRead,
        Self::NetRead,
        Self::DiskRead,
        Self::SafetyAttest,
    ];

    /// The name used in `helper.toml` and on the wire.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DockerRead => "docker.read",
            Self::DockerWrite => "docker.write",
            Self::SystemdRead => "systemd.read",
            Self::SystemdWrite => "systemd.write",
            Self::Nft => "nft",
            Self::SmartRead => "smart.read",
            Self::KernelRead => "kernel.read",
            Self::NetRead => "net.read",
            Self::DiskRead => "disk.read",
            Self::SafetyAttest => "safety.attest",
        }
    }

    /// Whether the group changes the host. Exactly `docker.write`, `systemd.write` and `nft`.
    #[must_use]
    pub const fn is_write(self) -> bool {
        matches!(self, Self::DockerWrite | Self::SystemdWrite | Self::Nft)
    }

    /// The group named `text`, or `None` for an unknown name.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|g| g.as_str() == text)
    }
}

impl std::fmt::Display for HelperGroup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The read groups a `Read` request may name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ReadGroup {
    /// Read-only Docker queries.
    #[serde(rename = "docker.read")]
    DockerRead,
    /// Read-only systemd queries.
    #[serde(rename = "systemd.read")]
    SystemdRead,
    /// SMART disk reads.
    #[serde(rename = "smart.read")]
    SmartRead,
    /// Kernel log reads.
    #[serde(rename = "kernel.read")]
    KernelRead,
    /// Network state reads.
    #[serde(rename = "net.read")]
    NetRead,
    /// Sizing the directories under three fixed roots.
    #[serde(rename = "disk.read")]
    DiskRead,
}

impl ReadGroup {
    /// The matching [`HelperGroup`].
    #[must_use]
    pub const fn group(self) -> HelperGroup {
        match self {
            Self::DockerRead => HelperGroup::DockerRead,
            Self::SystemdRead => HelperGroup::SystemdRead,
            Self::SmartRead => HelperGroup::SmartRead,
            Self::KernelRead => HelperGroup::KernelRead,
            Self::NetRead => HelperGroup::NetRead,
            Self::DiskRead => HelperGroup::DiskRead,
        }
    }
}

/// Whether a write group may be served on this platform: the platform record must be sound and
/// not blocked, and an untested platform needs the owner's per-host opt-in. The one truth
/// table, shared by the helper (to refuse) and the agent (to say what the helper offers).
///
/// # Errors
/// `PlatformBlocked` without a sound record or on a blocked tier; `WriteGroupNeedsOptIn` on an
/// untested tier without the opt-in.
pub fn write_tier_gate(
    record: crate::isolation::PlatformRecordState,
    tier: crate::isolation::PlatformTier,
    write_opt_in: bool,
) -> Result<(), super::UnavailableReason> {
    use crate::isolation::{PlatformRecordState, PlatformTier};
    match (record, tier) {
        (PlatformRecordState::Ok, PlatformTier::Supported) => Ok(()),
        (PlatformRecordState::Ok, PlatformTier::Untested) if write_opt_in => Ok(()),
        (PlatformRecordState::Ok, PlatformTier::Untested) => {
            Err(super::UnavailableReason::WriteGroupNeedsOptIn)
        }
        _ => Err(super::UnavailableReason::PlatformBlocked),
    }
}

/// Why the platform tier does not let skills run under the privilege boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillsTierRefusal {
    /// The tier is Blocked, or the agent cannot learn it: the platform record is missing or
    /// stale, or the helper does not answer. Nothing the owner acknowledges changes this.
    PlatformBlocked,
    /// The tier is Untested and the owner has not acknowledged it in `agent.toml`.
    NeedsAcknowledgement,
}

impl SkillsTierRefusal {
    /// The reason the agent reports in its skill runner status, which the hub turns back into
    /// the owner-facing explanation with [`from_code`](Self::from_code).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::PlatformBlocked => "platform_blocked",
            Self::NeedsAcknowledgement => "platform_untested",
        }
    }

    /// The refusal a status reason stands for, or `None` for any other reason.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        [Self::PlatformBlocked, Self::NeedsAcknowledgement]
            .into_iter()
            .find(|refusal| refusal.code() == code)
    }
}

/// Whether an agent running under the privilege boundary (as `domovoi-agent`) may run skills on
/// this platform: the platform record must be sound and not blocked, and an untested platform
/// needs the owner's acknowledgement (`[platform] acknowledge_untested` in `agent.toml`).
/// A record the agent cannot read counts as blocked, as it does for [`write_tier_gate`].
///
/// Root agents and container agents never reach this gate: the first run skills under the
/// "privilege boundary not in effect" label, the second run none.
///
/// # Errors
/// `PlatformBlocked` without a sound record or on a blocked tier; `NeedsAcknowledgement` on an
/// untested tier without the acknowledgement.
pub fn skills_tier_gate(
    record: crate::isolation::PlatformRecordState,
    tier: crate::isolation::PlatformTier,
    acknowledged: bool,
) -> Result<(), SkillsTierRefusal> {
    use crate::isolation::{PlatformRecordState, PlatformTier};
    match (record, tier) {
        (PlatformRecordState::Ok, PlatformTier::Supported) => Ok(()),
        (PlatformRecordState::Ok, PlatformTier::Untested) if acknowledged => Ok(()),
        (PlatformRecordState::Ok, PlatformTier::Untested) => {
            Err(SkillsTierRefusal::NeedsAcknowledgement)
        }
        _ => Err(SkillsTierRefusal::PlatformBlocked),
    }
}
