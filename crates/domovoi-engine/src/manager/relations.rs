//! The relations a decision needs: the owner's, which link incidents, and, when triage
//! attaches a report, the ones the owner turned down, which are never proposed again.

use std::sync::Arc;

use domovoi_core::ProposedEdge;
use domovoi_core::knowledge::{KnowledgeStatus, Relation};
use domovoi_core::ports::{KnowledgeRead, Page, RelationFilter, StoreError};

/// The most relations read for linking incidents in one decision.
const RELATIONS_READ: u32 = 2000;

/// The owner's relations that link incidents, and, when `refused` is asked for, the relations
/// that were retracted, newest first.
pub(super) async fn load(
    knowledge: Option<&Arc<dyn KnowledgeRead>>,
    refused: bool,
) -> Result<(Vec<Relation>, Vec<ProposedEdge>), StoreError> {
    let Some(knowledge) = knowledge else {
        return Ok((Vec::new(), Vec::new()));
    };
    let linking = knowledge
        .all_live_relations(RELATIONS_READ)
        .await?
        .into_iter()
        .map(|read| read.value)
        .filter(crate::links::links_incidents)
        .collect();
    if !refused {
        return Ok((linking, Vec::new()));
    }
    let filter = RelationFilter {
        include_retracted: true,
        ..RelationFilter::default()
    };
    let page = Page {
        cursor: None,
        limit: Page::MAX_LIMIT,
    };
    let turned_down = knowledge
        .relations(&filter, &page)
        .await?
        .items
        .into_iter()
        .filter(|r| r.status == KnowledgeStatus::Retracted)
        .filter_map(|r| {
            Some(ProposedEdge {
                from: r.from?,
                kind: r.kind,
                to: r.to?,
            })
        })
        .collect();
    Ok((linking, turned_down))
}
