//! Listings with several filters set at once, walked page by page with the cursor.

use domovoi_core::ports::{
    AuditEvent, AuditFilter, AuditLog, IncidentFilter, IncidentRepo, OperationFilter,
    OperationRepo, Page, Paged,
};
use domovoi_core::{
    Budgets, CheckKey, HostId, Incident, IncidentId, OperationId, PinnedSubject, TargetKey,
};
use domovoi_testkit::build::{T0, at, open_incident, resolved_incident};

use crate::common::Fresh;

/// Every item of a listing, two per page, following the cursor to the end.
async fn walk<T, F, Fut>(mut list: F) -> Vec<T>
where
    F: FnMut(Page) -> Fut,
    Fut: std::future::Future<Output = Paged<T>>,
{
    let mut page = Page::first(2);
    let mut all = Vec::new();
    loop {
        let got = list(page).await;
        assert!(got.items.len() <= 2);
        all.extend(got.items);
        match got.next_cursor {
            Some(cursor) => {
                page = Page {
                    cursor: Some(cursor),
                    limit: 2,
                }
            }
            None => return all,
        }
    }
}

#[tokio::test]
async fn audit_list_combines_filters_with_the_cursor() {
    let fresh = Fresh::new().await;
    for n in 0..12_i64 {
        let event = AuditEvent {
            at: at(n),
            actor: if n % 2 == 0 { "user:a" } else { "user:b" }.to_owned(),
            kind: if n % 3 == 0 { "x.one" } else { "x.two" }.to_owned(),
            subject: "thing:1".to_owned(),
            detail: serde_json::json!({ "n": n }),
        };
        fresh.store.append(&event).await.unwrap();
    }
    let filter = AuditFilter {
        actor: Some("user:a".to_owned()),
        kind: Some("x.two".to_owned()),
        subject: Some("thing:1".to_owned()),
        since: Some(at(3)),
    };
    let got = walk(|page| {
        let store = fresh.store.clone();
        let filter = filter.clone();
        async move { AuditLog::list(&store, &filter, &page).await.unwrap() }
    })
    .await;
    let seen: Vec<i64> = got
        .iter()
        .map(|e| e.detail["n"].as_i64().unwrap())
        .collect();
    // Even n (user:a), not a multiple of 3 (x.two), at or after 3; newest first.
    assert_eq!(seen, vec![10, 8, 4]);
}

#[tokio::test]
async fn incident_list_combines_filters_with_the_cursor() {
    let fresh = Fresh::new().await;
    let host = HostId::new();
    let other = HostId::new();
    let mut expected: Vec<IncidentId> = Vec::new();
    for n in 0..5 {
        let disk = open_incident(host, "disk.free", Some(&format!("/mnt/{n}"))).unwrap();
        expected.push(disk.id());
        let rows: [Incident; 3] = [
            disk,
            open_incident(host, "unit.failed", Some(&format!("u{n}"))).unwrap(),
            resolved_incident(host, "disk.full", Some(&format!("/d{n}")), at(5)).unwrap(),
        ];
        for incident in rows {
            IncidentRepo::insert(&fresh.store, &incident).await.unwrap();
        }
        let elsewhere = open_incident(other, "disk.free", Some(&format!("/mnt/{n}"))).unwrap();
        IncidentRepo::insert(&fresh.store, &elsewhere)
            .await
            .unwrap();
    }
    let filter = IncidentFilter {
        host: Some(host),
        active: Some(true),
        opened_since: Some(T0),
        text: Some("disk".to_owned()),
        ..IncidentFilter::default()
    };
    let got = walk(|page| {
        let store = fresh.store.clone();
        let filter = filter.clone();
        async move { IncidentRepo::list(&store, &filter, &page).await.unwrap() }
    })
    .await;
    // Every incident opens at T0, so the id orders them, newest (largest) first.
    expected.sort();
    expected.reverse();
    assert_eq!(got.iter().map(Incident::id).collect::<Vec<_>>(), expected);

    let resolved = IncidentFilter {
        host: Some(host),
        active: Some(false),
        ..IncidentFilter::default()
    };
    let got = walk(|page| {
        let store = fresh.store.clone();
        let filter = resolved.clone();
        async move { IncidentRepo::list(&store, &filter, &page).await.unwrap() }
    })
    .await;
    assert_eq!(got.len(), 5);
    assert!(got.iter().all(|i| i.check().as_str() == "disk.full"));
}

/// Inserts an operation row by raw SQL, pinned to `host`, created at second `secs`.
async fn raw_operation(fresh: &Fresh, status: &str, host: HostId, secs: i64) -> OperationId {
    let id = OperationId::new();
    let pinned = vec![PinnedSubject {
        host,
        check: CheckKey::parse("container.down").unwrap(),
        target: Some(TargetKey::parse("plex").unwrap()),
    }];
    sqlx::query(
        "INSERT INTO operations (id, kind, goal, status, budgets, pinned, created_at, updated_at) \
         VALUES (?, 'investigate', 'a goal', ?, ?, ?, ?, 0)",
    )
    .bind(id.to_string())
    .bind(status)
    .bind(serde_json::to_string(&Budgets::default()).unwrap())
    .bind(serde_json::to_string(&pinned).unwrap())
    .bind(secs * 1000)
    .execute(fresh.store.pool_for_tests())
    .await
    .unwrap();
    id
}

#[tokio::test]
async fn operation_list_combines_filters_with_the_cursor() {
    let fresh = Fresh::new().await;
    let host = HostId::new();
    let other = HostId::new();
    let mut expected = Vec::new();
    for n in 0..5 {
        // Two share each timestamp, so the cursor's id part matters too.
        for _ in 0..2 {
            expected.push((n, raw_operation(&fresh, "queued", host, n).await));
        }
        raw_operation(&fresh, "completed", host, n).await;
        raw_operation(&fresh, "queued", other, n).await;
    }
    let filter = OperationFilter {
        status: Some("queued".to_owned()),
        host: Some(host),
        kind: Some(domovoi_core::OperationKind::Investigate),
        ..OperationFilter::default()
    };
    let got = walk(|page| {
        let store = fresh.store.clone();
        let filter = filter.clone();
        async move { OperationRepo::list(&store, &filter, &page).await.unwrap() }
    })
    .await;
    expected.sort();
    expected.reverse();
    let expected: Vec<OperationId> = expected.into_iter().map(|(_, id)| id).collect();
    assert_eq!(got.iter().map(|o| o.id).collect::<Vec<_>>(), expected);
}
