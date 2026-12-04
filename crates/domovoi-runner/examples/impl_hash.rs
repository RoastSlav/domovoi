//! Prints the implementation hash the agent sends for a skill folder.
//!
//! `deploy/test/skill-runner.sh` calls it as `DOMOVOI_IMPL_HASH_CMD`, so the test asks the
//! runner to run a skill with the same hash the agent would compute:
//! `impl_hash <skills dir>/<name>` prints 64 hex digits.

#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::path::PathBuf;
use std::process::ExitCode;

use domovoi_core::{ImplHash, SkillName};
use domovoi_runner::SkillCatalog;

fn hash(dir: &str) -> Result<String, String> {
    let dir = PathBuf::from(dir)
        .canonicalize()
        .map_err(|e| format!("{dir}: {e}"))?;
    let root = dir.parent().ok_or("the skill folder has no parent")?;
    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("the skill folder has no usable name")?;
    let name: SkillName = name
        .parse()
        .map_err(|e| format!("{name} is not a skill name: {e}"))?;
    let (_, skill) = SkillCatalog::load_one(root, &name).map_err(|issue| issue.to_string())?;
    Ok(ImplHash::from_parts(skill.manifest_hash(), skill.entry_script_digest()).to_string())
}

fn main() -> ExitCode {
    let Some(dir) = std::env::args().nth(1) else {
        eprintln!("usage: impl_hash <skill folder>");
        return ExitCode::from(2);
    };
    match hash(&dir) {
        Ok(h) => {
            println!("{h}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("impl_hash: {e}");
            ExitCode::FAILURE
        }
    }
}
