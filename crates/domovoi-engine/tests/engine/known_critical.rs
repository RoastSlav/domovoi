//! A known condition made for a warning never silences a critical.

use domovoi_core::{AckRule, AckRuleId, CheckKey, HostId, Severity};
use domovoi_engine::EnginePolicy;
use domovoi_engine::manager::Write;

use crate::harness::{Sig, Sim};

fn rule(host: HostId) -> AckRule {
    AckRule {
        id: AckRuleId::new(),
        host: Some(host),
        check: CheckKey::parse("disk.free").unwrap(),
        target_pattern: None,
        predicates: Vec::new(),
        note: "dismissed a warning".to_owned(),
        expires_at: None,
        created_at: None,
        created_by: None,
    }
}

#[test]
fn a_known_condition_for_a_warning_does_not_silence_a_later_critical() {
    let mut sim = Sim::new(EnginePolicy::default());
    let host = HostId::new();
    sim.state.acks.push(rule(host));
    let warning = Sig::new(host, "disk.free", Some("/")).immediate();
    let quiet = sim.ingest(warning.firing(0), 0);
    assert!(
        quiet.events.iter().all(|e| !e.notify),
        "the warning stays quiet"
    );

    let critical = Sig::new(host, "disk.free", Some("/"))
        .immediate()
        .severity(Severity::Critical);
    let loud = sim.ingest(critical.firing(10), 10);
    assert!(!loud.events.is_empty());
    assert!(
        loud.events.iter().all(|e| e.notify),
        "a critical is sent although a known condition covers the target"
    );
    assert!(loud.writes.iter().any(|w| matches!(
        w,
        Write::Timeline(t) if t.kind == "known_condition.not_applied"
            && t.summary.contains("covered by known condition")
    )));
}

#[test]
fn a_new_critical_is_sent_when_a_known_condition_covers_its_target() {
    let mut sim = Sim::new(EnginePolicy::default());
    let host = HostId::new();
    sim.state.acks.push(rule(host));
    let critical = Sig::new(host, "disk.free", Some("/"))
        .immediate()
        .severity(Severity::Critical);
    let decision = sim.ingest(critical.firing(0), 0);
    assert!(decision.events.iter().all(|e| e.notify));
    assert!(!decision.events.is_empty());
}
