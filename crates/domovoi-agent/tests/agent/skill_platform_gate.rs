//! The platform tier gate on skills under the privilege boundary: a blocked or unknown tier
//! refuses every skill before anything is sent to the runner, an untested one needs the owner's
//! acknowledgement, and a root agent is not affected.

#![cfg(unix)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use domovoi_agent::helper_client::HelperRelay;
use domovoi_agent::production::skill_route;
use domovoi_agent::requests::run_read_skill;
use domovoi_agent::skill_runner::{
    ExpectedDirs, PlatformGate, RouteError, RunnerRoute, SkillRoute,
};
use domovoi_config::{AgentConfig, MapEnv};
use domovoi_core::Risk;
use domovoi_core::SkillName;
use domovoi_core::helper::{HELPER_PROTOCOL, HelperRequest, HelperResponse, SkillsTierRefusal};
use domovoi_core::isolation::{PlatformRecordState, PlatformTier};
use domovoi_core::ports::ProcessOutput;
use domovoi_core::skill_runner::RunnerReply;
use domovoi_proto::messages::SkillRunnerStatus;
use domovoi_testkit::build::T0;
use domovoi_testkit::{FakeClock, FakeProcessExecutor};

use crate::common::{Fixture, install};
use crate::helper_stub::{Stub, serve};
use crate::runner_rig::{Action, FakeRunner, always, health, run_reply};
use crate::skill_runner::{Rig, ok_status, rig};

fn tier_stub(dir: &Path, record: PlatformRecordState, tier: PlatformTier) -> Stub {
    let socket = dir.join("helper.sock");
    serve(
        &socket,
        Arc::new(move |request| match request {
            HelperRequest::Groups => HelperResponse::Groups {
                enabled: Vec::new(),
                ignored: Vec::new(),
                write_opt_in: false,
                platform_tier: tier,
                platform_record: record,
                firewall_selftest: None,
            },
            _ => HelperResponse::Health {
                protocol: HELPER_PROTOCOL,
                build: "test".to_owned(),
                pid: 7,
            },
        }),
    )
}

/// A route over the rig's fake runner, in the `Ok` state, gated on the stub's tier.
fn gated(rig: &Rig, acknowledged: bool) -> Arc<RunnerRoute> {
    let socket = rig.fixture.dir.path().join("helper.sock");
    let expected = ExpectedDirs {
        skills: rig.fixture.skills(),
        packages: "/var/lib/domovoi-packages".into(),
    };
    let route = Arc::new(
        RunnerRoute::new(
            rig.runner.client(rig.fixture.clock.clone()),
            expected,
            rig.fixture.clock.clone(),
        )
        .with_platform(PlatformGate::new(HelperRelay::new(socket), acknowledged)),
    );
    route.state().set(ok_status());
    route
}

fn one_rig() -> Rig {
    rig(always(Action::Reply(RunnerReply::Run(run_reply("ran")))))
}

#[tokio::test]
async fn boundary_agent_refuses_skill_on_blocked_tier() {
    let rig = one_rig();
    let _stub = tier_stub(
        rig.fixture.dir.path(),
        PlatformRecordState::Ok,
        PlatformTier::Blocked,
    );
    // Even with the acknowledgement, and with a healthy runner.
    let route = gated(&rig, true);
    let err = route.run(&rig.skill, &rig.args).await.unwrap_err();
    assert_eq!(
        err,
        RouteError::Platform(SkillsTierRefusal::PlatformBlocked)
    );
    assert!(err.to_string().starts_with("platform_blocked:"), "{err}");
    assert_eq!(
        rig.runner.accepted.load(Ordering::SeqCst),
        0,
        "nothing sent to the runner"
    );
    assert!(rig.fixture.exec.calls().is_empty(), "nothing spawned");
}

#[tokio::test]
async fn boundary_agent_refuses_skill_when_the_tier_is_unknown() {
    let rig = one_rig();
    // No helper listens: the tier cannot be learned.
    let route = gated(&rig, true);
    let err = route.run(&rig.skill, &rig.args).await.unwrap_err();
    assert_eq!(
        err,
        RouteError::Platform(SkillsTierRefusal::PlatformBlocked)
    );
    assert_eq!(rig.runner.accepted.load(Ordering::SeqCst), 0);

    let _stub = tier_stub(
        rig.fixture.dir.path(),
        PlatformRecordState::Stale,
        PlatformTier::Untested,
    );
    let err = route.run(&rig.skill, &rig.args).await.unwrap_err();
    assert_eq!(
        err,
        RouteError::Platform(SkillsTierRefusal::PlatformBlocked)
    );
    assert_eq!(rig.runner.accepted.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn boundary_agent_needs_the_acknowledgement_on_untested_tier() {
    let rig = one_rig();
    let _stub = tier_stub(
        rig.fixture.dir.path(),
        PlatformRecordState::Ok,
        PlatformTier::Untested,
    );
    let route = gated(&rig, false);
    let err = route.run(&rig.skill, &rig.args).await.unwrap_err();
    assert_eq!(
        err,
        RouteError::Platform(SkillsTierRefusal::NeedsAcknowledgement)
    );
    assert_eq!(rig.runner.accepted.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn boundary_agent_runs_skill_on_untested_after_ack() {
    let rig = one_rig();
    let _stub = tier_stub(
        rig.fixture.dir.path(),
        PlatformRecordState::Ok,
        PlatformTier::Untested,
    );
    let route = gated(&rig, true);
    let output = route.run(&rig.skill, &rig.args).await.unwrap();
    assert_eq!(output.stdout, "ran");
    assert_eq!(rig.runner.accepted.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn platform_refusal_is_reported_in_the_runner_status() {
    let fixture = Fixture::new();
    install(&fixture.skills(), "reader", "read");
    let run_dir = fixture.dir.path().join("run");
    std::fs::create_dir_all(&run_dir).unwrap();
    let packages = Path::new("/var/lib/domovoi-packages");
    let runner = FakeRunner::start(
        &run_dir,
        always(Action::Reply(health(&fixture.skills(), packages))),
    );
    let _stub = tier_stub(
        fixture.dir.path(),
        PlatformRecordState::Ok,
        PlatformTier::Untested,
    );
    let expected = ExpectedDirs {
        skills: fixture.skills(),
        packages: packages.into(),
    };
    let build = |acknowledged| {
        RunnerRoute::new(
            runner.client(fixture.clock.clone()),
            expected.clone(),
            fixture.clock.clone(),
        )
        .with_platform(PlatformGate::new(
            HelperRelay::new(fixture.dir.path().join("helper.sock")),
            acknowledged,
        ))
    };
    assert_eq!(
        build(false).refresh().await,
        SkillRunnerStatus::Unsupported {
            reason: "platform_untested".to_owned()
        }
    );
    assert!(matches!(
        build(true).refresh().await,
        SkillRunnerStatus::Ok { .. }
    ));
}

#[tokio::test]
async fn root_agent_skills_unaffected_by_tier() {
    let clock = Arc::new(FakeClock::new(T0));
    let exec = Arc::new(FakeProcessExecutor::new());
    let text = "[agent]\nhost_name = \"nas\"\nhub_url = \"wss://hub:7421\"\n";
    let config = domovoi_config::parse::<AgentConfig>(text, &MapEnv::new())
        .unwrap()
        .0;
    // Not acknowledged, and no helper to ask: a root agent runs the skill all the same.
    assert!(!config.platform.acknowledge_untested);
    let route = skill_route(&config, exec, clock, true, false);
    assert!(matches!(route, SkillRoute::Legacy(_)));

    let fixture = Fixture::new();
    install(&fixture.skills(), "reader", "read");
    let mut ctx = fixture.ctx(vec![Risk::Read], None, Vec::new());
    ctx.skills = route;
    let name = SkillName::parse("reader").unwrap();
    let entry = ctx
        .catalog
        .get(&name)
        .unwrap()
        .entry_path()
        .to_string_lossy()
        .into_owned();
    ctx.skills = SkillRoute::Legacy(fixture.exec.clone());
    fixture.exec.expect(
        &entry,
        &["plex"],
        ProcessOutput {
            exit_code: Some(0),
            signal: None,
            stdout: "legacy".to_owned(),
            stderr: String::new(),
            truncated: false,
            timed_out: false,
            duration_ms: 1,
        },
    );
    let args = BTreeMap::from([("service".to_owned(), "plex".to_owned())]);
    let (text, _) = run_read_skill(&ctx, &name, &args).await.unwrap();
    assert_eq!(text, "legacy");
}

#[tokio::test]
async fn production_runner_route_is_gated_on_the_platform_tier() {
    // No helper socket at the default path in a test: the production route cannot learn the
    // tier, so it refuses rather than runs.
    let clock = Arc::new(FakeClock::new(T0));
    let exec = Arc::new(FakeProcessExecutor::new());
    let text = "[agent]\nhost_name = \"nas\"\nhub_url = \"wss://hub:7421\"\n";
    let config = domovoi_config::parse::<AgentConfig>(text, &MapEnv::new())
        .unwrap()
        .0;
    let SkillRoute::Runner(route) = skill_route(&config, exec, clock, false, false) else {
        panic!("not a runner route");
    };
    let rig = one_rig();
    route.state().set(ok_status());
    assert_eq!(
        route.run(&rig.skill, &rig.args).await.unwrap_err(),
        RouteError::Platform(SkillsTierRefusal::PlatformBlocked)
    );
}
