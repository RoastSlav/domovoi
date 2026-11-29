use domovoi_core::helper::read::{DiskEntry, DiskRoot, ReadToken};
use domovoi_core::helper::{HelperGroup, HelperRequest, HelperResponse, UnavailableReason};
use domovoi_core::identity::{HostDirs, PathFacts, PathKind};
use domovoi_helper::reads::tools::disk::du_args;
use domovoi_testkit::FakeProcessExecutor;
use std::sync::Arc;

use crate::support::{ask, clock, context, exited, facts, healthy, ok};

const DU: &str = "/usr/bin/du";

fn du_answer(
    exec: &FakeProcessExecutor,
    root: DiskRoot,
    output: domovoi_core::ports::ProcessOutput,
) {
    let args = du_args(root);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    exec.expect(DU, &args, output);
}

fn plain_dir() -> PathFacts {
    facts(PathKind::Dir, 0o755, 0)
}

fn request(root: DiskRoot) -> HelperRequest {
    HelperRequest::DiskUsage { root }
}

#[tokio::test]
async fn the_biggest_directories_under_a_root_are_listed_without_the_roots_own_total() {
    let inspect = healthy(&HostDirs::default()).path("/var/log", plain_dir());
    let exec = Arc::new(FakeProcessExecutor::new());
    du_answer(
        &exec,
        DiskRoot::VarLog,
        ok("100\t/var/log/apt\x00900\t/var/log\x00700\t/var/log/journal\x00"),
    );
    let ctx = context(inspect, "", clock(), exec);
    let HelperResponse::DiskUsage { entries, truncated } =
        ask(&ctx, request(DiskRoot::VarLog)).await
    else {
        panic!("expected a disk usage answer");
    };
    assert!(!truncated);
    assert_eq!(
        entries,
        [
            DiskEntry {
                path: "/var/log/journal".to_owned(),
                bytes: 700
            },
            DiskEntry {
                path: "/var/log/apt".to_owned(),
                bytes: 100
            },
        ]
    );
}

#[tokio::test]
async fn a_nonzero_exit_that_still_printed_sizes_answers() {
    let inspect = healthy(&HostDirs::default()).path("/var/log", plain_dir());
    let exec = Arc::new(FakeProcessExecutor::new());
    du_answer(
        &exec,
        DiskRoot::VarLog,
        exited(1, "5\t/var/log/a\x00", "du: cannot read directory"),
    );
    let ctx = context(inspect, "", clock(), exec);
    let answer = ask(&ctx, request(DiskRoot::VarLog)).await;
    assert!(matches!(answer, HelperResponse::DiskUsage { ref entries, .. } if entries.len() == 1));
}

#[tokio::test]
async fn a_root_that_is_a_symlink_is_never_read() {
    let link = PathFacts {
        symlink: true,
        ..plain_dir()
    };
    let inspect = healthy(&HostDirs::default()).path("/home", link);
    let exec = Arc::new(FakeProcessExecutor::new());
    let ctx = context(inspect, "", clock(), exec.clone());
    let answer = ask(&ctx, request(DiskRoot::Home)).await;
    assert!(matches!(
        answer,
        HelperResponse::ReadFailed {
            token: ReadToken::DeviceNotAllowed,
            ..
        }
    ));
    assert!(exec.calls().is_empty(), "du must not run on a link");
}

#[tokio::test]
async fn a_root_that_does_not_exist_says_so_in_plain_words() {
    let inspect = healthy(&HostDirs::default());
    let ctx = context(inspect, "", clock(), Arc::new(FakeProcessExecutor::new()));
    let answer = ask(&ctx, request(DiskRoot::VarLibDocker)).await;
    let HelperResponse::ReadFailed { token, detail, .. } = answer else {
        panic!("expected a failure");
    };
    assert_eq!(token, ReadToken::TargetNotFound);
    assert!(detail.is_some_and(|d| d.contains("does not exist")));
}

#[tokio::test]
async fn a_home_the_service_unit_hides_is_reported_not_shown_as_empty() {
    let hidden = facts(PathKind::Dir, 0, 0);
    let inspect = healthy(&HostDirs::default()).path("/home", hidden);
    let ctx = context(inspect, "", clock(), Arc::new(FakeProcessExecutor::new()));
    let answer = ask(&ctx, request(DiskRoot::Home)).await;
    let HelperResponse::ReadFailed { token, detail, .. } = answer else {
        panic!("expected a failure");
    };
    assert_eq!(token, ReadToken::CommandFailed);
    assert!(detail.is_some_and(|d| d.contains("ProtectHome")));
}

#[tokio::test]
async fn the_read_is_refused_when_the_group_is_not_enabled() {
    let inspect = healthy(&HostDirs::default()).path("/var/log", plain_dir());
    let ctx = context(
        inspect,
        "groups = [\"smart.read\"]\n",
        clock(),
        Arc::new(FakeProcessExecutor::new()),
    );
    let answer = ask(&ctx, request(DiskRoot::VarLog)).await;
    assert_eq!(
        answer,
        HelperResponse::Unavailable {
            group: HelperGroup::DiskRead,
            reason: UnavailableReason::GroupDisabled
        }
    );
}
