//! `disk.free`: a read-only real disk and a mount whose usage cannot be read are findings.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use domovoi_checks::system::{DiskFree, FsStats, FsUsage};
use domovoi_core::Severity;
use domovoi_core::ports::FsError;

use crate::harness::{Harness, assert_firing, assert_ok, find, text};

const GIB: u64 = 1024 * 1024 * 1024;

/// Usage per mount; a mount that is missing cannot be read, one with size 0 reports none.
struct Stats(BTreeMap<&'static str, u64>);

#[async_trait]
impl FsStats for Stats {
    async fn usage(&self, mount_point: &str) -> Result<FsUsage, FsError> {
        let total = self
            .0
            .get(mount_point)
            .copied()
            .ok_or_else(|| FsError::Io("input/output error".to_owned()))?;
        Ok(FsUsage {
            total_bytes: total * GIB,
            available_bytes: total * GIB / 2,
        })
    }
}

fn disk(mounts: &[(&'static str, u64)]) -> DiskFree {
    DiskFree::new(Arc::new(Stats(mounts.iter().copied().collect()))).unwrap()
}

#[tokio::test]
async fn a_real_disk_remounted_read_only_is_a_warning_with_its_reason() {
    let mut h = Harness::new("disk_ro").await;
    let report = h.run(&disk(&[("/", 100)])).await;
    assert_firing(&report, Some("ro:/data"), Severity::Warning);
    let obs = find(&report, Some("ro:/data"));
    assert_eq!(text(obs, "reason"), "/etc/fstab lists it read-write");
    assert_ok(&report, Some("/"));
    let targets: Vec<&str> = report
        .observations
        .iter()
        .filter_map(|o| o.target.as_ref().map(|t| t.as_str()))
        .collect();
    assert!(!targets.contains(&"ro:/bulk"), "{targets:?}");
}

#[tokio::test]
async fn mounts_that_are_read_only_by_design_stay_quiet() {
    let mut h = Harness::new("disk_ro_by_design").await;
    let report = h.run(&disk(&[("/", 100)])).await;
    let targets: Vec<&str> = report
        .observations
        .iter()
        .filter_map(|o| o.target.as_ref().map(|t| t.as_str()))
        .collect();
    assert_eq!(targets, ["/"], "no read-only finding: {targets:?}");
}

#[tokio::test]
async fn a_mount_the_agent_sandbox_made_read_only_is_not_a_fault_but_a_real_one_still_fires() {
    let mut h = Harness::new("disk_ro_sandbox").await;
    // `/boot/firmware` and `/media/usb` are `ro` in the agent's view and `rw` in the init
    // namespace's (`/proc/1/mountinfo`); `/data` is `ro` in both.
    let report = h.run(&disk(&[("/", 100)])).await;
    assert_firing(&report, Some("ro:/data"), Severity::Warning);
    let targets: Vec<&str> = report
        .observations
        .iter()
        .filter_map(|o| o.target.as_ref().map(|t| t.as_str()))
        .collect();
    assert!(!targets.contains(&"ro:/boot/firmware"), "{targets:?}");
    assert!(!targets.contains(&"ro:/media/usb"), "{targets:?}");
}

#[tokio::test]
async fn a_mount_whose_usage_cannot_be_read_or_is_empty_is_a_warning() {
    let mut h = Harness::new("disk_odd").await;
    // `/bulk` and `/boot` are missing: their reads fail; `/mnt/c` reports 0 bytes.
    let report = h.run(&disk(&[("/", 100), ("/mnt/c", 0)])).await;
    assert_firing(&report, Some("/bulk"), Severity::Warning);
    assert!(
        find(&report, Some("/bulk"))
            .summary
            .contains("cannot be read")
    );
    assert_firing(&report, Some("/mnt/c"), Severity::Warning);
    assert!(find(&report, Some("/mnt/c")).summary.contains("0 bytes"));
}
