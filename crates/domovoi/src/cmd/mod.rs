//! One module per subcommand. Each parses nothing itself and calls library APIs.

pub(crate) mod agent;
mod agent_dirs;
mod agent_selftest;
mod audit;
mod check;
mod digest;
mod helper;
#[cfg(unix)]
mod helper_keys;
#[cfg(unix)]
mod helper_nft;
mod hub;
mod hub_run;
mod notify;
mod package;
mod restore;
mod selftest;
mod skill_runner;
mod upgrade;
mod version;

use crate::ExitCode;
use crate::log_ring::LogRing;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::Subcommand;
use domovoi_config::{AgentConfig, ConfigIssue, HubConfig, Secrets, SystemEnv};
use domovoi_core::ports::Redactor;
use domovoi_hub::PatternRedactor;
use domovoi_hub::settings::ConfigSources;

/// Where `hub.toml` is read from unless `--config` says otherwise.
pub const DEFAULT_HUB_CONFIG: &str = "/etc/domovoi/hub.toml";
/// Where `agent.toml` is read from unless `--config` says otherwise.
pub const DEFAULT_AGENT_CONFIG: &str = "/etc/domovoi/agent.toml";

/// Top-level subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run and administer the hub.
    #[command(subcommand)]
    Hub(hub::HubCommand),
    /// Run or enroll the agent.
    #[command(subcommand)]
    Agent(agent::AgentCommand),
    /// Serve, initialise or repair the root helper (runs as root).
    #[command(subcommand)]
    Helper(helper::HelperCommand),
    /// Serve the socket-activated skill runner (runs as the skill account).
    #[command(subcommand)]
    SkillRunner(skill_runner::SkillRunnerCommand),
    /// Validate configuration and skills, or run checks once.
    #[command(subcommand)]
    Check(check::CheckCommand),
    /// Test chat and notification delivery.
    #[command(subcommand)]
    Notify(notify::NotifyCommand),
    /// Push a synthetic critical signal through the whole pipeline.
    Selftest(selftest::SelftestArgs),
    /// Build and send the daily digest.
    #[command(subcommand)]
    Digest(digest::DigestCommand),
    /// Verify the audit log's hash chain or print its head.
    #[command(subcommand)]
    Audit(audit::AuditCommand),
    /// Import signed packages into the hub's store, or list them, with no hub running.
    #[command(subcommand)]
    Package(package::PackageCommand),
    /// Print the hub's OpenAPI document as JSON (used by `cargo xtask openapi`).
    #[command(hide = true)]
    Openapi,
    /// Print the JSON schema of `hub.toml` or `agent.toml` (used by `cargo xtask docs-config`).
    #[command(hide = true)]
    Schema {
        /// Which file's schema to print.
        #[arg(value_enum)]
        file: SchemaFile,
    },
    /// Install a backup as the hub's database, offline.
    Restore(restore::RestoreArgs),
    /// Replace this binary with a release and say what to restart.
    Upgrade(upgrade::UpgradeArgs),
    /// Print version and build information.
    Version,
}

impl Command {
    /// Whether this command's output is the point, so logs default to warnings only.
    pub fn is_quiet(&self) -> bool {
        !matches!(
            self,
            Self::Hub(hub::HubCommand::Run(_)) | Self::Agent(agent::AgentCommand::Run(_))
        )
    }
}

/// A configuration file whose schema `domovoi schema` prints.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum SchemaFile {
    /// `hub.toml`.
    Hub,
    /// `agent.toml`.
    Agent,
}

/// Runs `command` and returns the process exit code. `logs` is where the hub serves
/// recent log lines from; other commands do not use it.
pub fn run(command: Command, logs: Arc<LogRing>) -> anyhow::Result<ExitCode> {
    match command {
        Command::Version => version::run(),
        Command::Openapi => {
            print!("{}", domovoi_hub::router::openapi_json());
            Ok(ExitCode::SUCCESS)
        }
        Command::Schema { file } => {
            let schema = match file {
                SchemaFile::Hub => HubConfig::json_schema(),
                SchemaFile::Agent => AgentConfig::json_schema(),
            };
            println!("{}", serde_json::to_string_pretty(&schema)?);
            Ok(ExitCode::SUCCESS)
        }
        Command::Check(command) => check::run(command),
        Command::Hub(command) => block_on(hub::run(command, logs)),
        Command::Agent(command) => block_on(agent::run(command, logs)),
        Command::Helper(command) => block_on_light(helper::run(command)),
        Command::SkillRunner(command) => block_on_light(skill_runner::run(command)),
        Command::Notify(command) => block_on_light(notify::run(command)),
        Command::Selftest(args) => block_on(selftest::run(args)),
        Command::Digest(command) => block_on_light(digest::run(command)),
        Command::Audit(command) => block_on_light(audit::run(command)),
        Command::Package(command) => block_on_light(package::run(command)),
        Command::Restore(args) => block_on_light(restore::run(args)),
        Command::Upgrade(args) => block_on_light(upgrade::run(args)),
    }
}

/// Runs `future` on a multi-thread runtime with one worker per CPU. For the long-running hub
/// and agent modes, which spawn many concurrent tasks.
fn block_on<F: Future<Output = anyhow::Result<ExitCode>>>(future: F) -> anyhow::Result<ExitCode> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(future)
}

/// Runs `future` on a current-thread runtime, for the helper, the skill runner and the one-shot
/// commands: none of them spawns parallel tasks or calls `block_in_place`, and blocking work
/// goes through `spawn_blocking`, which has its own pool.
fn block_on_light<F: Future<Output = anyhow::Result<ExitCode>>>(
    future: F,
) -> anyhow::Result<ExitCode> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(future)
}

/// Prints `err` with its causes on standard error and returns exit code 1.
pub fn fail(err: &anyhow::Error) -> ExitCode {
    let mut stderr = std::io::stderr().lock();
    let _ = writeln!(stderr, "error: {err}");
    for cause in err.chain().skip(1) {
        let _ = writeln!(stderr, "  caused by: {cause}");
    }
    let denied = err
        .chain()
        .any(|cause| permission_hint(&cause.to_string()).is_some());
    if denied {
        let _ = writeln!(stderr, "{PERMISSION_HINT}");
    }
    ExitCode::FAILURE
}

/// What to do after a command was refused a file.
const PERMISSION_HINT: &str = "hint: this account may not read that path. Run the command with \
     sudo; for the agent's files use `sudo -u domovoi-agent domovoi ...`, which sees what the \
     agent sees.";

/// The hint for a message that reports a refused file, else `None`.
fn permission_hint(message: &str) -> Option<&'static str> {
    message
        .contains("Permission denied")
        .then_some(PERMISSION_HINT)
}

/// Prints a warning line on standard error.
pub fn warn(message: &str) {
    let _ = writeln!(std::io::stderr(), "{message}");
}

/// The agent configuration at `path`, validated with secrets resolved. Warnings go to
/// standard error; errors fail with every issue listed.
pub fn load_agent(path: &Path) -> anyhow::Result<AgentConfig> {
    loaded(path, domovoi_config::load_agent(path, &SystemEnv))
}

/// The agent configuration in `text`, reported as the file at `path`.
pub fn parse_agent(path: &Path, text: &str) -> anyhow::Result<AgentConfig> {
    loaded(path, domovoi_config::parse(text, &SystemEnv))
}

fn loaded<T>(
    path: &Path,
    result: Result<(T, Vec<ConfigIssue>), Vec<ConfigIssue>>,
) -> anyhow::Result<T> {
    match result {
        Ok((config, warnings)) => {
            for issue in warnings {
                warn(&format!("{}: {issue}", path.display()));
            }
            Ok(config)
        }
        Err(issues) => {
            let lines: Vec<String> = issues.iter().map(ToString::to_string).collect();
            anyhow::bail!("{} is not valid:\n  {}", path.display(), lines.join("\n  "))
        }
    }
}

/// A redactor for every secret in `config`.
pub fn redactor<C: Secrets + Clone>(config: &C) -> Arc<dyn Redactor> {
    let mut config = config.clone();
    let mut secrets = Vec::new();
    config.secrets_mut(&mut |_, secret| secrets.push(secret.value().clone()));
    Arc::new(PatternRedactor::new(secrets))
}

/// `--config` for hub commands.
#[derive(Debug, clap::Args)]
pub struct HubConfigArg {
    /// The hub configuration file. Optional: without it, `/etc/domovoi/hub.toml` is read
    /// when it exists, and otherwise the hub runs on defaults, the environment and the
    /// settings saved in the web UI.
    #[arg(long, short, env = "DOMOVOI_HUB_CONFIG")]
    pub config: Option<PathBuf>,
}

impl HubConfigArg {
    /// The file and environment layers. A file named explicitly must exist; the default
    /// one is used only when it does.
    pub fn sources(&self) -> anyhow::Result<ConfigSources> {
        let file = match &self.config {
            Some(path) if path.exists() => Some(path.clone()),
            Some(path) => anyhow::bail!("{} does not exist", path.display()),
            None => Some(PathBuf::from(DEFAULT_HUB_CONFIG)).filter(|p| p.exists()),
        };
        Ok(ConfigSources {
            file,
            env: Arc::new(SystemEnv),
        })
    }

    /// The effective settings: file, environment and the values saved in the web UI.
    /// Warnings go to standard error.
    pub async fn effective(&self) -> anyhow::Result<HubConfig> {
        let sources = self.sources()?;
        let (config, warnings) =
            domovoi_hub::settings::load_effective(&sources, &crate::init::SystemClock).await?;
        for issue in warnings {
            warn(&format!("settings: {issue}"));
        }
        Ok(config)
    }
}
