//! Relations triage proposes for a link between incidents: kept as inferred until the owner
//! makes one their own or turns it down, and refreshed while they keep linking incidents.

use domovoi_core::knowledge::{
    FactSource, KnowledgeStatus, KnowledgeWrite, Relation, RelationUpdate,
};
use domovoi_core::ports::{StateWrite, Transaction, Versioned};
use domovoi_core::{Actor, ProposedEdge, RelationId, UserId};

use super::error::KnowledgeError;
use super::graph::{RelationDraft, relation_journal};
use super::service::KnowledgeService;

/// Who records what triage proposed.
const TRIAGE: &str = "triage";

fn draft(edge: &ProposedEdge, source: FactSource) -> RelationDraft {
    RelationDraft {
        from: edge.from.clone(),
        kind: edge.kind,
        to: edge.to.clone(),
        source,
        observed_at: None,
        evidence: None,
    }
}

impl KnowledgeService {
    async fn live(
        &self,
        edge: &ProposedEdge,
    ) -> Result<Option<Versioned<Relation>>, KnowledgeError> {
        Ok(self
            .deps
            .read
            .live_relation(&edge.from, edge.kind, &edge.to)
            .await?)
    }

    /// Records `edge` as a relation triage inferred, for the owner to decide; an edge already
    /// known, whoever said it, is left as it is.
    pub async fn propose_relation(
        &self,
        edge: &ProposedEdge,
    ) -> Result<Versioned<Relation>, KnowledgeError> {
        if let Some(found) = self.live(edge).await? {
            return Ok(found);
        }
        let actor =
            Actor::system(TRIAGE).map_err(|e| KnowledgeError::InvalidInput(e.to_string()))?;
        self.record_relation(draft(edge, FactSource::Inferred), &actor)
            .await
    }

    /// Makes `edge` the owner's: an inferred relation for it is withdrawn and the owner's
    /// recorded in its place.
    pub async fn adopt_relation(
        &self,
        edge: &ProposedEdge,
        user: UserId,
    ) -> Result<Versioned<Relation>, KnowledgeError> {
        if let Some(found) = self.live(edge).await? {
            if found.value.source == FactSource::User {
                return Ok(found);
            }
            self.retract_relation(found.value.id, found.version, user)
                .await?;
        }
        self.assert_relation(draft(edge, FactSource::User), user)
            .await
    }

    /// Turns down `edge`: an inferred relation for it is withdrawn, so it is not proposed
    /// again. The owner's own relation is left alone; it is withdrawn on the knowledge page.
    pub async fn refuse_relation(
        &self,
        edge: &ProposedEdge,
        user: UserId,
    ) -> Result<(), KnowledgeError> {
        match self.live(edge).await? {
            Some(found) if found.value.source != FactSource::User => {
                self.retract_relation(found.value.id, found.version, user)
                    .await?;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Notes that relation `id` still holds, because it just linked two incidents: it is
    /// fresh again.
    pub async fn touch_relation(&self, id: RelationId) -> Result<(), KnowledgeError> {
        let _guard = self.lock.lock().await;
        let found = self.load_relation(id).await?;
        if !found.value.status.is_live() {
            return Ok(());
        }
        let now = self.now();
        let actor =
            Actor::system(TRIAGE).map_err(|e| KnowledgeError::InvalidInput(e.to_string()))?;
        let tx = Transaction::new()
            .write(StateWrite::Knowledge(KnowledgeWrite::RelationUpdate {
                id,
                expected: found.version,
                update: RelationUpdate {
                    status: (found.value.status == KnowledgeStatus::Stale)
                        .then_some(KnowledgeStatus::Current),
                    observed_at: Some(found.value.observed_at.max(now)),
                    retraction: None,
                },
            }))
            .journal(relation_journal(
                id,
                "refreshed",
                found.value.kind,
                &actor,
                now,
            ));
        self.apply(tx).await?;
        Ok(())
    }

    /// Withdraws the owner's relation `id`, as the owner asked when unlinking an incident it
    /// had linked.
    pub async fn withdraw_relation(
        &self,
        id: RelationId,
        user: UserId,
    ) -> Result<(), KnowledgeError> {
        let found = self.load_relation(id).await?;
        if found.value.status.is_live() {
            self.retract_relation(id, found.version, user).await?;
        }
        Ok(())
    }
}
