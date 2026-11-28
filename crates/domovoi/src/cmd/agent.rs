//! `domovoi agent run|enroll`.

use crate::ExitCode;
use std::path::PathBuf;
use std::sync::Arc;

use clap::{Args, Subcommand};
use domovoi_agent::{
    AgentRuntime, EnrollEnv, EnrollToken, Journal, JournalError, enroll, production,
};
use domovoi_core::ports::Clock as _;
use domovoi_runner::SandboxExecutor;
use url::Url;

use super::{DEFAULT_AGENT_CONFIG, load_agent, parse_agent, redactor};
use crate::init::{self, SystemClock};
use crate::log_ring::LogRing;

/// Agent subcommands.
#[derive(Debug, Subcommand)]
pub enum AgentCommand {
    /// Run the agent until SIGINT or SIGTERM.
    Run(ConfigArg),
    /// Trade a one-time token for this agent's identity and pin the hub's certificate.
    Enroll(EnrollArgs),
    /// Show what the link last recorded: connected, reconnecting or incompatible.
    Status(ConfigArg),
    /// Print the directories the skill runner unit is rendered with (used by the installer).
    #[command(hide = true)]
    Dirs(ConfigArg),
    /// Check the three identities, the directories and the isolation on this host.
    Selftest(super::agent_selftest::SelftestArgs),
    /// Create, inspect or reset the durable action journal.
    #[command(subcommand)]
    Journal(JournalCommand),
}

/// `agent journal` subcommands. Both are local owner actions and never reachable from the hub.
#[derive(Debug, Subcommand)]
pub enum JournalCommand {
    /// Create the journal for the first time. Refuses if either journal file exists.
    Init(ConfigArg),
    /// Archive the existing journal and start a new epoch. Refuses while the agent owns it.
    Reset(ConfigArg),
}

/// `--config` for agent commands.
#[derive(Debug, Args)]
pub struct ConfigArg {
    /// The agent configuration file.
    #[arg(long, short, env = "DOMOVOI_AGENT_CONFIG", default_value = DEFAULT_AGENT_CONFIG)]
    config: PathBuf,
}

/// `agent enroll`.
#[derive(Debug, Args)]
pub struct EnrollArgs {
    /// The hub's agent server, such as `wss://hub.lan:7421`.
    #[arg(long)]
    hub: Url,
    /// The token from `domovoi hub token create`.
    #[arg(long, env = "DOMOVOI_ENROLL_TOKEN", hide_env_values = true)]
    token: String,
    /// The hub certificate's SHA-256, as printed with the token.
    #[arg(long)]
    fingerprint: String,
    /// This host's name in Domovoi, as printed with the token. Used to write
    /// `agent.toml` when it does not exist yet, or to add `host_name` to a file without one.
    /// An existing file keeps its other settings; its `hub_url` becomes `--hub` when they
    /// differ.
    #[arg(long)]
    name: Option<String>,
    #[command(flatten)]
    config: ConfigArg,
}

pub async fn run(command: AgentCommand, logs: Arc<LogRing>) -> anyhow::Result<ExitCode> {
    match command {
        AgentCommand::Run(args) => {
            let config = load_agent(&args.config)?;
            let redactor = redactor(&config);
            // Scrub this process's log lines with this agent's secrets as they come in.
            logs.set_redactor(redactor.clone());
            // INV-2: the runner's sandbox is the agent's only way to start a process.
            let executor = Arc::new(SandboxExecutor::new(redactor.clone()));
            let deps = production::deps_with_boundary(
                &config,
                executor,
                Arc::new(SystemClock),
                redactor,
                Some(logs),
                boundary_in_effect(),
            )
            .await?;
            let agent = AgentRuntime::new(config, deps)
                .await?
                .with_build(env!("DOMOVOI_GIT_COMMIT"))
                .with_config_file(&args.config);
            agent.run(init::shutdown_on_signals()).await?;
            Ok(ExitCode::SUCCESS)
        }
        AgentCommand::Dirs(args) => dirs(&args),
        AgentCommand::Selftest(args) => super::agent_selftest::run(args).await,
        AgentCommand::Journal(command) => {
            let (args, reset) = match command {
                JournalCommand::Init(args) => (args, false),
                JournalCommand::Reset(args) => (args, true),
            };
            let config = load_agent(&args.config)?;
            let clock = SystemClock;
            let fs = production::host_fs(&config);
            let snapshot = domovoi_agent::boot_snapshot(&*fs).await?;
            let boot_id = snapshot.boot_id.to_string();
            let dir = &config.agent.state_dir;
            let result = if reset {
                Journal::reset(dir, clock.now(), &boot_id, snapshot.monotonic_ns)
            } else {
                Journal::init(dir, clock.now(), &boot_id, snapshot.monotonic_ns)
            };
            match result {
                Ok(epoch) => {
                    println!(
                        "The action journal at {} now uses epoch {epoch}.",
                        dir.display()
                    );
                    hand_over_state(dir)?;
                    Ok(ExitCode::SUCCESS)
                }
                Err(JournalError::Locked(_)) => {
                    super::warn(
                        "the agent owns the journal; stop it with `systemctl stop domovoi-agent`, \
                         run this command, then start it again",
                    );
                    Ok(ExitCode::FAILURE)
                }
                Err(err) => Err(err.into()),
            }
        }
        AgentCommand::Status(args) => {
            let config = load_agent(&args.config)?;
            match domovoi_agent::link::status::read(&config.agent.state_dir)? {
                None => println!("no status recorded; the agent has not run yet."),
                Some(status) if status.state == "incompatible" => {
                    match (
                        status.agent_protocol.as_deref(),
                        status.hub_protocol.as_deref(),
                    ) {
                        (Some(agent), Some(hub)) => {
                            println!(
                                "incompatible: this agent speaks protocol {agent}, the hub \
                                 speaks {hub}. Upgrade the agent, then restart it. (updated {})",
                                status.updated_at
                            );
                            if let Some(detail) = status.detail {
                                println!("{detail}");
                            }
                        }
                        _ => {
                            // An `agent_too_old` reject names no protocol pair; the stored
                            // detail says what happened.
                            let detail = status
                                .detail
                                .unwrap_or_else(|| "upgrade the agent, then restart it".to_owned());
                            println!("incompatible: {detail} (updated {})", status.updated_at);
                        }
                    }
                }
                Some(status) if status.state == "connected" => {
                    let since = status.connected_since.unwrap_or(status.updated_at);
                    println!("connected since {since}.");
                }
                Some(status) => {
                    let detail = status.detail.unwrap_or_else(|| "not connected".to_owned());
                    println!("{}: {detail} (updated {})", status.state, status.updated_at);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        AgentCommand::Enroll(args) => {
            let path = &args.config.config;
            if !path.exists() {
                let name = args.name.as_deref().ok_or_else(|| {
                    anyhow::anyhow!(
                        "{} does not exist; pass --name (as printed with the token) to write it",
                        path.display()
                    )
                })?;
                domovoi_agent::config_file::write_if_absent(
                    path,
                    name,
                    &args.hub,
                    &args.fingerprint,
                )?;
                println!("Wrote {}.", path.display());
            }
            // The file need not repeat what the command line already says.
            let completed =
                domovoi_agent::config_file::complete(path, args.name.as_deref(), &args.hub)?;
            let config = parse_agent(path, &completed.text).inspect_err(|_| {
                if args.name.is_none() {
                    super::warn("pass --name (as printed with the token) to give the host name");
                }
            })?;
            let fingerprint = production::parse_fingerprint(&args.fingerprint)
                .map_err(|err| anyhow::anyhow!("--fingerprint: {err}"))?;
            // The token is spent when the hub answers. Everything this command writes afterwards
            // is checked now, so a read-only file or directory fails with the token intact.
            if !completed.added.is_empty() || config.agent.hub_url != args.hub {
                domovoi_agent::config_file::check_writable(path).map_err(|err| {
                    anyhow::anyhow!(
                        "cannot update {}: {err}. Nothing was sent to the hub, so the enrollment \
                         token is still valid. Run this command as the account that owns the \
                         file (for example with sudo), or fix its permissions, and run it again",
                        path.display()
                    )
                })?;
            }
            let clock = SystemClock;
            let fs = production::host_fs(&config);
            let identity = enroll(
                &args.hub,
                EnrollToken::new(args.token.trim()),
                Some(fingerprint),
                &config,
                &config.agent.state_dir,
                EnrollEnv {
                    clock: &clock,
                    fs: &*fs,
                },
            )
            .await?;
            // The hub has spent the token. A failure from here on says so, and what to do.
            finish_enrollment(path, &args, &config, &completed)
                .await
                .map_err(|err| {
                    anyhow::anyhow!(
                        "the hub enrolled this agent (host {}, agent {}) and the identity is \
                         saved, but a later step failed: {err}. The enrollment token is now \
                         used; fix this, then run `domovoi agent run`, or create a new invite \
                         and enroll again",
                        identity.host_id,
                        identity.agent_id
                    )
                })?;
            println!(
                "Enrolled as host {} (agent {}). {}",
                identity.host_id,
                identity.agent_id,
                start_hint(std::path::Path::new(AGENT_UNIT).exists())
            );
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// The systemd unit the installer puts in place for the agent.
const AGENT_UNIT: &str = "/etc/systemd/system/domovoi-agent.service";

/// The closing sentence of `agent enroll`: how to start the agent. With the installer's unit in
/// place the person enables it; without one the agent is run by hand.
fn start_hint(unit_installed: bool) -> &'static str {
    if unit_installed {
        "Start it with: sudo systemctl enable --now domovoi-agent"
    } else {
        "Start it with `domovoi agent run`."
    }
}

/// What `agent enroll` does once the hub has answered: edits `agent.toml` and hands the state
/// over to the agent account.
async fn finish_enrollment(
    path: &std::path::Path,
    args: &EnrollArgs,
    config: &domovoi_config::AgentConfig,
    completed: &domovoi_agent::config_file::Completed,
) -> anyhow::Result<()> {
    // Only a successful enrollment changes an existing file: a failed attempt (wrong
    // port, wrong token) leaves `agent.toml` as it was.
    if !completed.added.is_empty() {
        domovoi_agent::config_file::save(path, &completed.text)?;
        println!(
            "Added {} to {}.",
            completed.added.join(" and "),
            path.display()
        );
    }
    if config.agent.hub_url != args.hub && domovoi_agent::config_file::set_hub_url(path, &args.hub)?
    {
        println!(
            "Changed the hub address in {} to {}.",
            path.display(),
            args.hub
        );
    }
    hand_over_state(&config.agent.state_dir)?;
    if let Some(epoch) = ensure_journal(config).await? {
        hand_over_state(&config.agent.state_dir)?;
        println!("Created the action journal (epoch {epoch}).");
    }
    Ok(())
}

/// Creates the action journal when the state directory has none, so a freshly enrolled
/// agent can start. Returns the new epoch, or `None` when a journal (or part of one) is
/// already there: that is never touched, because a reset is the person's decision. `agent
/// run` does not create it either; only enrolling does.
pub(crate) async fn ensure_journal(
    config: &domovoi_config::AgentConfig,
) -> anyhow::Result<Option<String>> {
    let dir = &config.agent.state_dir;
    let present = |name: &str| dir.join(name).exists();
    if present(domovoi_agent::journal::META_FILE) || present(domovoi_agent::journal::JOURNAL_FILE) {
        return Ok(None);
    }
    let fs = production::host_fs(config);
    let snapshot = domovoi_agent::boot_snapshot(&*fs).await?;
    let boot_id = snapshot.boot_id.to_string();
    let now = SystemClock.now();
    match Journal::init(dir, now, &boot_id, snapshot.monotonic_ns) {
        Ok(epoch) => Ok(Some(epoch.to_string())),
        // The agent is running and owns it: nothing to create.
        Err(JournalError::Locked(_)) => Ok(None),
        Err(err) => Err(err.into()),
    }
}

/// Whether this process is the `domovoi-agent` account with exactly the expected groups,
/// looked at once at start (ST-01, ST-02).
#[cfg(unix)]
fn boundary_in_effect() -> bool {
    domovoi_core::isolation::inspect_boundary(&domovoi_helper::inspect::UnixHostInspect::new())
        .in_effect()
}

#[cfg(not(unix))]
fn boundary_in_effect() -> bool {
    false
}

/// After an owner command that ran as root, gives the agent account what it wrote in `dir`,
/// so the unprivileged agent can read it. Does nothing when not root or when the account is
/// missing.
fn hand_over_state(dir: &std::path::Path) -> anyhow::Result<()> {
    if let Some(owner) = domovoi_agent::state_owner::resolve_agent_owner()? {
        let report = domovoi_agent::state_owner::hand_over(dir, owner)?;
        println!(
            "Gave {} of {} entries in {} to the agent account.",
            report.changed,
            report.visited,
            dir.display()
        );
    }
    Ok(())
}

/// `agent dirs`: the two runner directories from `agent.toml` (defaults when it does not exist).
fn dirs(args: &ConfigArg) -> anyhow::Result<ExitCode> {
    use super::agent_dirs::RunnerDirs;
    let resolved = if args.config.exists() {
        let config = load_agent(&args.config)?;
        RunnerDirs::resolve(Some((&config.agent.skills_dir, &config.agent.packages_dir)))
    } else {
        RunnerDirs::resolve(None)
    };
    match resolved {
        Ok(dirs) => {
            print!("{}", dirs.render());
            Ok(ExitCode::SUCCESS)
        }
        Err(why) => {
            super::warn(&why);
            Ok(ExitCode::FAILURE)
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::{ensure_journal, start_hint};

    /// An agent config whose host files (boot id, uptime) live under `root`.
    fn config(root: &std::path::Path) -> anyhow::Result<domovoi_config::AgentConfig> {
        let host = root.join("host");
        std::fs::create_dir_all(host.join("proc/sys/kernel/random"))?;
        std::fs::write(
            host.join("proc/sys/kernel/random/boot_id"),
            "018f0000-0000-7000-8000-000000000001\n",
        )?;
        std::fs::write(host.join("proc/uptime"), "1.00 1.00\n")?;
        let path = root.join("agent.toml");
        std::fs::write(
            &path,
            format!(
                "[agent]\nhost_name = \"box\"\nhub_url = \"wss://hub.example:7421\"\nstate_dir = '{}'\nskills_dir = '{}'\nhost_root = '{}'\n[docker]\nenabled = false\n",
                root.join("state").display(),
                root.join("skills").display(),
                host.display(),
            ),
        )?;
        super::load_agent(&path)
    }

    #[test]
    fn enroll_ends_with_the_systemctl_command_when_a_unit_is_installed() {
        assert_eq!(
            start_hint(true),
            "Start it with: sudo systemctl enable --now domovoi-agent"
        );
        assert_eq!(start_hint(false), "Start it with `domovoi agent run`.");
    }

    #[tokio::test]
    async fn enrolling_creates_the_journal_once_and_never_touches_an_existing_one()
    -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let config = config(dir.path())?;

        let first = ensure_journal(&config).await?;
        assert!(first.is_some(), "a fresh state directory gets a journal");
        assert!(config.agent.state_dir.join("action-journal.json").exists());

        let again = ensure_journal(&config).await?;
        assert_eq!(again, None, "an existing journal is left alone");
        Ok(())
    }
}
