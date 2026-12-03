//! Loading operation snapshots: one at a time, or a page of them in one read.

use std::collections::HashMap;

use domovoi_core::ports::{StoreError, Versioned};
use domovoi_core::{OperationId, OperationSnapshot};
use sqlx::SqliteConnection;

use super::operations_rows::{
    EdgeRow, ExecutionRow, OperationRow, StepRow, execution_columns, operation_columns,
    step_columns,
};
use crate::codec::{json, parse};
use crate::db::Store;
use crate::error::db;

/// The rows behind one snapshot, each list already in snapshot order.
#[derive(Default)]
struct Parts {
    steps: Vec<StepRow>,
    edges: Vec<EdgeRow>,
    executions: Vec<ExecutionRow>,
    incidents: Vec<String>,
}

impl Parts {
    /// The snapshot of `row` with these parts.
    fn assemble(self, row: OperationRow) -> Result<OperationSnapshot, StoreError> {
        let Versioned {
            value: operation,
            version,
        } = row.into_versioned()?;
        Ok(OperationSnapshot {
            operation,
            version,
            steps: self
                .steps
                .into_iter()
                .map(StepRow::into_record)
                .collect::<Result<_, _>>()?,
            edges: self
                .edges
                .into_iter()
                .map(EdgeRow::into_edge)
                .collect::<Result<_, _>>()?,
            executions: self
                .executions
                .into_iter()
                .map(ExecutionRow::into_versioned)
                .collect::<Result<_, _>>()?,
            incidents: self
                .incidents
                .into_iter()
                .map(|incident| parse(&incident, "incident id"))
                .collect::<Result<_, _>>()?,
        })
    }
}

/// The snapshot of the operation with `id`, read on `conn` (inside the caller's transaction).
async fn load_one(
    conn: &mut SqliteConnection,
    id: OperationId,
) -> Result<Option<OperationSnapshot>, StoreError> {
    const OPERATION: &str = concat!(operation_columns!(), " WHERE id = ?");
    const STEPS: &str = concat!(step_columns!(), " WHERE operation_id = ? ORDER BY ordinal");
    const EDGES: &str = "SELECT operation_id, from_step, to_step, kind FROM step_edges \
        WHERE operation_id = ? ORDER BY rowid";
    const EXECUTIONS: &str = concat!(
        execution_columns!(),
        " WHERE operation_id = ? ORDER BY \
         (SELECT ordinal FROM steps WHERE steps.id = executions.execution_id)"
    );
    const INCIDENTS: &str = "SELECT incident_id FROM operation_incidents \
        WHERE operation_id = ? ORDER BY incident_id";
    let key = id.to_string();
    let row: Option<OperationRow> = sqlx::query_as(OPERATION)
        .bind(&key)
        .fetch_optional(&mut *conn)
        .await
        .map_err(db)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let steps = sqlx::query_as(STEPS)
        .bind(&key)
        .fetch_all(&mut *conn)
        .await
        .map_err(db)?;
    let edges = sqlx::query_as(EDGES)
        .bind(&key)
        .fetch_all(&mut *conn)
        .await
        .map_err(db)?;
    let executions = sqlx::query_as(EXECUTIONS)
        .bind(&key)
        .fetch_all(&mut *conn)
        .await
        .map_err(db)?;
    let incidents: Vec<(String,)> = sqlx::query_as(INCIDENTS)
        .bind(&key)
        .fetch_all(&mut *conn)
        .await
        .map_err(db)?;
    let parts = Parts {
        steps,
        edges,
        executions,
        incidents: incidents.into_iter().map(|(id,)| id).collect(),
    };
    parts.assemble(row).map(Some)
}

/// The snapshot of the operation with `id`, from one read transaction.
pub(super) async fn load(
    store: &Store,
    id: OperationId,
) -> Result<Option<OperationSnapshot>, StoreError> {
    // One read transaction: every query sees the same snapshot.
    let mut tx = store.read.begin().await.map_err(db)?;
    let snapshot = load_one(&mut tx, id).await?;
    tx.commit().await.map_err(db)?;
    Ok(snapshot)
}

/// The snapshots of `ids` in their order, missing ids left out and repeats returned once,
/// from one read transaction with one query per table.
pub(super) async fn load_many(
    store: &Store,
    ids: &[OperationId],
) -> Result<Vec<OperationSnapshot>, StoreError> {
    const OPERATIONS: &str = concat!(
        operation_columns!(),
        " WHERE id IN (SELECT value FROM json_each(?1))"
    );
    const STEPS: &str = concat!(
        step_columns!(),
        " WHERE operation_id IN (SELECT value FROM json_each(?1)) ORDER BY operation_id, ordinal"
    );
    const EDGES: &str = "SELECT operation_id, from_step, to_step, kind FROM step_edges \
        WHERE operation_id IN (SELECT value FROM json_each(?1)) ORDER BY operation_id, rowid";
    const EXECUTIONS: &str = concat!(
        execution_columns!(),
        " WHERE operation_id IN (SELECT value FROM json_each(?1)) ORDER BY operation_id, \
         (SELECT ordinal FROM steps WHERE steps.id = executions.execution_id)"
    );
    const INCIDENTS: &str = "SELECT operation_id, incident_id FROM operation_incidents \
        WHERE operation_id IN (SELECT value FROM json_each(?1)) \
        ORDER BY operation_id, incident_id";
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let keys: Vec<String> = ids.iter().map(ToString::to_string).collect();
    let keys_json = json(&keys)?;
    let mut tx = store.read.begin().await.map_err(db)?;
    let rows: Vec<OperationRow> = sqlx::query_as(OPERATIONS)
        .bind(&keys_json)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
    let steps: Vec<StepRow> = sqlx::query_as(STEPS)
        .bind(&keys_json)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
    let edges: Vec<EdgeRow> = sqlx::query_as(EDGES)
        .bind(&keys_json)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
    let executions: Vec<ExecutionRow> = sqlx::query_as(EXECUTIONS)
        .bind(&keys_json)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
    let incidents: Vec<(String, String)> = sqlx::query_as(INCIDENTS)
        .bind(&keys_json)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
    tx.commit().await.map_err(db)?;

    // Each list was read ordered by operation first, so pushing keeps the per-snapshot order.
    let mut parts: HashMap<String, Parts> = HashMap::new();
    for step in steps {
        parts
            .entry(step.operation_id.clone())
            .or_default()
            .steps
            .push(step);
    }
    for edge in edges {
        parts
            .entry(edge.operation_id.clone())
            .or_default()
            .edges
            .push(edge);
    }
    for execution in executions {
        parts
            .entry(execution.operation_id.clone())
            .or_default()
            .executions
            .push(execution);
    }
    for (operation, incident) in incidents {
        parts.entry(operation).or_default().incidents.push(incident);
    }
    let mut rows: HashMap<String, OperationRow> =
        rows.into_iter().map(|row| (row.id.clone(), row)).collect();
    let mut out = Vec::with_capacity(rows.len());
    for key in keys {
        // `remove` also drops a repeated id: its row is gone after the first.
        if let Some(row) = rows.remove(&key) {
            let parts = parts.remove(&key).unwrap_or_default();
            out.push(parts.assemble(row)?);
        }
    }
    Ok(out)
}
