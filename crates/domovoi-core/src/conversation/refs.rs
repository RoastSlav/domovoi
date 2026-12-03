//! References an answer makes to things Domovoi knows, written in the text as
//! `[incident:ID]`, `[operation:ID]` or `[host:ID]`. The model may only cite what it was
//! shown, so a finished answer keeps only the tags of known things and drops the rest.

use std::collections::{BTreeMap, BTreeSet};

/// The kinds of thing an answer may cite.
pub const REF_KINDS: [&str; 3] = ["incident", "operation", "host"];

/// The longest id a tag may carry, in characters.
const MAX_ID_CHARS: usize = 64;

/// The tag for one thing, such as `incident:0190…`, without its brackets.
#[must_use]
pub fn ref_key(kind: &str, id: &impl std::fmt::Display) -> String {
    format!("{kind}:{id}")
}

/// The longest text between a tag's colon and its closing bracket that is still read as a tag.
const MAX_TAG_TAIL_CHARS: usize = 96;

/// One tag found in a text: its byte range, brackets included, and its cleaned key, or `None`
/// when what follows the kind is not an id.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Tag {
    start: usize,
    end: usize,
    key: Option<String>,
}

/// An id as a model wrote it, with look-alike hyphens (a model may write U+2011) made plain and
/// spaces dropped; `None` when it is still not an id.
fn clean_id(raw: &str) -> Option<String> {
    let id: String = raw
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{FE63}' | '\u{FF0D}' => '-',
            other => other,
        })
        .collect();
    let ok = !id.is_empty()
        && id.chars().count() <= MAX_ID_CHARS
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ok.then_some(id)
}

/// Every tag in `text` that names a known kind, in order: `[kind:…]`.
fn tags(text: &str) -> Vec<Tag> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(offset) = text[from..].find('[') {
        let start = from + offset;
        from = start + 1;
        let rest = &text[start + 1..];
        let Some(kind) = REF_KINDS
            .iter()
            .find(|kind| rest.starts_with(&format!("{kind}:")))
        else {
            continue;
        };
        let tail = &rest[kind.len() + 1..];
        let Some(close) = tail.find(']') else {
            continue;
        };
        let raw = &tail[..close];
        if raw.contains('\n') || raw.chars().count() > MAX_TAG_TAIL_CHARS {
            continue;
        }
        let end = start + 1 + kind.len() + 1 + close + 1;
        found.push(Tag {
            start,
            end,
            key: clean_id(raw).map(|id| format!("{kind}:{id}")),
        });
        from = end;
    }
    found
}

/// The keys of every well-formed tag in `text`, such as `incident:0190…`, in order and without
/// repeats.
#[must_use]
pub fn refs_in(text: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    tags(text)
        .into_iter()
        .filter_map(|tag| tag.key)
        .filter(|key| seen.insert(key.clone()))
        .collect()
}

/// `text` with every tag whose key is in `known` written cleanly and every other tag removed,
/// along with the space before it, so a made-up, stale or garbled reference never reaches the
/// screen.
#[must_use]
pub fn keep_known(text: &str, known: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for tag in tags(text) {
        match tag.key.filter(|key| known.contains(key)) {
            Some(key) => {
                out.push_str(&text[last..tag.start]);
                out.push_str(&format!("[{key}]"));
            }
            None => {
                let before = text[last..tag.start].trim_end_matches(char::is_whitespace);
                out.push_str(before);
            }
        }
        last = tag.end;
    }
    out.push_str(&text[last..]);
    out
}

/// Words that show a question or an answer is about an operation rather than its incident.
const OPERATION_WORDS: [&str; 6] = [
    "investigat",
    "operation",
    "approv",
    "remediat",
    "diagnos",
    "waiting for",
];

/// Whether `text` talks about an operation: an investigation, an approval, a fix.
#[must_use]
pub fn about_operations(text: &str) -> bool {
    let lower = text.to_lowercase();
    OPERATION_WORDS.iter().any(|word| lower.contains(word))
}

/// `text` with each cited incident that has an operation swapped for its newest operation,
/// when `about` (the question and answer) is about operations and that operation is not cited
/// already. `operations` maps an incident's key to its operations' keys, newest first.
#[must_use]
pub fn prefer_operations(
    text: &str,
    about: &str,
    operations: &BTreeMap<String, Vec<String>>,
) -> String {
    if !about_operations(about) {
        return text.to_owned();
    }
    let cited: BTreeSet<String> = refs_in(text).into_iter().collect();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for tag in tags(text) {
        let swap = tag
            .key
            .as_ref()
            .and_then(|key| operations.get(key))
            .and_then(|ops| ops.first())
            .filter(|op| !cited.contains(*op));
        if let Some(op) = swap {
            out.push_str(&text[last..tag.start]);
            out.push_str(&format!("[{op}]"));
            last = tag.end;
        }
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";

    fn known(keys: &[&str]) -> BTreeSet<String> {
        keys.iter().map(|k| (*k).to_owned()).collect()
    }

    #[test]
    fn finds_each_tag_once_in_order() {
        let text = format!("See [incident:{ID}] and [host:abc], again [incident:{ID}].");
        assert_eq!(
            refs_in(&text),
            vec![format!("incident:{ID}"), "host:abc".to_owned()]
        );
    }

    #[test]
    fn ignores_brackets_that_are_not_tags() {
        let text = "a [link](x) [note: hi] [pod:abc] [incident:] [host:a/b] [[host:ok]]";
        assert_eq!(refs_in(text), vec!["host:ok".to_owned()]);
    }

    #[test]
    fn a_known_tag_written_with_look_alike_hyphens_is_kept_and_written_plainly() {
        // gpt-oss writes some hyphens of an id as U+2011.
        let text = format!(
            "Look at it {}.",
            "[incident:0190a1b2-c3d4\u{2011}7e5f\u{2011}8a9b]"
        );
        let kept = keep_known(&text, &known(&["incident:0190a1b2-c3d4-7e5f-8a9b"]));
        assert_eq!(kept, "Look at it [incident:0190a1b2-c3d4-7e5f-8a9b].");
    }

    #[test]
    fn a_garbled_or_unknown_tag_is_removed_rather_than_shown() {
        let text = "See [incident:not/an id] and [host:nope] here.";
        assert_eq!(keep_known(text, &known(&[])), "See and here.");
    }

    #[test]
    fn keeps_known_tags_and_drops_unknown_ones_with_their_space() {
        let text = format!("The disk fills [incident:{ID}] on laptop2 [host:nope].");
        let kept = keep_known(&text, &known(&[&format!("incident:{ID}")]));
        assert_eq!(kept, format!("The disk fills [incident:{ID}] on laptop2."));
    }

    #[test]
    fn a_text_without_tags_is_unchanged() {
        let text = "Nothing to cite here [really].\n";
        assert_eq!(keep_known(text, &BTreeSet::new()), text);
    }

    fn linked() -> BTreeMap<String, Vec<String>> {
        [(
            "incident:i1".to_owned(),
            vec!["operation:new".to_owned(), "operation:old".to_owned()],
        )]
        .into_iter()
        .collect()
    }

    #[test]
    fn a_question_about_an_investigation_cites_the_operation_not_the_incident() {
        let text = "Not yet: it waits for approval [incident:i1].";
        assert_eq!(
            prefer_operations(text, "was it investigated?", &linked()),
            "Not yet: it waits for approval [operation:new]."
        );
    }

    #[test]
    fn a_question_about_the_incident_keeps_the_incident() {
        let text = "The battery runs low [incident:i1].";
        assert_eq!(
            prefer_operations(text, "which host needs attention first?", &linked()),
            text
        );
    }

    #[test]
    fn an_operation_already_cited_is_not_cited_twice() {
        let text = "Its investigation [operation:new] on [incident:i1].";
        assert_eq!(
            prefer_operations(text, "was it investigated?", &linked()),
            text
        );
    }
}
