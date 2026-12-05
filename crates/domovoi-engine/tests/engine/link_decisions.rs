//! The owner confirms the cause triage proposed, or says it is not related; a confirmed link
//! can be undone the same way.

use domovoi_core::{IncidentId, LinkDirection, LinkVia, RelationId, UserId};
use domovoi_engine::manager::Command;
use domovoi_engine::{CommandError, EventKind};

use super::proposals::{GPU, PLEX, attach, both, by_target, link};
use crate::harness::{Sim, kinds};

fn proposed() -> (Sim, IncidentId, IncidentId) {
    let host = domovoi_core::HostId::new();
    let (mut sim, gpu, plex) = both(host);
    attach(
        &mut sim,
        plex,
        Some(link(gpu, LinkDirection::CausedBy, true)),
    );
    (sim, gpu, plex)
}

fn confirm(sim: &mut Sim, incident: IncidentId, relation: Option<RelationId>) -> Vec<EventKind> {
    kinds(&sim.run(
        Command::ConfirmLink {
            incident,
            by: UserId::new(),
            relation,
        },
        400,
    ))
}

fn unlink(sim: &mut Sim, incident: IncidentId) -> Result<Vec<EventKind>, CommandError> {
    sim.try_run(
        Command::Unlink {
            incident,
            by: UserId::new(),
        },
        500,
    )
    .map(|d| kinds(&d))
}

#[test]
fn confirming_makes_the_incident_follow_its_cause() {
    let (mut sim, gpu, plex) = proposed();
    let relation = RelationId::new();
    let said = confirm(&mut sim, plex, Some(relation));
    let child = by_target(&sim, PLEX);
    assert_eq!(child.follows(), Some(gpu));
    assert_eq!(
        child.parent_link().map(|l| l.via),
        Some(LinkVia::Relation { relation })
    );
    assert!(child.proposal().is_none(), "the proposal is used up");
    assert!(
        said.iter()
            .any(|k| matches!(k, EventKind::IncidentLinked { parent, .. } if *parent == gpu)),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|k| matches!(k, EventKind::IncidentAffects { child, .. } if *child == plex)),
        "{said:?}"
    );
}

#[test]
fn a_link_without_a_relation_is_the_owners_alone() {
    let (mut sim, _, plex) = proposed();
    confirm(&mut sim, plex, None);
    assert_eq!(
        by_target(&sim, PLEX).parent_link().map(|l| l.via),
        Some(LinkVia::Owner)
    );
}

#[test]
fn nothing_to_confirm_is_refused() {
    let host = domovoi_core::HostId::new();
    let (mut sim, _, plex) = both(host);
    let refused = sim.try_run(
        Command::ConfirmLink {
            incident: plex,
            by: UserId::new(),
            relation: None,
        },
        400,
    );
    assert!(
        matches!(refused, Err(CommandError::NotAllowed(_))),
        "{refused:?}"
    );
}

#[test]
fn not_related_turns_down_the_proposal_for_good() {
    let (mut sim, gpu, plex) = proposed();
    let said = unlink(&mut sim, plex).unwrap();
    assert!(
        said.iter().any(|k| matches!(k, EventKind::IncidentUnlinked { proposal: true, parent } if *parent == gpu)),
        "{said:?}"
    );
    let child = by_target(&sim, PLEX);
    assert!(child.proposal().is_none());
    assert!(
        !child.may_follow(gpu),
        "not proposed or linked again this episode"
    );
}

#[test]
fn unlinking_lets_the_incident_speak_for_itself_again() {
    let (mut sim, gpu, plex) = proposed();
    confirm(&mut sim, plex, None);
    let said = unlink(&mut sim, plex).unwrap();
    assert!(
        said.iter().any(|k| matches!(
            k,
            EventKind::IncidentUnlinked {
                proposal: false,
                ..
            }
        )),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|k| matches!(k, EventKind::IncidentUnaffected { child } if *child == plex)),
        "the cause's card drops it: {said:?}"
    );
    let child = by_target(&sim, PLEX);
    assert!(child.follows().is_none());
    assert!(!child.may_follow(gpu));
    assert!(by_target(&sim, GPU).follows().is_none());
}

#[test]
fn unlinking_what_follows_nothing_is_refused() {
    let host = domovoi_core::HostId::new();
    let (mut sim, _, plex) = both(host);
    assert!(matches!(
        unlink(&mut sim, plex),
        Err(CommandError::NotAllowed(_))
    ));
}
