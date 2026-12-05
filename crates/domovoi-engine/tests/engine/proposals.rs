//! Triage may propose that one open incident caused another; the proposal is checked and
//! kept on the incident that would follow, for the owner to decide.

use std::collections::BTreeMap;

use domovoi_core::knowledge::{FactSource, KnowledgeStatus, Relation, RelationKind, SubjectRef};
use domovoi_core::{
    Actor, HostId, Incident, IncidentId, LinkDirection, ProposedEdge, ProposedLink,
    ProposedRelation, RelationId, TriageOutcome, TriageReport, UserId, Verdict,
};
use domovoi_engine::manager::{Command, Decision};
use domovoi_engine::{EnginePolicy, EventKind};
use jiff::Timestamp;

use crate::harness::{Sig, Sim, kinds};

pub(crate) const GPU: &str = "nvidia-cdi-refresh.service";
pub(crate) const PLEX: &str = "plexmediaserver.service";

pub(crate) fn report(link: Option<ProposedLink>) -> TriageReport {
    TriageReport {
        headline: "Plex cannot start".to_owned(),
        summary: "s".to_owned(),
        cause: "The NVIDIA module is mismatched.".to_owned(),
        evidence: Vec::new(),
        verdict: Verdict::ActionNeeded,
        next_step: "n".to_owned(),
        manual_steps: Vec::new(),
        proposals: Vec::new(),
        details: String::new(),
        related: link.map(Box::new),
    }
}

pub(crate) fn tail(id: IncidentId) -> String {
    let id = id.to_string();
    id[id.len() - 8..].to_owned()
}

pub(crate) fn link(other: IncidentId, direction: LinkDirection, relation: bool) -> ProposedLink {
    ProposedLink {
        incident: tail(other),
        direction,
        relation: relation.then(|| ProposedRelation {
            from: PLEX.to_owned(),
            kind: RelationKind::DependsOn,
            to: GPU.to_owned(),
        }),
        why: "Plex segfaults in cuInit since the driver unit failed.".to_owned(),
    }
}

pub(crate) fn attach(sim: &mut Sim, incident: IncidentId, link: Option<ProposedLink>) -> Decision {
    sim.run(
        Command::AttachTriage {
            incident,
            outcome: TriageOutcome::Report(report(link)),
            tokens: BTreeMap::new(),
            seen_until: None,
        },
        300,
    )
}

pub(crate) fn by_target<'a>(sim: &'a Sim, name: &str) -> &'a Incident {
    sim.state
        .active
        .iter()
        .find(|i| i.target().is_some_and(|t| t.as_str() == name))
        .unwrap()
}

/// GPU and Plex both open on one host, apart.
pub(crate) fn both(host: HostId) -> (Sim, IncidentId, IncidentId) {
    let mut sim = Sim::new(EnginePolicy::default());
    for (name, at) in [(GPU, 0), (PLEX, 60)] {
        let sig = Sig::new(host, "unit.failed", Some(name)).immediate();
        sim.ingest(sig.firing(at), at);
    }
    let gpu = by_target(&sim, GPU).id();
    let plex = by_target(&sim, PLEX).id();
    (sim, gpu, plex)
}

pub(crate) fn edge(host: HostId) -> ProposedEdge {
    let unit = |name: &str| SubjectRef::Unit {
        host,
        name: name.to_owned(),
    };
    ProposedEdge {
        from: unit(PLEX),
        kind: RelationKind::DependsOn,
        to: unit(GPU),
    }
}

#[test]
fn a_cause_found_by_triage_waits_on_the_incident_that_would_follow() {
    let host = HostId::new();
    let (mut sim, gpu, plex) = both(host);
    let decision = attach(
        &mut sim,
        plex,
        Some(link(gpu, LinkDirection::CausedBy, true)),
    );
    let said = kinds(&decision);
    assert!(
        said.iter()
            .any(|k| matches!(k, EventKind::LinkProposed { parent, .. } if *parent == gpu)),
        "{said:?}"
    );
    let proposal = by_target(&sim, PLEX).proposal().cloned().unwrap();
    assert_eq!(proposal.parent, gpu);
    assert_eq!(proposal.relation, Some(edge(host)));
    assert!(
        by_target(&sim, PLEX).follows().is_none(),
        "the owner decides"
    );
    // The report itself is stored as usual.
    assert!(
        said.iter()
            .any(|k| matches!(k, EventKind::TriageCompleted { .. }))
    );
}

#[test]
fn triage_of_the_cause_can_propose_what_it_causes() {
    let host = HostId::new();
    let (mut sim, gpu, plex) = both(host);
    attach(
        &mut sim,
        gpu,
        Some(link(plex, LinkDirection::Causing, true)),
    );
    assert_eq!(
        by_target(&sim, PLEX).proposal().map(|p| p.parent),
        Some(gpu)
    );
    assert!(by_target(&sim, GPU).proposal().is_none());
}

#[test]
fn a_one_off_cause_is_proposed_without_a_relation() {
    let host = HostId::new();
    let (mut sim, gpu, plex) = both(host);
    attach(
        &mut sim,
        plex,
        Some(link(gpu, LinkDirection::CausedBy, false)),
    );
    let proposal = by_target(&sim, PLEX).proposal().cloned().unwrap();
    assert_eq!(proposal.relation, None);
    // A relation naming something neither incident is about is dropped, the link kept.
    let mut wrong = link(gpu, LinkDirection::CausedBy, true);
    if let Some(r) = wrong.relation.as_mut() {
        r.to = "docker.service".to_owned();
    }
    let (mut sim, gpu, plex) = both(host);
    wrong.incident = tail(gpu);
    attach(&mut sim, plex, Some(wrong));
    assert_eq!(by_target(&sim, PLEX).proposal().unwrap().relation, None);
}

#[test]
fn a_proposal_that_does_not_hold_up_is_not_offered() {
    let host = HostId::new();
    let (mut sim, gpu, plex) = both(host);
    let mut bad = Vec::new();
    // An id that is too short, unknown or the incident itself.
    let mut short = link(gpu, LinkDirection::CausedBy, false);
    short.incident = short.incident[4..].to_owned();
    bad.push(short);
    bad.push(link(IncidentId::new(), LinkDirection::CausedBy, false));
    bad.push(link(plex, LinkDirection::CausedBy, false));
    for proposed in bad {
        let said = kinds(&attach(&mut sim, plex, Some(proposed.clone())));
        assert!(
            !said
                .iter()
                .any(|k| matches!(k, EventKind::LinkProposed { .. })),
            "{proposed:?}"
        );
    }
    // Another host's incident is never named.
    let elsewhere = Sig::new(HostId::new(), "unit.failed", Some(GPU)).immediate();
    sim.ingest(elsewhere.firing(120), 120);
    let theirs = sim
        .state
        .active
        .iter()
        .find(|i| i.host() != host)
        .unwrap()
        .id();
    attach(
        &mut sim,
        plex,
        Some(link(theirs, LinkDirection::CausedBy, false)),
    );
    assert!(by_target(&sim, PLEX).proposal().is_none());
}

#[test]
fn a_relation_the_owner_turned_down_or_already_has_is_not_proposed() {
    let host = HostId::new();
    let (mut sim, gpu, plex) = both(host);
    sim.state.refused.push(edge(host));
    attach(
        &mut sim,
        plex,
        Some(link(gpu, LinkDirection::CausedBy, true)),
    );
    assert!(by_target(&sim, PLEX).proposal().is_none());

    let (mut sim, gpu, plex) = both(host);
    let e = edge(host);
    sim.state.relations.push(Relation {
        id: RelationId::new(),
        from: Some(e.from),
        kind: e.kind,
        to: Some(e.to),
        source: FactSource::User,
        status: KnowledgeStatus::Current,
        observed_at: Timestamp::UNIX_EPOCH,
        evidence: None,
        actor: Actor::User(UserId::new()),
        created_at: Timestamp::UNIX_EPOCH,
        retracted_at: None,
        retracted_by: None,
        content_purged_at: None,
    });
    attach(
        &mut sim,
        plex,
        Some(link(gpu, LinkDirection::CausedBy, true)),
    );
    assert!(by_target(&sim, PLEX).proposal().is_none());
}

#[test]
fn a_security_incident_is_never_proposed_to_follow() {
    let host = HostId::new();
    let (mut sim, gpu, _) = both(host);
    let login = Sig::new(host, "security.ssh_login", Some("root@203.0.113.9")).immediate();
    sim.ingest(login.firing(120), 120);
    let id = by_target(&sim, "root@203.0.113.9").id();
    attach(
        &mut sim,
        id,
        Some(link(gpu, LinkDirection::CausedBy, false)),
    );
    assert!(by_target(&sim, "root@203.0.113.9").proposal().is_none());
}

#[test]
fn the_models_link_parses_from_its_json() {
    let text = r#"{"headline":"Plex cannot start","summary":"s","cause":"c","verdict":"ACTION_NEEDED",
        "next_step":"n","link":{"incident":"[3f9c2a1b]","direction":"caused_by",
        "relation":{"from":"plexmediaserver.service","kind":"depends_on","to":"nvidia-cdi-refresh.service"},
        "why":"Plex fails in cuInit."}}"#;
    let report = domovoi_engine::triage::parse_report(text).unwrap();
    let link = report.related.unwrap();
    assert_eq!(link.direction, LinkDirection::CausedBy);
    assert_eq!(link.relation.unwrap().kind, RelationKind::DependsOn);
    // Without one, nothing is written back.
    let plain = serde_json::to_value(report_without_link()).unwrap();
    assert!(plain.get("link").is_none());
}

fn report_without_link() -> TriageReport {
    report(None)
}
