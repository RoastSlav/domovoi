//! Per-notifier delivery markers for incident events.

use async_trait::async_trait;
use domovoi_core::IncidentId;
use domovoi_core::ports::{NotifierEventRepo, NotifierMarker, StoreError, StoredIncidentEvent};
use jiff::Timestamp;

use crate::codec::{from_json, from_ms, ms, parse, uint};
use crate::db::Store;
use crate::error::db;

/// The `incident_id` of a notifier's baseline row.
const BASELINE: &str = "";

fn int(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

#[async_trait]
impl NotifierEventRepo for Store {
    async fn ensure_baseline(&self, notifier: &str, at: Timestamp) -> Result<(), StoreError> {
        const SQL: &str = "INSERT OR IGNORE INTO notifier_events \
            (notifier, incident_id, last_seq, last_kind, announced, sent_at) \
            VALUES (?, ?, (SELECT COALESCE(MAX(seq), 0) FROM incident_events), 'baseline', 0, ?)";
        sqlx::query(SQL)
            .bind(notifier)
            .bind(BASELINE)
            .bind(ms(at))
            .execute(&self.write)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn marker(
        &self,
        notifier: &str,
        incident: IncidentId,
    ) -> Result<NotifierMarker, StoreError> {
        const SQL: &str = "SELECT last_seq, last_kind, announced, sent_at FROM notifier_events \
            WHERE notifier = ? AND incident_id IN (?, ?) \
            ORDER BY incident_id = ? DESC LIMIT 1";
        let id = incident.to_string();
        let row: Option<(i64, String, bool, i64)> = sqlx::query_as(SQL)
            .bind(notifier)
            .bind(&id)
            .bind(BASELINE)
            .bind(&id)
            .fetch_optional(&self.read)
            .await
            .map_err(db)?;
        let Some((seq, kind, announced, at)) = row else {
            return Ok(NotifierMarker {
                last_seq: 0,
                last_kind: "baseline".to_owned(),
                announced: false,
                sent_at: Timestamp::UNIX_EPOCH,
            });
        };
        let incident_row = kind != "baseline";
        Ok(NotifierMarker {
            last_seq: uint(seq),
            last_kind: kind,
            announced: announced && incident_row,
            sent_at: from_ms(at)?,
        })
    }

    async fn put_marker(
        &self,
        notifier: &str,
        incident: IncidentId,
        marker: &NotifierMarker,
    ) -> Result<(), StoreError> {
        const SQL: &str = "INSERT INTO notifier_events \
            (notifier, incident_id, last_seq, last_kind, announced, sent_at) \
            VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT (notifier, incident_id) DO UPDATE SET \
            last_seq = excluded.last_seq, last_kind = excluded.last_kind, \
            announced = excluded.announced, sent_at = excluded.sent_at";
        sqlx::query(SQL)
            .bind(notifier)
            .bind(incident.to_string())
            .bind(int(marker.last_seq))
            .bind(&marker.last_kind)
            .bind(marker.announced)
            .bind(ms(marker.sent_at))
            .execute(&self.write)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn pending(&self, notifier: &str) -> Result<Vec<IncidentId>, StoreError> {
        const SQL: &str = "SELECT DISTINCT e.incident_id FROM incident_events e \
            LEFT JOIN notifier_events m ON m.notifier = ?1 AND m.incident_id = e.incident_id \
            WHERE e.kind IN ('status.changed', 'severity.changed') AND e.seq > COALESCE(m.last_seq, \
                (SELECT last_seq FROM notifier_events WHERE notifier = ?1 AND incident_id = ''), 0) \
            ORDER BY e.incident_id";
        let rows: Vec<(String,)> = sqlx::query_as(SQL)
            .bind(notifier)
            .fetch_all(&self.read)
            .await
            .map_err(db)?;
        rows.into_iter()
            .map(|(id,)| parse(&id, "incident id"))
            .collect()
    }

    async fn events_after(
        &self,
        incident: IncidentId,
        after: u64,
    ) -> Result<Vec<StoredIncidentEvent>, StoreError> {
        const SQL: &str = "SELECT seq, at, kind, detail FROM incident_events \
            WHERE incident_id = ? AND seq > ? AND kind IN ('status.changed', 'severity.changed') \
            ORDER BY seq";
        let rows: Vec<(i64, i64, String, String)> = sqlx::query_as(SQL)
            .bind(incident.to_string())
            .bind(int(after))
            .fetch_all(&self.read)
            .await
            .map_err(db)?;
        rows.into_iter()
            .map(|(seq, at, kind, detail)| {
                Ok(StoredIncidentEvent {
                    seq: uint(seq),
                    at: from_ms(at)?,
                    kind,
                    detail: from_json(&detail, "timeline detail")?,
                })
            })
            .collect()
    }
}
