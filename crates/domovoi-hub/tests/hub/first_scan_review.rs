//! The review of what a new host's first scan found, over the API.

use axum::http::StatusCode;
use domovoi_core::first_scan::{FIRST_RUN_AUTHOR, FIRST_RUN_NOTE};
use domovoi_core::ports::{AckRepo, IncidentRepo};
use domovoi_core::{
    AckRule, AckRuleId, CheckKey, Evidence, EvidenceValue, IncidentStatus, Severity, Signal,
    SignalClass, SourceKind, TargetKey, TargetPattern, stamp_first_scan,
};
use serde_json::{Value, json};

use crate::api_harness::{Api, Login, api};

/// A finding the hub stamped as found on the nas's first scan.
fn stamped(a: &Api, check: &str, target: &str, severity: Severity) -> Signal {
    Signal::firing(
        SourceKind::Agent,
        a.nas.id,
        CheckKey::parse(check).unwrap(),
        Some(TargetKey::parse(target).unwrap()),
        severity,
        format!("{check} on {target}"),
        a.now(),
    )
    .with_class(SignalClass::Immediate)
    .with_evidence(stamp_first_scan(&Evidence::new(), true))
}

async fn found(a: &Api, signals: Vec<Signal>) {
    a.manager.ingest(signals).await.unwrap();
}

async fn review(a: &Api, login: &Login) -> Value {
    let reply = a.get("/api/v1/hosts/nas/first-scan", login).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    reply.body
}

fn decision_uri(id: &str) -> String {
    format!("/api/v1/incidents/{id}/first-scan-decision")
}

fn incident_id(review: &Value, check: &str) -> String {
    review["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["findings"].as_array().unwrap())
        .find(|f| f["incident"]["check"] == check)
        .unwrap_or_else(|| panic!("no {check} finding in {review}"))["incident"]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn the_review_lists_real_findings_worst_first_then_history_and_counts_what_waits() {
    let a = api().await;
    let login = a.admin().await;
    found(
        &a,
        vec![
            stamped(
                &a,
                "unit.failed",
                "smartmontools.service",
                Severity::Warning,
            ),
            stamped(&a, "disk.free", "/", Severity::Critical),
            stamped(&a, "security.ssh_login", "root", Severity::Info),
        ],
    )
    .await;

    let body = review(&a, &login).await;
    assert_eq!(body["waiting"], 3);
    let groups = body["groups"].as_array().unwrap();
    assert_eq!(groups[0]["class"], "real");
    assert_eq!(groups[1]["class"], "history");
    let real = groups[0]["findings"].as_array().unwrap();
    assert_eq!(real[0]["incident"]["check"], "disk.free", "worst first");
    assert_eq!(real[1]["incident"]["check"], "unit.failed");
    assert_eq!(
        groups[1]["findings"][0]["incident"]["check"],
        "security.ssh_login"
    );

    let host = a.get("/api/v1/hosts/nas", &login).await;
    assert_eq!(host.body["host"]["first_scan_waiting"], 3, "{}", host.text);
}

#[tokio::test]
async fn deciding_expected_makes_a_known_condition_closes_the_incident_and_audits_the_person() {
    let a = api().await;
    let login = a.admin().await;
    found(
        &a,
        vec![stamped(
            &a,
            "unit.failed",
            "smartmontools.service",
            Severity::Warning,
        )],
    )
    .await;
    let id = incident_id(&review(&a, &login).await, "unit.failed");

    let reply = a
        .post(
            &decision_uri(&id),
            &login,
            json!({ "decision": "expected", "note": "smartd is not used on this box", "expires_in_minutes": 1440 }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);

    let rules = AckRepo::list_rules(&*a.store).await.unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].note, "smartd is not used on this box");
    assert_eq!(rules[0].check.as_str(), "unit.failed");
    assert!(
        rules[0].expires_at.is_some(),
        "the optional expiry was kept"
    );
    let incident = IncidentRepo::get(&*a.store, id.parse().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(incident.status(), IncidentStatus::Resolved);

    let audited = a.audit_events("first_scan.decided").await;
    assert_eq!(audited.len(), 1, "one audit row for the decision");
    assert!(
        audited[0].actor.starts_with("user:"),
        "{}",
        audited[0].actor
    );
    assert_eq!(audited[0].detail["decision"], "expected");
    let body = review(&a, &login).await;
    assert_eq!(body["waiting"], 0);
    assert_eq!(body["groups"][0]["findings"][0]["decision"], "expected");
}

#[tokio::test]
async fn deciding_problem_keeps_the_incident_and_takes_it_off_the_waiting_list() {
    let a = api().await;
    let login = a.admin().await;
    found(&a, vec![stamped(&a, "disk.free", "/", Severity::Critical)]).await;
    let id = incident_id(&review(&a, &login).await, "disk.free");

    let reply = a
        .post(&decision_uri(&id), &login, json!({ "decision": "problem" }))
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text);

    let incident = IncidentRepo::get(&*a.store, id.parse().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_ne!(
        incident.status(),
        IncidentStatus::Resolved,
        "it stays an incident"
    );
    assert!(
        AckRepo::list_rules(&*a.store).await.unwrap().is_empty(),
        "no known condition"
    );
    let body = review(&a, &login).await;
    assert_eq!(body["waiting"], 0);
    assert_eq!(body["groups"][0]["findings"][0]["decision"], "problem");
    let again = a
        .post(&decision_uri(&id), &login, json!({ "decision": "problem" }))
        .await;
    assert_eq!(
        again.status,
        StatusCode::CONFLICT,
        "a finding is decided once"
    );
}

#[tokio::test]
async fn an_expected_decision_needs_a_note_and_an_ordinary_incident_cannot_be_decided() {
    let a = api().await;
    let login = a.admin().await;
    found(
        &a,
        vec![stamped(&a, "unit.failed", "x.service", Severity::Warning)],
    )
    .await;
    let id = incident_id(&review(&a, &login).await, "unit.failed");
    let bare = a
        .post(
            &decision_uri(&id),
            &login,
            json!({ "decision": "expected" }),
        )
        .await;
    assert_eq!(bare.status, StatusCode::BAD_REQUEST, "{}", bare.text);
    assert!(AckRepo::list_rules(&*a.store).await.unwrap().is_empty());

    let ordinary = a
        .post(
            &decision_uri(&a.incident.id().to_string()),
            &login,
            json!({ "decision": "problem" }),
        )
        .await;
    assert_eq!(ordinary.status, StatusCode::CONFLICT, "{}", ordinary.text);
}

#[tokio::test]
async fn marking_the_known_group_expected_leaves_the_real_findings_waiting() {
    let a = api().await;
    let login = a.admin().await;
    for port in ["0.0.0.0:22/tcp", "0.0.0.0:80/tcp"] {
        AckRepo::put_rule(
            &*a.store,
            &AckRule {
                id: AckRuleId::new(),
                host: Some(a.nas.id),
                check: CheckKey::parse("security.new_port").unwrap(),
                target_pattern: Some(TargetPattern::parse(port).unwrap()),
                predicates: Vec::new(),
                note: FIRST_RUN_NOTE.to_owned(),
                expires_at: None,
                created_at: Some(a.now()),
                created_by: Some(FIRST_RUN_AUTHOR.to_owned()),
            },
        )
        .await
        .unwrap();
    }
    found(
        &a,
        vec![stamped(&a, "unit.failed", "x.service", Severity::Warning)],
    )
    .await;
    let before = review(&a, &login).await;
    assert_eq!(
        before["known"].as_array().unwrap().len(),
        2,
        "listed, never hidden"
    );
    assert_eq!(before["known_unreviewed"], 2);

    let reply = a
        .post(
            "/api/v1/hosts/nas/first-scan/accept-known",
            &login,
            json!({}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text);
    assert_eq!(reply.body["accepted"], 2);
    let after = review(&a, &login).await;
    assert_eq!(after["known"].as_array().unwrap().len(), 2, "still listed");
    assert_eq!(after["known_unreviewed"], 0);
    assert_eq!(
        after["waiting"], 1,
        "the failed unit still needs its own decision"
    );
    assert_eq!(a.audit_events("ack_rule.reviewed").await.len(), 2);
}

#[tokio::test]
async fn the_review_needs_a_session() {
    let a = api().await;
    let reply = a
        .send(
            axum::http::Method::GET,
            "/api/v1/hosts/nas/first-scan",
            None,
            None,
        )
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    let _ = EvidenceValue::Bool(true);
}
