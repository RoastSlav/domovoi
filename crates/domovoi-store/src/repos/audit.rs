//! The audit log: append and list only. The database rejects every `UPDATE` and `DELETE`
//! on `audit_log` with a trigger (INV-7).

use async_trait::async_trait;
use domovoi_core::ports::{AuditEvent, AuditFilter, AuditLog, Page, Paged, StoreError};

use crate::audit_chain::insert_audit;
use crate::codec::{Cursor, fetch_limit, from_json, from_ms, ms, paginate};
use crate::db::Store;
use crate::error::db;
use crate::filters::Filtered;

#[derive(sqlx::FromRow)]
struct AuditRow {
    seq: i64,
    at: i64,
    actor: String,
    kind: String,
    subject: String,
    detail: String,
}

#[async_trait]
impl AuditLog for Store {
    async fn append(&self, event: &AuditEvent) -> Result<u64, StoreError> {
        let what = format!("an audit row ({})", event.kind);
        let mut tx = crate::pool_wait::begin_immediate(&self.write, &what)
            .await
            .map_err(db)?;
        let seq = insert_audit(&mut tx, event).await?;
        tx.commit().await.map_err(db)?;
        Ok(seq)
    }

    async fn list(
        &self,
        filter: &AuditFilter,
        page: &Page,
    ) -> Result<Paged<AuditEvent>, StoreError> {
        let (after, _) = Cursor::bind(page.cursor.as_deref())?;
        let limit = page.effective_limit();
        let mut query =
            Filtered::new("SELECT seq, at, actor, kind, subject, detail FROM audit_log");
        if let Some(actor) = &filter.actor {
            query.and_bind("actor = ", actor.clone());
        }
        if let Some(kind) = &filter.kind {
            query.and_bind("kind = ", kind.clone());
        }
        if let Some(subject) = &filter.subject {
            query.and_bind("subject = ", subject.clone());
        }
        if let Some(since) = filter.since {
            query.and_bind("at >= ", ms(since));
        }
        if let Some(after) = after {
            query.and_bind("seq < ", after);
        }
        let mut query = query.finish(" ORDER BY seq DESC LIMIT ");
        query.push_bind(fetch_limit(limit));
        let rows: Vec<AuditRow> = query
            .build_query_as()
            .fetch_all(&self.read)
            .await
            .map_err(db)?;
        let (rows, next_cursor) = paginate(rows, limit, |r| Cursor {
            key: r.seq,
            id: String::new(),
        });
        let items = rows
            .into_iter()
            .map(|r| {
                Ok(AuditEvent {
                    at: from_ms(r.at)?,
                    actor: r.actor,
                    kind: r.kind,
                    subject: r.subject,
                    detail: from_json(&r.detail, "audit detail")?,
                })
            })
            .collect::<Result<_, StoreError>>()?;
        Ok(Paged { items, next_cursor })
    }
}
