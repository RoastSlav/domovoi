//! Bot commands: their registration, and a command message as
//! [`InteractionKind::Command`] for the hub, which answers. The set is Discord's.

use domovoi_core::InteractionKind;
use serde_json::{Value, json};

pub use crate::discord::commands::{MUTE_DURATIONS, NAMES};

/// What each command says it does in Telegram's command menu.
const DESCRIPTIONS: [&str; 4] = [
    "Hosts and their open incidents",
    "Open incidents, newest first",
    "Mute an incident: /mute <incident> <1h|4h|24h>",
    "Send today's digest now",
];

/// The body of `setMyCommands`, scoped to the incident chat.
#[must_use]
pub fn definitions(chat_id: i64) -> Value {
    let commands: Vec<Value> = NAMES
        .iter()
        .zip(DESCRIPTIONS)
        .map(|(name, description)| json!({ "command": name, "description": description }))
        .collect();
    json!({
        "commands": commands,
        "scope": { "type": "chat", "chat_id": chat_id },
    })
}

/// A message such as `/mute@my_bot ab12cd34 1h` as the command it asks for. `None` when it
/// is not a command of ours, or is addressed to another bot (`bot` is ours, without `@`).
#[must_use]
pub fn command_kind(text: &str, bot: Option<&str>) -> Option<InteractionKind> {
    let mut words = text.split_whitespace();
    let head = words.next()?.strip_prefix('/')?;
    let (name, addressed) = match head.split_once('@') {
        Some((name, to)) => (name, Some(to)),
        None => (head, None),
    };
    if let Some(to) = addressed
        && bot.is_none_or(|ours| !ours.eq_ignore_ascii_case(to))
    {
        return None;
    }
    let name = name.to_ascii_lowercase();
    if !NAMES.contains(&name.as_str()) {
        return None;
    }
    let args: Vec<String> = words.map(str::to_owned).collect();
    let args = match name.as_str() {
        "mute" => args.into_iter().take(2).collect(),
        "status" => args.into_iter().take(1).collect(),
        _ => Vec::new(),
    };
    Some(InteractionKind::Command { name, args })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(name: &str, args: &[&str]) -> Option<InteractionKind> {
        Some(InteractionKind::Command {
            name: name.to_owned(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
        })
    }

    #[test]
    fn the_menu_lists_the_same_commands_as_discord() {
        let body = definitions(-100);
        let names: Vec<&str> = body["commands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["command"].as_str().unwrap())
            .collect();
        assert_eq!(names, NAMES);
        assert_eq!(body["scope"]["chat_id"], -100);
    }

    #[test]
    fn commands_become_interactions_with_their_arguments() {
        assert_eq!(command_kind("/incidents", None), command("incidents", &[]));
        assert_eq!(
            command_kind("/status nas", None),
            command("status", &["nas"])
        );
        assert_eq!(
            command_kind("/mute ab12cd34 1h extra", None),
            command("mute", &["ab12cd34", "1h"])
        );
        assert_eq!(command_kind("/STATUS", None), command("status", &[]));
    }

    #[test]
    fn a_command_for_another_bot_or_that_is_not_ours_is_ignored() {
        assert_eq!(command_kind("/status@other_bot", Some("my_bot")), None);
        assert_eq!(
            command_kind("/status@my_bot", Some("my_bot")),
            command("status", &[])
        );
        assert_eq!(command_kind("/status@my_bot", None), None);
        assert_eq!(command_kind("/settings", None), None);
        assert_eq!(command_kind("hello /status", None), None);
        assert_eq!(command_kind("", None), None);
    }
}
