//! Route groups of the API router, kept apart so `mod.rs` stays within the file size limit.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::{ApiState, first_scan, incident_links, knowledge, knowledge_graph};

/// Adds the knowledge routes (facts, relations, entities) and the first-scan review routes.
pub(super) fn knowledge_and_first_scan(router: OpenApiRouter<ApiState>) -> OpenApiRouter<ApiState> {
    router
        .routes(routes!(knowledge::list, knowledge::assert_fact))
        .routes(routes!(knowledge::get))
        .routes(routes!(knowledge::accept))
        .routes(routes!(knowledge::retract))
        .routes(routes!(knowledge::verify))
        .routes(routes!(knowledge::confirm))
        .routes(routes!(knowledge::management_paths))
        .routes(routes!(
            knowledge_graph::list_relations,
            knowledge_graph::assert_relation
        ))
        .routes(routes!(knowledge_graph::retract_relation))
        .routes(routes!(incident_links::accept_relation))
        .routes(routes!(incident_links::confirm_link))
        .routes(routes!(incident_links::unlink))
        .routes(routes!(
            knowledge_graph::list_entities,
            knowledge_graph::create_entity
        ))
        .routes(routes!(
            knowledge_graph::rename_entity,
            knowledge_graph::delete_entity
        ))
        .routes(routes!(first_scan::get))
        .routes(routes!(first_scan::decide_finding))
        .routes(routes!(first_scan::accept_known))
}
