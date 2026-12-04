//! The `agent.toml` an enrollment writes is readable by the agent's own account whatever the
//! umask of the shell that ran it. Its own test binary, because it changes the process umask.
#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;

use domovoi_agent::config_file::write_if_absent;
use nix::sys::stat::{Mode, umask};
use url::Url;

#[test]
fn an_enrolled_agent_toml_is_world_readable_under_a_strict_umask() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agent.toml");
    let hub = Url::parse("wss://hub.lan:7421/").unwrap();

    let before = umask(Mode::from_bits_truncate(0o077));
    let wrote = write_if_absent(&path, "kuker", &hub, "AB:CD");
    umask(before);

    assert!(wrote.unwrap());
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o644);
}
