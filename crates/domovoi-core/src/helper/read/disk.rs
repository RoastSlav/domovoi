//! The disk usage read: the one place its three allowed roots are named.

use serde::{Deserialize, Serialize};

/// A directory whose children `disk.read` may size. The set is closed on purpose: a request
/// names one of these three, never a path, so the allow-list is the type itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DiskRoot {
    /// The system logs.
    #[serde(rename = "/var/log")]
    VarLog,
    /// The container engine's data.
    #[serde(rename = "/var/lib/docker")]
    VarLibDocker,
    /// Every account's home.
    #[serde(rename = "/home")]
    Home,
}

impl DiskRoot {
    /// Every root, in the order a manifest lists them.
    pub const ALL: [Self; 3] = [Self::VarLog, Self::VarLibDocker, Self::Home];

    /// The absolute path of the root.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::VarLog => "/var/log",
            Self::VarLibDocker => "/var/lib/docker",
            Self::Home => "/home",
        }
    }

    /// The root named by `text`, or `None` for any other path.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|root| root.path() == text)
    }
}

/// How many directories one answer lists.
pub const MAX_DISK_ENTRIES: usize = 20;
/// Seconds the helper lets `du` run for one disk usage read.
pub const DISK_TOOL_TIMEOUT_SECS: u64 = 25;
/// Seconds the agent waits for the helper's answer to a disk usage read: the tool's time plus
/// room for the helper's own work.
pub const DISK_EXCHANGE_SECS: u64 = 35;

/// One directory directly under a root, with the bytes it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskEntry {
    /// The directory's absolute path.
    pub path: String,
    /// The bytes it holds on disk.
    pub bytes: u64,
}

/// The largest directories under a root, biggest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskUsageOutput {
    /// At most [`MAX_DISK_ENTRIES`] directories.
    pub entries: Vec<DiskEntry>,
    /// Whether `du` was cut at its output limit, so a directory may be missing.
    pub truncated: bool,
}
