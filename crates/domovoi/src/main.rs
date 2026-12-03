//! The `domovoi` binary: hub, agent and CLI tools in one executable.
//!
//! This is the outer composition root (ARCHITECTURE.md R6). It parses the command line,
//! initialises crypto, logging and metrics once, and hands each subcommand to library
//! code in `cmd/`. No business logic lives here.

#![allow(clippy::print_stdout)]

mod cmd;
mod init;
mod local_link;
mod log_ring;

/// musl's allocator is slow under contention, so the static builds use mimalloc.
#[cfg(target_env = "musl")]
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

use clap::Parser;

use crate::cmd::Command;
use crate::init::{LogFormat, Logging};

/// The process exit status every command returns.
pub type ExitCode = std::process::ExitCode;

/// Command-line interface.
#[derive(Debug, Parser)]
#[command(
    name = "domovoi",
    version,
    about = "Self-hosted server overseer with AI triage and human-approved actions"
)]
struct Cli {
    /// Log output format.
    #[arg(long, global = true, value_enum, default_value_t = LogFormat::Human)]
    log_format: LogFormat,
    /// Log filter, such as `info` or `domovoi_hub=debug`. Overrides `RUST_LOG`.
    #[arg(long, global = true)]
    log_level: Option<String>,
    #[command(subcommand)]
    command: Option<Command>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let command = cli.command.unwrap_or(Command::Version);
    if let Err(err) = init::install_crypto() {
        return cmd::fail(&err);
    }
    let logs = init::logging(&Logging {
        format: cli.log_format,
        filter: cli.log_level,
        quiet: command.is_quiet(),
    });
    match cmd::run(command, logs) {
        Ok(code) => code,
        Err(err) => cmd::fail(&err),
    }
}
