//! Confirming and undoing links between incidents through the API and the card buttons.

use axum::http::StatusCode;
use domovoi_core::CardButton;
use domovoi_core::ports::InteractionSink;
use serde_json::json;

use crate::api_harness::api;
use crate::interactions::{ALLOWED, chat, press};

#[tokio::test]
async fn nothing_to_confirm_or_undo_is_a_conflict() {
    let a = api().await;
    let login = a.admin().await;
    let id = a.incident.id();
    let confirm = a
        .post(
            &format!("/api/v1/incidents/{id}/link/confirm"),
            &login,
            json!({}),
        )
        .await;
    assert_eq!(confirm.status, StatusCode::CONFLICT, "{}", confirm.text);
    let unlink = a
        .post(
            &format!("/api/v1/incidents/{id}/unlink"),
            &login,
            json!({ "remove_relation": true }),
        )
        .await;
    assert_eq!(unlink.status, StatusCode::CONFLICT, "{}", unlink.text);
    let unknown = a
        .post(
            &format!(
                "/api/v1/incidents/{}/unlink",
                domovoi_core::IncidentId::new()
            ),
            &login,
            json!({}),
        )
        .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND, "{}", unknown.text);
}

#[tokio::test]
async fn the_link_buttons_say_why_they_cannot_act() {
    let a = api().await;
    a.admin().await;
    let c = chat(&a).await;
    for button in [CardButton::ConfirmLink, CardButton::NotRelated] {
        let reply = c
            .authorizer
            .deliver(press(&a, ALLOWED, button.clone()))
            .await;
        let text = format!("{reply:?}");
        assert!(
            text.contains("confirmed") || text.contains("follow"),
            "{button:?}: {text}"
        );
    }
}
