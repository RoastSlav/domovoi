//! Reading operations. Writing them is the unit of work's job: see `uow/operations.rs`.

use async_trait::async_trait;
use domovoi_core::ports::{OperationFilter, OperationRepo, Page, Paged, StoreError, Versioned};
use domovoi_core::{
    ContractId, ExecutionId, ExecutionRecord, HostId, IncidentId, Operation, OperationId,
    OperationSnapshot,
};
use jiff::Timestamp;

use super::operations_rows::{ExecutionRow, OperationRow, execution_columns, operation_columns};
use crate::codec::{Cursor, fetch_limit, json, ms, paginate};
use crate::db::Store;
use crate::error::db;
use crate::filters::Filtered;

#[async_trait]
impl OperationRepo for Store {
    async fn get(&self, id: OperationId) -> Result<Option<Versioned<Operation>>, StoreError> {
        const SQL: &str = concat!(operation_columns!(), " WHERE id = ?");
        let row: Option<OperationRow> = sqlx::query_as(SQL)
            .bind(id.to_string())
            .fetch_optional(&self.read)
            .await
            .map_err(db)?;
        row.map(OperationRow::into_versioned).transpose()
    }

    async fn load(&self, id: OperationId) -> Result<Option<OperationSnapshot>, StoreError> {
        super::operations_load::load(self, id).await
    }

    async fn load_many(&self, ids: &[OperationId]) -> Result<Vec<OperationSnapshot>, StoreError> {
        super::operations_load::load_many(self, ids).await
    }

    async fn list(
        &self,
        filter: &OperationFilter,
        page: &Page,
    ) -> Result<Paged<Operation>, StoreError> {
        let (after_key, after_id) = Cursor::bind(page.cursor.as_deref())?;
        let limit = page.effective_limit();
        let mut query = Filtered::new(operation_columns!());
        if let Some(status) = &filter.status {
            query.and_bind("status = ", status.clone());
        }
        if let Some(incident) = filter.incident {
            query
                .and()
                .push(
                    "EXISTS (SELECT 1 FROM operation_incidents i \
                     WHERE i.operation_id = operations.id AND i.incident_id = ",
                )
                .push_bind(incident.to_string())
                .push(")");
        }
        if let Some(host) = filter.host {
            query
                .and()
                .push(
                    "EXISTS (SELECT 1 FROM json_each(operations.pinned) p \
                     WHERE json_extract(p.value, '$.host') = ",
                )
                .push_bind(host.to_string())
                .push(")");
        }
        if let Some(kind) = filter.kind {
            query.and_bind("kind = ", kind.as_str());
        }
        if let Some(key) = after_key {
            query
                .and()
                .push("(created_at < ")
                .push_bind(key)
                .push(" OR (created_at = ")
                .push_bind(key)
                .push(" AND id < ")
                .push_bind(after_id)
                .push("))");
        }
        let mut query = query.finish(" ORDER BY created_at DESC, id DESC LIMIT ");
        query.push_bind(fetch_limit(limit));
        let rows: Vec<OperationRow> = query
            .build_query_as()
            .fetch_all(&self.read)
            .await
            .map_err(db)?;
        let operations = rows
            .into_iter()
            .map(OperationRow::into_versioned)
            .collect::<Result<Vec<_>, _>>()?;
        let (operations, next_cursor) = paginate(operations, limit, |row| Cursor {
            key: ms(row.value.created_at),
            id: row.value.id.to_string(),
        });
        Ok(Paged {
            items: operations.into_iter().map(|row| row.value).collect(),
            next_cursor,
        })
    }

    async fn for_incident(&self, incident: IncidentId) -> Result<Vec<Operation>, StoreError> {
        const SQL: &str = concat!(
            operation_columns!(),
            " WHERE id IN (SELECT operation_id FROM operation_incidents WHERE incident_id = ?) \
             ORDER BY created_at DESC, id DESC"
        );
        let rows: Vec<OperationRow> = sqlx::query_as(SQL)
            .bind(incident.to_string())
            .fetch_all(&self.read)
            .await
            .map_err(db)?;
        rows.into_iter().map(OperationRow::into_operation).collect()
    }

    async fn execution(
        &self,
        id: ExecutionId,
    ) -> Result<Option<Versioned<ExecutionRecord>>, StoreError> {
        const SQL: &str = concat!(execution_columns!(), " WHERE executions.execution_id = ?");
        let row: Option<ExecutionRow> = sqlx::query_as(SQL)
            .bind(id.to_string())
            .fetch_optional(&self.read)
            .await
            .map_err(db)?;
        row.map(ExecutionRow::into_versioned).transpose()
    }

    async fn dispatched_on(&self, host: HostId) -> Result<Vec<ExecutionRecord>, StoreError> {
        const SQL: &str = concat!(
            execution_columns!(),
            " WHERE host_id = ? AND \
             (SELECT status FROM steps WHERE steps.id = executions.execution_id) = 'running' \
             ORDER BY created_at, executions.execution_id"
        );
        let rows: Vec<ExecutionRow> = sqlx::query_as(SQL)
            .bind(host.to_string())
            .fetch_all(&self.read)
            .await
            .map_err(db)?;
        rows.into_iter().map(ExecutionRow::into_record).collect()
    }

    async fn dispatched_since(
        &self,
        host: HostId,
        contract: &ContractId,
        since: Timestamp,
    ) -> Result<u32, StoreError> {
        const SQL: &str = "SELECT count(*) FROM executions \
            WHERE host_id = ? AND contract = ? AND dispatched_at >= ?";
        let (count,): (i64,) = sqlx::query_as(SQL)
            .bind(host.to_string())
            .bind(contract.as_str())
            .bind(ms(since))
            .fetch_one(&self.read)
            .await
            .map_err(db)?;
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    async fn dispatched_between(
        &self,
        host: HostId,
        from: Timestamp,
        to: Timestamp,
    ) -> Result<Vec<ExecutionRecord>, StoreError> {
        const SQL: &str = concat!(
            execution_columns!(),
            " WHERE host_id = ? AND dispatched_at >= ? AND dispatched_at <= ? \
             ORDER BY dispatched_at, executions.execution_id"
        );
        let rows: Vec<ExecutionRow> = sqlx::query_as(SQL)
            .bind(host.to_string())
            .bind(ms(from))
            .bind(ms(to))
            .fetch_all(&self.read)
            .await
            .map_err(db)?;
        rows.into_iter().map(ExecutionRow::into_record).collect()
    }

    async fn with_status(
        &self,
        statuses: &[&str],
        limit: u16,
    ) -> Result<Vec<Operation>, StoreError> {
        const SQL: &str = concat!(
            operation_columns!(),
            " WHERE status IN (SELECT value FROM json_each(?1)) \
             ORDER BY created_at, id LIMIT ?2"
        );
        let rows: Vec<OperationRow> = sqlx::query_as(SQL)
            .bind(json(statuses)?)
            .bind(i64::from(limit.clamp(1, Page::MAX_LIMIT)))
            .fetch_all(&self.read)
            .await
            .map_err(db)?;
        rows.into_iter().map(OperationRow::into_operation).collect()
    }
}
