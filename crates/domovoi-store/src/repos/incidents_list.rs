//! Listing incidents: filters, newest first, keyset pages.

use domovoi_core::Incident;
use domovoi_core::ports::{IncidentFilter, Page, Paged, StoreError};

use crate::codec::{Cursor, fetch_limit, from_json, ms, name, paginate};
use crate::db::Store;
use crate::error::db;
use crate::filters::Filtered;

/// One page of incidents matching `filter`, newest `opened_at` first.
pub(super) async fn list(
    store: &Store,
    filter: &IncidentFilter,
    page: &Page,
) -> Result<Paged<Incident>, StoreError> {
    // The group an incident is in, as `IncidentGroup::name` spells it.
    const GROUP: &str = " = CASE \
        WHEN status = 'open' THEN CASE json_extract(body, '$.verdict') \
            WHEN 'MONITOR' THEN 'monitor' \
            WHEN 'EXPECTED' THEN 'expected' \
            ELSE 'needs_action' END \
        WHEN status IN ('acked', 'muted') THEN 'handled' \
        ELSE status END";
    let (after_key, after_id) = Cursor::bind(page.cursor.as_deref())?;
    let limit = page.effective_limit();
    let mut query = Filtered::new("SELECT body, opened_at, id FROM incidents");
    if let Some(host) = filter.host {
        query.and_bind("host_id = ", host.to_string());
    }
    match filter.active {
        Some(true) => {
            query.and().push("status <> 'resolved'");
        }
        Some(false) => {
            query.and().push("status = 'resolved'");
        }
        None => {}
    }
    if let Some(since) = filter.opened_since {
        query.and_bind("opened_at >= ", ms(since));
    }
    if let Some(key) = after_key {
        query
            .and()
            .push("(opened_at < ")
            .push_bind(key)
            .push(" OR (opened_at = ")
            .push_bind(key)
            .push(" AND id < ")
            .push_bind(after_id)
            .push("))");
    }
    if let Some(status) = &filter.status {
        query.and_bind("status = ", status.clone());
    }
    if let Some(severity) = filter.severity {
        query.and_bind("severity = ", name(&severity)?);
    }
    if let Some(group) = filter.group {
        query.and().push_bind(group.name()).push(GROUP);
    }
    if let Some(text) = &filter.text {
        let pattern = like_pattern(text);
        query
            .and()
            .push("(title LIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '!' OR check_key LIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '!' OR target LIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '!')");
    }
    let mut query = query.finish(" ORDER BY opened_at DESC, id DESC LIMIT ");
    query.push_bind(fetch_limit(limit));
    let rows: Vec<(String, i64, String)> = query
        .build_query_as()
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
