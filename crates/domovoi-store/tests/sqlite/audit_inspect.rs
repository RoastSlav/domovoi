//! `AuditInspect` on SQLite: rows with their chain fields and read-only reads.

use domovoi_core::audit_chain::{BreakReason, ChainStatus, VerifyScope};
use domovoi_core::ports::{
    AuditEvent, AuditFilter, AuditInspect, AuditLog, AuditRowFilter, Page, StoreError,
};
use domovoi_store::Store;
use domovoi_testkit::build::at;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::common::Fresh;

const NO_UPDATE: &str = "CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log BEGIN \
    SELECT RAISE(ABORT, 'audit_log is append-only'); END";
const NO_ANCHOR_UPDATE: &str = "CREATE TRIGGER audit_anchor_no_update BEFORE UPDATE ON audit_anchor BEGIN \
    SELECT RAISE(ABORT, 'audit_anchor is append-only'); END";

async fn append(store: &Store, kind: &str) -> u64 {
    let event = AuditEvent {
        at: at(100),
        actor: "system:test".to_owned(),
        kind: kind.to_owned(),
        subject: "subject".to_owned(),
        detail: Value::Null,
    };
    AuditLog::append(store, &event).await.unwrap()
}

async fn exec(pool: &SqlitePool, sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
        .execute(pool)
        .await
        .unwrap();
}

fn seqs(rows: &[domovoi_core::audit_chain::ChainRow]) -> Vec<u64> {
    rows.iter().map(|r| r.seq).collect()
}

#[tokio::test]
async fn rows_come_newest_first_with_their_chain_fields() {
    let f = Fresh::new().await;
    for _ in 0..3 {
        append(&f.store, "k").await;
    }
    let page = f
        .store
        .rows(&AuditRowFilter::default(), &Page::first(10))
        .await
        .unwrap();
    assert_eq!(seqs(&page.items), [3, 2, 1]);
    assert!(
        page.items
            .iter()
            .all(|r| r.hash.is_some() && r.prev_hash.is_some())
    );
    let anchor = f.store.anchor().await.unwrap().unwrap();
    assert_eq!(page.items[2].prev_hash, Some(anchor.hash()));
    assert_eq!(page.items[1].prev_hash, page.items[2].hash);
    assert_eq!(page.items[0].prev_hash, page.items[1].hash);
}

#[tokio::test]
async fn rows_page_with_a_cursor_until_the_last_page_has_none() {
    let f = Fresh::new().await;
    for _ in 0..5 {
        append(&f.store, "k").await;
    }
    let filter = AuditRowFilter::default();
    let mut page = Page::first(2);
    let mut got = Vec::new();
    loop {
        let out = f.store.rows(&filter, &page).await.unwrap();
        got.push(seqs(&out.items));
        match out.next_cursor {
            Some(c) => {
                page = Page {
                    cursor: Some(c),
                    ..Page::first(2)
                }
            }
            None => break,
        }
    }
    assert_eq!(got, [vec![5, 4], vec![3, 2], vec![1]]);
}

#[tokio::test]
async fn kind_filter_narrows_the_rows() {
    let f = Fresh::new().await;
    append(&f.store, "new.a").await;
    let b = append(&f.store, "new.b").await;
    let filter = AuditRowFilter {
        events: AuditFilter {
            kind: Some("new.b".to_owned()),
            ..AuditFilter::default()
        },
        ..AuditRowFilter::default()
    };
    let out = f.store.rows(&filter, &Page::first(50)).await.unwrap();
    assert_eq!(seqs(&out.items), [b]);
}

#[tokio::test]
async fn a_row_that_lost_its_hash_breaks_the_chain() {
    let f = Fresh::new().await;
    append(&f.store, "k").await;
    append(&f.store, "k").await;
    let pool = f.store.pool_for_tests();
    exec(pool, "DROP TRIGGER audit_log_no_update").await;
    exec(pool, "UPDATE audit_log SET hash = NULL WHERE seq = 2").await;
    exec(pool, NO_UPDATE).await;
    let page = Page::first(10);
    let chained = f
        .store
        .rows(&AuditRowFilter::default(), &page)
        .await
        .unwrap();
    let row = chained.items.iter().find(|r| r.seq == 2).unwrap();
    assert!(row.hash.is_none());
    let report = f.store.verify(VerifyScope::Full).await.unwrap();
    assert!(matches!(
        report.chained,
        ChainStatus::Broken {
            reason: BreakReason::MissingChainFields,
            ..
        }
    ));
}

#[tokio::test]
async fn anchor_head_and_verify_agree_with_the_store_methods() {
    let f = Fresh::new().await;
    append(&f.store, "k").await;
    append(&f.store, "k").await;
    assert_eq!(
        f.store.anchor().await.unwrap(),
        f.store.audit_anchor().await.unwrap()
    );
    assert_eq!(
        f.store.head().await.unwrap(),
        f.store.audit_head().await.unwrap()
    );
    assert_eq!(
        f.store.verify(VerifyScope::Last(1)).await.unwrap(),
        f.store.verify_audit(VerifyScope::Last(1)).await.unwrap()
    );
}

#[tokio::test]
async fn an_edited_anchor_is_an_error_not_a_report() {
    let f = Fresh::new().await;
    append(&f.store, "k").await;
    let pool = f.store.pool_for_tests();
    exec(pool, "DROP TRIGGER audit_anchor_no_update").await;
    exec(pool, "UPDATE audit_anchor SET install_id = 'edited'").await;
    exec(pool, NO_ANCHOR_UPDATE).await;
    assert!(matches!(
        f.store.anchor().await,
        Err(StoreError::Backend(_))
    ));
    assert!(matches!(
        f.store.verify(VerifyScope::Full).await,
        Err(StoreError::Backend(_))
    ));
    let rows = f
        .store
        .rows(&AuditRowFilter::default(), &Page::first(10))
        .await
        .unwrap();
    assert_eq!(rows.items.len(), 1);
}

#[tokio::test]
async fn reading_the_audit_rows_writes_nothing() {
    let f = Fresh::new().await;
    append(&f.store, "k").await;
    let count = || async {
        let a: (i64,) = sqlx::query_as("SELECT count(*) FROM audit_log")
            .fetch_one(f.store.pool_for_tests())
            .await
            .unwrap();
        let b: (i64,) = sqlx::query_as("SELECT count(*) FROM audit_anchor")
            .fetch_one(f.store.pool_for_tests())
            .await
            .unwrap();
        (a.0, b.0)
    };
    let before = count().await;
    f.store
        .rows(&AuditRowFilter::default(), &Page::first(10))
        .await
        .unwrap();
    f.store.anchor().await.unwrap();
    f.store.head().await.unwrap();
    f.store.verify(VerifyScope::Full).await.unwrap();
    f.store.verify(VerifyScope::Last(5)).await.unwrap();
    assert_eq!(count().await, before);
}

async fn append_event(
    store: &Store,
    second: i64,
    actor: &str,
    kind: &str,
    subject: &str,
    detail: Value,
) -> u64 {
    let event = AuditEvent {
        at: at(second),
        actor: actor.to_owned(),
        kind: kind.to_owned(),
        subject: subject.to_owned(),
        detail,
    };
    AuditLog::append(store, &event).await.unwrap()
}

async fn filtered(store: &Store, filter: AuditRowFilter) -> Vec<u64> {
    seqs(&store.rows(&filter, &Page::first(50)).await.unwrap().items)
}

#[tokio::test]
async fn page_filters_narrow_by_group_who_time_host_and_text() {
    use domovoi_core::ports::ActorClass;
    use serde_json::json;
    let f = Fresh::new().await;
    let s = &f.store;
    let fact = append_event(
        s,
        100,
        "user:1",
        "knowledge.fact.asserted",
        "fact:1",
        json!({"subject": "host:h1"}),
    )
    .await;
    let icon = append_event(
        s,
        200,
        "system:hub",
        "host.icon_set",
        "host:h2",
        Value::Null,
    )
    .await;
    let chat = append_event(
        s,
        300,
        "chat:discord:9",
        "chat.ack",
        "incident:7",
        json!({"note": "Disk FULL on nas"}),
    )
    .await;
    let near = append_event(
        s,
        400,
        "hub:known-condition",
        "knowledgex.other",
        "x",
        Value::Null,
    )
    .await;
    let none = AuditRowFilter::default;
    let group = AuditRowFilter {
        kind_group: Some("knowledge".to_owned()),
        ..none()
    };
    assert_eq!(filtered(s, group).await, [fact]);
    let domovoi = AuditRowFilter {
        who: Some(ActorClass::Domovoi),
        ..none()
    };
    assert_eq!(filtered(s, domovoi).await, [near, icon]);
    let person = AuditRowFilter {
        who: Some(ActorClass::Person),
        ..none()
    };
    assert_eq!(filtered(s, person).await, [fact]);
    let window = AuditRowFilter {
        events: AuditFilter {
            since: Some(at(200)),
            ..AuditFilter::default()
        },
        until: Some(at(400)),
        ..none()
    };
    assert_eq!(filtered(s, window).await, [chat, icon]);
    let h1 = AuditRowFilter {
        host: Some("h1".to_owned()),
        ..none()
    };
    assert_eq!(filtered(s, h1).await, [fact]);
    let h2 = AuditRowFilter {
        host: Some("h2".to_owned()),
        ..none()
    };
    assert_eq!(filtered(s, h2).await, [icon]);
    let text = AuditRowFilter {
        text: Some("disk full".to_owned()),
        ..none()
    };
    assert_eq!(filtered(s, text).await, [chat]);
}
