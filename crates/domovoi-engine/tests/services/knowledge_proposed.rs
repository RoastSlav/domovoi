//! Relations proposed with a link between incidents: recorded as inferred, made the owner's
//! on confirm, withdrawn on refusal, and kept fresh while they link incidents.

use domovoi_core::knowledge::{FactSource, KnowledgeStatus, RelationKind, SubjectRef};
use domovoi_core::ports::KnowledgeRead;
use domovoi_core::{HostId, ProposedEdge, UserId};
use jiff::SignedDuration;

use super::knowledge::{DAY, rig};

fn plex_on_gpu() -> ProposedEdge {
    let host = HostId::new();
    let unit = |name: &str| SubjectRef::Unit {
        host,
        name: name.to_owned(),
    };
    ProposedEdge {
        from: unit("plexmediaserver.service"),
        kind: RelationKind::DependsOn,
        to: unit("nvidia-cdi-refresh.service"),
    }
}

#[tokio::test]
async fn a_proposed_relation_waits_as_inferred_until_the_owner_adopts_it() {
    let r = rig();
    let edge = plex_on_gpu();
    let proposed = r.service.propose_relation(&edge).await.unwrap();
    assert_eq!(proposed.value.source, FactSource::Inferred);
    assert_eq!(
        r.service.propose_relation(&edge).await.unwrap().value.id,
        proposed.value.id,
        "proposing again changes nothing"
    );

    let owned = r
        .service
        .adopt_relation(&edge, UserId::new())
        .await
        .unwrap();
    assert_eq!(owned.value.source, FactSource::User);
    let old = r.store.relation(proposed.value.id).await.unwrap().unwrap();
    assert_eq!(old.value.status, KnowledgeStatus::Retracted);
    assert_eq!(
        r.service
            .adopt_relation(&edge, UserId::new())
            .await
            .unwrap()
            .value
            .id,
        owned.value.id,
        "already the owner's"
    );
}

#[tokio::test]
async fn a_refused_relation_is_withdrawn_but_the_owners_own_is_not() {
    let r = rig();
    let edge = plex_on_gpu();
    let proposed = r.service.propose_relation(&edge).await.unwrap();
    r.service
        .refuse_relation(&edge, UserId::new())
        .await
        .unwrap();
    let gone = r.store.relation(proposed.value.id).await.unwrap().unwrap();
    assert_eq!(gone.value.status, KnowledgeStatus::Retracted);

    let owned = r
        .service
        .adopt_relation(&edge, UserId::new())
        .await
        .unwrap();
    r.service
        .refuse_relation(&edge, UserId::new())
        .await
        .unwrap();
    let kept = r.store.relation(owned.value.id).await.unwrap().unwrap();
    assert!(kept.value.status.is_live());

    r.service
        .withdraw_relation(owned.value.id, UserId::new())
        .await
        .unwrap();
    let withdrawn = r.store.relation(owned.value.id).await.unwrap().unwrap();
    assert_eq!(withdrawn.value.status, KnowledgeStatus::Retracted);
}

#[tokio::test]
async fn a_relation_that_links_incidents_is_fresh_again() {
    let r = rig();
    let owned = r
        .service
        .adopt_relation(&plex_on_gpu(), UserId::new())
        .await
        .unwrap();
    r.clock.advance(SignedDuration::from_secs(400 * DAY));
    r.service.sweep().await.unwrap();
    let stale = r.store.relation(owned.value.id).await.unwrap().unwrap();
    assert_eq!(stale.value.status, KnowledgeStatus::Stale);

    r.service.touch_relation(owned.value.id).await.unwrap();
    let fresh = r.store.relation(owned.value.id).await.unwrap().unwrap();
    assert_eq!(fresh.value.status, KnowledgeStatus::Current);
    assert_eq!(fresh.value.observed_at, r.service.now());
}
