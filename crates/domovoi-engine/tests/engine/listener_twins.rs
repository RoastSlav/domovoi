//! A listener on every IPv4 and every IPv6 address is one finding, new or gone.

use domovoi_core::{AckRule, AckRuleId, CheckKey, HostId, Incident, IncidentStatus};
use domovoi_engine::EnginePolicy;
use domovoi_engine::manager::{Command, Write};

use crate::harness::{Sig, Sim};

fn rule_for(host: HostId, check: &str, target: &str) -> AckRule {
    AckRule {
        id: AckRuleId::new(),
        host: Some(host),
        check: CheckKey::parse(check).unwrap(),
        target_pattern: Some(domovoi_core::TargetPattern::parse(target).unwrap()),
        predicates: Vec::new(),
        note: "expected".to_owned(),
        expires_at: None,
        created_at: None,
        created_by: None,
    }
}

#[test]
fn a_new_listener_on_both_address_families_opens_one_incident() {
    let mut sim = Sim::new(EnginePolicy::default());
    let host = HostId::new();
    let v4 = Sig::new(host, "security.new_port", Some("0.0.0.0:9090/tcp")).immediate();
    let v6 = Sig::new(host, "security.new_port", Some("[::]:9090/tcp")).immediate();
    sim.run(Command::Ingest(vec![v4.firing(0), v6.firing(0)]), 0);
    sim.run(Command::Ingest(vec![v4.firing(60), v6.firing(60)]), 60);
    let incident = sim.only_active();
    assert_eq!(incident.target().unwrap().as_str(), "0.0.0.0:9090/tcp");
    assert_eq!(incident.status(), IncidentStatus::Open);

    // Another port, or a specific address, is still its own finding.
    let other = Sig::new(host, "security.new_port", Some("[::]:9100/tcp")).immediate();
    let lan = Sig::new(host, "security.new_port", Some("192.168.1.5:9090/tcp")).immediate();
    sim.run(
        Command::Ingest(vec![other.firing(120), lan.firing(120)]),
        120,
    );
    assert_eq!(sim.state.active.len(), 3);
}

#[test]
fn a_listener_gone_from_both_address_families_opens_one_incident() {
    let mut sim = Sim::new(EnginePolicy::default());
    let host = HostId::new();
    // Only the IPv4 listener was accepted; the rule covers its twin too.
    sim.state
        .acks
        .push(rule_for(host, "security.new_port", "0.0.0.0:3000/tcp"));
    let v4 = Sig::new(host, "security.listener_gone", Some("0.0.0.0:3000/tcp")).immediate();
    let v6 = Sig::new(host, "security.listener_gone", Some("[::]:3000/tcp")).immediate();
    sim.run(Command::Ingest(vec![v6.firing(0), v4.firing(0)]), 0);
    let incident = sim.only_active();
    assert_eq!(incident.target().unwrap().as_str(), "[::]:3000/tcp");
}

#[test]
fn a_rule_for_one_address_family_covers_the_twin_listener() {
    let mut sim = Sim::new(EnginePolicy::default());
    let host = HostId::new();
    sim.state
        .acks
        .push(rule_for(host, "security.new_port", "[::]:22/tcp"));
    let v4 = Sig::new(host, "security.new_port", Some("0.0.0.0:22/tcp")).immediate();
    let decision = sim.ingest(v4.firing(0), 0);
    assert!(
        matches!(decision.writes.as_slice(), [Write::InsertSignal(_, None)]),
        "stored as expected: {:?}",
        decision.writes
    );
    assert!(sim.state.active.is_empty());
}

/// An open incident for `signal`, as one opened before twins were joined.
fn open_incident(signal: &domovoi_core::Signal, policy: &EnginePolicy) -> Incident {
    let mut incident = Incident::new_pending(signal, signal.observed_at());
    domovoi_core::apply(
        &mut incident,
        domovoi_core::IncidentEvent::Firing {
            severity: signal.severity(),
            class: signal.class(),
            observed_at: signal.observed_at(),
            value: None,
        },
        &policy.incident,
        signal.observed_at(),
    )
    .unwrap();
    incident
}

#[test]
fn twins_open_as_two_incidents_become_one_kept_in_the_older() {
    let mut sim = Sim::new(EnginePolicy::default());
    let host = HostId::new();
    let v4 = Sig::new(host, "security.new_port", Some("0.0.0.0:9633/tcp")).immediate();
    let v6 = Sig::new(host, "security.new_port", Some("[::]:9633/tcp")).immediate();
    let older = open_incident(&v6.firing(0), &sim.policy);
    let newer = open_incident(&v4.firing(5), &sim.policy);
    assert_eq!(older.status(), IncidentStatus::Open);
    sim.state.active.push(std::sync::Arc::new(older.clone()));
    sim.state.active.push(std::sync::Arc::new(newer.clone()));

    let decision = sim.ingest(v4.firing(60), 60);
    let kept = sim.only_active();
    assert_eq!(kept.id(), older.id(), "the older incident stays");
    assert!(kept.is_member(&newer.fingerprint()));
    let closed = sim.state.resolved.get(&newer.fingerprint()).unwrap();
    assert_eq!(
        closed.status(),
        IncidentStatus::Resolved,
        "{:?}",
        decision.writes
    );

    // Later signals of either twin go to the kept incident only.
    sim.run(Command::Ingest(vec![v4.firing(120), v6.firing(120)]), 120);
    assert_eq!(sim.only_active().id(), older.id());
}
