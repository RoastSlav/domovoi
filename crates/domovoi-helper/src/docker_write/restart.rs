//! `container.restart`: inspect, apply the owner's rules, spend the budget, restart by full id
//! and check the new start. In this order, and nothing else.
//!
//! This is the only file that builds the `docker` argument vector, and the only one in the
//! helper that names a Docker write. The argv is `restart --time 10 -- <full id>` after the
//! engine's own socket, never a shell and never a name taken from the request.

use std::collections::BTreeMap;
use std::path::Path;

use domovoi_config::HelperConfig;
use domovoi_core::helper::CONTAINER_RESTART_SECS;
use domovoi_core::helper::read::ContainerRef;
use domovoi_core::ports::{Clock, DockerReadApi, DockerReadError, HostInspect, ProcessExecutor};
use domovoi_core::unit::{UnitRefusal, keys};
use jiff::SignedDuration;

use crate::reads::tools::{Tool, locate, spec};
use crate::state::StateLock;
use crate::systemd::Budget;

/// What a container restart needs: the engine view, a process runner and the owner's rules.
pub struct RestartEnv<'a> {
    /// Reads the engine: the container before and after, and which engine it is.
    pub api: &'a dyn DockerReadApi,
    /// Runs the `docker` command line program.
    pub exec: &'a dyn ProcessExecutor,
    /// Vets the program.
    pub inspect: &'a dyn HostInspect,
    /// The clock the budget runs on.
    pub clock: &'a dyn Clock,
    /// The helper's state directory, holding the budget and the lock.
    pub state_dir: &'a Path,
    /// `helper.toml`: protected and listed containers, and `mutations_per_hour`.
    pub config: &'a HelperConfig,
}

/// The grace Docker gives the container to stop before it is killed, in seconds.
const STOP_GRACE_SECS: &str = "10";

/// The argument vector of the one restart command: the engine's socket, then `restart`, the
/// grace, `--` and the container's full id. The id comes from the engine's own answer, so it
/// cannot start with a dash, and `--` ends the options anyway.
#[must_use]
pub fn restart_argv(endpoint: &str, id: &str) -> Vec<String> {
    vec![
        "--host".to_owned(),
        format!("unix://{endpoint}"),
        "restart".to_owned(),
        "--time".to_owned(),
        STOP_GRACE_SECS.to_owned(),
        "--".to_owned(),
        id.to_owned(),
    ]
}

/// A refusal of the owner's rules for the container with this `name` and full `id`.
///
/// A protected container, by name or by id, is never restarted. `[docker] write_containers` is
/// the whole allowlist, by name; an empty list allows no container, as an empty
/// `[systemd] restart_units` allows no unit.
pub fn check_rules(config: &HelperConfig, name: &str, id: &str) -> Result<(), UnitRefusal> {
    let protected = &config.safety.protected_containers;
    if protected.iter().any(|entry| entry == name || entry == id) {
        return Err(UnitRefusal::TargetProtected);
    }
    let listed = &config.docker.write_containers;
    if !listed.iter().any(|entry| entry == name) {
        return Err(UnitRefusal::TargetNotAllowlisted);
    }
    Ok(())
}

/// What `inspect` says about a container: its full id, its name without the leading slash, and
/// when it last started.
struct Seen {
    id: String,
    name: String,
    started_at: String,
}

fn seen(document: &serde_json::Value) -> Option<Seen> {
    let text =
        |value: Option<&serde_json::Value>| value.and_then(|v| v.as_str()).map(str::to_owned);
    Some(Seen {
        id: text(document.get("Id"))?,
        name: text(document.get("Name"))?
            .trim_start_matches('/')
            .to_owned(),
        started_at: text(document.get("State").and_then(|s| s.get("StartedAt")))
            .unwrap_or_default(),
    })
}

fn running(document: &serde_json::Value) -> bool {
    document
        .get("State")
        .and_then(|s| s.get("Running"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

fn unfound(error: &DockerReadError) -> UnitRefusal {
    match error {
        DockerReadError::NotFound => UnitRefusal::TargetNotFound,
        _ => UnitRefusal::ReadFailed,
    }
}

/// Restarts the container `target`. The tier gate has already passed.
pub async fn restart(
    env: &RestartEnv<'_>,
    target: &ContainerRef,
) -> Result<BTreeMap<String, String>, UnitRefusal> {
    // The helper-side lock serialises helper requests only.
    let lock = StateLock::open(env.state_dir).map_err(|_| UnitRefusal::ReadFailed)?;
    let guard = lock.acquire().map_err(|_| UnitRefusal::ReadFailed)?;

    // The container must exist now, and the rules apply to the id and name the engine reports.
    let before_document = env.api.inspect(target).await.map_err(|e| unfound(&e))?;
    let before = seen(&before_document).ok_or(UnitRefusal::ReadFailed)?;
    check_rules(env.config, &before.name, &before.id)?;

    // The one engine whose socket the read client opened is the one the command talks to.
    let engine = env
        .api
        .engine()
        .await
        .map_err(|_| UnitRefusal::ReadFailed)?;
    if engine.engine != "Docker" {
        return Err(UnitRefusal::ReadFailed);
    }

    // The budget, spent before the restart so a crash still counts. The per-target ring has no
    // start-limit interval here, so only the helper-wide count applies.
    let now = env.clock.now();
    let mut budget = Budget::load(env.state_dir)?;
    let key = format!("container:{}", before.id);
    budget.check(&key, now, env.config.limits.mutations_per_hour, 0, 0)?;
    budget.record(&key, now, 0);
    budget.store(&guard, env.state_dir)?;

    let program = locate(env.inspect, Tool::Docker).ok_or(UnitRefusal::ReadFailed)?;
    let mut command = spec(program, restart_argv(&engine.endpoint, &before.id));
    command.timeout =
        SignedDuration::from_secs(i64::try_from(CONTAINER_RESTART_SECS).unwrap_or(30));
    let output = env
        .exec
        .run(command)
        .await
        .map_err(|_| UnitRefusal::RestartFailed)?;
    if output.timed_out || output.exit_code != Some(0) {
        return Err(UnitRefusal::RestartFailed);
    }

    // The container's own start time, never the command's word.
    let after_document = env.api.inspect(target).await.ok();
    let after = after_document.as_ref().and_then(seen);
    let verified = after_document.as_ref().is_some_and(running)
        && after
            .as_ref()
            .is_some_and(|a| a.id == before.id && a.started_at != before.started_at);
    let mut out = BTreeMap::new();
    out.insert(keys::OUT_RESTARTED.to_owned(), "true".to_owned());
    out.insert(keys::OUT_STARTED_BEFORE.to_owned(), before.started_at);
    out.insert(
        keys::OUT_STARTED_AFTER.to_owned(),
        after.map(|a| a.started_at).unwrap_or_default(),
    );
    out.insert(
        keys::OUT_VERIFICATION.to_owned(),
        if verified {
            keys::VERIFIED
        } else {
            keys::UNVERIFIED
        }
        .to_owned(),
    );
    Ok(out)
}
