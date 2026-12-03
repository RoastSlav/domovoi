//! How each call the model made is recorded in the incident's tool-use list.

use domovoi_core::meta::MetaTool;
use domovoi_core::{ReadTool, SkillSummary};
use serde_json::Value;

use crate::triage::agent::ToolUse;

/// Longest model-supplied target stored in a timeline entry: the names are untrusted
/// text, so only a short piece of an unknown one is worth keeping.
const MAX_RAW_TOOL_USE: usize = 96;

/// The name every call outside the closed sets is recorded under.
const UNKNOWN: &str = "unknown tool";

/// A call recorded under the name `unknown tool`, keeping a short piece of what was asked.
pub(super) fn unknown(name: &str, refused: bool) -> ToolUse {
    ToolUse {
        tool: UNKNOWN.to_owned(),
        skill: None,
        failed: !refused,
        refused,
        raw: Some(cut(name)),
        detail: None,
        reason: None,
    }
}

/// The record of a call to `name` with `input`. `request_evidence` is recorded as the read
/// tool it names (with the skill for `run_read_skill`, only when the host catalogues it); the
/// other meta-tools under their own names; anything else as `unknown tool`.
pub(super) fn recorded(
    name: &str,
    input: &Value,
    skills: &[SkillSummary],
    failed: bool,
    refused: bool,
) -> ToolUse {
    let (tool, skill, raw) = if name == MetaTool::RequestEvidence.name() {
        let read = input.get("tool").and_then(Value::as_str).unwrap_or("");
        let skill = (read == ReadTool::RunReadSkill.name())
            .then(|| {
                input
                    .get("args")
                    .and_then(|args| args.get("skill"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .flatten();
        read_target(read, skill, skills)
    } else if MetaTool::from_name(name).is_some() {
        (name.to_owned(), None, None)
    } else {
        (UNKNOWN.to_owned(), None, Some(cut(name)))
    };
    ToolUse {
        tool,
        skill,
        failed,
        refused,
        raw,
        detail: None,
        reason: None,
    }
}

/// Recorded shape `(tool, skill, raw)` of a read. A name outside the closed
/// [`ReadTool::ALL`] collapses into one `unknown tool` row; a skill counts only when the host
/// catalogues it. The rejected target is kept cut short for the audit.
fn read_target(
    name: &str,
    skill: Option<String>,
    skills: &[SkillSummary],
) -> (String, Option<String>, Option<String>) {
    if ReadTool::from_name(name).is_none() {
        return (UNKNOWN.to_owned(), None, Some(cut(name)));
    }
    match skill {
        None => (name.to_owned(), None, None),
        Some(candidate) if skills.iter().any(|s| s.name.as_str() == candidate) => {
            (name.to_owned(), Some(candidate), None)
        }
        Some(candidate) => (name.to_owned(), None, Some(cut(&candidate))),
    }
}

fn cut(text: &str) -> String {
    text.chars().take(MAX_RAW_TOOL_USE).collect()
}

/// Arguments that name what a read is about, shown before limits such as `lines`.
const SUBJECT_KEYS: [&str; 10] = [
    "tool",
    "unit",
    "container",
    "service",
    "skill",
    "query",
    "path",
    "port",
    "name",
    "contract",
];

/// Longest detail or reason kept with a recorded call, in characters.
const MAX_NOTE: usize = 160;

/// What a call asked for, as `key=value` pairs: the arguments of the read a
/// `request_evidence` names, or the call's own input. `None` when it asked for nothing.
/// `redact` runs over the result, since the values are model-supplied.
pub(super) fn detail(name: &str, input: &Value, redact: impl Fn(&str) -> String) -> Option<String> {
    let args = if name == MetaTool::RequestEvidence.name() {
        input.get("args")
    } else {
        Some(input)
    };
    let mut pairs: Vec<(usize, String)> = args
        .and_then(Value::as_object)?
        .iter()
        .filter_map(|(key, value)| {
            let value = match value {
                Value::Null => return None,
                Value::String(text) if text.trim().is_empty() => return None,
                Value::String(text) => text.clone(),
                Value::Array(items) => items
                    .iter()
                    .map(|item| {
                        item.as_str()
                            .map_or_else(|| item.to_string(), str::to_owned)
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
                other => other.to_string(),
            };
            let rank = SUBJECT_KEYS
                .iter()
                .position(|subject| subject == key)
                .unwrap_or(SUBJECT_KEYS.len());
            Some((rank, format!("{key}={value}")))
        })
        .collect();
    if pairs.is_empty() {
        return None;
    }
    // What the read is about comes first, so a short view tells two reads apart.
    pairs.sort_by_key(|(rank, _)| *rank);
    let text: Vec<String> = pairs.into_iter().map(|(_, pair)| pair).collect();
    Some(note(&redact(&text.join(", "))))
}

/// Why a call gave nothing, from the text the model was handed: its first line, without the
/// `error: ` prefix the tool results carry.
pub(super) fn reason(result: &str) -> String {
    let first = result.lines().next().unwrap_or_default();
    note(first.strip_prefix("error: ").unwrap_or(first))
}

/// `text` cut to [`MAX_NOTE`] characters, with an ellipsis when cut.
fn note(text: &str) -> String {
    if text.chars().count() <= MAX_NOTE {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(MAX_NOTE - 1).collect();
    cut.push('…');
    cut
}
