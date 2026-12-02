//! A host's icon: the hub's guess, the owner's choice, and how it is audited.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::api_harness::{Api, Login, api};

async fn nas(a: &Api, login: &Login) -> Value {
    let hosts = a.get("/api/v1/hosts", login).await;
    hosts
        .body
        .as_array()
        .into_iter()
        .flatten()
        .find(|host| host["name"] == "nas")
        .cloned()
        .unwrap_or(Value::Null)
}

async fn put_icon(a: &Api, login: &Login, name: &str, icon: Value) -> crate::api_harness::Reply {
    a.send(
        Method::PUT,
        &format!("/api/v1/hosts/{name}/icon"),
        Some(login),
        Some(json!({ "icon": icon })),
    )
    .await
}

#[tokio::test]
async fn a_host_shows_the_guessed_icon_until_the_owner_chooses_one() {
    let a = api().await;
    let login = a.admin().await;
    let before = nas(&a, &login).await;
    assert_eq!(before["icon"], "server");
    assert_eq!(before["icon_choice"], Value::Null);

    let set = put_icon(&a, &login, "nas", json!("nas")).await;
    assert_eq!(set.status, StatusCode::OK);
    assert_eq!(set.body["icon"], "nas");
    assert_eq!(set.body["icon_choice"], "nas");

    let listed = nas(&a, &login).await;
    assert_eq!(listed["icon"], "nas");
    assert_eq!(listed["icon_choice"], "nas");
}

#[tokio::test]
async fn clearing_the_icon_returns_to_the_guess() {
    let a = api().await;
    let login = a.admin().await;
    put_icon(&a, &login, "nas", json!("router")).await;
    let cleared = put_icon(&a, &login, "nas", Value::Null).await;
    assert_eq!(cleared.status, StatusCode::OK);
    assert_eq!(cleared.body["icon"], "server");
    assert_eq!(cleared.body["icon_choice"], Value::Null);
    assert_eq!(nas(&a, &login).await["icon"], "server");
}

#[tokio::test]
async fn an_unknown_icon_is_refused_and_changes_nothing() {
    let a = api().await;
    let login = a.admin().await;
    put_icon(&a, &login, "nas", json!("gpu")).await;
    let refused = put_icon(&a, &login, "nas", json!("toaster")).await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert!(
        refused.body["message"]
            .as_str()
            .unwrap()
            .contains("toaster"),
        "{}",
        refused.body
    );
    assert_eq!(nas(&a, &login).await["icon_choice"], "gpu");
}

#[tokio::test]
async fn an_icon_for_an_unknown_host_is_not_found() {
    let a = api().await;
    let login = a.admin().await;
    let missing = put_icon(&a, &login, "ghost", json!("nas")).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn setting_an_icon_needs_a_login() {
    let a = api().await;
    let reply = a
        .send(
            Method::PUT,
            "/api/v1/hosts/nas/icon",
            None,
            Some(json!({ "icon": "nas" })),
        )
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn changing_an_icon_writes_an_audit_entry() {
    let a = api().await;
    let login = a.admin().await;
    put_icon(&a, &login, "nas", json!("firewall")).await;
    put_icon(&a, &login, "nas", Value::Null).await;
    let events = a.audit_events("host.icon_set").await;
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].subject, "host:nas");
    assert_eq!(events[0].detail, json!({ "icon": null }));
    assert_eq!(events[1].detail, json!({ "icon": "firewall" }));
    assert!(events[0].actor.starts_with("user:"));
}
