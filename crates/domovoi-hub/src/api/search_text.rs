//! Text handling for search: folding, tokens with their place in the original text, a light
//! stemmer, a bounded edit distance, and how well one query word matches one text word.
//! Pure functions; `search_rank` builds the ranking on top.

/// One word of a text, folded, with where it sits in the original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Token {
    /// The folded word: lowercased, accents removed.
    pub text: String,
    /// Byte range in the original text.
    pub bytes: (usize, usize),
    /// Range in UTF-16 code units, which is how a browser counts string positions.
    pub utf16: (u32, u32),
    /// The original characters' UTF-16 widths, to mark only the matched start of a word.
    pub widths: Vec<u8>,
}

/// The folded form of one character, lowercased, accents removed, appended to `out`.
fn fold_into(c: char, out: &mut String) {
    for lower in c.to_lowercase() {
        let folded = match lower {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ą' => "a",
            'ç' | 'ć' | 'č' => "c",
            'ď' | 'đ' => "d",
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => "e",
            'ì' | 'í' | 'î' | 'ï' | 'ī' => "i",
            'ł' => "l",
            'ñ' | 'ń' | 'ň' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => "o",
            'ř' => "r",
            'ś' | 'š' | 'ş' => "s",
            'ť' => "t",
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => "u",
            'ý' | 'ÿ' => "y",
            'ź' | 'ż' | 'ž' => "z",
            'ß' => "ss",
            'æ' => "ae",
            'œ' => "oe",
            'ё' => "е",
            other => {
                out.push(other);
                continue;
            }
        };
        out.push_str(folded);
    }
}

/// The words of `text`: runs of letters and digits, folded, with their places.
#[must_use]
pub(super) fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut current: Option<Token> = None;
    let mut utf16 = 0u32;
    for (at, c) in text.char_indices() {
        let width = u32::try_from(c.len_utf16()).unwrap_or(1);
        if c.is_alphanumeric() {
            let token = current.get_or_insert_with(|| Token {
                text: String::new(),
                bytes: (at, at),
                utf16: (utf16, utf16),
                widths: Vec::new(),
            });
            fold_into(c, &mut token.text);
            token.bytes.1 = at + c.len_utf8();
            token.utf16.1 = utf16 + width;
            token.widths.push(u8::try_from(width).unwrap_or(1));
        } else if let Some(token) = current.take() {
            out.push(token);
        }
        utf16 += width;
    }
    out.extend(current);
    out
}

/// A light English stem, so `backups` and `backup`, or `restarted` and `restart`, meet. Short words and words
/// with digits stay as they are.
#[must_use]
pub(super) fn stem(word: &str) -> &str {
    if word.chars().count() <= 3 || word.chars().any(|c| c.is_ascii_digit()) {
        return word;
    }
    for (suffix, min) in [("ies", 5), ("ing", 6), ("ed", 5)] {
        if word.len() >= min
            && let Some(rest) = word.strip_suffix(suffix)
        {
            return rest;
        }
    }
    if let Some(rest) = word.strip_suffix("es")
        && ["s", "x", "z", "ch", "sh"]
            .iter()
            .any(|end| rest.ends_with(end))
    {
        return rest;
    }
    match word.strip_suffix('s') {
        Some(rest) if !rest.ends_with('s') => rest,
        _ => word,
    }
}

/// The optimal string alignment distance between `a` and `b` (edits, with a swap of two
/// neighbours as one edit), or `None` once it is surely above `max`.
#[must_use]
pub(super) fn distance(a: &str, b: &str, max: usize) -> Option<usize> {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > max {
        return None;
    }
    let width = b.len() + 1;
    let mut rows = vec![0usize; (a.len() + 1) * width];
    for (j, cell) in rows.iter_mut().take(width).enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        rows[i * width] = i;
        let mut best = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut d = (rows[(i - 1) * width + j] + 1)
                .min(rows[i * width + j - 1] + 1)
                .min(rows[(i - 1) * width + j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(rows[(i - 2) * width + j - 2] + 1);
            }
            rows[i * width + j] = d;
            best = best.min(d);
        }
        if best > max {
            return None;
        }
    }
    let d = rows[a.len() * width + b.len()];
    (d <= max).then_some(d)
}

/// How one query word met one text word.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct WordMatch {
    /// 1.0 for the same word, down to about 0.3 for a word found inside another.
    pub quality: f64,
    /// How many leading characters of the text word to mark; `None` marks all of it.
    pub marked_chars: Option<usize>,
}

/// How well query word `q` matches text word `t`. `typing` says `q` is the last word of a
/// query that has not ended, so it is probably half typed: a prefix of it counts nearly as
/// much as the whole word. Words holding digits match only exactly or as a prefix, because
/// `sdb1` and `sdb2` are different disks.
#[must_use]
pub(super) fn word_match(q: &str, t: &str, typing: bool) -> Option<WordMatch> {
    let whole = |quality| {
        Some(WordMatch {
            quality,
            marked_chars: None,
        })
    };
    if q == t {
        return whole(1.0);
    }
    let qn = q.chars().count();
    let tn = t.chars().count();
    let digits = q.chars().any(|c| c.is_ascii_digit()) || t.chars().any(|c| c.is_ascii_digit());
    if t.starts_with(q) && (typing || qn >= 2) {
        let ratio = qn as f64 / tn as f64;
        let quality = if typing {
            0.75 + 0.2 * ratio
        } else {
            0.55 + 0.3 * ratio
        };
        return Some(WordMatch {
            quality,
            marked_chars: Some(qn),
        });
    }
    if digits {
        return None;
    }
    if qn >= 4 && stem(q) == stem(t) {
        return whole(0.95);
    }
    if qn >= 4 {
        let max = if qn >= 8 { 2 } else { 1 };
        if let Some(d) = distance(q, t, max) {
            return whole(if d == 1 { 0.7 } else { 0.55 });
        }
        if typing && tn > qn {
            let head: String = t.chars().take(qn).collect();
            if distance(q, &head, 1).is_some() {
                return Some(WordMatch {
                    quality: 0.5,
                    marked_chars: Some(qn),
                });
            }
        }
        if t.contains(q) {
            return whole(0.3);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_fold_case_and_accents_and_keep_browser_positions() {
        let found = tokens("Café-NAS 😀 Ёлка");
        let texts: Vec<_> = found.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(texts, ["cafe", "nas", "елка"]);
        // The emoji is two UTF-16 units, so the last word starts at 12, not 11.
        assert_eq!(found[2].utf16, (12, 16));
        assert_eq!(
            &"Café-NAS 😀 Ёлка"[found[0].bytes.0..found[0].bytes.1],
            "Café"
        );
    }

    #[test]
    fn stems_meet_across_plural_and_tense() {
        assert_eq!(stem("backups"), stem("backup"));
        assert_eq!(stem("restarted"), stem("restart"));
        assert_eq!(stem("entries"), "entr");
        assert_eq!(stem("class"), "class");
        assert_eq!(stem("notes"), stem("note"));
        assert_eq!(stem("boxes"), stem("box"));
        assert_eq!(stem("sdb1s"), "sdb1s");
    }

    #[test]
    fn distance_counts_a_swap_as_one_edit_and_stops_early() {
        assert_eq!(distance("ngnix", "nginx", 1), Some(1));
        assert_eq!(distance("backpu", "backup", 1), Some(1));
        assert_eq!(distance("docker", "podman", 2), None);
        assert_eq!(distance("a", "abcd", 2), None);
    }

    #[test]
    fn a_half_typed_last_word_counts_more_than_an_earlier_prefix() {
        let typing = word_match("bac", "backup", true).unwrap().quality;
        let earlier = word_match("bac", "backup", false).unwrap().quality;
        assert!(typing > earlier);
        assert!(word_match("b", "backup", false).is_none());
        assert!(word_match("b", "backup", true).is_some());
    }

    #[test]
    fn typos_are_forgiven_by_length_but_never_in_words_with_digits() {
        assert!(word_match("nignx", "nginx", false).is_some());
        assert!(word_match("nas", "nfs", false).is_none());
        assert!(word_match("sdb2", "sdb1", false).is_none());
        assert!(word_match("certifcate", "certificate", false).is_some());
    }

    #[test]
    fn exact_beats_stem_beats_prefix_beats_typo_beats_inside() {
        let q = |a, b| word_match(a, b, false).map_or(0.0, |m| m.quality);
        assert!(q("backup", "backup") > q("backups", "backup"));
        assert!(q("backups", "backup") > q("backu", "backup"));
        assert!(q("backu", "backup") > q("bakcup", "backup"));
        assert!(q("bakcup", "backup") > q("estor", "restoring"));
    }
}
