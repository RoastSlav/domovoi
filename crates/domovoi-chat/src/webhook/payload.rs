//! The JSON body one message becomes, and how a request proves where it came from.

use domovoi_core::ports::{MessageKind, OutboundMessage};
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use serde_json::{Value, json};
use sha2::Sha256;

/// The header carrying `sha256=<hex>`: the HMAC-SHA256 of `<timestamp>.<body>`. Inbound
/// webhooks verify the same header, so one recipe covers both directions.
pub const SIGNATURE_HEADER: &str = "x-domovoi-signature";

/// The header carrying the Unix time in seconds that the signature covers.
pub const TIMESTAMP_HEADER: &str = "x-domovoi-timestamp";

/// The header that lets a receiver drop a request it already handled. It is the message
/// id, and stays the same when a delivery is retried.
pub const IDEMPOTENCY_HEADER: &str = "idempotency-key";

/// The payload version a receiver can check.
pub const VERSION: u32 = 1;

/// The name of `kind` in the payload.
#[must_use]
pub fn kind_name(kind: MessageKind) -> &'static str {
    match kind {
        MessageKind::Digest => "digest",
        MessageKind::QuietSummary => "quiet_summary",
        MessageKind::JoinSummary => "join_summary",
        MessageKind::Test => "test",
        MessageKind::IncidentOpened => "incident.opened",
        MessageKind::IncidentEscalated => "incident.escalated",
        MessageKind::IncidentReopened => "incident.reopened",
        MessageKind::IncidentResolved => "incident.resolved",
        // Kinds added later; a receiver should treat an unknown name as informational.
        _ => "other",
    }
}

/// The body for `msg`, sent at `sent_at` by the hub called `hub`.
#[must_use]
pub fn body(msg: &OutboundMessage, hub: &str, sent_at: Timestamp, url: Option<&str>) -> Value {
    let Some(incident) = &msg.incident else {
        return envelope(msg, hub, sent_at, url.map(str::to_owned));
    };
    let link = url.map(|base| format!("{}/incidents/{}", base.trim_end_matches('/'), incident.id));
    let mut value = envelope(msg, hub, sent_at, link);
    value["incident"] = json!({
        "id": incident.id.to_string(),
        "host": incident.host,
        "severity": incident.severity.to_string(),
        "previous_severity": incident.previous_severity.map(|s| s.to_string()),
        "title": incident.title,
        "status": incident.status,
        "sequence": incident.sequence,
        "occurred_at": incident.occurred_at.to_string(),
    });
    value
}

fn envelope(msg: &OutboundMessage, hub: &str, sent_at: Timestamp, url: Option<String>) -> Value {
    json!({
        "version": VERSION,
        "id": msg.id.as_uuid().to_string(),
        "kind": kind_name(msg.kind),
        "hub": hub,
        "sent_at": sent_at.to_string(),
        "title": msg.title,
        "severity": msg.severity.map(|s| s.to_string()),
        "markdown": msg.markdown,
        "url": url,
    })
}

/// `sha256=<hex>` over `<timestamp>.<body>` with `key`, or `None` if the key is unusable.
#[must_use]
pub fn signature(key: &[u8], timestamp: i64, body: &[u8]) -> Option<String> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).ok()?;
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(body);
    Some(format!(
        "sha256={}",
        hex::encode(mac.finalize().into_bytes())
    ))
}
