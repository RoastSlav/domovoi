//! `disk.read`: the largest directories directly under one of three fixed roots.
//!
//! The root is a [`DiskRoot`], never a path from the wire. Before `du` runs the root itself is
//! looked at without following links: a symlink or anything but a directory is refused, so a
//! link cannot point the read somewhere else. `du` runs on one filesystem only and does not
//! follow links below the root either.

use std::path::Path;

use domovoi_core::helper::read::{
    DISK_TOOL_TIMEOUT_SECS, DiskEntry, DiskRoot, DiskUsageOutput, MAX_DISK_ENTRIES, ReadFailure,
    ReadToken,
};
use domovoi_core::identity::PathKind;
use domovoi_core::ports::InspectError;

use super::{Tool, ToolEnv, command_failed, run_for, to_strings};

/// The arguments of `du`: NUL-terminated records, one filesystem, children of the root only,
/// sizes in bytes. The root follows `--`, so it cannot be read as an option.
#[must_use]
pub fn du_args(root: DiskRoot) -> Vec<String> {
    let mut args = to_strings(&[
        "--null",
        "--one-file-system",
        "--max-depth=1",
        "--block-size=1",
        "--",
    ]);
    args.push(root.path().to_owned());
    args
}

/// Why the root cannot be sized, or `Ok` when it is a plain directory this process can see.
fn check_root(env: ToolEnv<'_>, root: DiskRoot) -> Result<(), ReadFailure> {
    let facts = match env.inspect.lstat(Path::new(root.path())) {
        Ok(facts) => facts,
        Err(InspectError::NotFound) => {
            return Err(ReadFailure::with_detail(
                ReadToken::TargetNotFound,
                "this directory does not exist on the host",
            ));
        }
        Err(_) => {
            return Err(ReadFailure::with_detail(
                ReadToken::CommandFailed,
                "the helper could not look at this directory",
            ));
        }
    };
    if facts.symlink || facts.kind != Some(PathKind::Dir) {
        return Err(ReadFailure::with_detail(
            ReadToken::DeviceNotAllowed,
            "this path is a link or not a directory, so it is not read",
        ));
    }
    // A directory with no permission bits at all is the helper unit's own mask over the home
    // directories (ProtectHome=yes): `du` would answer "empty", which is not the truth.
    if root == DiskRoot::Home && facts.mode & 0o777 == 0 {
        return Err(ReadFailure::with_detail(
            ReadToken::CommandFailed,
            "the helper's service unit hides the home directories (ProtectHome)",
        ));
    }
    Ok(())
}

/// The top [`MAX_DISK_ENTRIES`] directories directly under `root`, biggest first. A run that
/// exits non-zero but printed sizes (an unreadable subdirectory) still answers.
pub async fn usage(env: ToolEnv<'_>, root: DiskRoot) -> Result<DiskUsageOutput, ReadFailure> {
    check_root(env, root)?;
    let output = run_for(env, Tool::Du, du_args(root), DISK_TOOL_TIMEOUT_SECS).await?;
    if output.exit_code != Some(0) && output.stdout.trim().is_empty() {
        return Err(command_failed(&output));
    }
    Ok(DiskUsageOutput {
        entries: top(&output.stdout, root),
        truncated: output.truncated,
    })
}

/// The children of `root` in `du`'s NUL-terminated output, biggest first, at most
/// [`MAX_DISK_ENTRIES`]. The root's own total line and any record outside the root are dropped.
#[must_use]
pub fn top(text: &str, root: DiskRoot) -> Vec<DiskEntry> {
    let prefix = format!("{}/", root.path());
    let mut found: Vec<DiskEntry> = text
        .split('\0')
        .filter_map(|record| {
            let (size, path) = record.split_once('\t')?;
            let bytes = size.trim().parse().ok()?;
            let path = path.trim_start_matches('\n');
            let child = path.strip_prefix(&prefix)?;
            (!child.is_empty() && !child.contains('/')).then(|| DiskEntry {
                path: path.to_owned(),
                bytes,
            })
        })
        .collect();
    found.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    found.truncate(MAX_DISK_ENTRIES);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_root_total_and_foreign_records_are_dropped_and_the_rest_sorted() {
        let records = [
            "10\t/var/log/a",
            "300\t/var/log/big",
            "900\t/var/log",
            "5\t/var/log/a/deep",
            "700\t/etc/x",
            "300\t/var/log/b",
        ];
        let text: String = records.iter().map(|r| format!("{r}\0")).collect();
        let paths: Vec<_> = top(&text, DiskRoot::VarLog)
            .into_iter()
            .map(|e| (e.path, e.bytes))
            .collect();
        assert_eq!(
            paths,
            [
                ("/var/log/b".to_owned(), 300),
                ("/var/log/big".to_owned(), 300),
                ("/var/log/a".to_owned(), 10),
            ]
        );
    }

    #[test]
    fn only_twenty_entries_are_kept() {
        let text: String = (0..30).map(|i| format!("{i}\t/home/u{i}\0")).collect();
        let kept = top(&text, DiskRoot::Home);
        assert_eq!(kept.len(), MAX_DISK_ENTRIES);
        assert_eq!(kept[0].bytes, 29);
    }

    #[test]
    fn the_root_follows_a_double_dash() {
        let args = du_args(DiskRoot::VarLibDocker);
        let at = args.iter().position(|a| a == "--").expect("separator");
        assert_eq!(args[at + 1], "/var/lib/docker");
        assert_eq!(args.len(), at + 2);
    }
}
