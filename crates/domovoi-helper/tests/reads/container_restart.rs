//! `docker.write`: the container restart, its gate, its rules, its budget and its one argv.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use domovoi_config::{HelperConfig, parse_helper};
use domovoi_core::helper::read::{ContainerRef, ContainerWire, DockerEngineInfo, EventWire};
use domovoi_core::helper::{HelperGroup, HelperRequest, HelperResponse, UnavailableReason};
use domovoi_core::ports::{DockerReadApi, DockerReadError};
use domovoi_helper::docker_write::{RestartEnv, restart, restart_argv};
use domovoi_testkit::{FakeClock, FakeHostInspect, FakeProcessExecutor};
use jiff::Timestamp;
use serde_json::{Value, json};

use crate::support::{ask, clock, context, exited, healthy, ok, tool_facts};

const ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const SOCKET: &str = "/var/run/docker.sock";

/// An engine that answers `inspect` from a queue, so the container can look different after the
/// restart, and refuses everything else.
struct Engine {
    inspects: Mutex<Vec<Result<Value, DockerReadError>>>,
    info: DockerEngineInfo,
}

impl Engine {
    fn docker(inspects: Vec<Result<Value, DockerReadError>>) -> Arc<Self> {
        Arc::new(Self {
            inspects: Mutex::new(inspects),
            info: DockerEngineInfo {
                engine: "Docker".to_owned(),
                endpoint: SOCKET.to_owned(),
            },
        })
    }
}

#[async_trait]
impl DockerReadApi for Engine {
    async fn engine(&self) -> Result<DockerEngineInfo, DockerReadError> {
        Ok(self.info.clone())
    }

    async fn list(&self) -> Result<Vec<ContainerWire>, DockerReadError> {
        Err(DockerReadError::Refused)
    }

    async fn events(&self, _: Timestamp, _: Timestamp) -> Result<Vec<EventWire>, DockerReadError> {
        Err(DockerReadError::Refused)
    }

    async fn inspect(&self, _: &ContainerRef) -> Result<Value, DockerReadError> {
        let mut queue = self.inspects.lock().expect("lock");
        if queue.len() > 1 {
            queue.remove(0)
        } else {
            queue
                .first()
                .cloned()
                .unwrap_or(Err(DockerReadError::NotFound))
        }
    }

    async fn logs(&self, _: &ContainerRef, _: u16) -> Result<String, DockerReadError> {
        Err(DockerReadError::Refused)
    }
}

fn document(name: &str, started: &str, running: bool) -> Result<Value, DockerReadError> {
    Ok(json!({
        "Id": ID,
        "Name": format!("/{name}"),
        "State": { "Running": running, "StartedAt": started },
    }))
}

fn config(toml: &str) -> HelperConfig {
    parse_helper(toml)
        .map(|(config, _)| config)
        .expect("config")
}

fn docker_ok() -> Arc<FakeProcessExecutor> {
    let exec = Arc::new(FakeProcessExecutor::new());
    exec.expect("/usr/bin/docker", &restart_args(), ok(""));
    exec
}

fn restart_args() -> Vec<&'static str> {
    vec![
        "--host",
        "unix:///var/run/docker.sock",
        "restart",
        "--time",
        "10",
        "--",
        ID,
    ]
}

/// A host with the `docker` program installed at its first candidate.
fn host() -> FakeHostInspect {
    FakeHostInspect::new().path("/usr/bin/docker", tool_facts())
}

struct World {
    dir: tempfile::TempDir,
    clock: FakeClock,
    inspect: FakeHostInspect,
}

fn world() -> World {
    let dir = tempfile::tempdir().expect("dir");
    std::fs::write(dir.path().join("state.lock"), "").expect("lock file");
    World {
        dir,
        clock: FakeClock::new("2026-05-01T12:00:00Z".parse().expect("time")),
        inspect: host(),
    }
}

async fn run(
    w: &World,
    api: &Engine,
    exec: &FakeProcessExecutor,
    toml: &str,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let config = config(toml);
    let env = RestartEnv {
        api,
        exec,
        inspect: &w.inspect,
        clock: &w.clock,
        state_dir: w.dir.path(),
        config: &config,
    };
    restart(&env, &ContainerRef::parse(ID).expect("id"))
        .await
        .map_err(|refusal| refusal.token().to_owned())
}

const ALLOWED: &str = "[limits]\nmutations_per_hour = 5\n[docker]\nwrite_containers = [\"web\"]\n";
/// The same limits with no `[docker]` section: an empty allowlist.
const NO_LIST: &str = "[limits]\nmutations_per_hour = 5\n";

#[tokio::test]
async fn a_container_restart_runs_one_docker_argv_and_checks_the_new_start() {
    let w = world();
    let api = Engine::docker(vec![
        document("web", "2026-05-01T10:00:00Z", true),
        document("web", "2026-05-01T12:00:01Z", true),
    ]);
    let exec = docker_ok();
    let out = run(&w, &api, &exec, ALLOWED).await.expect("restarted");
    assert_eq!(out["restarted"], "true");
    assert_eq!(out["verification"], "verified");
    assert_eq!(out["started_at_before"], "2026-05-01T10:00:00Z");
    assert_eq!(out["started_at_after"], "2026-05-01T12:00:01Z");
    let calls = exec.calls();
    assert_eq!(calls.len(), 1, "one process and nothing else");
    assert_eq!(calls[0].program, "/usr/bin/docker");
    assert_eq!(calls[0].args, restart_args());
    assert_eq!(calls[0].args, restart_argv(SOCKET, ID));
    assert!(calls[0].env.is_empty() && calls[0].stdin.is_none());
}

#[tokio::test]
async fn a_restart_that_leaves_the_start_time_alone_is_unverified() {
    let w = world();
    let api = Engine::docker(vec![document("web", "2026-05-01T10:00:00Z", true)]);
    let out = run(&w, &api, &docker_ok(), ALLOWED)
        .await
        .expect("restarted");
    assert_eq!(out["verification"], "unverified");
}

#[tokio::test]
async fn a_container_that_does_not_exist_is_refused_and_nothing_runs() {
    let w = world();
    let api = Engine::docker(vec![Err(DockerReadError::NotFound)]);
    let exec = docker_ok();
    assert_eq!(
        run(&w, &api, &exec, ALLOWED).await,
        Err("target_not_found".to_owned())
    );
    assert!(exec.calls().is_empty());
}

#[tokio::test]
async fn a_protected_container_is_refused_by_name_and_by_id() {
    for protected in ["web", ID] {
        let w = world();
        let api = Engine::docker(vec![document("web", "2026-05-01T10:00:00Z", true)]);
        let exec = docker_ok();
        let toml = format!("{ALLOWED}[safety]\nprotected_containers = [\"{protected}\"]\n");
        assert_eq!(
            run(&w, &api, &exec, &toml).await,
            Err("target_protected".to_owned()),
            "{protected}"
        );
        assert!(exec.calls().is_empty());
    }
}

#[tokio::test]
async fn docker_write_with_empty_allowlist_restarts_nothing() {
    let w = world();
    let api = Engine::docker(vec![document("web", "2026-05-01T10:00:00Z", true)]);
    let exec = docker_ok();
    for toml in [
        NO_LIST,
        &format!("{NO_LIST}[docker]\nwrite_containers = []\n"),
    ] {
        assert_eq!(
            run(&w, &api, &exec, toml).await,
            Err("target_not_allowlisted".to_owned())
        );
    }
    assert!(exec.calls().is_empty());
}

#[tokio::test]
async fn docker_write_restarts_only_listed_container() {
    let w = world();
    let api = Engine::docker(vec![document("web", "2026-05-01T10:00:00Z", true)]);
    let exec = docker_ok();
    let other = format!("{NO_LIST}[docker]\nwrite_containers = [\"db\"]\n");
    assert_eq!(
        run(&w, &api, &exec, &other).await,
        Err("target_not_allowlisted".to_owned())
    );
    assert!(exec.calls().is_empty());
    assert!(run(&w, &api, &exec, ALLOWED).await.is_ok());
}

#[tokio::test]
async fn protected_container_refused_even_when_listed() {
    let w = world();
    let api = Engine::docker(vec![document("web", "2026-05-01T10:00:00Z", true)]);
    let exec = docker_ok();
    let toml = format!("{ALLOWED}[safety]\nprotected_containers = [\"web\"]\n");
    assert_eq!(
        run(&w, &api, &exec, &toml).await,
        Err("target_protected".to_owned())
    );
    assert!(exec.calls().is_empty());
}

#[tokio::test]
async fn the_hourly_write_budget_is_shared_and_spent_before_the_restart() {
    let w = world();
    let api = Engine::docker(vec![document("web", "2026-05-01T10:00:00Z", true)]);
    let exec = docker_ok();
    // A fresh install accepts no write.
    assert_eq!(
        run(&w, &api, &exec, "[docker]\nwrite_containers = [\"web\"]\n").await,
        Err("restart_budget_exhausted".to_owned())
    );
    assert!(exec.calls().is_empty());
    // One an hour: the first goes, the second waits.
    let one = "[limits]\nmutations_per_hour = 1\n[docker]\nwrite_containers = [\"web\"]\n";
    assert!(run(&w, &api, &exec, one).await.is_ok());
    assert_eq!(
        run(&w, &api, &exec, one).await,
        Err("restart_budget_exhausted".to_owned())
    );
    assert_eq!(exec.calls().len(), 1);
}

#[tokio::test]
async fn an_engine_that_is_not_docker_is_refused_and_nothing_runs() {
    let w = world();
    let api = Arc::new(Engine {
        inspects: Mutex::new(vec![document("web", "2026-05-01T10:00:00Z", true)]),
        info: DockerEngineInfo {
            engine: "Podman".to_owned(),
            endpoint: "/run/podman/podman.sock".to_owned(),
        },
    });
    let exec = docker_ok();
    assert_eq!(
        run(&w, &api, &exec, ALLOWED).await,
        Err("read_failed".to_owned())
    );
    assert!(exec.calls().is_empty());
}

#[tokio::test]
async fn a_failing_docker_command_is_restart_failed() {
    let w = world();
    let api = Engine::docker(vec![document("web", "2026-05-01T10:00:00Z", true)]);
    let exec = Arc::new(FakeProcessExecutor::new());
    exec.expect("/usr/bin/docker", &restart_args(), exited(1, "", "boom"));
    assert_eq!(
        run(&w, &api, &exec, ALLOWED).await,
        Err("restart_failed".to_owned())
    );
}

fn request() -> HelperRequest {
    HelperRequest::ContainerRestart {
        container: ContainerRef::parse(ID).expect("id"),
    }
}

#[tokio::test]
async fn a_container_restart_is_gated_before_any_program_runs() {
    let exec = Arc::new(FakeProcessExecutor::new());
    // A fresh install has no write group.
    let fresh = context(
        healthy(&domovoi_core::identity::HostDirs::default()),
        "",
        clock(),
        exec.clone(),
    );
    assert_eq!(
        ask(&fresh, request()).await,
        HelperResponse::Unavailable {
            group: HelperGroup::DockerWrite,
            reason: UnavailableReason::GroupDisabled
        }
    );
    // The group is named but there is no platform record for this kernel: blocked. The group
    // `systemd.write` does not open it.
    for groups in ["docker.write", "systemd.write"] {
        let named = context(
            healthy(&domovoi_core::identity::HostDirs::default()),
            &format!("groups = [\"{groups}\"]\n"),
            clock(),
            exec.clone(),
        );
        let expected = if groups == "docker.write" {
            UnavailableReason::PlatformBlocked
        } else {
            UnavailableReason::GroupDisabled
        };
        assert_eq!(
            ask(&named, request()).await,
            HelperResponse::Unavailable {
                group: HelperGroup::DockerWrite,
                reason: expected
            },
            "{groups}"
        );
    }
    assert!(exec.calls().is_empty());
}
