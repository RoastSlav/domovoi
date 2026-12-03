//! Listing incidents: filters, newest first, keyset pages.

use domovoi_core::ports::{IncidentFilter, Page, Paged, StoreError};
use domovoi_core::{Incident, IncidentGroup};

use crate::codec::{Cursor, fetch_limit, from_json, ms, name, paginate};
use crate::db::Store;
use crate::error::db;

/// One page of incidents matching `filter`, newest `opened_at` first.
pub(super) async fn list(
    store: &Store,
    filter: &IncidentFilter,
    page: &Page,
) -> Result<Paged<Incident>, StoreError> {
    const SQL: &str = "SELECT body, opened_at, id FROM incidents \
        WHERE (?1 IS NULL OR host_id = ?1) \
          AND (?2 IS NULL OR (status <> 'resolved') = ?2) \
          AND (?3 IS NULL OR opened_at >= ?3) \
          AND (?4 IS NULL OR opened_at < ?4 OR (opened_at = ?4 AND id < ?5)) \
          AND (?7 IS NULL OR status = ?7) \
          AND (?8 IS NULL OR severity = ?8) \
          AND (?9 IS NULL OR ?9 = CASE \
                WHEN status = 'open' THEN CASE json_extract(body, '$.verdict') \
                    WHEN 'MONITOR' THEN 'monitor' \
                    WHEN 'EXPECTED' THEN 'expected' \
                    ELSE 'needs_action' END \
                WHEN status IN ('acked', 'muted') THEN 'handled' \
                ELSE status END) \
          AND (?10 IS NULL OR title LIKE ?10 ESCAPE '!' OR check_key LIKE ?10 ESCAPE '!' \
               OR target LIKE ?10 ESCAPE '!') \
        ORDER BY opened_at DESC, id DESC LIMIT ?6";
    let (after_key, after_id) = Cursor::bind(page.cursor.as_deref())?;
    let limit = page.effective_limit();
    let rows: Vec<(String, i64, String)> = sqlx::query_as(SQL)
        .bind(filter.host.map(|h| h.to_string()))
        .bind(filter.active)
        .bind(filter.opened_since.map(ms))
        .bind(after_key)
        .bind(after_id)
        .bind(fetch_limit(limit))
        .bind(filter.status.as_deref())
        .bind(filter.severity.map(|s| name(&s)).transpose()?)
        .bind(filter.group.map(IncidentGroup::name))
        .bind(filter.text.as_deref().map(like_pattern))
        .fetch_all(&store.read)
        .await
        .map_err(db)?;
    let (rows, next_cursor) = paginate(rows, limit, |(_, key, id)| Cursor {
        key: *key,
        id: id.clone(),
    });
    let items = rows
        .iter()
        .map(|(body, _, _)| from_json(body, "incident"))
        .collect::<Result<_, _>>()?;
    Ok(Paged { items, next_cursor })
}

/// A `LIKE` pattern matching anything that contains `text` literally, with `!` as the escape.
fn like_pattern(text: &str) -> String {
    let mut pattern = String::with_capacity(text.len() + 2);
    pattern.push('%');
    for c in text.chars() {
        if matches!(c, '%' | '_' | '!') {
            pattern.push('!');
        }
        pattern.push(c);
    }
    pattern.push('%');
    pattern
}
