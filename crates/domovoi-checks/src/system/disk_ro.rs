//! The companion of `disk.free` for a read-only mount that should be writable.
//!
//! `disk.free` skips read-only mounts because a read-only filesystem cannot fill up. A real
//! disk that the kernel remounted read-only after errors is the opposite: it is broken and
//! nothing says so. This finds those: a mount of a writable filesystem type on a block
//! device, mounted `ro`, while `/etc/fstab` lists the mount point without `ro`, or while the
//! same device and root are mounted `rw` elsewhere. Loop devices, optical drives, squashfs,
//! the sandbox paths in [`SANDBOX_READ_ONLY`], mounts the init namespace has read-write (the
//! agent's sandbox makes them read-only in its own view) and mounts the fstab marks `ro` stay
//! quiet.

use domovoi_core::ports::HostFs;

use super::disk::Mount;

/// Mount points that systemd makes read-only for the agent (`ProtectSystem=full`,
/// `ProtectHome=read-only`) while the disk under them is an ordinary writable one, so a
/// full `/boot` or `/home` must still be reported although it shows as `ro` here. Mounts nested
/// under them, such as `/boot/firmware`, are re-mounted read-only the same way.
pub const SANDBOX_READ_ONLY: &[&str] = &[
    "/usr",
    "/boot",
    "/boot/efi",
    "/boot/firmware",
    "/efi",
    "/etc",
    "/home",
];

/// Filesystem types that are meant to be writable.
const WRITABLE_FS: &[&str] = &[
    "ext2", "ext3", "ext4", "xfs", "btrfs", "f2fs", "jfs", "reiserfs", "vfat", "exfat", "ntfs",
    "ntfs3", "zfs",
];

/// A mount that is read-only although it should not be, and why that is believed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnexpectedReadOnly {
    /// The mount.
    pub mount: Mount,
    /// One sentence naming the evidence.
    pub reason: String,
}

/// The mount points `/etc/fstab` lists without the `ro` option.
fn fstab_writable(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let _spec = fields.next()?;
            let file = fields.next()?;
            let _fstype = fields.next()?;
            let options = fields.next().unwrap_or("defaults");
            (!options.split(',').any(|o| o == "ro")).then(|| file.to_owned())
        })
        .collect()
}

/// One line of `/proc/self/mountinfo`, reduced to what is compared.
struct Info {
    device: String,
    root: String,
    mount_point: String,
    read_only: bool,
}

fn mountinfo(text: &str) -> Vec<Info> {
    text.lines()
        .filter_map(|line| {
            let (before, after) = line.split_once(" - ")?;
            let head: Vec<&str> = before.split_whitespace().collect();
            let device = after.split_whitespace().nth(1)?;
            Some(Info {
                device: device.to_owned(),
                root: (*head.get(3)?).to_owned(),
                mount_point: (*head.get(4)?).to_owned(),
                read_only: head.get(5)?.split(',').any(|o| o == "ro"),
            })
        })
        .collect()
}

fn is_block_device(device: &str) -> bool {
    device.starts_with("/dev/")
        && !["/dev/loop", "/dev/sr", "/dev/ram", "/dev/zram"]
            .iter()
            .any(|p| device.starts_with(p))
}

/// Why `mount` is believed to be read-only by accident, if it is.
fn why(mount: &Mount, writable: &[String], info: &[Info]) -> Option<String> {
    if writable.contains(&mount.mount_point) {
        return Some("/etc/fstab lists it read-write".to_owned());
    }
    let this = info
        .iter()
        .find(|i| i.read_only && i.device == mount.device && i.mount_point == mount.mount_point)?;
    info.iter()
        .find(|i| {
            !i.read_only
                && i.device == this.device
                && i.root == this.root
                && i.mount_point != this.mount_point
        })
        .map(|i| format!("the same device is mounted read-write at {}", i.mount_point))
}

/// Whether the init namespace mounts the same device at the same point read-write, which makes
/// the read-only line of this namespace the agent's sandbox, not a fault of the disk.
fn writable_on_the_host(init: &[Info], mount: &Mount) -> bool {
    init.iter()
        .any(|i| !i.read_only && i.device == mount.device && i.mount_point == mount.mount_point)
}

/// Read-only mounts of real disks that are not meant to be read-only.
pub async fn unexpected_read_only(fs: &dyn HostFs, mounts: &[Mount]) -> Vec<UnexpectedReadOnly> {
    let fstab = fs.read_to_string("/etc/fstab").await.ok();
    let writable = fstab.as_deref().map(fstab_writable).unwrap_or_default();
    let info = fs
        .read_to_string("/proc/self/mountinfo")
        .await
        .ok()
        .map(|t| mountinfo(&t))
        .unwrap_or_default();
    // The agent's own sandbox re-mounts paths read-only in its mount namespace only. The init
    // namespace's view, when it can be read, shows what the host really did; when it cannot
    // (not root, no `/proc/1`), nothing is excused by it.
    let init = fs
        .read_to_string("/proc/1/mountinfo")
        .await
        .ok()
        .map(|t| mountinfo(&t))
        .unwrap_or_default();
    let mut found: Vec<UnexpectedReadOnly> = Vec::new();
    for mount in mounts.iter().filter(|m| {
        m.read_only
            && WRITABLE_FS.contains(&m.fstype.as_str())
            && is_block_device(&m.device)
            && !SANDBOX_READ_ONLY.contains(&m.mount_point.as_str())
            && !writable_on_the_host(&init, m)
    }) {
        if found
            .iter()
            .any(|f| f.mount.mount_point == mount.mount_point)
        {
            continue;
        }
        if let Some(reason) = why(mount, &writable, &info) {
            found.push(UnexpectedReadOnly {
                mount: mount.clone(),
                reason,
            });
        }
    }
    found
}
