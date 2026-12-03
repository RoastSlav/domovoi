//! The query words that are not about content: words naming a kind of thing ("notes",
//! "alerts"), which narrow a search to that kind, and filler words ("how", "the"), which
//! are dropped. Both apply only when other words remain to search with.

/// Words that name a kind, folded, with the kind they name.
const KIND_WORDS: [(&str, &str); 27] = [
    ("host", "host"),
    ("hosts", "host"),
    ("server", "host"),
    ("servers", "host"),
    ("machine", "host"),
    ("machines", "host"),
    ("incident", "incident"),
    ("incidents", "incident"),
    ("alert", "incident"),
    ("alerts", "incident"),
    ("operation", "operation"),
    ("operations", "operation"),
    ("note", "note"),
    ("notes", "note"),
    ("runbook", "note"),
    ("runbooks", "note"),
    ("fact", "fact"),
    ("facts", "fact"),
    ("chat", "chat"),
    ("chats", "chat"),
    ("conversation", "chat"),
    ("conversations", "chat"),
    ("package", "package"),
    ("packages", "package"),
    ("rule", "rule"),
    ("rules", "rule"),
    ("policy", "rule"),
];

/// Words that carry no meaning in a search, folded.
const FILLER: [&str; 27] = [
    "a", "about", "an", "and", "are", "at", "for", "from", "how", "i", "in", "is", "it", "me",
    "my", "of", "on", "or", "show", "the", "to", "what", "when", "where", "which", "why", "with",
];

/// The kind a folded word names, if it names one.
#[must_use]
pub(super) fn kind_of(word: &str) -> Option<&'static str> {
    KIND_WORDS
        .iter()
        .find(|(w, _)| *w == word)
        .map(|(_, kind)| *kind)
}

/// Whether a folded word is filler.
#[must_use]
pub(super) fn is_filler(word: &str) -> bool {
    FILLER.contains(&word)
}

/// A query's words read two ways.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Split {
    /// The words to search with once kind words are taken out.
    pub words: Vec<String>,
    /// The kinds those kind words narrow to; empty when none narrow.
    pub kinds: Vec<&'static str>,
    /// The words without filler but with the kind words kept, for the literal reading:
    /// "changing packages" may name a rule titled so, not packages about "changing".
    pub literal: Vec<String>,
}

/// Splits folded query words into the words to search with and the kinds to narrow to.
/// Filler goes first, then kind words, each only if words remain after it; so "notes" alone
/// searches for the word, and "the" alone searches for "the".
#[must_use]
pub(super) fn split(words: Vec<String>, typing: bool) -> Split {
    let last = words.len().saturating_sub(1);
    // A half-typed last word is never treated as filler or a kind: "no" may become "notes",
    // "a" may become "alerts".
    let settled = |i: usize| !(typing && i == last);
    let content: Vec<(usize, String)> = words
        .iter()
        .cloned()
        .enumerate()
        .filter(|(i, w)| !(settled(*i) && is_filler(w)))
        .collect();
    let content = if content.is_empty() {
        words.into_iter().enumerate().collect()
    } else {
        content
    };
    let mut kinds = Vec::new();
    let rest: Vec<String> = content
        .iter()
        .filter(|(i, w)| match kind_of(w) {
            Some(kind) if settled(*i) || content.len() > 1 => {
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
                false
            }
            _ => true,
        })
        .map(|(_, w)| w.clone())
        .collect();
    let literal: Vec<String> = content.into_iter().map(|(_, w)| w).collect();
    if rest.is_empty() {
        return Split {
            words: literal.clone(),
            kinds: Vec::new(),
            literal,
        };
    }
    Split {
        words: rest,
        kinds,
        literal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &[&str], typing: bool) -> (Vec<String>, Vec<&'static str>) {
        let split = split(text.iter().map(|w| (*w).to_owned()).collect(), typing);
        (split.words, split.kinds)
    }

    #[test]
    fn the_literal_reading_keeps_kind_words_and_drops_filler() {
        let split = split(
            vec!["the".into(), "changing".into(), "packages".into()],
            false,
        );
        assert_eq!(split.literal, ["changing", "packages"]);
        assert_eq!(split.kinds, ["package"]);
    }

    #[test]
    fn kind_words_narrow_when_other_words_remain() {
        assert_eq!(
            run(&["nas", "notes"], false),
            (vec!["nas".to_owned()], vec!["note"])
        );
        assert_eq!(run(&["notes"], false), (vec!["notes".to_owned()], vec![]));
    }

    #[test]
    fn filler_is_dropped_unless_it_is_all_there_is() {
        assert_eq!(
            run(&["how", "to", "restore", "nas"], false).0,
            ["restore", "nas"]
        );
        assert_eq!(run(&["the"], false).0, ["the"]);
    }

    #[test]
    fn a_half_typed_last_word_is_kept_as_typed() {
        assert_eq!(run(&["nas", "no"], true).0, ["nas", "no"]);
        assert_eq!(run(&["nas", "a"], true).0, ["nas", "a"]);
    }
}
