//! The mount mask of ST-13, checked from inside the runner at every request.
//!
//! The unit hides `/etc/domovoi`, `/var/lib` and `/run` behind empty tmpfs mounts and binds back
//! only the skills and packages directories. A local drop-in can remove that. Every other
//! protection (file modes, peer uids) still holds then, but the runner refuses to serve rather
//! than run skills in a view that shows host state.

use std::path::{Path, PathBuf};

use domovoi_core::identity::{HostDirs, expected_paths};
use domovoi_core::ports::{Access, HostInspect, Probe};
use domovoi_core::skill_runner::{RUNNER_SOCKET_PATH, Refusal, RefusalCode};

/// What `/run` may show: the manager's own directory, as ST-13 allows.
const RUN_ALLOWED: &[&str] = &["systemd"];

/// Fails when the runner can see anything the mask is meant to hide.
///
/// `binds` are the directories bound back into the view (skills and packages); the names that
/// lead to them are the only ones the masked parents may list. `ENOENT` is the only pass for a
/// hidden path: `EACCES` there means the mask is not what stopped the access.
pub(super) fn check(inspect: &dyn HostInspect, binds: &[&Path]) -> Result<(), Refusal> {
    let dirs = HostDirs::default();
    let mut faults = Vec::new();
    let hidden = [
        (dirs.etc_dir.join("agent.toml"), Probe::Open),
        (dirs.etc_dir.join("helper.toml"), Probe::Open),
        (dirs.state_dir.clone(), Probe::Stat),
        (dirs.helper_dir.clone(), Probe::Stat),
        (dirs.helper_socket.clone(), Probe::Stat),
        (PathBuf::from(RUNNER_SOCKET_PATH), Probe::Stat),
    ];
    // Everything the path table puts inside the two state directories, the helper key included.
    let state_paths = expected_paths(&dirs)
        .into_iter()
        .map(|spec| spec.path)
        .filter(|path| path.starts_with(&dirs.state_dir) || path.starts_with(&dirs.helper_dir))
        .map(|path| (path, Probe::Stat));
    for (path, how) in hidden.into_iter().chain(state_paths) {
        let access = inspect.probe(&path, how);
        if access != Access::NotFound {
            faults.push(format!("{} is not hidden ({access:?})", path.display()));
        }
    }
    let var_lib = Path::new("/var/lib");
    let run = Path::new("/run");
    for (dir, allowed) in [
        (
            dirs.etc_dir.as_path(),
            names_leading_to(&dirs.etc_dir, binds),
        ),
        (var_lib, names_leading_to(var_lib, binds)),
        (run, RUN_ALLOWED.iter().map(|n| (*n).to_owned()).collect()),
    ] {
        match inspect.list_dir(dir) {
            Ok(names) => {
                let extra: Vec<&String> = names.iter().filter(|n| !allowed.contains(n)).collect();
                if !extra.is_empty() {
                    faults.push(format!("{} lists {extra:?}", dir.display()));
                }
            }
            Err(_) => faults.push(format!("{} cannot be listed", dir.display())),
        }
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(Refusal {
            code: RefusalCode::IsolationMaskMissing,
            detail: format!(
                "the runner sees host state: {}; remove the drop-in that changed its unit and run `domovoi agent selftest`",
                faults.join("; ")
            ),
        })
    }
}

/// The first path component below `dir` of every bind that lives under it.
fn names_leading_to(dir: &Path, binds: &[&Path]) -> Vec<String> {
    binds
        .iter()
        .filter_map(|bind| bind.strip_prefix(dir).ok())
        .filter_map(|rest| rest.components().next())
        .map(|name| name.as_os_str().to_string_lossy().into_owned())
        .collect()
}
