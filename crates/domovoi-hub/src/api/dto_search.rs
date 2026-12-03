//! Wire types of the search over everything: one request, hits grouped by kind, ranked the
//! same way across kinds.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::dto_knowledge::KnowledgeFactDto;
use super::dto_policy_rule::RuleDto;

/// The kinds the search covers, in the order groups are returned when scores tie.
pub const SEARCH_KINDS: [&str; 8] = [
    "host",
    "incident",
    "operation",
    "note",
    "fact",
    "chat",
    "package",
    "rule",
];

/// What to search for.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchParams {
    /// The search text, 1 to 200 characters. Words match the start of words, ignoring case.
    pub q: Option<String>,
    /// Only these kinds, comma separated (see the `kind` of a hit). Default: every kind.
    pub kinds: Option<String>,
    /// Only things about this host, by name. Hosts, packages and rules are left out of a
    /// host search except the host itself.
    pub host: Option<String>,
    /// The most hits per kind, 1 to 50. Default 5.
    pub limit: Option<u16>,
}

/// One thing that matched.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SearchHitDto {
    /// `host`, `incident`, `operation`, `note`, `fact`, `chat`, `package` or `rule`.
    pub kind: String,
    /// What opens it: the host's name, the package's name, otherwise the record's id.
    pub id: String,
    /// The line a person reads first.
    pub title: String,
    /// A second line, when there is something short to say.
    pub detail: Option<String>,
    /// Text around the match in a longer body, when the match was there.
    pub snippet: Option<String>,
    /// Matched ranges of `title` as `[start, end)` in UTF-16 units, for highlighting.
    pub title_marks: Vec<[u32; 2]>,
    /// Matched ranges of `snippet`, the same way.
    pub snippet_marks: Vec<[u32; 2]>,
    /// The name of the host it is about, if one.
    pub host: Option<String>,
    /// Where it stands, in the words of its own list (`open`, `succeeded`, `online`, ...).
    pub state: Option<String>,
    /// When it last changed.
    #[schema(value_type = Option<String>, format = DateTime)]
    pub at: Option<Timestamp>,
    /// A package's newest version.
    pub version: Option<String>,
    /// The fact, for a `fact` hit, so the page words it like the Knowledge page.
    pub fact: Option<KnowledgeFactDto>,
    /// The rule, for a `rule` hit, so the page words it like the Policy page.
    pub rule: Option<RuleDto>,
    /// The shared ranking; higher is better, comparable across kinds.
    pub score: f64,
}

/// The hits of one kind, best first.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SearchGroupDto {
    /// The kind.
    pub kind: String,
    /// How many matched in all, before the per-kind limit; capped at 200.
    pub total: u32,
    /// The best ones, at most the limit.
    pub hits: Vec<SearchHitDto>,
}

/// The answer to a search.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SearchResultDto {
    /// The text searched for, redacted.
    pub query: String,
    /// Groups that have hits, the group with the best hit first.
    pub groups: Vec<SearchGroupDto>,
}
