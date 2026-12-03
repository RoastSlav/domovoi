//! References an answer makes to things Domovoi knows, written in the text as
//! `[incident:ID]`, `[operation:ID]` or `[host:ID]`. The model may only cite what it was
//! shown, so a finished answer keeps only the tags of known things and drops the rest.

use std::collections::BTreeSet;

/// The kinds of thing an answer may cite.
pub const REF_KINDS: [&str; 3] = ["incident", "operation", "host"];

/// The longest id a tag may carry, in characters.
const MAX_ID_CHARS: usize = 64;

/// The tag for one thing, such as `incident:0190…`, without its brackets.
#[must_use]
pub fn ref_key(kind: &str, id: &impl std::fmt::Display) -> String {
    format!("{kind}:{id}")
}

/// One tag found in a text: its byte range, brackets included, and its key.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Tag {
    start: usize,
    end: usize,
    key: String,
}

/// Every well-formed tag in `text`, in order.
fn tags(text: &str) -> Vec<Tag> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(offset) = text[from..].find('[') {
        let start = from + offset;
        from = start + 1;
        let rest = &text[start + 1..];
        let Some(close) = rest.find(']') else { break };
        let inner = &rest[..close];
        let Some((kind, id)) = inner.split_once(':') else {
            continue;
        };
        let id_ok = !id.is_empty()
            && id.chars().count() <= MAX_ID_CHARS
            && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if REF_KINDS.contains(&kind) && id_ok {
            let end = start + 1 + close + 1;
            found.push(Tag {
                start,
                end,
                key: inner.to_owned(),
            });
            from = end;
        }
    }
    found
}

/// The keys of every tag in `text`, such as `incident:0190…`, in order and without repeats.
#[must_use]
pub fn refs_in(text: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    tags(text)
        .into_iter()
        .filter(|tag| seen.insert(tag.key.clone()))
        .map(|tag| tag.key)
        .collect()
}

/// `text` with every tag whose key is not in `known` removed, along with the space before it,
/// so a made-up or stale reference never reaches the screen.
#[must_use]
pub fn keep_known(text: &str, known: &BTreeSet<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for tag in tags(text) {
        if known.contains(&tag.key) {
            continue;
        }
        let before = text[last..tag.start].trim_end_matches([' ', '\t']);
        out.push_str(before);
        last = tag.end;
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
        let text = "a [link](x) [note: hi] [pod:abc] [incident:] [host:a b] [[host:ok]]";
        assert_eq!(refs_in(text), vec!["host:ok".to_owned()]);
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
}
