//! The search over everything: what it finds, how it ranks across kinds, and what it refuses.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::api_harness::{Api, Login, PASSWORD, api};

async fn search(a: &Api, login: &Login, query: &str) -> crate::api_harness::Reply {
    let mut uri = String::from("/api/v1/search?");
    uri.push_str(&url_query(query));
    a.get(&uri, login).await
}

fn url_query(query: &str) -> String {
    let mut out = String::new();
    for pair in query.split('&') {
        if !out.is_empty() {
            out.push('&');
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        out.push_str(key);
        out.push('=');
        for byte in value.bytes() {
            match byte {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b',' => {
                    out.push(char::from(byte));
                }
                _ => out.push_str(&format!("%{byte:02X}")),
            }
        }
    }
    out
}

fn kinds(body: &Value) -> Vec<String> {
    body["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|g| g["kind"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn titles(body: &Value, kind: &str) -> Vec<String> {
    body["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| g["kind"] == kind)
        .flat_map(|g| g["hits"].as_array().cloned().unwrap_or_default())
        .map(|h| h["title"].as_str().unwrap_or_default().to_owned())
        .collect()
}

async fn note(a: &Api, login: &Login, host: Option<&str>, title: &str, body: &str) {
    let made = a
        .post(
            "/api/v1/notes",
            login,
            json!({ "host": host, "title": title, "body_markdown": body }),
        )
        .await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.text);
}

#[tokio::test]
async fn a_host_name_finds_the_host_first_and_what_is_about_it() {
    let a = api().await;
    let login = a.admin().await;
    note(
        &a,
        &login,
        Some("nas"),
        "Restoring snapshots",
        "Mount, then restore.",
    )
    .await;
    let found = search(&a, &login, "q=nas").await;
    assert_eq!(found.status, StatusCode::OK, "{}", found.text);
    assert_eq!(kinds(&found.body)[0], "host", "{}", found.body);
    assert_eq!(titles(&found.body, "host"), ["nas"]);
    assert!(titles(&found.body, "note").contains(&"Restoring snapshots".to_owned()));
}

#[tokio::test]
async fn a_half_typed_word_finds_a_note_and_marks_the_typed_part() {
    let a = api().await;
    let login = a.admin().await;
    note(&a, &login, None, "Router settings", "The DHCP range.").await;
    let found = search(&a, &login, "q=rout").await;
    let group = &found.body["groups"][0];
    assert_eq!(group["kind"], "note", "{}", found.body);
    let hit = &group["hits"][0];
    assert_eq!(hit["title"], "Router settings");
    assert_eq!(hit["title_marks"], json!([[0, 4]]));
}

#[tokio::test]
async fn a_body_match_comes_with_a_snippet() {
    let a = api().await;
    let login = a.admin().await;
    note(
        &a,
        &login,
        None,
        "Upgrades",
        "Stop the worker before the database.",
    )
    .await;
    let found = search(&a, &login, "q=worker").await;
    let hit = &found.body["groups"][0]["hits"][0];
    assert_eq!(hit["title"], "Upgrades", "{}", found.body);
    let snippet = hit["snippet"].as_str().unwrap();
    assert!(snippet.contains("worker"), "{snippet}");
    assert_eq!(hit["snippet_marks"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_kind_word_narrows_the_search_to_that_kind() {
    let a = api().await;
    let login = a.admin().await;
    note(&a, &login, Some("nas"), "Disks", "Replace the second disk.").await;
    let found = search(&a, &login, "q=nas notes").await;
    assert_eq!(kinds(&found.body), ["note"], "{}", found.body);
}

#[tokio::test]
async fn kinds_and_limit_shape_the_answer() {
    let a = api().await;
    let login = a.admin().await;
    for i in 0..4 {
        note(&a, &login, None, &format!("Backup step {i}"), "").await;
    }
    let found = search(&a, &login, "q=backup&kinds=note,host&limit=2").await;
    assert_eq!(kinds(&found.body), ["note"], "{}", found.body);
    let group = &found.body["groups"][0];
    assert_eq!(group["total"], 4);
    assert_eq!(group["hits"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn a_host_search_leaves_out_other_hosts_notes() {
    let a = api().await;
    let login = a.admin().await;
    note(&a, &login, Some("nas"), "Fans", "").await;
    note(&a, &login, None, "Fans everywhere", "").await;
    let found = search(&a, &login, "q=fans&host=nas").await;
    assert_eq!(titles(&found.body, "note"), ["Fans"], "{}", found.body);
}

#[tokio::test]
async fn empty_long_and_unknown_requests_are_refused() {
    let a = api().await;
    let login = a.admin().await;
    assert_eq!(
        search(&a, &login, "q=").await.status,
        StatusCode::BAD_REQUEST
    );
    let long = "x".repeat(201);
    assert_eq!(
        search(&a, &login, &format!("q={long}")).await.status,
        StatusCode::BAD_REQUEST
    );
    let unknown = search(&a, &login, "q=nas&kinds=toaster").await;
    assert_eq!(unknown.status, StatusCode::BAD_REQUEST);
    assert!(
        unknown.body["message"]
            .as_str()
            .unwrap()
            .contains("toaster")
    );
    assert_eq!(
        search(&a, &login, "q=nas&host=nowhere").await.status,
        StatusCode::NOT_FOUND
    );
}

/// Publishes `rules` as the active policy.
async fn publish_rules(a: &Api, login: &Login, rules: Value) {
    let draft = a
        .send(
            Method::PUT,
            "/api/v1/policy/draft",
            Some(login),
            Some(json!({ "rules": rules })),
        )
        .await;
    assert_eq!(draft.status, StatusCode::OK, "{}", draft.text);
    let preview = a
        .send(
            Method::POST,
            "/api/v1/policy/preview",
            Some(login),
            Some(json!({ "rules": rules, "base_revision": null })),
        )
        .await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.text);
    let body = json!({
        "revision": draft.body["draft"]["revision"],
        "preview_hash": preview.body["preview_hash"],
        "acknowledged": preview.body["blocking"],
        "password": PASSWORD,
    });
    let published = a
        .send(
            Method::POST,
            "/api/v1/policy/draft/publish",
            Some(login),
            Some(body),
        )
        .await;
    assert!(published.status.is_success(), "{}", published.text);
}

#[tokio::test]
async fn a_rule_is_found_by_the_words_the_policy_page_shows() {
    let a = api().await;
    let login = a.admin().await;
    let rule = json!({
        "id": "no-destruction", "enabled": true, "shadow": false, "locked": false,
        "host": { "kind": "all" }, "capability": { "kind": "effect", "effect": "destructive" },
        "targets": { "kind": "any" }, "conditions": [], "outcome": "deny", "note": "",
    });
    publish_rules(&a, &login, json!([rule])).await;
    for query in [
        "anything destructive",
        "anything destr",
        "destructive never",
    ] {
        let found = search(&a, &login, &format!("q={query}&kinds=rule")).await;
        assert_eq!(found.status, StatusCode::OK, "{}", found.text);
        assert_eq!(
            titles(&found.body, "rule"),
            ["Anything destructive"],
            "{query}"
        );
    }
}
