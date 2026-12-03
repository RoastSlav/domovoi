//! The one ranking every search hit shares, so a host, a note and an incident compare in one
//! list. Pure: documents and a query in, scores, marks and snippets out.
//!
//! Text relevance is BM25F over four fields (title, keys, context, body) with graded word
//! matches from [`search_text::word_match`]: rare words weigh more, repeats saturate, long
//! bodies are normalised. On top: coverage (every word must count, a long query may drop a
//! light one), title shape (the exact title, a title that starts with the query, the words in
//! order), body proximity, then priors that only reorder close matches (freshness on a
//! half-life per kind, and how much the thing needs a person now).

use jiff::Timestamp;

use super::search_text::{Token, WordMatch, tokens, word_match};
use super::search_words;

/// Field weights: title, keys (names, tags, labels), context (host, kind and state words), body.
const WEIGHT: [f64; 4] = [3.0, 2.0, 1.2, 0.7];
/// How much each field's length counts against it.
const LENGTH_BIAS: [f64; 4] = [0.3, 0.3, 0.0, 0.75];
/// BM25 saturation: how fast repeats stop adding.
const K1: f64 = 1.2;
/// A match at least this good counts as the word being there, for document frequency, marks
/// and title shape.
const SOLID: f64 = 0.5;
/// The most words of a body read, so a huge note costs the same as a long one.
const BODY_WORDS: usize = 400;
/// The most query words used.
const QUERY_WORDS: usize = 8;
/// Words in a snippet.
const SNIPPET_WORDS: usize = 18;

/// One thing that can be found, in the words a person would search with.
#[derive(Debug, Clone, Default)]
pub(super) struct Doc {
    /// The kind, as a hit names it (`host`, `note`, ...), for kind words in a query.
    pub kind: &'static str,
    /// What a person reads first: a title, a host name, a package name.
    pub title: String,
    /// Short names that identify it: tags, labels, versions, subjects.
    pub keys: String,
    /// Words about it rather than in it: its host's name, its kind, its state.
    pub context: String,
    /// Longer text: a note's body, a summary, a value.
    pub body: String,
    /// When it last changed.
    pub at: Option<Timestamp>,
    /// Days for the freshness bonus to halve; `None` for things that do not age (hosts).
    pub half_life_days: Option<f64>,
    /// How much it needs a person now, -1 to 1 (an approval waiting is 1, a dismissed incident
    /// below 0).
    pub prior: f64,
    /// The store's own full-text search found it, by whole words in fields not seen here.
    pub store_hit: bool,
}

/// A search text taken apart.
#[derive(Debug, Clone)]
pub(super) struct Query {
    /// The folded words to search with, at most [`QUERY_WORDS`].
    pub words: Vec<String>,
    /// Kinds the query named ("nas notes" names notes); empty for every kind.
    pub kinds: Vec<&'static str>,
    /// The words with kind words kept, for reading the query literally as well; empty when
    /// no kind word narrowed it.
    pub literal: Vec<String>,
    /// Every word as typed, filler and kind words included, for a title that is the whole
    /// phrase ("How is the battery?").
    pub phrase: Vec<String>,
    /// The text does not end in a space or punctuation, so its last word is probably still
    /// being typed.
    pub typing: bool,
}

impl Query {
    /// The query of `text`.
    #[must_use]
    pub(super) fn parse(text: &str) -> Self {
        let mut words: Vec<String> = tokens(text).into_iter().map(|t| t.text).collect();
        words.dedup();
        let typing = text.chars().last().is_some_and(char::is_alphanumeric);
        let mut phrase = words.clone();
        phrase.truncate(QUERY_WORDS);
        let split = search_words::split(words, typing);
        let mut words = split.words;
        words.truncate(QUERY_WORDS);
        let mut literal = if split.kinds.is_empty() {
            Vec::new()
        } else {
            split.literal
        };
        literal.truncate(QUERY_WORDS);
        Self {
            words,
            kinds: split.kinds,
            literal,
            phrase,
            typing,
        }
    }

    fn typing_at(&self, i: usize) -> bool {
        self.typing && i + 1 == self.words.len()
    }
}

/// Text around a match in a body, with the matched words marked.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Snippet {
    /// The excerpt on one line, with `…` where it was cut.
    pub text: String,
    /// Marked ranges in UTF-16 units of `text`.
    pub marks: Vec<(u32, u32)>,
}

/// A document that matched.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Ranked {
    /// The shared score; higher is better.
    pub score: f64,
    /// Marked ranges of the title, in UTF-16 units.
    pub title_marks: Vec<(u32, u32)>,
    /// An excerpt of the body, when the match was there and not in the title.
    pub snippet: Option<Snippet>,
}

/// Where each query word met one field: token index and match, per word.
type Hits = Vec<Vec<(usize, WordMatch)>>;

struct Prepared {
    fields: [Vec<Token>; 4],
    /// `hits[field][word]`.
    hits: [Hits; 4],
}

impl Prepared {
    fn new(doc: &Doc, query: &Query) -> Self {
        let mut body = tokens(&doc.body);
        body.truncate(BODY_WORDS);
        let fields = [
            tokens(&doc.title),
            tokens(&doc.keys),
            tokens(&doc.context),
            body,
        ];
        let hits = std::array::from_fn(|f| {
            query
                .words
                .iter()
                .enumerate()
                .map(|(i, q)| {
                    fields[f]
                        .iter()
                        .enumerate()
                        .filter_map(|(at, t)| {
                            word_match(q, &t.text, query.typing_at(i)).map(|m| (at, m))
                        })
                        .collect()
                })
                .collect()
        });
        Self { fields, hits }
    }

    /// The best match of word `i` anywhere.
    fn best(&self, i: usize) -> f64 {
        self.hits
            .iter()
            .flat_map(|field| field[i].iter().map(|(_, m)| m.quality))
            .fold(0.0, f64::max)
    }

    /// The first solid place of word `i` in field `f`.
    fn solid_at(&self, f: usize, i: usize) -> Option<usize> {
        self.hits[f][i]
            .iter()
            .find(|(_, m)| m.quality >= SOLID)
            .map(|(at, _)| *at)
    }
}

/// The ranking of every document in `docs` for `query` at `now`: `None` for one that does
/// not match. Word weights come from `docs` as a whole, so rank everything one search
/// returns together.
#[must_use]
pub(super) fn rank(query: &Query, docs: &[Doc], now: Timestamp) -> Vec<Option<Ranked>> {
    let narrowed = rank_reading(query, docs, now);
    if query.kinds.is_empty() {
        return narrowed;
    }
    // A kind word may also be part of a name: "changing packages" is a rule's title. A thing of
    // the named kind is judged by the narrowed reading, where the kind word only says what it
    // is; anything else is judged literally, the kind word one of the words its name must hold.
    let literal = Query {
        words: query.literal.clone(),
        kinds: Vec::new(),
        literal: Vec::new(),
        phrase: query.phrase.clone(),
        typing: query.typing,
    };
    narrowed
        .into_iter()
        .zip(rank_reading(&literal, docs, now))
        .zip(docs)
        .map(|((narrow, literal), doc)| {
            if query.kinds.contains(&doc.kind) {
                narrow
            } else {
                literal
            }
        })
        .collect()
}

/// Scores every document against one reading of the query.
fn rank_reading(query: &Query, docs: &[Doc], now: Timestamp) -> Vec<Option<Ranked>> {
    if query.words.is_empty() || docs.is_empty() {
        return vec![None; docs.len()];
    }
    let prepared: Vec<Prepared> = docs.iter().map(|d| Prepared::new(d, query)).collect();
    let n = prepared.len() as f64;
    let idf: Vec<f64> = (0..query.words.len())
        .map(|i| {
            let df = prepared.iter().filter(|p| p.best(i) >= SOLID).count() as f64;
            (1.0 + (n - df + 0.5) / (df + 0.5)).ln().max(0.2)
        })
        .collect();
    let average: [f64; 4] = std::array::from_fn(|f| {
        let total: usize = prepared.iter().map(|p| p.fields[f].len()).sum();
        (total as f64 / n).max(1.0)
    });
    docs.iter()
        .zip(&prepared)
        .map(|(doc, p)| {
            let wanted = query.kinds.is_empty() || query.kinds.contains(&doc.kind);
            wanted
                .then(|| score_one(query, doc, p, &idf, &average, now))
                .flatten()
        })
        .collect()
}

fn score_one(
    query: &Query,
    doc: &Doc,
    p: &Prepared,
    idf: &[f64],
    average: &[f64; 4],
    now: Timestamp,
) -> Option<Ranked> {
    let words = query.words.len();
    let ideal: f64 = idf
        .iter()
        .map(|w| w * WEIGHT[0] * (K1 + 1.0) / (WEIGHT[0] + K1))
        .sum();
    let mut text = 0.0;
    let (mut matched_idf, mut missing) = (0.0, 0usize);
    for (i, weight) in idf.iter().enumerate() {
        let tf: f64 = (0..4)
            .map(|f| {
                let sum: f64 = p.hits[f][i].iter().take(3).map(|(_, m)| m.quality).sum();
                let norm =
                    1.0 - LENGTH_BIAS[f] + LENGTH_BIAS[f] * p.fields[f].len() as f64 / average[f];
                WEIGHT[f] * sum / norm
            })
            .sum();
        if tf > 0.0 {
            matched_idf += weight;
            text += weight * tf * (K1 + 1.0) / (tf + K1);
        } else {
            missing += 1;
        }
    }
    let total_idf: f64 = idf.iter().sum();
    let coverage = matched_idf / total_idf;
    let allowed = if words <= 2 { 0 } else { words / 3 };
    let mut rel = if missing <= allowed && coverage >= 0.65 {
        (text / ideal).min(1.0) * coverage * coverage + shape(query, p)
    } else if let Some(rel) = acronym(query, &p.fields[0]) {
        rel
    } else if doc.store_hit {
        0.3
    } else {
        return None;
    };
    if missing > 0 && doc.store_hit {
        rel = rel.max(0.3);
    }
    let fresh = match (doc.half_life_days, doc.at) {
        (Some(half), Some(at)) => {
            let days = now.duration_since(at).as_secs_f64().max(0.0) / 86_400.0;
            0.5_f64.powf(days / half)
        }
        _ => 0.0,
    };
    let factor = 1.0 + 0.12 * fresh + 0.10 * doc.prior.clamp(-1.0, 1.0);
    Some(Ranked {
        score: 100.0 * rel * factor,
        title_marks: title_marks(query, p),
        snippet: snippet(query, doc, p),
    })
}

/// Bonuses for how the words sit: the whole title, the title's start, all of them in the
/// title in order, or close together in the body.
fn shape(query: &Query, p: &Prepared) -> f64 {
    let words = query.words.len();
    let title = &p.fields[0];
    let at_start = |i: usize| {
        title
            .get(i)
            .and_then(|t| word_match(&query.words[i], &t.text, query.typing_at(i)))
    };
    let mut bonus = phrase_bonus(query, title);
    if title.len() == words && (0..words).all(|i| at_start(i).is_some_and(|m| m.quality >= 0.9)) {
        bonus += 0.40;
    } else if title.len() >= words
        && (0..words).all(|i| at_start(i).is_some_and(|m| m.quality >= SOLID))
    {
        bonus += 0.25;
    }
    let places: Option<Vec<usize>> = (0..words).map(|i| p.solid_at(0, i)).collect();
    if let Some(places) = places {
        bonus += 0.10;
        if words > 1 && places.windows(2).all(|w| w[1] == w[0] + 1) {
            bonus += 0.15;
        } else if words > 1 && places.windows(2).all(|w| w[1] > w[0]) {
            bonus += 0.06;
        }
    } else if words > 1
        && let Some(window) = tightest_window(&p.hits[3])
    {
        bonus += 0.08 * words as f64 / window as f64;
    }
    bonus
}

/// When filler or kind words were set aside, a title holding the whole phrase as typed still
/// gets the bonus of an exact or leading title: "how is the battery" finds the chat "How is
/// the battery?" first.
fn phrase_bonus(query: &Query, title: &[Token]) -> f64 {
    let phrase = &query.phrase;
    if phrase.len() <= query.words.len() || title.len() < phrase.len() {
        return 0.0;
    }
    let fits = |start: usize| {
        phrase.iter().enumerate().all(|(i, q)| {
            let typing = query.typing && i + 1 == phrase.len();
            word_match(q, &title[start + i].text, typing).is_some_and(|m| m.quality >= 0.9)
        })
    };
    // The same total an exact multi-word title earns: exact (0.40) plus in order (0.15).
    if title.len() == phrase.len() && fits(0) {
        0.55
    } else if (0..=title.len() - phrase.len()).any(fits) {
        0.30
    } else {
        0.0
    }
}

/// The fewest body words that hold every query word, if the body holds them all.
fn tightest_window(hits: &Hits) -> Option<usize> {
    let mut places: Vec<(usize, usize)> = hits
        .iter()
        .enumerate()
        .flat_map(|(i, list)| {
            list.iter()
                .filter(|(_, m)| m.quality >= SOLID)
                .map(move |(at, _)| (*at, i))
        })
        .collect();
    places.sort_unstable();
    let words = hits.len();
    let mut seen = vec![0usize; words];
    let (mut have, mut left, mut best) = (0, 0, None::<usize>);
    for right in 0..places.len() {
        let word = places[right].1;
        seen[word] += 1;
        if seen[word] == 1 {
            have += 1;
        }
        while have == words {
            let span = places[right].0 - places[left].0 + 1;
            best = Some(best.map_or(span, |b| b.min(span)));
            let gone = places[left].1;
            seen[gone] -= 1;
            if seen[gone] == 0 {
                have -= 1;
            }
            left += 1;
        }
    }
    best
}

/// A one-word query that spells the initials of a title of two or more words: `dfn` for
/// "Disk full on nas" would need every word, so only leading initials count.
fn acronym(query: &Query, title: &[Token]) -> Option<f64> {
    let [q] = query.words.as_slice() else {
        return None;
    };
    if title.len() < 2 || q.chars().count() < 2 || q.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let initials: String = title.iter().filter_map(|t| t.text.chars().next()).collect();
    (initials == *q || (query.typing && initials.starts_with(q.as_str()))).then_some(0.45)
}

fn title_marks(query: &Query, p: &Prepared) -> Vec<(u32, u32)> {
    let title = &p.fields[0];
    let mut marks: Vec<(u32, u32)> = (0..query.words.len())
        .flat_map(|i| p.hits[0][i].iter().filter(|(_, m)| m.quality >= SOLID))
        .map(|(at, m)| mark(&title[*at], *m))
        .collect();
    marks.sort_unstable();
    marks.dedup_by(|b, a| {
        let overlap = b.0 <= a.1;
        if overlap {
            a.1 = a.1.max(b.1);
        }
        overlap
    });
    marks
}

/// The marked range of one token: all of it, or the matched start of it.
fn mark(token: &Token, m: WordMatch) -> (u32, u32) {
    let end = match m.marked_chars {
        Some(chars) => {
            token.utf16.0
                + token
                    .widths
                    .iter()
                    .take(chars)
                    .map(|w| u32::from(*w))
                    .sum::<u32>()
        }
        None => token.utf16.1,
    };
    (token.utf16.0, end.min(token.utf16.1))
}

/// The best excerpt of the body when some query word is there but not in the title.
fn snippet(query: &Query, doc: &Doc, p: &Prepared) -> Option<Snippet> {
    let body = &p.fields[3];
    let wanted: Vec<usize> = (0..query.words.len())
        .filter(|&i| p.solid_at(0, i).is_none() && p.solid_at(3, i).is_some())
        .collect();
    if wanted.is_empty() {
        return None;
    }
    let solid = |i: usize| p.hits[3][i].iter().filter(|(_, m)| m.quality >= SOLID);
    let starts: Vec<usize> = wanted
        .iter()
        .flat_map(|&i| solid(i).map(|(at, _)| at.saturating_sub(4)))
        .collect();
    let covered = |start: usize| {
        let end = start + SNIPPET_WORDS;
        let words = (0..query.words.len())
            .filter(|&i| solid(i).any(|(at, _)| (start..end).contains(at)))
            .count();
        (words, std::cmp::Reverse(start))
    };
    let start = starts.into_iter().max_by_key(|&s| covered(s))?;
    let end = (start + SNIPPET_WORDS).min(body.len()) - 1;
    let lead = if start > 0 { "…" } else { "" };
    let tail = if end + 1 < body.len() { "…" } else { "" };
    let raw = &doc.body[body[start].bytes.0..body[end].bytes.1];
    let flat: String = raw
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect();
    let shift = body[start].utf16.0;
    let offset = u32::from(start > 0);
    let marks = (0..query.words.len())
        .flat_map(|i| {
            solid(i)
                .filter(|(at, _)| (start..=end).contains(at))
                .collect::<Vec<_>>()
        })
        .map(|(at, m)| {
            let (a, b) = mark(&body[*at], *m);
            (a - shift + offset, b - shift + offset)
        })
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    Some(Snippet {
        text: format!("{lead}{flat}{tail}"),
        marks,
    })
}

#[cfg(test)]
#[path = "search_rank_tests.rs"]
mod tests;
