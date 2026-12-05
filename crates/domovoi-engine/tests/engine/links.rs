//! The owner's relations link an incident to the open incident it depends on, whichever
//! opens first, and the link ends when the child outlives its parent.

use domovoi_core::knowledge::{FactSource, KnowledgeStatus, Relation, RelationKind, SubjectRef};
use domovoi_core::{Actor, HostId, IncidentId, IncidentStatus, RelationId, UserId};
use domovoi_engine::manager::Command;
use domovoi_engine::{EnginePolicy, EventKind};
use jiff::Timestamp;

use crate::harness::{Sig, Sim, kinds};

const GPU: &str = "nvidia-cdi-refresh.service";
const PLEX: &str = "plexmediaserver.service";

fn unit(host: HostId, name: &str) -> SubjectRef {
    SubjectRef::Unit {
        host,
        name: name.to_owned(),
    }
}

fn relation(from: SubjectRef, kind: RelationKind, to: SubjectRef, source: FactSource) -> Relation {
    Relation {
        id: RelationId::new(),
        from: Some(from),
        kind,
        to: Some(to),
        source,
        status: KnowledgeStatus::Current,
        observed_at: Timestamp::UNIX_EPOCH,
        evidence: None,
        actor: Actor::User(UserId::new()),
        created_at: Timestamp::UNIX_EPOCH,
        retracted_at: None,
        retracted_by: None,
        content_purged_at: None,
    }
}

/// A hub that knows Plex depends on the GPU helper unit on `host`.
fn knowing(host: HostId) -> Sim {
    let mut sim = Sim::new(EnginePolicy::default());
    sim.state.relations.push(relation(
        unit(host, PLEX),
        RelationKind::DependsOn,
        unit(host, GPU),
        FactSource::User,
    ));
    sim
}

fn failed(host: HostId, name: &'static str) -> Sig {
    Sig::new(host, "unit.failed", Some(name)).immediate()
}

fn id_of(sim: &Sim, name: &str) -> IncidentId {
    sim.state
        .active
        .iter()
        .find(|i| i.target().is_some_and(|t| t.as_str() == name))
        .map(|i| i.id())
        .unwrap()
}

fn follows(sim: &Sim, name: &str) -> Option<IncidentId> {
    sim.state
        .active
        .iter()
        .find(|i| i.target().is_some_and(|t| t.as_str() == name))
        .and_then(|i| i.follows())
}

fn linked(events: &[EventKind]) -> usize {
    events
        .iter()
        .filter(|k| matches!(k, EventKind::IncidentLinked { .. }))
        .count()
}

#[test]
fn a_child_that_opens_after_its_cause_follows_it_without_triage() {
    let host = HostId::new();
    let mut sim = knowing(host);
    sim.ingest(failed(host, GPU).firing(0), 0);
    let decision = sim.ingest(failed(host, PLEX).firing(60), 60);
    assert_eq!(follows(&sim, PLEX), Some(id_of(&sim, GPU)));
    let said = kinds(&decision);
    assert_eq!(linked(&said), 1);
    assert!(
        !said.contains(&EventKind::TriageRequested),
        "the cause's triage covers it: {said:?}"
    );
    // The opening event already carries the link, so no card is posted for it.
    let opened = decision
        .events
        .iter()
        .find(|e| e.kind == EventKind::IncidentOpened)
        .unwrap();
    assert!(opened.incident.follows().is_some());
    assert!(opened.incident.untriaged());
}

#[test]
fn a_child_that_opened_first_follows_its_cause_once_that_opens() {
    let host = HostId::new();
    let mut sim = knowing(host);
    sim.ingest(failed(host, PLEX).firing(0), 0);
    assert_eq!(follows(&sim, PLEX), None);
    let decision = sim.ingest(failed(host, GPU).firing(60), 60);
    assert_eq!(follows(&sim, PLEX), Some(id_of(&sim, GPU)));
    assert_eq!(linked(&kinds(&decision)), 1);
    let plex = sim
        .state
        .active
        .iter()
        .find(|i| i.follows().is_some())
        .unwrap();
    assert!(
        !plex.untriaged(),
        "it was triaged as its own incident already"
    );
}

#[test]
fn a_pending_cause_is_not_followed_until_it_confirms() {
    let host = HostId::new();
    let mut sim = knowing(host);
    sim.ingest(failed(host, PLEX).firing(0), 0);
    let gpu = Sig::new(host, "unit.failed", Some(GPU));
    sim.ingest(gpu.firing(30), 30);
    assert_eq!(follows(&sim, PLEX), None, "the cause is only pending");
    sim.ingest(gpu.firing(90), 90);
    assert!(follows(&sim, PLEX).is_some());
}

#[test]
fn a_member_of_a_burst_is_matched_too() {
    let host = HostId::new();
    let mut sim = knowing(host);
    sim.policy.burst_window = Some(jiff::SignedDuration::from_mins(10));
    // The GPU unit joins an incident that a driver path unit opened.
    sim.ingest(failed(host, "nvidia-cdi-refresh.path").firing(0), 0);
    sim.ingest(failed(host, GPU).firing(30), 30);
    assert_eq!(sim.state.active.len(), 1);
    // Plex comes a quarter of an hour later, past the burst: its own incident, but linked.
    sim.ingest(failed(host, PLEX).firing(900), 900);
    assert_eq!(sim.state.active.len(), 2);
    assert!(follows(&sim, PLEX).is_some());
}

#[test]
fn only_the_owners_relations_of_a_needing_kind_link() {
    let host = HostId::new();
    for (kind, source) in [
        (RelationKind::DependsOn, FactSource::Inferred),
        (RelationKind::BacksUpTo, FactSource::User),
    ] {
        let mut sim = Sim::new(EnginePolicy::default());
        sim.state
            .relations
            .push(relation(unit(host, PLEX), kind, unit(host, GPU), source));
        sim.ingest(failed(host, GPU).firing(0), 0);
        sim.ingest(failed(host, PLEX).firing(60), 60);
        assert_eq!(follows(&sim, PLEX), None, "{kind:?} from {source:?}");
    }
    // A stale relation of the owner's still links.
    let mut sim = knowing(host);
    sim.state.relations[0].status = KnowledgeStatus::Stale;
    sim.ingest(failed(host, GPU).firing(0), 0);
    sim.ingest(failed(host, PLEX).firing(60), 60);
    assert!(follows(&sim, PLEX).is_some());
}

#[test]
fn a_security_incident_never_follows_and_a_circle_is_refused() {
    let host = HostId::new();
    let mut sim = knowing(host);
    // Each needs the other.
    sim.state.relations.push(relation(
        unit(host, GPU),
        RelationKind::DependsOn,
        unit(host, PLEX),
        FactSource::User,
    ));
    sim.ingest(failed(host, GPU).firing(0), 0);
    sim.ingest(failed(host, PLEX).firing(60), 60);
    let following = sim
        .state
        .active
        .iter()
        .filter(|i| i.follows().is_some())
        .count();
    assert_eq!(following, 1, "one follows the other, never both");

    let mut sim = Sim::new(EnginePolicy::default());
    sim.state.relations.push(relation(
        SubjectRef::Unit {
            host,
            name: "sshd.service".to_owned(),
        },
        RelationKind::DependsOn,
        unit(host, GPU),
        FactSource::User,
    ));
    sim.ingest(failed(host, GPU).firing(0), 0);
    sim.ingest(
        Sig::new(host, "security.ssh_login", Some("sshd.service"))
            .immediate()
            .firing(60),
        60,
    );
    assert!(sim.state.active.iter().all(|i| i.follows().is_none()));
}

#[test]
fn a_child_that_clears_with_its_cause_says_nothing_of_its_own() {
    let host = HostId::new();
    let mut sim = knowing(host);
    sim.ingest(failed(host, GPU).firing(0), 0);
    sim.ingest(failed(host, PLEX).firing(60), 60);
    sim.ingest(failed(host, GPU).resolved(120), 120);
    let decision = sim.ingest(failed(host, PLEX).resolved(180), 180);
    assert!(
        !kinds(&decision)
            .iter()
            .any(|k| matches!(k, EventKind::IncidentOutlivedCause { .. }))
    );
    assert!(sim.state.active.is_empty());
}

#[test]
fn a_child_that_outlives_its_cause_speaks_up_and_is_not_relinked() {
    let host = HostId::new();
    let mut sim = knowing(host);
    sim.ingest(failed(host, GPU).firing(0), 0);
    sim.ingest(failed(host, PLEX).firing(60), 60);
    sim.ingest(failed(host, GPU).resolved(120), 120);
    // Within the grace it still follows.
    let early = sim.run(Command::Tick, 240);
    assert!(kinds(&early).is_empty(), "{:?}", kinds(&early));
    assert!(follows(&sim, PLEX).is_some());
    let late = sim.run(Command::Tick, 120 + 6 * 60);
    let said = kinds(&late);
    assert!(
        said.iter()
            .any(|k| matches!(k, EventKind::IncidentOutlivedCause { .. })),
        "{said:?}"
    );
    assert!(said.contains(&EventKind::TriageRequested), "never triaged");
    assert_eq!(follows(&sim, PLEX), None);
    // The cause comes back within its reopen window: Plex stays on its own this episode.
    sim.ingest(failed(host, GPU).firing(900), 900);
    assert_eq!(follows(&sim, PLEX), None);
    let plex = sim
        .state
        .active
        .iter()
        .find(|i| i.target().is_some_and(|t| t.as_str() == PLEX))
        .unwrap();
    assert_eq!(plex.status(), IncidentStatus::Open);
}
