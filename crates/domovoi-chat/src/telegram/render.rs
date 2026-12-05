//! A [`Card`] as a Telegram message: HTML text and an inline keyboard.

use domovoi_core::{Card, CardButton, CardPlan, ExecutionId, Risk};
use serde_json::{Value, json};

use super::callbacks::Callbacks;
use super::html::{MAX_MESSAGE, escape};
use super::settings::TelegramSettings;
use crate::discord::embed::{clip, title};
use crate::discord::ids::short_id;

/// The most buttons in one keyboard row.
pub const ROW_SIZE: usize = 2;

/// The longest button label, in characters. Telegram cuts longer ones on screen.
pub const MAX_LABEL: usize = 64;

/// The longest bullet or next step shown when a card has to be shortened to fit.
const COMPACT: usize = 160;

fn plan_label(card: &Card, execution: ExecutionId, verb: &str) -> String {
    match card.plans.iter().find(|plan| plan.execution == execution) {
        Some(plan) => clip(
            &format!("{verb} {} on {}", plan.skill, plan.host),
            MAX_LABEL,
        ),
        None => verb.to_owned(),
    }
}

fn plan_lines(plan: &CardPlan) -> [String; 3] {
    let risk = match plan.risk {
        Risk::Read => "read",
        Risk::Write => "write",
        Risk::Destructive => "destructive",
    };
    let args = plan.args_text().map_or_else(
        || "arguments too long to show here; review in the web UI".to_owned(),
        |text| format!("<code>{}</code>", escape(&text)),
    );
    [
        "<b>Waiting for approval</b>".to_owned(),
        format!(
            "<code>{}</code> on <b>{}</b> · {risk} · {args}",
            escape(&plan.skill),
            escape(&plan.host.to_string())
        ),
        format!(
            "Plan <code>{}</code> · expires {}",
            escape(&plan.plan_short),
            plan.expires_at.strftime("%Y-%m-%d %H:%M UTC")
        ),
    ]
}

fn text_with(card: &Card, settings: &TelegramSettings, compact: bool) -> String {
    let shorten = |text: &str| {
        if compact {
            clip(text, COMPACT)
        } else {
            text.to_owned()
        }
    };
    let mut lines = vec![format!(
        "<b><a href=\"{}\">{}</a></b>",
        escape(&settings.incident_url(card.incident)),
        escape(&title(card))
    )];
    let section = |lines: &mut Vec<String>, body: Vec<String>| {
        if !body.is_empty() {
            lines.push(String::new());
            lines.extend(body);
        }
    };
    if let Some(status) = &card.status {
        section(&mut lines, vec![format!("<b>{}</b>", escape(status))]);
    }
    for plan in card.plans.iter().take(domovoi_core::card::MAX_PLANS) {
        section(&mut lines, plan_lines(plan).to_vec());
    }
    section(
        &mut lines,
        card.bullets
            .iter()
            .take(domovoi_core::card::MAX_BULLETS)
            .map(|b| format!("• {}", escape(&shorten(b))))
            .collect(),
    );
    if let Some(next) = &card.next_step {
        section(
            &mut lines,
            vec![format!("<b>Next:</b> {}", escape(&shorten(next)))],
        );
    }
    lines.push(String::new());
    lines.push(format!("incident <code>{}</code>", short_id(card.incident)));
    lines.join("\n")
}

/// The card's message text as Telegram HTML. The title links to the incident's page, which
/// is also how a reply to the card is traced back to its incident. A card too long for one
/// message is shortened.
#[must_use]
pub fn text(card: &Card, settings: &TelegramSettings) -> String {
    let full = text_with(card, settings, false);
    if full.chars().count() <= MAX_MESSAGE {
        return full;
    }
    text_with(card, settings, true)
}

/// The card's inline keyboard as the `reply_markup` Telegram wants. A resolved card has no
/// buttons. `links` says whether link buttons may be used.
#[must_use]
pub fn keyboard(
    card: &Card,
    settings: &TelegramSettings,
    callbacks: &Callbacks,
    links: bool,
) -> Value {
    if card.resolved {
        return json!({ "inline_keyboard": [] });
    }
    let buttons: Vec<Value> = card
        .buttons
        .iter()
        .filter_map(|button| {
            let (label, link) = match button {
                CardButton::Ack => ("Ack".to_owned(), false),
                CardButton::Mute1h => ("Mute 1h".to_owned(), false),
                CardButton::Unmute => ("Unmute".to_owned(), false),
                CardButton::Details => ("Details".to_owned(), false),
                CardButton::ConfirmLink => ("Confirm cause".to_owned(), false),
                CardButton::NotRelated => ("Not related".to_owned(), false),
                CardButton::Approve { execution, .. } => {
                    (plan_label(card, *execution, "Approve"), false)
                }
                CardButton::Deny { execution, .. } => (plan_label(card, *execution, "Deny"), false),
                // Destructive actions are approved in the web UI only (INV-6). A link button
                // never reaches the hub.
                CardButton::OpenInWeb { .. } => ("Approve in web UI".to_owned(), true),
            };
            if link {
                links.then(|| json!({ "text": label, "url": settings.incident_url(card.incident) }))
            } else {
                let data = callbacks.data(card.incident, button)?;
                Some(json!({ "text": label, "callback_data": data }))
            }
        })
        .collect();
    let rows: Vec<&[Value]> = buttons.chunks(ROW_SIZE).collect();
    json!({ "inline_keyboard": rows })
}

#[cfg(test)]
mod tests {
    use domovoi_core::{CardBadge, HostName, Severity};

    use super::*;

    fn card() -> Card {
        Card {
            incident: domovoi_core::IncidentId::new(),
            host: HostName::parse("nas").unwrap(),
            badge: CardBadge::Severity(Severity::Warning),
            headline: "Disk <90%> & rising".to_owned(),
            bullets: vec!["/data is 93% full".to_owned()],
            next_step: Some("Clear old backups".to_owned()),
            buttons: vec![CardButton::Ack, CardButton::Mute1h, CardButton::Details],
            plans: Vec::new(),
            details: None,
            resolved: false,
            status: None,
        }
    }

    fn settings() -> TelegramSettings {
        TelegramSettings::new(-100, url::Url::parse("https://h.example").unwrap())
    }

    #[test]
    fn text_escapes_everything_and_links_the_title() {
        let card = card();
        let text = text(&card, &settings());
        assert!(text.contains("Disk &lt;90%&gt; &amp; rising"), "{text}");
        assert!(text.contains(&format!(
            "href=\"https://h.example/incidents/{}\"",
            card.incident
        )));
        assert!(!text.contains("<90%>"));
        assert!(text.contains("<b>Next:</b> Clear old backups"));
    }

    #[test]
    fn a_card_too_long_for_one_message_is_shortened() {
        let mut card = card();
        card.bullets = vec!["x".repeat(2000); 3];
        let long = text_with(&card, &settings(), false);
        assert!(long.chars().count() > MAX_MESSAGE);
        assert!(text(&card, &settings()).chars().count() <= MAX_MESSAGE);
    }

    #[test]
    fn keyboard_has_callback_buttons_in_rows_and_none_when_resolved() {
        let mut card = card();
        let callbacks = Callbacks::default();
        let markup = keyboard(&card, &settings(), &callbacks, true);
        let rows = markup["inline_keyboard"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].as_array().unwrap().len(), 2);
        assert_eq!(rows[0][0]["text"], "Ack");
        assert!(rows[0][0]["callback_data"].as_str().unwrap().len() <= 64);
        card.resolved = true;
        assert_eq!(
            keyboard(&card, &settings(), &callbacks, true),
            json!({ "inline_keyboard": [] })
        );
    }

    #[test]
    fn destructive_actions_get_a_link_button_without_callback_data() {
        let mut card = card();
        card.buttons = vec![CardButton::OpenInWeb {
            execution: ExecutionId::new(),
        }];
        let callbacks = Callbacks::default();
        let markup = keyboard(&card, &settings(), &callbacks, true);
        let button = &markup["inline_keyboard"][0][0];
        assert_eq!(button["text"], "Approve in web UI");
        assert!(button.get("callback_data").is_none());
        assert!(button["url"].as_str().unwrap().contains("/incidents/"));
        let without = keyboard(&card, &settings(), &callbacks, false);
        assert_eq!(without, json!({ "inline_keyboard": [] }));
    }
}
