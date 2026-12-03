//! Approving a proposed container restart on the existing approval route (ADR 0045): the password
//! and the container's name typed out, bound to the plan hash that holds the container's full id.
//! Chat and a changed container are refused.

use std::collections::BTreeMap;

use axum::http::StatusCode;
use domovoi_core::capability::{TargetName, TargetQuery};
use domovoi_core::ports::{InteractionSink, Presence, TargetResolver};
use domovoi_core::{
    ApprovalChannel, CapabilityPlan, CheckKey, ContractId, ExecutionId, ExecutionIntent,
    InteractionReply, JournalEpoch, OperationId, StepId, TargetKey,
};
use domovoi_engine::chat_token::{mint_token, token_hash};
use domovoi_engine::operations::ExecutionRequest;
use serde_json::json;
use uuid::Uuid;

use crate::api_harness::{Api, PASSWORD, api_with_operations, t0};
use crate::interactions::{ALLOWED, chat, press};

const OLD_ID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const NEW_ID: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn connect(a: &Api) {
    a.link.set_presence(
        a.nas.id,
        Presence::Connected {
            since: t0(),
            version: "0.1.0".to_owned(),
        },
    );
    a.link.set_journal_epoch(
        a.nas.id,
        JournalEpoch::from_uuid(Uuid::from_u128(a.nas.id.as_uuid().as_u128())),
    );
}

async fn propose(a: &Api) -> (OperationId, StepId) {
    let op = a.create_operation("restart plex", true).await;
    let request = ExecutionRequest {
        intent: ExecutionIntent {
            contract: ContractId::parse("container.restart").unwrap(),
            contract_version: 1,
            host: a.nas.id,
            check: CheckKey::parse("container.down").unwrap(),
            target: Some(TargetKey::parse("plex").unwrap()),
            args: BTreeMap::from([("container".to_owned(), "plex".to_owned())]),
            retry_of: None,
        },
        parent: None,
        caused_by: None,
    };
    let step = a
        .ops()
        .propose_execution(op, request)
        .await
        .expect("the restart is proposed");
    (op, step)
}

async fn stored(a: &Api, op: OperationId, step: StepId) -> domovoi_core::ExecutionRecord {
    let snapshot = a
        .state
        .deps()
        .operation_repo
        .load(op)
        .await
        .unwrap()
        .unwrap();
    snapshot.execution_of(step).unwrap().value.clone()
}

fn uri(op: OperationId, step: StepId) -> String {
    format!("/api/v1/operations/{op}/steps/{step}/approve")
}

#[tokio::test]
async fn the_proposal_binds_the_full_container_id_and_a_recreated_container_changes_it() {
    let a = api_with_operations().await;
    connect(&a);
    a.resolver.set_container(a.nas.id, "plex", OLD_ID);
    let (op, step) = propose(&a).await;
    let row = stored(&a, op, step).await;

    let hash_for = async |id: &str| {
        a.resolver.set_container(a.nas.id, "plex", id);
        let resolved = a
            .resolver
            .resolve(TargetQuery::Container {
                host: a.nas.id,
                name: TargetName::parse("plex").unwrap(),
            })
            .await
            .unwrap();
        CapabilityPlan::container_restart(
            a.nas.id,
            &resolved.host_key,
            &resolved.identity,
            &row.args,
            ExecutionId::from_step(step),
        )
        .hash()
    };
    assert_eq!(row.plan_hash, hash_for(OLD_ID).await);
    assert_ne!(row.plan_hash, hash_for(NEW_ID).await);
}

#[tokio::test]
async fn a_person_approves_a_container_restart_with_the_password_and_the_typed_name() {
    let a = api_with_operations().await;
    let login = a.admin().await;
    connect(&a);
    a.resolver.set_container(a.nas.id, "plex", OLD_ID);
    let (op, step) = propose(&a).await;
    let hash = stored(&a, op, step).await.plan_hash.to_string();

    for body in [
        json!({ "plan_hash": hash, "confirm_text": "plex" }),
        json!({ "plan_hash": hash, "confirm_text": "plex", "password": "wrong" }),
        json!({ "plan_hash": hash, "confirm_text": "plex2", "password": PASSWORD }),
        json!({ "plan_hash": hash, "password": PASSWORD }),
    ] {
        let reply = a.post(&uri(op, step), &login, body).await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{}", reply.text);
    }
    assert!(stored(&a, op, step).await.approval().is_none());

    let ok = a
        .post(
            &uri(op, step),
            &login,
            json!({ "plan_hash": hash, "confirm_text": "plex", "password": PASSWORD }),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.text);
    let approval = stored(&a, op, step).await;
    let approval = approval.approval().expect("approved");
    assert!(matches!(
        approval.approval().channel(),
        ApprovalChannel::Web {
            typed_confirmation: true
        }
    ));
}

#[tokio::test]
async fn a_wrong_typed_name_for_a_restart_asks_for_the_container_or_unit_name() {
    let a = api_with_operations().await;
    let login = a.admin().await;
    connect(&a);
    a.resolver.set_container(a.nas.id, "plex", OLD_ID);
    let (op, step) = propose(&a).await;
    let hash = stored(&a, op, step).await.plan_hash.to_string();
    let reply = a
        .post(
            &uri(op, step),
            &login,
            json!({ "plan_hash": hash, "confirm_text": "plex2", "password": PASSWORD }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN, "{}", reply.text);
    assert!(
        reply.text.contains("name of the container or unit"),
        "{}",
        reply.text
    );
    assert!(!reply.text.contains("skill"), "{}", reply.text);
}

#[tokio::test]
async fn a_wrong_plan_hash_does_not_approve_a_container_restart() {
    let a = api_with_operations().await;
    let login = a.admin().await;
    connect(&a);
    a.resolver.set_container(a.nas.id, "plex", OLD_ID);
    let (op, step) = propose(&a).await;
    let other = "0".repeat(64);
    let reply = a
        .post(
            &uri(op, step),
            &login,
            json!({ "plan_hash": other, "confirm_text": "plex", "password": PASSWORD }),
        )
        .await;
    assert!(!reply.status.is_success(), "{}", reply.text);
    assert!(stored(&a, op, step).await.approval().is_none());
}

#[tokio::test]
async fn chat_cannot_approve_a_container_restart() {
    let a = api_with_operations().await;
    a.admin().await;
    connect(&a);
    a.resolver.set_container(a.nas.id, "plex", OLD_ID);
    let (op, step) = propose(&a).await;
    let token = mint_token();
    a.ops()
        .rotate_chat_token(op, step, token_hash(&token))
        .await
        .unwrap();
    let hash = stored(&a, op, step).await.plan_hash;
    let c = chat(&a).await;
    let button = domovoi_core::CardButton::Approve {
        execution: ExecutionId::from_step(step),
        token,
        plan_prefix: Some(hex::encode(&hash.as_bytes()[..3])),
    };
    let reply = c.authorizer.deliver(press(&a, ALLOWED, button)).await;
    assert!(
        matches!(&reply, InteractionReply::Rejected { reason } if reason.contains("web UI")),
        "{reply:?}"
    );
    assert!(stored(&a, op, step).await.approval().is_none());
}
