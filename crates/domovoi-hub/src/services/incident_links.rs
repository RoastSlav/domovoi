//! Confirming or undoing a link between incidents: the incident manager changes the
//! incidents, the knowledge service the relation behind the link.

use domovoi_core::{IncidentId, LinkVia};
use domovoi_engine::CommandError;
use domovoi_engine::knowledge::KnowledgeError;

use super::Caller;
use super::incidents::IncidentService;

fn store(err: &KnowledgeError) -> CommandError {
    CommandError::Store(err.to_string())
}

impl IncidentService {
    async fn active(&self, incident: IncidentId) -> Result<domovoi_core::Incident, CommandError> {
        self.incidents
            .get(incident)
            .await
            .map_err(|e| CommandError::Store(e.to_string()))?
            .ok_or(CommandError::UnknownIncident(incident))
    }

    /// Confirms the cause triage proposed for `incident`: the relation behind it, if any,
    /// becomes the caller's, and the incident follows its cause.
    pub async fn confirm_link(
        &self,
        caller: &Caller,
        incident: IncidentId,
    ) -> Result<(), CommandError> {
        let found = self.active(incident).await?;
        let proposal = found.proposal().ok_or_else(|| {
            CommandError::NotAllowed("Nothing is waiting to be confirmed.".to_owned())
        })?;
        let relation = match (&proposal.relation, &self.knowledge) {
            (Some(edge), Some(knowledge)) => Some(
                knowledge
                    .adopt_relation(edge, caller.user())
                    .await
                    .map_err(|e| store(&e))?
                    .value
                    .id,
            ),
            _ => None,
        };
        self.manager
            .confirm_link(incident, caller.user(), relation)
            .await
    }

    /// Says `incident` is not caused by the incident it follows, or turns down the proposed
    /// cause. A turned-down relation is withdrawn so it is not proposed again; the caller's own
    /// relation is withdrawn only when `remove_relation` asks for it.
    pub async fn unlink(
        &self,
        caller: &Caller,
        incident: IncidentId,
        remove_relation: bool,
    ) -> Result<(), CommandError> {
        let found = self.active(incident).await?;
        if let Some(knowledge) = &self.knowledge {
            if found.follows().is_none()
                && let Some(edge) = found.proposal().and_then(|p| p.relation.as_ref())
            {
                knowledge
                    .refuse_relation(edge, caller.user())
                    .await
                    .map_err(|e| store(&e))?;
            }
            if remove_relation
                && let Some(LinkVia::Relation { relation }) = found.parent_link().map(|l| l.via)
            {
                knowledge
                    .withdraw_relation(relation, caller.user())
                    .await
                    .map_err(|e| store(&e))?;
            }
        }
        self.manager.unlink(incident, caller.user()).await
    }
}
