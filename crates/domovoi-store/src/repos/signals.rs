//! Signals and their incident links.
//!
//! A repeat of a condition already stored within [`domovoi_core::SIGNAL_COALESCE_WINDOW`] does
//! not grow a row: the stored row takes the newest observation and counts the repeat, and the
//! link to an incident is written once. A stored signal id given again is still a conflict.

use domovoi_core::ports::StoreError;
use domovoi_core::{IncidentId, Signal, SignalStatus};
use sqlx::SqliteConnection;

use crate::codec::{json, ms, name};
use crate::error::db;

/// Stores a signal and, if given, links it to an incident.
pub(crate) async fn insert_signal_and_link(
    conn: &mut SqliteConnection,
    signal: &Signal,
    incident: Option<IncidentId>,
) -> Result<(), StoreError> {
    const REPEAT: &str = "SELECT id FROM signals \
        WHERE host_id = ? AND check_key = ? AND target IS ? AND status = ? AND observed_at >= ? \
        ORDER BY observed_at DESC LIMIT 1";
    const FOLD: &str = "UPDATE signals SET observed_at = ?, body = ?, repeats = repeats + 1 \
        WHERE id = ?";
    const SIGNAL: &str = "INSERT INTO signals \
        (id, host_id, check_key, target, status, severity, observed_at, body) \
        VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(id) DO NOTHING";
    let cutoff = match signal
        .observed_at()
        .checked_sub(domovoi_core::SIGNAL_COALESCE_WINDOW)
    {
        Ok(at) => ms(at),
        Err(_) => i64::MIN,
    };
    let found: Option<String> = sqlx::query_scalar(REPEAT)
        .bind(signal.host().to_string())
        .bind(signal.check().to_string())
        .bind(signal.target().map(ToString::to_string))
        .bind(signal_status(signal.status()))
        .bind(cutoff)
        .fetch_optional(&mut *conn)
        .await
        .map_err(db)?;
    if let Some(id) = found {
        if id == signal.id().to_string() {
            return Err(StoreError::Conflict("signal id exists".to_owned()));
        }
        sqlx::query(FOLD)
            .bind(ms(signal.observed_at()))
            .bind(json(signal)?)
            .bind(&id)
            .execute(&mut *conn)
            .await
            .map_err(db)?;
        link_once(conn, incident, &id).await?;
        return Ok(());
    }
    let inserted = sqlx::query(SIGNAL)
        .bind(signal.id().to_string())
        .bind(signal.host().to_string())
        .bind(signal.check().to_string())
        .bind(signal.target().map(ToString::to_string))
        .bind(signal_status(signal.status()))
        .bind(name(&signal.severity())?)
        .bind(ms(signal.observed_at()))
        .bind(json(signal)?)
        .execute(&mut *conn)
        .await
        .map_err(db)?;
    // Nothing inserted: the id is taken, and the stored signal stays as it was.
    if inserted.rows_affected() == 0 {
        return Err(StoreError::Conflict("signal id exists".to_owned()));
    }
    link_once(conn, incident, &signal.id().to_string()).await?;
    Ok(())
}

/// Links `signal_id` to `incident`, at most once.
async fn link_once(
    conn: &mut SqliteConnection,
    incident: Option<IncidentId>,
    signal_id: &str,
) -> Result<(), StoreError> {
    let Some(incident) = incident else {
        return Ok(());
    };
    const LINKED: &str = "SELECT 1 FROM incident_signals WHERE incident_id = ? AND signal_id = ? \
        LIMIT 1";
    let linked: Option<i64> = sqlx::query_scalar(LINKED)
        .bind(incident.to_string())
        .bind(signal_id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(db)?;
    if linked.is_some() {
        return Ok(());
    }
    sqlx::query("INSERT INTO incident_signals (incident_id, signal_id) VALUES (?, ?)")
        .bind(incident.to_string())
        .bind(signal_id)
        .execute(&mut *conn)
        .await
        .map_err(db)?;
    Ok(())
}

fn signal_status(status: SignalStatus) -> &'static str {
    match status {
        SignalStatus::Firing => "firing",
        SignalStatus::Resolved => "resolved",
    }
}
