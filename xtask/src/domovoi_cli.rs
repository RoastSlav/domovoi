//! Running the `domovoi` binary for the generated-file checks.

use std::path::Path;
use std::process::{Command, Output};

/// Runs `domovoi <args>` and returns its output. With `DOMOVOI_BIN` set, that binary runs as
/// it is (CI points it at the one the tests built); otherwise `cargo run` builds it first.
pub fn run(root: &Path, args: &[&str]) -> anyhow::Result<Output> {
    let mut command = match std::env::var_os("DOMOVOI_BIN") {
        Some(bin) => {
            println!("==> {} {}", bin.to_string_lossy(), args.join(" "));
            Command::new(bin)
        }
        None => {
            println!("==> cargo run -q -p domovoi -- {}", args.join(" "));
            let mut cargo = Command::new("cargo");
            cargo.args(["run", "-q", "--locked", "-p", "domovoi", "--"]);
            cargo
        }
    };
    Ok(command.current_dir(root).args(args).output()?)
}
