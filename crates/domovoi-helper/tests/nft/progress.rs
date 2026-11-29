//! What the helper says while the firewall self-test runs in the background, and that saying it
//! never opens the gate.

use domovoi_core::containment::{
    FirewallSelftestState, Gate, UntestedReason, gate_for, selftest_state,
};
use domovoi_helper::nft::selftest::progress::{
    clear_marker, fault_result, finish, read_marker, start_marker, state,
};
use domovoi_helper::nft::selftest::{current_key, read_result};
use domovoi_helper::nft::{apply, confirm};
use uuid::Uuid;

use super::world::{World, facts, no_sys, state as world_state, unverified};

const HOST: &str = "203.0.113.7/32";

#[test]
fn a_running_marker_alone_never_opens_the_gate() {
    let w = World::new();
    let lock = w.lock();
    let guard = lock.acquire().expect("lock");
    start_marker(&guard, w.path(), w.now()).expect("marker");
    let key = current_key("6.8.0", "nftables v1.0.9");
    assert!(read_marker(w.path()).is_some());
    assert!(read_result(w.path()).is_none());
    assert_eq!(
        gate_for(read_result(w.path()).as_ref(), &key, true),
        Gate::BlockedUntested {
            reason: UntestedReason::NeverRun
        }
    );
    assert!(matches!(
        state(w.path(), "6.8.0", w.now()),
        FirewallSelftestState::Running { .. }
    ));
}

#[test]
fn a_finished_run_clears_the_marker_and_a_failed_run_reads_as_failed_with_its_reason() {
    let w = World::new();
    let lock = w.lock();
    let guard = lock.acquire().expect("lock");
    start_marker(&guard, w.path(), w.now()).expect("marker");
    let key = current_key("6.8.0", "nftables v1.0.9");
    let fault = fault_result(key.clone(), "ip is unusable", w.now());
    finish(&guard, w.path(), &fault).expect("finish");
    assert!(read_marker(w.path()).is_none(), "the marker is gone");
    match state(w.path(), "6.8.0", w.now()) {
        FirewallSelftestState::Failed { reason, .. } => {
            assert!(reason.contains("ip is unusable"), "{reason}");
        }
        other => panic!("expected failed, got {other:?}"),
    }
    assert!(matches!(
        gate_for(read_result(w.path()).as_ref(), &key, true),
        Gate::BlockedUntested {
            reason: UntestedReason::Inconclusive
        }
    ));
    clear_marker(&guard, w.path());
}

#[test]
fn a_marker_left_by_a_dead_run_stops_counting_as_running() {
    let w = World::new();
    let lock = w.lock();
    let guard = lock.acquire().expect("lock");
    start_marker(&guard, w.path(), w.now()).expect("marker");
    w.advance(60 * 30);
    assert_eq!(
        selftest_state(None, read_marker(w.path()).as_ref(), "6.8.0", w.now()),
        FirewallSelftestState::NotStarted
    );
}

#[tokio::test]
async fn a_block_while_the_test_runs_is_refused_with_the_waiting_sentence() {
    let w = World::new();
    let lock = w.lock();
    let guard = lock.acquire().expect("lock");
    start_marker(&guard, w.path(), w.now()).expect("marker");
    drop(guard);
    let sys = no_sys();
    let guard = lock.acquire().expect("lock");
    let cx = w.cx(&guard, &sys);
    let mut f = facts(Gate::BlockedUntested {
        reason: UntestedReason::NeverRun,
    });
    f.selftest = state(w.path(), "6.8.0", w.now());
    let st = world_state(&cx, f).await;
    for refusal in [
        apply::apply(&cx, &st, Uuid::from_u128(1), HOST, 600, Some(&unverified()))
            .await
            .expect_err("blocked"),
        confirm::confirm(&cx, &st, Uuid::from_u128(1), HOST, 600, Some(&unverified()))
            .await
            .expect_err("blocked"),
    ] {
        assert!(
            refusal.detail.contains(
                "the firewall self-test has not finished yet (running since 00:00 UTC, usually about 2 minutes)"
            ),
            "{}",
            refusal.detail
        );
    }
}
