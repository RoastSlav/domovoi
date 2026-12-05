//! The text one message becomes in a Matrix room: a plain `body` and an escaped
//! `formatted_body`, from the same content the JSON webhook carries.

use domovoi_core::ports::OutboundMessage;
use serde_json::{Value, json};

/// The `m.room.message` content for `msg`. `public_url` is the hub's web address, when
/// set; it becomes a link to the incident, or to the hub for any other message.
#[must_use]
pub fn content(msg: &OutboundMessage, public_url: Option<&str>) -> Value {
    let severity = msg.severity.map(|s| s.to_string());
    let host = msg.incident.as_ref().map(|i| i.host.as_str());
    let link = public_url.map(|base| {
        let base = base.trim_end_matches('/');
        match &msg.incident {
            Some(incident) => format!("{base}/incidents/{}", incident.id),
            None => base.to_owned(),
        }
    });
    let summary = msg.markdown.trim();

    let mut plain = String::new();
    let mut html = String::new();
    if let Some(word) = &severity {
        plain.push_str(&format!("[{word}] "));
        html.push_str(&format!("<strong>[{}] ", escape(word)));
    }
    plain.push_str(&msg.title);
    if severity.is_some() {
        html.push_str(&format!("{}</strong>", escape(&msg.title)));
    } else {
        html.push_str(&format!("<strong>{}</strong>", escape(&msg.title)));
    }
    if let Some(host) = host {
        plain.push_str(&format!("\nHost: {host}"));
        html.push_str(&format!("<br>Host: <code>{}</code>", escape(host)));
    }
    if !summary.is_empty() {
        plain.push_str(&format!("\n\n{summary}"));
        html.push_str(&format!(
            "<br><br>{}",
            escape(summary)
                .split('\n')
                .map(bold)
                .collect::<Vec<_>>()
                .join("<br>")
        ));
    }
    if let Some(link) = &link {
        plain.push_str(&format!("\n\n{link}"));
        html.push_str(&format!(
            "<br><br><a href=\"{}\">{}</a>",
            escape(link),
            escape(link)
        ));
    }
    json!({
        "msgtype": "m.text",
        "body": plain,
        "format": "org.matrix.custom.html",
        "formatted_body": html,
    })
}

/// `**word**` pairs in one already escaped line as bold; an unpaired marker stays as written.
fn bold(text: &str) -> String {
    let parts: Vec<&str> = text.split("**").collect();
    if parts.len() < 3 {
        return text.to_owned();
    }
    let pairs = (parts.len() - 1) / 2 * 2;
    let mut out = String::with_capacity(text.len());
    for (i, part) in parts.iter().enumerate() {
        match i {
            0 => {}
            i if i > pairs => out.push_str("**"),
            i if i % 2 == 1 => out.push_str("<strong>"),
            _ => out.push_str("</strong>"),
        }
        out.push_str(part);
    }
    out
}

/// `text` with the characters HTML gives a meaning replaced.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}
