//! `GET /api/v1/search`: one search over hosts, incidents, operations, notes, facts, Operator
//! chats, packages and policy rules, ranked together (see `search_rank`). Read only.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::{Query, State};

use super::dto_knowledge::KnowledgeFactDto;
use super::dto_search::{
    SEARCH_KINDS, SearchGroupDto, SearchHitDto, SearchParams, SearchResultDto,
};
use super::error::{ApiError, ErrorBody};
use super::search_rank::{self, Ranked};
use super::search_sources::{self as sources, Context, Found};
use super::search_sources_more as more;
use super::{ApiState, Authed, host_named};

/// The longest search text, in characters.
const MAX_QUERY_CHARS: usize = 200;
/// How much each repeat of the same thing keeps of its score: the second copy of a weekly
/// incident 80 %, the third 64 %.
const REPEAT_KEEP: f64 = 0.8;
/// The most matches counted per kind.
const MAX_TOTAL: u32 = 200;
/// Hits below this share of the best hit's score are noise next to it (a word found once in
/// a long body when the title of something else is the query) and are left out.
const RELATIVE_FLOOR: f64 = 0.08;
/// Hits below this score are left out whatever else matched.
const ABSOLUTE_FLOOR: f64 = 5.0;

/// Searches everything the owner can open.
#[utoipa::path(
    get, path = "/api/v1/search", operation_id = "search", tag = "search",
    params(SearchParams),
    responses(
        (status = 200, description = "The hits, grouped by kind", body = SearchResultDto),
        (status = 400, description = "No search text, text that is too long, or an unknown kind", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "No such host", body = ErrorBody),
    )
)]
pub(super) async fn search(
    State(state): State<ApiState>,
    _auth: Authed,
    Query(params): Query<SearchParams>,
) -> Result<Json<SearchResultDto>, ApiError> {
    let text = params.q.clone().unwrap_or_default();
    if text.trim().is_empty() {
        return Err(ApiError::BadRequest(
            "type something to search for".to_owned(),
        ));
    }
    if text.chars().count() > MAX_QUERY_CHARS {
        return Err(ApiError::BadRequest(
            "the search text has at most 200 characters".to_owned(),
        ));
    }
    let kinds = kinds(params.kinds.as_deref())?;
    let limit = usize::from(params.limit.unwrap_or(5).clamp(1, 50));
    let host = match params.host.as_deref() {
        Some(name) => Some(host_named(&state, name).await?),
        None => None,
    };
    let names = state
        .deps
        .hosts
        .list_hosts()
        .await?
        .into_iter()
        .map(|h| (h.id, h.name.to_string()))
        .collect();
    let ctx = Context {
        text: text.clone(),
        host,
        names,
        now: state.deps.clock.now(),
    };
    let found = gather(&state, &ctx, &kinds).await?;
    let query = search_rank::Query::parse(&text);
    let docs: Vec<_> = found.iter().map(|f| f.doc.clone()).collect();
    let ranked = search_rank::rank(&query, &docs, ctx.now);
    let mut scored: Vec<(Found, Ranked)> = found
        .into_iter()
        .zip(ranked)
        .filter_map(|(f, r)| r.map(|r| (f, r)))
        .collect();
    dampen_repeats(&mut scored);
    let best = scored.iter().map(|(_, r)| r.score).fold(0.0, f64::max);
    let floor = (best * RELATIVE_FLOOR).max(ABSOLUTE_FLOOR);
    scored.retain(|(_, r)| r.score >= floor);
    let groups = group(&state, scored, limit, ctx.now).await?;
    Ok(Json(SearchResultDto {
        query: state.deps.redactor.redact(&text),
        groups,
    }))
}

/// The kinds asked for, every kind when none were named.
fn kinds(list: Option<&str>) -> Result<Vec<&'static str>, ApiError> {
    let Some(list) = list.filter(|l| !l.trim().is_empty()) else {
        return Ok(SEARCH_KINDS.to_vec());
    };
    list.split(',')
        .map(str::trim)
        .map(|name| {
            SEARCH_KINDS
                .iter()
                .find(|kind| **kind == name)
                .copied()
                .ok_or_else(|| {
                    ApiError::BadRequest(format!("`{name}` is not a kind of search hit"))
                })
        })
        .collect()
}

/// Every candidate of the asked kinds, read at once.
async fn gather(state: &ApiState, ctx: &Context, kinds: &[&str]) -> Result<Vec<Found>, ApiError> {
    let wants = |kind: &str| kinds.contains(&kind);
    let none = || async { Ok::<Vec<Found>, ApiError>(Vec::new()) };
    let (hosts, incidents, operations, notes, facts, chats, packages, rules) = futures::join!(
        async {
            if wants("host") {
                sources::hosts(state, ctx).await
            } else {
                none().await
            }
        },
        async {
            if wants("incident") {
                sources::incidents(state, ctx).await
            } else {
                none().await
            }
        },
        async {
            if wants("operation") {
                sources::operations(state, ctx).await
            } else {
                none().await
            }
        },
        async {
            if wants("note") {
                more::notes(state, ctx).await
            } else {
                none().await
            }
        },
        async {
            if wants("fact") {
                more::facts(state, ctx).await
            } else {
                none().await
            }
        },
        async {
            if wants("chat") {
                more::chats(state, ctx).await
            } else {
                none().await
            }
        },
        async {
            if wants("package") {
                more::packages(state, ctx).await
            } else {
                none().await
            }
        },
        async {
            if wants("rule") {
                more::rules(state, ctx).await
            } else {
                none().await
            }
        },
    );
    let mut all = Vec::new();
    for part in [
        hosts, incidents, operations, notes, facts, chats, packages, rules,
    ] {
        all.extend(part?);
    }
    Ok(all)
}

/// Lowers each repeat of the same thing below the first, best first: the newest copy of a
/// weekly incident keeps its place and the older ones step back instead of filling the list.
fn dampen_repeats(scored: &mut [(Found, Ranked)]) {
    scored.sort_by(|a, b| b.1.score.total_cmp(&a.1.score));
    let mut seen: BTreeMap<String, i32> = BTreeMap::new();
    for (found, ranked) in scored.iter_mut() {
        if let Some(key) = &found.repeat_key {
            let count = seen.entry(key.clone()).or_insert(0);
            ranked.score *= REPEAT_KEEP.powi(*count);
            *count += 1;
        }
    }
}

/// The hits grouped by kind, best first, each group cut to `limit`, groups ordered by their
/// best hit.
async fn group(
    state: &ApiState,
    mut scored: Vec<(Found, Ranked)>,
    limit: usize,
    now: jiff::Timestamp,
) -> Result<Vec<SearchGroupDto>, ApiError> {
    scored.sort_by(|a, b| b.1.score.total_cmp(&a.1.score));
    let mut groups: Vec<SearchGroupDto> = Vec::new();
    for (found, ranked) in scored {
        let index = match groups.iter().position(|g| g.kind == found.hit.kind) {
            Some(index) => index,
            None => {
                groups.push(SearchGroupDto {
                    kind: found.hit.kind.clone(),
                    total: 0,
                    hits: Vec::new(),
                });
                groups.len() - 1
            }
        };
        let group = &mut groups[index];
        group.total = (group.total + 1).min(MAX_TOTAL);
        if group.hits.len() < limit {
            group.hits.push(finish(state, found, ranked, now).await?);
        }
    }
    Ok(groups)
}

/// The hit with its score, marks and snippet, and a fact read with its current version.
async fn finish(
    state: &ApiState,
    found: Found,
    ranked: Ranked,
    now: jiff::Timestamp,
) -> Result<SearchHitDto, ApiError> {
    let mut hit = found.hit;
    hit.score = (ranked.score * 10.0).round() / 10.0;
    // Marks point into the ranked title; a hit shown under another title (a fact) has none.
    if found.doc.title == hit.title {
        hit.title_marks = ranked.title_marks.iter().map(|&(a, b)| [a, b]).collect();
    }
    if let Some(snippet) = ranked.snippet {
        let redacted = state.deps.redactor.redact(&snippet.text);
        // A redaction changes the text's length, and the marks would point at the wrong words.
        if redacted == snippet.text {
            hit.snippet_marks = snippet.marks.iter().map(|&(a, b)| [a, b]).collect();
        }
        hit.snippet = Some(redacted);
    }
    if let Some(fact) = found.fact {
        let stored = state
            .services()
            .knowledge
            .with_versions(std::slice::from_ref(&fact))
            .await
            .map_err(|err| ApiError::internal("reading a found fact", err))?;
        hit.fact = stored.first().map(|f| KnowledgeFactDto::new(f, now));
    }
    Ok(hit)
}
