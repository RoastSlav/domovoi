//! Telegram's HTML subset: escaping, and Discord-style Markdown (what the hub writes) as
//! that HTML.

/// The most characters Telegram accepts in one message, after entities are parsed.
pub const MAX_MESSAGE: usize = 4096;

/// `text` with `&`, `<`, `>` and `"` escaped, safe in HTML text and in an attribute.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// `**bold**` and `` `code` `` inside one line, everything else escaped. A marker with no
/// partner stays literal, and tags never overlap.
fn inline(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("**")
            && let Some(end) = after.find("**")
            && end > 0
        {
            out.push_str("<b>");
            out.push_str(&inline(&after[..end]));
            out.push_str("</b>");
            rest = &after[end + 2..];
            continue;
        }
        if let Some(after) = rest.strip_prefix('`')
            && let Some(end) = after.find('`')
            && end > 0
        {
            out.push_str("<code>");
            out.push_str(&escape(&after[..end]));
            out.push_str("</code>");
            rest = &after[end + 1..];
            continue;
        }
        let Some(ch) = rest.chars().next() else {
            break;
        };
        out.push_str(&escape(ch.encode_utf8(&mut [0; 4])));
        rest = &rest[ch.len_utf8()..];
    }
    out
}

/// `markdown` as Telegram HTML: bold, inline code and fenced code blocks; all other text is
/// escaped, so nothing in it can add a tag or a link.
#[must_use]
pub fn from_markdown(markdown: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut fence: Option<Vec<&str>> = None;
    for line in markdown.split('\n') {
        if line.trim_start().starts_with("```") {
            match fence.take() {
                Some(code) => lines.push(format!("<pre>{}</pre>", escape(&code.join("\n")))),
                None => fence = Some(Vec::new()),
            }
            continue;
        }
        match fence.as_mut() {
            Some(code) => code.push(line),
            None => lines.push(inline(line)),
        }
    }
    if let Some(code) = fence {
        lines.push(format!("<pre>{}</pre>", escape(&code.join("\n"))));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_the_characters_telegram_parses() {
        assert_eq!(escape("a<b>&\"c\""), "a&lt;b&gt;&amp;&quot;c&quot;");
    }

    #[test]
    fn bold_code_and_fences_become_tags_and_the_rest_is_escaped() {
        assert_eq!(
            from_markdown("**Disk** is `full` <script>"),
            "<b>Disk</b> is <code>full</code> &lt;script&gt;"
        );
        assert_eq!(
            from_markdown("```\nrm <x>\n```\nafter"),
            "<pre>rm &lt;x&gt;</pre>\nafter"
        );
        assert_eq!(from_markdown("```\nopen"), "<pre>open</pre>");
    }

    #[test]
    fn unpaired_markers_stay_literal_and_tags_nest() {
        assert_eq!(from_markdown("a ** b"), "a ** b");
        assert_eq!(from_markdown("a ` b"), "a ` b");
        assert_eq!(from_markdown("**a `b` c**"), "<b>a <code>b</code> c</b>");
        assert_eq!(from_markdown("****"), "****");
    }

    #[test]
    fn angle_links_are_text_not_markup() {
        assert_eq!(
            from_markdown("— <https://h.example/incidents/1>"),
            "— &lt;https://h.example/incidents/1&gt;"
        );
    }
}
