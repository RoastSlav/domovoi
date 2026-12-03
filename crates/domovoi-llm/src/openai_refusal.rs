//! Telling a server that does not know a request field apart from one that rejects a value,
//! so a capability is withdrawn only when the server cannot take it.

use domovoi_core::ports::{LlmCapability, LlmError};

/// Words a server uses when it does not know a request field, as opposed to rejecting a
/// value of one. A capability is withdrawn only when one of these appears, so an invalid
/// model, a context overflow or a bad tool schema stays an ordinary error.
const REFUSAL_PHRASES: [&str; 10] = [
    "not supported",
    "unsupported",
    "does not support",
    "do not support",
    "not allowed",
    "not permitted",
    "unknown field",
    "unknown parameter",
    "unexpected",
    "unrecognized",
];

/// Words that name the tool capability itself, rather than a tool's schema or arguments.
const TOOL_FIELD_PHRASES: [&str; 11] = [
    "tool calling",
    "tool calls",
    "tool_calls",
    "tools are",
    "tools is",
    "tools not",
    "support tools",
    "support tool",
    "\"tools\"",
    "'tools'",
    "`tools`",
];

/// The capability a specific 4xx refusal is about, or `None` when the error is about
/// anything else. Only a refusal phrase together with the capability's own field counts.
pub(crate) fn refused_capability(err: &LlmError) -> Option<LlmCapability> {
    let LlmError::InvalidResponse(detail) = err else {
        return None;
    };
    // `Auth` covers 401 and 403, `RateLimited` covers 429; every other 4xx arrives here.
    if !detail.starts_with("HTTP 4") {
        return None;
    }
    let text = detail.to_ascii_lowercase();
    if !REFUSAL_PHRASES.iter().any(|phrase| text.contains(phrase)) {
        return None;
    }
    if text.contains("stream_options") || text.contains("include_usage") {
        return Some(LlmCapability::StreamUsage);
    }
    if TOOL_FIELD_PHRASES
        .iter()
        .any(|phrase| text.contains(phrase))
    {
        return Some(LlmCapability::Tools);
    }
    None
}
