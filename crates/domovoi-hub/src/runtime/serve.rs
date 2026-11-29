//! Listener ownership and phased shutdown.

use jiff::{SignedDuration, Timestamp};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

mod gateway_health;

use std::sync::Arc;

use domovoi_core::ports::{ChatError, ChatGateway, InteractionSink};

use self::gateway_health::GatewayHealth;
use super::{HubRuntime, RuntimeError};

pub(super) async fn run(
    runtime: HubRuntime,
    shutdown: CancellationToken,
) -> Result<(), RuntimeError> {
    let HubRuntime {
        lock,
        config,
        clock,
        store,
        bus,
        manager,
        agent_server,
        app,
        dispatcher,
        events,
        schedulers,
        gateways,
        manager_task,
        triage_task,
        conversation_task,
        operations_task,
        packages_task,
        profile_task,
        knowledge_task,
        policy_task,
        intake_shutdown,
        worker_shutdown,
        manager_shutdown,
        delivery_shutdown,
        ..
    } = runtime;
    let web = TcpListener::bind(config.web.bind)
        .await
        .map_err(|source| RuntimeError::Bind {
            name: "web",
            source,
        })?;
    let agents = agent_server.bind().await?;
    tracing::info!(
        web = %web.local_addr().map_or_else(|_| "unknown".to_owned(), |a| a.to_string()),
        agents = %agents.local_addr().map_or_else(|_| "unknown".to_owned(), |a| a.to_string()),
        gateways = gateways.len(),
        "ready: listening for the web UI and for agents",
    );
    let health = Arc::new(GatewayHealth::new(
        store.clone(),
        store.clone(),
        clock.clone(),
        schedulers.redactor.clone(),
    ));
    let (stopped_tx, mut stopped_rx) = mpsc::channel(4);
    let mut intake_tasks = Vec::new();
    intake_tasks.extend(schedulers.spawn(intake_shutdown.clone()));
    intake_tasks.push(profile_task);
    intake_tasks.push(knowledge_task);
    let serving = agent_server.clone();
    let report = stopped_tx.clone();
    intake_tasks.push(tokio::spawn(async move {
        let result = serving.serve(agents).await;
        let outcome = result.map_err(|err| RuntimeError::Serve(err.to_string()));
        let _ = report.send(outcome).await;
    }));
    let presence = agent_server.clone();
    let report = stopped_tx.clone();
    intake_tasks.push(tokio::spawn(async move {
        let result = presence.run_presence().await;
        let outcome = result.map_err(|err| RuntimeError::Serve(err.to_string()));
        let _ = report.send(outcome).await;
    }));
    let report = stopped_tx.clone();
    let stop_http = intake_shutdown.clone();
    let trusted_proxies = config.web.trusted_proxies.clone();
    intake_tasks.push(tokio::spawn(async move {
        let limits = super::web_serve::WebLimits {
            trusted_proxies,
            ..super::web_serve::WebLimits::default()
        };
        super::web_serve::serve(web, app, stop_http, limits).await;
        // The loop only ends when the hub is stopping; a listener that failed is retried
        // inside it, so there is no error to report.
        let _ = report.send(Ok(())).await;
    }));
    for (gateway, sink) in gateways {
        let stop = intake_shutdown.clone();
        gateway.set_status(health.clone());
        let health = health.clone();
        intake_tasks.push(tokio::spawn(run_gateway(gateway, sink, stop, health)));
    }
    drop(stopped_tx);
    let delivery_task = tokio::spawn(dispatcher.run(events, delivery_shutdown.clone()));
    let outcome = tokio::select! {
        () = shutdown.cancelled() => Ok(()),
        stopped = stopped_rx.recv() => stopped.unwrap_or_else(|| {
            Err(RuntimeError::Serve("every hub listener stopped".to_owned()))
        }),
    };

    let total = deadline(clock.now(), 15);
    intake_shutdown.cancel();
    agent_server.shutdown();
    let intake_deadline = deadline(clock.now(), 2).min(total);
    let mut clean = true;
    for mut task in intake_tasks {
        clean &= finish(&mut task, &clock, intake_deadline).await;
    }
    drop(manager);

    worker_shutdown.cancel();
    // A model call cannot be waited out for long: the investigation's effects are durable and
    // a claimed one is retried when the hub starts again, so a run still in flight is cut off
    // after a short grace. That is expected, not an unclean stop, and the short shared grace
    // leaves the later phases their time (a settings save restarts the hub through this path).
    let grace = deadline(clock.now(), TRIAGE_GRACE_SECS).min(total);
    let cut_off = tokio::join!(
        async {
            match triage_task {
                Some(mut task) => !finish_quietly(&mut task, &clock, grace).await,
                None => false,
            }
        },
        async {
            match operations_task {
                Some(mut task) => !finish_quietly(&mut task, &clock, grace).await,
                None => false,
            }
        },
    );
    if cut_off.0 || cut_off.1 {
        tracing::info!("an investigation was still running; it is retried after the restart");
    }
    {
        let mut task = conversation_task;
        clean &= finish(&mut task, &clock, total).await;
    }
    if let Some(mut task) = policy_task {
        clean &= finish(&mut task, &clock, total).await;
    }
    {
        let mut task = packages_task;
        clean &= finish(&mut task, &clock, total).await;
    }

    manager_shutdown.cancel();
    let mut manager_task = manager_task;
    clean &= finish(&mut manager_task, &clock, total).await;
    drop(bus);
    delivery_shutdown.cancel();
    let mut delivery_task = delivery_task;
    clean &= finish(&mut delivery_task, &clock, total).await;

    let closing = store.close();
    tokio::pin!(closing);
    tokio::select! {
        () = &mut closing => {}
        () = clock.sleep_until(total) => clean = false,
    }
    // Released only once the store is closed, so a CLI admin command never sees a
    // half-closed database.
    drop(lock);
    if clean {
        outcome
    } else {
        Err(RuntimeError::ShutdownTimeout)
    }
}

/// Runs one chat gateway until the hub stops or the gateway ends for good. A gateway that ends
/// is logged once and recorded as a finding, because nothing restarts it.
pub(super) async fn run_gateway(
    gateway: Arc<dyn ChatGateway>,
    sink: Arc<dyn InteractionSink>,
    stop: CancellationToken,
    health: Arc<GatewayHealth>,
) {
    tokio::select! {
        () = stop.cancelled() => {}
        result = gateway.run(sink) => {
            if let Err(err) = result {
                tracing::error!(
                    %err,
                    gateway = %gateway.platform(),
                    "chat gateway stopped; chat on this platform is off until the hub is restarted, it does not retry"
                );
                let reason = match &err {
                    ChatError::Transport(text) | ChatError::Rejected(text) => text.clone(),
                    other => other.to_string(),
                };
                health.down(gateway.platform(), &reason).await;
            }
        }
    }
}

fn deadline(now: Timestamp, seconds: i64) -> Timestamp {
    now.checked_add(SignedDuration::from_secs(seconds))
        .unwrap_or(now)
}

/// How long a running investigation may keep going once shutdown starts.
const TRIAGE_GRACE_SECS: i64 = 8;

async fn finish(
    task: &mut JoinHandle<()>,
    clock: &std::sync::Arc<dyn domovoi_core::ports::Clock>,
    until: Timestamp,
) -> bool {
    finish_with(task, clock, until, true).await
}

/// [`finish`] for a task whose being cut off is expected: no warning.
async fn finish_quietly(
    task: &mut JoinHandle<()>,
    clock: &std::sync::Arc<dyn domovoi_core::ports::Clock>,
    until: Timestamp,
) -> bool {
    finish_with(task, clock, until, false).await
}

async fn finish_with(
    task: &mut JoinHandle<()>,
    clock: &std::sync::Arc<dyn domovoi_core::ports::Clock>,
    until: Timestamp,
    warn_on_timeout: bool,
) -> bool {
    tokio::select! {
        result = &mut *task => {
            if let Err(err) = result
                && !err.is_cancelled()
            {
                tracing::warn!(%err, "a hub task failed");
            }
            true
        }
        () = clock.sleep_until(until) => {
            if warn_on_timeout {
                tracing::warn!(deadline = %until, "hub shutdown phase timed out");
            }
            task.abort();
            let _ = task.await;
            false
        }
    }
}
