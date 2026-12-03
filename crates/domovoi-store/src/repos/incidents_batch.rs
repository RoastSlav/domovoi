//! Incident reads for many ids or fingerprints at once, one query each instead of one per key.

use std::collections::{BTreeMap, HashMap};

use domovoi_core::ports::{IncidentTimelineEntry, StoreError};
use domovoi_core::triage::show_timeline;
use domovoi_core::{Fingerprint, Incident, IncidentId};
use jiff::Timestamp;

use crate::codec::{from_json, from_ms, json, ms, name};
use crate::db::Store;
use crate::error::db;

/// The stored names of `fingerprints` as a JSON array, and the fingerprint behind each name.
fn fingerprint_keys(
    fingerprints: &[Fingerprint],
) -> Result<(String, HashMap<String, Fingerprint>), StoreError> {
    let mut by_name = HashMap::with_capacity(fingerprints.len());
    for fingerprint in fingerprints {
        by_name.insert(name(fingerprint)?, *fingerprint);
    }
    let names: Vec<&String> = by_name.keys().collect();
    Ok((json(&names)?, by_name))
}

/// Decodes `(fingerprint, body)` rows into incidents keyed by the fingerprint asked for.
fn by_fingerprint(
    rows: Vec<(String, String)>,
    asked: &HashMap<String, Fingerprint>,
) -> Result<BTreeMap<Fingerprint, Incident>, StoreError> {
    let mut found = BTreeMap::new();
    for (stored, body) in rows {
        if let Some(fingerprint) = asked.get(&stored) {
            found.insert(*fingerprint, from_json(&body, "incident")?);
        }
    }
    Ok(found)
}

/// The active incident of each of `fingerprints` that has one.
pub(super) async fn find_active_by_fingerprints(
    store: &Store,
    fingerprints: &[Fingerprint],
) -> Result<BTreeMap<Fingerprint, Incident>, StoreError> {
    const SQL: &str = "SELECT fingerprint, body FROM incidents \
        WHERE fingerprint IN (SELECT value FROM json_each(?)) AND status <> 'resolved'";
    if fingerprints.is_empty() {
        return Ok(BTreeMap::new());
    }
    let (keys, asked) = fingerprint_keys(fingerprints)?;
    let rows: Vec<(String, String)> = sqlx::query_as(SQL)
        .bind(keys)
        .fetch_all(&store.read)
        .await
        .map_err(db)?;
    by_fingerprint(rows, &asked)
}

/// For each of `fingerprints`, the incident resolved most recently at or after `since`.
pub(super) async fn find_recent_resolved_by_fingerprints(
    store: &Store,
    fingerprints: &[Fingerprint],
    since: Timestamp,
) -> Result<BTreeMap<Fingerprint, Incident>, StoreError> {
    // The same choice as the single lookup (`ORDER BY resolved_at DESC, id DESC LIMIT 1`),
    // made per fingerprint.
    const SQL: &str = "SELECT fingerprint, body FROM ( \
            SELECT fingerprint, body, row_number() OVER ( \
                PARTITION BY fingerprint ORDER BY resolved_at DESC, id DESC) AS n \
            FROM incidents \
            WHERE fingerprint IN (SELECT value FROM json_each(?1)) \
              AND status = 'resolved' AND resolved_at >= ?2) \
        WHERE n = 1";
    if fingerprints.is_empty() {
        return Ok(BTreeMap::new());
    }
    let (keys, asked) = fingerprint_keys(fingerprints)?;
    let rows: Vec<(String, String)> = sqlx::query_as(SQL)
        .bind(keys)
        .bind(ms(since))
        .fetch_all(&store.read)
        .await
        .map_err(db)?;
    by_fingerprint(rows, &asked)
}

/// The timelines of `ids`, every id present (empty when unknown), from one read transaction.
pub(super) async fn timelines(
    store: &Store,
    ids: &[IncidentId],
) -> Result<BTreeMap<IncidentId, Vec<IncidentTimelineEntry>>, StoreError> {
    const EVENTS: &str = "SELECT incident_id, at, kind, summary, detail FROM incident_events \
        WHERE incident_id IN (SELECT value FROM json_each(?)) ORDER BY incident_id, seq";
    const INCIDENTS: &str =
        "SELECT body FROM incidents WHERE id IN (SELECT value FROM json_each(?))";
    let mut found: BTreeMap<IncidentId, Vec<IncidentTimelineEntry>> =
        ids.iter().map(|&id| (id, Vec::new())).collect();
    if ids.is_empty() {
        return Ok(found);
    }
    let asked: HashMap<String, IncidentId> = ids.iter().map(|&id| (id.to_string(), id)).collect();
    let keys: Vec<&String> = asked.keys().collect();
    let keys = json(&keys)?;
    let mut tx = store.read.begin().await.map_err(db)?;
    let rows: Vec<(String, i64, String, String, String)> = sqlx::query_as(EVENTS)
        .bind(&keys)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
    let incidents: Vec<(String,)> = sqlx::query_as(INCIDENTS)
        .bind(&keys)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
    tx.commit().await.map_err(db)?;
    for (incident, at, kind, summary, detail) in rows {
        let Some(&id) = asked.get(&incident) else {
            continue;
        };
        found.entry(id).or_default().push(IncidentTimelineEntry {
            incident: id,
            at: from_ms(at)?,
            kind,
            summary,
            detail: from_json(&detail, "timeline detail")?,
        });
    }
    // As in the single read: a security event stored as expected, or answered with another
    // event's report, is never shown as that.
    for (body,) in incidents {
        let incident: Incident = from_json(&body, "incident")?;
        if let Some(entries) = found.get_mut(&incident.id()) {
            show_timeline(incident.check(), incident.title(), entries);
        }
    }
    Ok(found)
}
