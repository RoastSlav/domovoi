//! The OpenAPI document's header: title, tags and the session cookie scheme.

use utoipa::OpenApi;
use utoipa::openapi::security::{ApiKey, ApiKeyValue, SecurityScheme};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Domovoi hub API",
        // The API's version, not the crate's: release bumps must not change the committed spec.
        version = "1",
        description = "The hub's JSON API. Log in with `POST /api/v1/auth/login`; the session is a cookie. Send the session's `csrf_token` as `X-CSRF-Token` on every unsafe request."
    ),
    modifiers(&SessionCookie),
    tags(
        (name = "auth", description = "Setup, login and sessions"),
        (name = "incidents", description = "Incidents and their triage"),
        (name = "operations", description = "Operations, their steps and step approvals"),
        (name = "experience", description = "Summaries of finished operations, similar past operations and search"),
        (name = "policy", description = "Policy versions, shadow decisions, the simulator and publication"),
        (name = "knowledge", description = "Facts, relations and entities the hub knows"),
        (name = "operator", description = "Operator conversations: read-only questions about the hosts"),
        (name = "audit", description = "The audit log and its verification"),
        (name = "hosts", description = "Hosts, enrollment and skills"),
        (name = "notes", description = "Host and global notes"),
        (name = "search", description = "One search over hosts, incidents, operations, notes, facts, chats, packages and rules"),
        (name = "packages", description = "Signed packages: import, install jobs and what hosts report"),
        (name = "containment", description = "Timed blocks of one external source: status, refresh, approval and early release"),
        (name = "helper", description = "A host's privileged helper: its key, the owner's pin and the verified attestation"),
        (name = "me", description = "The signed-in person's own preferences"),
        (name = "system", description = "Settings, advisories, digest, events and health")
    )
)]
pub(super) struct ApiDoc;

struct SessionCookie;

impl utoipa::Modify for SessionCookie {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "session",
            SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::new(
                crate::auth::session::COOKIE,
            ))),
        );
    }
}
