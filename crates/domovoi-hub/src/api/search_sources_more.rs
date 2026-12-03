//! Search candidates from knowledge and configuration: notes, facts, Operator chats,
//! packages and policy rules. See `search_sources` for the records of what happened.

use std::collections::{BTreeMap, BTreeSet};

use domovoi_core::HostId;
use domovoi_core::knowledge::SubjectRef;
use domovoi_core::ports::{ConversationFilter, FactFilter};

use super::ApiState;
use super::dto_policy_rule::{HostScopeDto, PolicyCapabilityDto, RuleDto, TargetsDto};
use super::error::ApiError;
use super::search_rank::Doc;
use super::search_sources::{Context, Found, STORE_HITS, hit, page};

/// Notes: every note read whole; there are rarely more than a few hundred.
pub(super) async fn notes(state: &ApiState, ctx: &Context) -> Result<Vec<Found>, ApiError> {
    let repo = &state.deps.notes;
    // A search narrowed to one host shows that host's notes only, not the global ones.
    let (mut notes, hosts): (_, Vec<HostId>) = match ctx.host_id() {
        Some(host) => (Vec::new(), vec![host]),
        None => (repo.list(None).await?, ctx.names.keys().copied().collect()),
    };
    for host in hosts {
        notes.extend(repo.list(Some(host)).await?);
    }
    Ok(notes
        .iter()
        .map(|note| {
            let host = note.host.map(|h| ctx.name(h));
            let mut found = hit("note", note.id.to_string(), &note.title);
            found.host.clone_from(&host);
            found.at = Some(note.updated_at);
            found.detail = (!note.tags.is_empty()).then(|| note.tags.join(", "));
            Found {
                doc: Doc {
                    kind: "note",
                    title: note.title.clone(),
                    keys: note.tags.join(" "),
                    context: format!("{} note notes runbook", host.unwrap_or_default()),
                    body: note.body_markdown.clone(),
                    at: Some(note.updated_at),
                    half_life_days: Some(90.0),
                    prior: 0.2,
                    ..Doc::default()
                },
                hit: found,
                fact: None,
                repeat_key: None,
            }
        })
        .collect())
}

/// A fact subject's own name (a container, a unit, a named thing; empty for a whole host)
/// and the name of the host it is on. The host name is context, not title: otherwise every
/// fact about a host would outrank the host's incidents when its name is searched.
fn subject_words(
    subject: &SubjectRef,
    ctx: &Context,
    entities: &BTreeMap<String, String>,
) -> (String, String) {
    match subject {
        SubjectRef::Host(host) => (String::new(), ctx.name(*host)),
        SubjectRef::Container { host, name } | SubjectRef::Unit { host, name } => {
            (name.clone(), ctx.name(*host))
        }
        SubjectRef::Entity(id) => (
            entities.get(&id.to_string()).cloned().unwrap_or_default(),
            String::new(),
        ),
    }
}

/// Facts: the newest read whole, older ones by the store's search; withdrawn ones never.
pub(super) async fn facts(state: &ApiState, ctx: &Context) -> Result<Vec<Found>, ApiError> {
    let knowledge = &state.services().knowledge;
    let fail = |err| ApiError::internal("reading facts for a search", err);
    let filter = FactFilter {
        host: ctx.host_id(),
        ..FactFilter::default()
    };
    let recent = knowledge.facts(&filter, &page()).await.map_err(fail)?;
    let older = knowledge
        .search(&ctx.text, ctx.host_id(), STORE_HITS)
        .await
        .map_err(fail)?;
    let entities: BTreeMap<String, String> = knowledge
        .entities()
        .await
        .map_err(fail)?
        .into_iter()
        .map(|e| {
            (
                e.value.id.to_string(),
                format!("{} {}", e.value.name, e.value.kind),
            )
        })
        .collect();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let all = recent
        .items
        .iter()
        .map(|f| (f, false))
        .chain(older.iter().map(|h| (&h.fact, true)));
    for (fact, store_hit) in all {
        let status = fact.effective_status(ctx.now).as_str();
        if matches!(status, "retracted" | "superseded") || !seen.insert(fact.id) {
            continue;
        }
        let (own, on) = subject_words(&fact.subject, ctx, &entities);
        let value = match &fact.value {
            Some(serde_json::Value::String(text)) => text.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        };
        let shown = if own.is_empty() { &on } else { &own };
        let mut found = hit("fact", fact.id.to_string(), shown);
        found.host = fact.subject.host().map(|h| ctx.name(h));
        found.state = Some(status.to_owned());
        found.at = Some(fact.observed_at);
        out.push(Found {
            doc: Doc {
                kind: "fact",
                title: format!("{own} {}", fact.predicate.as_str().replace('_', " ")),
                keys: value.clone(),
                context: format!("{on} fact facts knowledge {status}"),
                at: Some(fact.observed_at),
                half_life_days: Some(60.0),
                prior: if status == "disputed" { 0.5 } else { 0.0 },
                store_hit,
                ..Doc::default()
            },
            hit: found,
            fact: Some(fact.clone()),
            repeat_key: None,
        });
    }
    Ok(out)
}

/// Operator chats, by title.
pub(super) async fn chats(state: &ApiState, ctx: &Context) -> Result<Vec<Found>, ApiError> {
    let filter = ConversationFilter {
        host: ctx.host_id(),
        ..ConversationFilter::default()
    };
    let rows = state.deps.conversations.list(&filter, &page()).await?;
    Ok(rows
        .items
        .iter()
        .filter(|row| !row.conversation.title.is_empty())
        .map(|row| {
            let c = &row.conversation;
            let host = c.scope.host().map(|h| ctx.name(h));
            let mut found = hit("chat", c.id.to_string(), &c.title);
            found.host.clone_from(&host);
            found.at = Some(c.updated_at);
            Found {
                doc: Doc {
                    kind: "chat",
                    title: c.title.clone(),
                    context: format!("{} chat operator conversation", host.unwrap_or_default()),
                    at: Some(c.updated_at),
                    half_life_days: Some(10.0),
                    ..Doc::default()
                },
                hit: found,
                fact: None,
                repeat_key: Some(c.title.to_lowercase()),
            }
        })
        .collect())
}

/// Packages in the store, one hit per name at its newest version.
pub(super) async fn packages(state: &ApiState, ctx: &Context) -> Result<Vec<Found>, ApiError> {
    if ctx.host.is_some() {
        return Ok(Vec::new());
    }
    let rows = state
        .services()
        .packages
        .list()
        .await
        .map_err(|err| ApiError::internal("listing packages for a search", err))?;
    let mut newest: BTreeMap<String, &domovoi_core::install::PackageArtifact> = BTreeMap::new();
    for row in &rows {
        let name = row.name.to_string();
        if newest
            .get(&name)
            .is_none_or(|seen| seen.imported_at < row.imported_at)
        {
            newest.insert(name, row);
        }
    }
    Ok(newest
        .into_iter()
        .map(|(name, row)| {
            let mut found = hit("package", name.clone(), &name);
            found.version = Some(row.version.to_string());
            found.detail = row.signer_label.clone();
            found.at = Some(row.imported_at);
            Found {
                doc: Doc {
                    kind: "package",
                    title: name,
                    keys: format!(
                        "{} {}",
                        row.version,
                        row.signer_label.clone().unwrap_or_default()
                    ),
                    context: "package packages skills".to_owned(),
                    at: Some(row.imported_at),
                    half_life_days: Some(60.0),
                    ..Doc::default()
                },
                hit: found,
                fact: None,
                repeat_key: None,
            }
        })
        .collect())
}

/// The words a rule is found by: what it covers, where, and its note.
fn rule_words(rule: &RuleDto, ctx: &Context) -> (String, String) {
    let covers = match &rule.capability {
        PolicyCapabilityDto::Any => "everything".to_owned(),
        PolicyCapabilityDto::Effect { effect } => effect.clone(),
        PolicyCapabilityDto::Category { category } => category.clone(),
        PolicyCapabilityDto::Contract { contract } => contract.clone(),
    };
    let host = match &rule.host {
        HostScopeDto::All => "all hosts".to_owned(),
        HostScopeDto::Host { host_id } => {
            host_id.parse().map(|id| ctx.name(id)).unwrap_or_default()
        }
    };
    let targets = match &rule.targets {
        TargetsDto::Any => String::new(),
        TargetsDto::Exact { names } => names.join(" "),
    };
    let outcome = match rule.outcome.as_str() {
        "allow" => "allow on its own",
        "require_approval" => "asks approval",
        _ if rule.locked => "never locked deny",
        _ => "never deny",
    };
    (
        format!("{covers} {targets}"),
        format!("{host} rule policy {outcome}"),
    )
}

/// Rules of the active policy.
pub(super) async fn rules(state: &ApiState, ctx: &Context) -> Result<Vec<Found>, ApiError> {
    let repo = &state.deps.policy;
    let Some(active) = repo.active().await? else {
        return Ok(Vec::new());
    };
    let stored = repo.rules(active.id).await?;
    let rules = domovoi_engine::policy_shadow::decode_rules(&stored)
        .map_err(|err| ApiError::internal("stored policy rules unreadable", err))?;
    let host = ctx.host_id().map(|h| h.to_string());
    Ok(rules
        .iter()
        .map(RuleDto::from)
        .filter(|rule| match (&host, &rule.host) {
            (None, _) => true,
            (Some(want), HostScopeDto::Host { host_id }) => want == host_id,
            (Some(_), HostScopeDto::All) => false,
        })
        .map(|rule| {
            let (covers, context) = rule_words(&rule, ctx);
            let title = if rule.note.is_empty() {
                covers.clone()
            } else {
                rule.note.clone()
            };
            let mut found = hit("rule", rule.id.clone(), &title);
            found.state = Some(if rule.enabled {
                rule.outcome.clone()
            } else {
                "disabled".to_owned()
            });
            let prior = if rule.enabled { 0.0 } else { -0.3 };
            found.rule = Some(rule);
            Found {
                doc: Doc {
                    kind: "rule",
                    title,
                    keys: covers,
                    context,
                    prior,
                    ..Doc::default()
                },
                hit: found,
                fact: None,
                repeat_key: None,
            }
        })
        .collect())
}
