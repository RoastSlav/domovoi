//! `domovoi hub run`: the supervisor around the hub runtime (ADR 0017).
//!
//! It starts the runtime from the settings layers and restarts it in this process when
//! settings saved in the web UI ask for it: it checks the new settings first and answers
//! the waiting request, then stops the runtime (within its 15 s budget) and starts it
//! again on the same data directory. If the new runtime will not start, it goes back to
//! the previous settings. The hub crate never restarts itself.

use std::path::PathBuf;
use std::sync::Arc;

use domovoi_config::AgentConfig;
use domovoi_core::ports::{Clock, ProcessExecutor, Redactor};
use domovoi_hub::runtime::setup_link::{self, SetupLinkOutcome};
use domovoi_hub::runtime::{HubDeps, HubRuntime, LocalAgents, banner};
use domovoi_hub::settings::{ApplyRequest, ConfigSources};
use domovoi_runner::SandboxExecutor;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

use super::{HubConfigArg, redactor, warn};
use crate::ExitCode;
use crate::init::{self, SystemClock};
use crate::local_link;
use crate::log_ring::LogRing;

/// `hub run`.
#[derive(Debug, clap::Args)]
pub struct RunArgs {
    #[command(flatten)]
    config: HubConfigArg,
    /// Also run an agent for this machine in the same process (single-box mode).
    #[arg(long, value_name = "AGENT_TOML")]
    with_local_agent: Option<PathBuf>,
}

/// How one run of the runtime ended.
enum Ended {
    /// Shutdown was requested, or the runtime stopped by itself.
    Stopped(Result<(), domovoi_hub::runtime::RuntimeError>),
    /// New settings passed preflight; start again.
    Restart,
}

pub async fn run(args: RunArgs, logs: Arc<LogRing>) -> anyhow::Result<ExitCode> {
    let sources = args.config.sources()?;
    let local_agent: Option<AgentConfig> = args
        .with_local_agent
        .as_deref()
        .map(super::load_agent)
        .transpose()?;
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let metrics = init::metrics()?;
    let shutdown = init::shutdown_on_signals();
    let (apply_tx, mut apply_rx) = mpsc::channel::<ApplyRequest>(1);
    let (local_tx, local_rx) = watch::channel::<Option<LocalAgents>>(None);

    let mut agent = None;
    let mut restarting = false;
    loop {
        let (executor, rules) = executor_for(&sources, &*clock).await;
        // Scrub what this start logs with the secrets its settings hold now, so a later
        // settings change cannot uncover a line this start already scrubbed.
        logs.set_redactor(rules);
        let deps = || HubDeps {
            clock: clock.clone(),
            process_executor: Some(executor.clone()),
            metrics: Some(metrics.clone()),
            apply: Some(apply_tx.clone()),
            logs: Some(logs.clone()),
        };
        let mut rolled_back = false;
        let started = match HubRuntime::start(sources.clone(), deps()).await {
            Ok(runtime) if restarting => match runtime.verify_gateways().await {
                Ok(()) => Ok(runtime),
                Err(err) => {
                    // A bot token the platform refuses can never connect: free the data
                    // directory and take the rollback path below.
                    runtime.discard().await;
                    Err(err)
                }
            },
            other => other,
        };
        let runtime = match started {
            Ok(runtime) => runtime,
            Err(err) if restarting => {
                let why = format!("the hub did not start with the new settings: {err}");
                warn(&why);
                let data_dir =
                    domovoi_config::bootstrap_data_dir(sources.file.as_deref(), &*sources.env)
                        .map_err(|issues| anyhow::anyhow!("{issues:?}"))?;
                tracing::error!(
                    %why,
                    "the hub did not start with the new settings; rolling back to the previous settings"
                );
                domovoi_hub::settings::rollback(&data_dir, &*clock, &why).await?;
                rolled_back = true;
                HubRuntime::start(sources.clone(), deps()).await?
            }
            Err(err) => return Err(err.into()),
        };
        runtime.log_banner(env!("DOMOVOI_GIT_COMMIT"));
        if restarting {
            if rolled_back {
                tracing::warn!(
                    revision = runtime.settings_revision().unwrap_or(0),
                    "the hub is running the previous settings again; the new settings were not applied"
                );
            } else {
                runtime.record_applied().await;
                tracing::info!(
                    revision = runtime.settings_revision().unwrap_or(0),
                    "the hub is back with the new settings"
                );
            }
        }
        match runtime.setup_link().await? {
            Some(link) => announce_setup_link(&runtime, &link),
            None => setup_link::clear(runtime.data_dir()),
        }
        let _ = local_tx.send(Some(runtime.local_agents()));
        if agent.is_none()
            && let Some(config) = local_agent.clone()
        {
            agent = Some(tokio::spawn(local_link::run_agent(
                local_rx.clone(),
                config,
                executor.clone(),
                clock.clone(),
                logs.clone(),
                shutdown.clone(),
            )));
        }
        match supervise(runtime, &shutdown, &mut apply_rx, &clock, &executor).await {
            Ended::Restart => {
                tracing::info!(
                    "new settings were saved; stopping the hub to start it again with them"
                );
                let _ = local_tx.send(None);
                restarting = true;
            }
            Ended::Stopped(result) => {
                shutdown.cancel();
                if let Some(agent) = agent {
                    match agent.await {
                        Ok(Ok(())) => {}
                        Ok(Err(err)) => warn(&format!("the local agent stopped: {err:#}")),
                        Err(err) => warn(&format!("the local agent task failed: {err}")),
                    }
                }
                result?;
                return Ok(ExitCode::SUCCESS);
            }
        }
    }
}

/// Hands the one-time setup link to the person starting the hub. Standard output is the log
/// in a container and under a service manager, so the link is printed only on a terminal
/// nobody else reads; anywhere else it goes to a file only the hub's account can read, and
/// the output names that file, never the link. The structured log gets a short token prefix.
fn announce_setup_link(runtime: &HubRuntime, link: &str) {
    let terminal = setup_link::stdout_is_private_terminal();
    match setup_link::publish(link, runtime.data_dir(), terminal) {
        Ok(SetupLinkOutcome::Terminal) => {
            banner::log_setup_pending(link, "the terminal");
            println!("No account exists yet. Finish setup in the web UI within 24 hours:");
            println!("  {link}");
            if let Some(hint) = setup_link::address_hint(link, runtime.public_url_is_set()) {
                println!("{hint}");
            }
        }
        Ok(SetupLinkOutcome::File(path)) => {
            banner::log_setup_pending(link, &path.display().to_string());
            println!(
                "No account exists yet. The one-time setup link (valid 24 hours) was written to: {}",
                path.display()
            );
            println!("Read that file, then open the link in a browser.");
            if let Some(hint) = setup_link::address_hint(link, runtime.public_url_is_set()) {
                println!("{hint}");
            }
            runtime.remove_setup_file_when_used(path);
        }
        Err(err) => {
            warn(&format!(
                "could not write the setup link to {}: {err}",
                runtime.data_dir().display()
            ));
            if terminal {
                println!("No account exists yet. Finish setup in the web UI within 24 hours:");
                println!("  {link}");
            }
        }
    }
    println!("(or run `domovoi hub set-password` while the hub is stopped)");
}

/// Runs `runtime` until shutdown, until it stops, or until new settings pass preflight.
async fn supervise(
    runtime: HubRuntime,
    shutdown: &CancellationToken,
    apply_rx: &mut mpsc::Receiver<ApplyRequest>,
    clock: &Arc<dyn Clock>,
    executor: &Arc<dyn ProcessExecutor>,
) -> Ended {
    let stop = shutdown.child_token();
    let mut running = tokio::spawn(runtime.run(stop.clone()));
    loop {
        tokio::select! {
            result = &mut running => {
                return Ended::Stopped(result.unwrap_or_else(|err| {
                    Err(domovoi_hub::runtime::RuntimeError::Serve(err.to_string()))
                }));
            }
            Some(request) = apply_rx.recv() => {
                match HubRuntime::preflight(&request.config, clock, Some(executor.clone())) {
                    Ok(()) => {
                        let _ = request.reply.send(Ok(()));
                        stop.cancel();
                        if let Ok(Err(err)) = (&mut running).await {
                            tracing::warn!(%err, "the hub stopped uncleanly before restarting");
                        }
                        if shutdown.is_cancelled() {
                            return Ended::Stopped(Ok(()));
                        }
                        return Ended::Restart;
                    }
                    Err(err) => {
                        tracing::warn!(%err, "new settings failed preflight; keeping the current ones");
                        let _ = request.reply.send(Err(err.to_string()));
                    }
                }
            }
        }
    }
}

/// The process executor for this start, and the redaction rules the settings hold now,
/// which the log ring uses too so its lines are scrubbed while they come in.
async fn executor_for(
    sources: &ConfigSources,
    clock: &dyn Clock,
) -> (Arc<dyn ProcessExecutor>, Arc<dyn Redactor>) {
    let rules = match domovoi_hub::settings::load_effective(sources, clock).await {
        Ok((config, _)) => redactor(&config),
        Err(_) => Arc::new(domovoi_hub::PatternRedactor::default()),
    };
    let executor = Arc::new(SandboxExecutor::new(rules.clone()));
    (executor, rules)
}
