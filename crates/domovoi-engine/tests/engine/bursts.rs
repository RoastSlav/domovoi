//! Problems that start together on one host are one incident: who joins a burst, when a
//! member counts and what is said about it.

use domovoi_core::{AckRule, AckRuleId, CheckKey, HostId, IncidentStatus, Severity, UserId};
use domovoi_engine::manager::Command;
use domovoi_engine::{EnginePolicy, EventKind};
use jiff::SignedDuration;

use crate::harness::{Sig, Sim, kinds};

fn bursty() -> EnginePolicy {
    EnginePolicy {
        burst_window: Some(SignedDuration::from_mins(10)),
        ..EnginePolicy::default()
    }
}

fn expected_listener(host: HostId, target: &str) -> AckRule {
    AckRule {
        id: AckRuleId::new(),
        host: Some(host),
        check: CheckKey::parse("security.new_port").unwrap(),
        target_pattern: Some(domovoi_core::TargetPattern::parse(target).unwrap()),
        predicates: Vec::new(),
        note: "expected".to_owned(),
        expires_at: None,
        created_at: None,
        created_by: None,
    }
}

fn grouped(kinds: &[EventKind]) -> Vec<String> {
    kinds
        .iter()
        .filter_map(|k| match k {
            EventKind::IncidentGrouped { summary } => Some(summary.clone()),
            _ => None,
        })
        .collect()
}

/// A unit that opened an incident at 0 and 60 seconds on `host`.
fn opened(sim: &mut Sim, host: HostId) -> Sig {
    let cdi = Sig::new(host, "unit.failed", Some("nvidia-cdi-refresh.service"));
    sim.ingest(cdi.firing(0), 0);
    sim.ingest(cdi.firing(60), 60);
    assert_eq!(sim.only_active().status(), IncidentStatus::Open);
    cdi
}

#[test]
fn problems_that_start_together_on_one_host_are_one_incident() {
    let mut sim = Sim::new(bursty());
    let host = HostId::new();
    opened(&mut sim, host);
    let plex = Sig::new(host, "unit.failed", Some("plexmediaserver.service"));
    let first = sim.ingest(plex.firing(90), 90);
    assert!(
        first.events.is_empty(),
        "not counted yet: {:?}",
        kinds(&first)
    );
    let second = sim.ingest(plex.firing(150), 150);
    assert_eq!(grouped(&kinds(&second)), ["unit.failed firing"]);
    assert!(kinds(&second).contains(&EventKind::TriageRequested));
    assert_eq!(sim.state.active.len(), 1, "one incident");
    // Once it counts, it is an ordinary member: its firings only fold.
    let third = sim.ingest(plex.firing(210), 210);
    assert!(grouped(&kinds(&third)).is_empty());
    assert_eq!(sim.state.active.len(), 1);
}

#[test]
fn two_one_off_blips_never_open_an_incident_between_them() {
    let mut sim = Sim::new(bursty());
    let host = HostId::new();
    let cpu = Sig::new(host, "cpu.load", None);
    let mem = Sig::new(host, "mem.used", None);
    let mut said = Vec::new();
    said.extend(kinds(&sim.ingest(cpu.firing(0), 0)));
    said.extend(kinds(&sim.ingest(mem.firing(30), 30)));
    said.extend(kinds(&sim.ingest(cpu.resolved(60), 60)));
    said.extend(kinds(&sim.ingest(mem.resolved(90), 90)));
    assert!(said.is_empty(), "{said:?}");
    assert!(sim.state.active.is_empty(), "{:#?}", sim.state.active);
}

#[test]
fn a_member_that_clears_before_it_counts_is_dropped_as_a_flap() {
    let mut sim = Sim::new(bursty());
    let host = HostId::new();
    opened(&mut sim, host);
    let link = Sig::new(host, "net.link", Some("eth0"));
    let blip = Sig::new(host, "net.link", Some("eth0"));
    sim.ingest(link.firing(90), 90);
    let cleared = sim.run(Command::Ingest(vec![blip.resolved(100)]), 100);
    assert!(cleared.events.is_empty(), "{:?}", kinds(&cleared));
    assert_eq!(cleared.flaps, 1);
    let incident = sim.only_active();
    assert!(!incident.is_member(&link.firing(0).fingerprint()));
    assert_eq!(incident.status(), IncidentStatus::Open);
}

#[test]
fn a_problem_after_the_burst_has_settled_opens_its_own_incident() {
    let mut sim = Sim::new(bursty());
    let host = HostId::new();
    opened(&mut sim, host);
    // Eleven quiet minutes after the incident opened: a burst of its own.
    let disk = Sig::new(host, "disk.free", Some("/")).immediate();
    sim.ingest(disk.firing(60 + 11 * 60), 60 + 11 * 60);
    assert_eq!(sim.state.active.len(), 2);
}

#[test]
fn a_burst_that_keeps_gathering_stops_after_three_windows() {
    let mut sim = Sim::new(bursty());
    let host = HostId::new();
    opened(&mut sim, host);
    // A new problem every nine minutes keeps the burst going, up to 30 minutes from opening.
    for (n, mins) in [9, 18, 27].into_iter().enumerate() {
        let target = ["a.service", "b.service", "c.service"][n];
        let sig = Sig::new(host, "unit.failed", Some(target)).immediate();
        sim.ingest(sig.firing(mins * 60), mins * 60);
        assert_eq!(sim.state.active.len(), 1, "joined at {mins}m");
    }
    let late = Sig::new(host, "unit.failed", Some("d.service")).immediate();
    sim.ingest(late.firing(36 * 60), 36 * 60);
    assert_eq!(sim.state.active.len(), 2, "past the burst's span");
}

#[test]
fn security_events_other_hosts_and_handled_incidents_stay_apart() {
    let mut sim = Sim::new(bursty());
    let host = HostId::new();
    opened(&mut sim, host);
    let id = sim.only_active().id();
    // A login is a question of its own, whatever else is going on.
    let login = Sig::new(host, "security.ssh_login", Some("root@203.0.113.9")).immediate();
    sim.ingest(login.firing(90), 90);
    assert_eq!(sim.state.active.len(), 2);
    // Another host is another burst.
    let elsewhere = Sig::new(HostId::new(), "unit.failed", Some("x.service")).immediate();
    sim.ingest(elsewhere.firing(95), 95);
    assert_eq!(sim.state.active.len(), 3);
    // A new problem does not hide under an incident a person acknowledged.
    sim.run(
        Command::Ack {
            incident: id,
            by: UserId::new(),
        },
        100,
    );
    let next = Sig::new(host, "unit.failed", Some("y.service")).immediate();
    sim.ingest(next.firing(110), 110);
    assert_eq!(sim.state.active.len(), 4);
}

#[test]
fn gone_listeners_gather_among_themselves_in_one_line() {
    let mut sim = Sim::new(bursty());
    let host = HostId::new();
    opened(&mut sim, host);
    let ports = ["0.0.0.0:1901/udp", "0.0.0.0:32410/udp", "0.0.0.0:32412/udp"];
    for port in ports {
        sim.state.acks.push(expected_listener(host, port));
    }
    // Nobody said this one was expected: it does not join anything either.
    let unexpected = "0.0.0.0:5353/udp";
    let gone = |port: &'static str| {
        Sig::new(host, "security.listener_gone", Some(port))
            .immediate()
            .firing(120)
    };
    let mut batch: Vec<_> = ports.iter().map(|p| gone(p)).collect();
    batch.push(gone(unexpected));
    let decision = sim.run(Command::Ingest(batch), 120);
    // The unit's incident and one for the listeners.
    assert_eq!(sim.state.active.len(), 2, "{:#?}", sim.state.active);
    let listeners = sim
        .state
        .active
        .iter()
        .find(|i| i.check().as_str() == "security.listener_gone")
        .unwrap();
    assert_eq!(listeners.related().count(), 2);
    let lines = grouped(&kinds(&decision));
    assert_eq!(
        lines,
        ["security.listener_gone firing; security.listener_gone firing"],
        "the two that joined are one line"
    );
}

#[test]
fn a_critical_member_raises_the_incident_once_it_counts() {
    let mut sim = Sim::new(bursty());
    let host = HostId::new();
    opened(&mut sim, host);
    let exporter = Sig::new(host, "container.expected_down", Some("plex-exporter"))
        .severity(Severity::Critical);
    sim.ingest(exporter.firing(90), 90);
    assert_eq!(sim.only_active().severity(), Severity::Warning, "not yet");
    let counted = sim.ingest(exporter.firing(150), 150);
    assert_eq!(sim.only_active().severity(), Severity::Critical);
    assert!(kinds(&counted).iter().any(|k| matches!(
        k,
        EventKind::IncidentEscalated {
            to: Severity::Critical,
            ..
        }
    )));
}

#[test]
fn with_bursts_off_every_problem_is_its_own_incident() {
    let mut sim = Sim::new(EnginePolicy::default());
    let host = HostId::new();
    opened(&mut sim, host);
    let plex = Sig::new(host, "unit.failed", Some("plexmediaserver.service")).immediate();
    sim.ingest(plex.firing(90), 90);
    assert_eq!(sim.state.active.len(), 2);
}
