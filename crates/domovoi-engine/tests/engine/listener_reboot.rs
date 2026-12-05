//! A server reboots and its listeners come back over minutes. Replayed from tyron on
//! 2026-12-05: nmbd bound to every Docker bridge again only once Docker was up, and the agent
//! reported 53 listeners gone that only the first-run list knew. That opened 53 incidents; it
//! must open none.

use domovoi_core::first_scan::{FIRST_RUN_AUTHOR, FIRST_RUN_NOTE};
use domovoi_core::{
    AckRule, AckRuleId, CheckKey, HostId, IncidentStatus, Severity, Signal, SignalClass,
    SourceKind, TargetKey, TargetPattern,
};
use domovoi_engine::EnginePolicy;
use domovoi_engine::manager::{Command, Write};
use domovoi_testkit::build::at;
use jiff::SignedDuration;

use crate::harness::Sim;

/// The listeners tyron reported gone: nmbd's two NetBIOS ports on 26 bridges, and seerr.
fn reboot_listeners() -> Vec<String> {
    let mut out: Vec<String> = (17..43)
        .flat_map(|net| [137, 138].map(|port| format!("172.{net}.0.1:{port}/udp")))
        .collect();
    out.push("0.0.0.0:5055/tcp".to_owned());
    out
}

fn found_on_first_run(host: HostId, listener: &str) -> AckRule {
    AckRule {
        id: AckRuleId::new(),
        host: Some(host),
        check: CheckKey::parse("security.new_port").unwrap(),
        target_pattern: Some(TargetPattern::parse(listener).unwrap()),
        predicates: Vec::new(),
        note: FIRST_RUN_NOTE.to_owned(),
        expires_at: None,
        created_at: Some(at(-86_400)),
        created_by: Some(FIRST_RUN_AUTHOR.to_owned()),
    }
}

fn gone(host: HostId, listener: &str, secs: i64) -> Signal {
    Signal::firing(
        SourceKind::Agent,
        host,
        CheckKey::parse("security.listener_gone").unwrap(),
        Some(TargetKey::parse(listener).unwrap()),
        Severity::Warning,
        format!("expected listener {listener} is gone"),
        at(secs),
    )
    .with_class(SignalClass::Immediate)
}

fn back(host: HostId, listener: &str, secs: i64) -> Signal {
    Signal::resolved(
        SourceKind::Agent,
        host,
        CheckKey::parse("security.listener_gone").unwrap(),
        Some(TargetKey::parse(listener).unwrap()),
        format!("listener {listener} is back"),
        at(secs),
    )
    .with_class(SignalClass::Immediate)
}

fn policy() -> EnginePolicy {
    EnginePolicy {
        burst_window: Some(SignedDuration::from_mins(10)),
        ..EnginePolicy::default()
    }
}

#[test]
fn a_reboot_of_listeners_only_the_first_run_knew_opens_nothing() {
    let mut sim = Sim::new(policy());
    let tyron = HostId::new();
    let listeners = reboot_listeners();
    assert_eq!(listeners.len(), 53);
    sim.state
        .acks
        .extend(listeners.iter().map(|l| found_on_first_run(tyron, l)));

    let batch = listeners.iter().map(|l| gone(tyron, l, 0)).collect();
    let decision = sim.run(Command::Ingest(batch), 0);
    assert!(decision.events.is_empty(), "nobody is told");
    assert!(sim.state.active.is_empty(), "no incident at all");
    let stored = decision
        .writes
        .iter()
        .filter(|w| matches!(w, Write::InsertSignal(s, None) if s.evidence().get("not_raised").is_some()))
        .count();
    assert_eq!(stored, 53, "each is kept, with why it raised nothing");

    // The listeners come back: nothing to close, still nothing said.
    let batch = listeners.iter().map(|l| back(tyron, l, 600)).collect();
    let decision = sim.run(Command::Ingest(batch), 600);
    assert!(decision.events.is_empty());
    assert!(sim.state.active.is_empty());
}

#[test]
fn a_reviewed_listener_that_goes_opens_one_incident_and_its_return_closes_it() {
    let mut sim = Sim::new(policy());
    let tyron = HostId::new();
    let listeners = reboot_listeners();
    sim.state
        .acks
        .extend(listeners.iter().map(|l| found_on_first_run(tyron, l)));
    // The owner reviewed seerr's entry: that one is expected.
    let seerr = "0.0.0.0:5055/tcp";
    let reviewed = sim
        .state
        .acks
        .iter_mut()
        .find(|r| r.target_pattern.as_ref().is_some_and(|p| p.names(seerr)))
        .unwrap();
    reviewed.note = "seerr, expected".to_owned();

    let batch = listeners.iter().map(|l| gone(tyron, l, 0)).collect();
    sim.run(Command::Ingest(batch), 0);
    let incident = sim.only_active();
    assert_eq!(incident.target().unwrap().as_str(), seerr);
    assert_eq!(incident.status(), IncidentStatus::Open);

    sim.run(Command::Ingest(vec![back(tyron, seerr, 300)]), 300);
    assert!(
        sim.state.active.is_empty(),
        "the listener is back, so the incident resolved"
    );
}
