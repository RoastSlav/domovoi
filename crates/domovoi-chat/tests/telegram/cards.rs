use domovoi_core::ports::{ChatError, ChatGateway, MessageRef, Notifier, OutboundMessage};
use domovoi_core::{CardButton, ExecutionId, IncidentId, OutboundMessageId, Severity};
use jiff::SignedDuration;
use serde_json::json;

use super::harness::{Bot, card, failed, ok};

fn basic() -> Vec<CardButton> {
    vec![CardButton::Ack, CardButton::Mute1h, CardButton::Details]
}

fn posted(id: i64) -> serde_json::Value {
    json!({ "message_id": id, "chat": { "id": super::harness::CHAT } })
}

#[tokio::test]
async fn a_card_is_posted_as_escaped_html_with_an_inline_keyboard() {
    let bot = Bot::start().await;
    bot.on("sendMessage", ok(&posted(41))).await;
    let incident = IncidentId::new();

    let message = bot
        .gateway()
        .post_card(&card(incident, basic()))
        .await
        .unwrap();

    assert_eq!(message.platform, "telegram");
    assert_eq!(message.id, "41");
    let sent = &bot.bodies("sendMessage").await[0];
    assert_eq!(sent["chat_id"], super::harness::CHAT);
    assert_eq!(sent["parse_mode"], "HTML");
    assert_eq!(sent["link_preview_options"]["is_disabled"], true);
    let text = sent["text"].as_str().unwrap();
    assert!(
        text.contains("Disk /srv is 93% &lt;full&gt; &amp; rising"),
        "{text}"
    );
    assert!(text.contains(&format!("https://domovoi.example.net/incidents/{incident}")));
    let rows = sent["reply_markup"]["inline_keyboard"].as_array().unwrap();
    let labels: Vec<&str> = rows
        .iter()
        .flat_map(|row| row.as_array().unwrap())
        .map(|b| b["text"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["Ack", "Mute 1h", "Details"]);
    for button in rows.iter().flat_map(|row| row.as_array().unwrap()) {
        assert!(button["callback_data"].as_str().unwrap().len() <= 64);
    }
}

#[tokio::test]
async fn an_approval_button_carries_an_opaque_id_not_the_token() {
    let bot = Bot::start().await;
    bot.on("sendMessage", ok(&posted(41))).await;
    let approve = CardButton::Approve {
        execution: ExecutionId::new(),
        token: "ab".repeat(32),
        plan_prefix: Some("01ffab".to_owned()),
    };
    bot.gateway()
        .post_card(&card(IncidentId::new(), vec![approve]))
        .await
        .unwrap();
    let sent = &bot.bodies("sendMessage").await[0];
    let data = sent["reply_markup"]["inline_keyboard"][0][0]["callback_data"]
        .as_str()
        .unwrap();
    assert!(data.len() <= 64 && !data.contains("abab"), "{data}");
}

#[tokio::test]
async fn updating_a_card_edits_the_same_message_in_place() {
    let bot = Bot::start().await;
    bot.on("editMessageText", ok(&posted(41))).await;
    let incident = IncidentId::new();
    let mut resolved = card(incident, basic());
    resolved.resolved = true;
    let msg = MessageRef {
        platform: "telegram".to_owned(),
        id: "41".to_owned(),
    };

    bot.gateway().update_card(&msg, &resolved).await.unwrap();

    let edit = &bot.bodies("editMessageText").await[0];
    assert_eq!(edit["message_id"], 41);
    assert_eq!(edit["chat_id"], super::harness::CHAT);
    assert!(edit["text"].as_str().unwrap().starts_with("<b><a href="));
    assert_eq!(edit["reply_markup"], json!({ "inline_keyboard": [] }));
}

#[tokio::test]
async fn an_edit_that_changes_nothing_is_not_an_error() {
    let bot = Bot::start().await;
    bot.on(
        "editMessageText",
        failed(
            400,
            "Bad Request: message is not modified: specified new message content",
            json!(null),
        ),
    )
    .await;
    let msg = MessageRef {
        platform: "telegram".to_owned(),
        id: "41".to_owned(),
    };
    bot.gateway()
        .update_card(&msg, &card(IncidentId::new(), basic()))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_deleted_card_is_not_found() {
    let bot = Bot::start().await;
    bot.on(
        "editMessageText",
        failed(400, "Bad Request: message to edit not found", json!(null)),
    )
    .await;
    let msg = MessageRef {
        platform: "telegram".to_owned(),
        id: "41".to_owned(),
    };
    let err = bot
        .gateway()
        .update_card(&msg, &card(IncidentId::new(), basic()))
        .await
        .unwrap_err();
    assert_eq!(err, ChatError::NotFound);
}

#[tokio::test]
async fn a_rate_limit_carries_the_wait_telegram_asked_for() {
    let bot = Bot::start().await;
    bot.on(
        "sendMessage",
        failed(
            429,
            "Too Many Requests: retry after 7",
            json!({ "retry_after": 7 }),
        ),
    )
    .await;
    let err = bot
        .gateway()
        .post_card(&card(IncidentId::new(), basic()))
        .await
        .unwrap_err();
    assert_eq!(
        err,
        ChatError::RateLimited {
            retry_after: Some(SignedDuration::from_secs(7))
        }
    );
}

#[tokio::test]
async fn a_link_telegram_refuses_is_retried_without_link_buttons() {
    let bot = Bot::start().await;
    bot.on_times(
        "sendMessage",
        1,
        failed(400, "Bad Request: wrong HTTP URL specified", json!(null)),
    )
    .await;
    bot.on("sendMessage", ok(&posted(42))).await;
    let to_web = CardButton::OpenInWeb {
        execution: ExecutionId::new(),
    };
    let message = bot
        .gateway()
        .post_card(&card(IncidentId::new(), vec![CardButton::Ack, to_web]))
        .await
        .unwrap();
    assert_eq!(message.id, "42");
    let sent = bot.bodies("sendMessage").await;
    assert_eq!(sent.len(), 2);
    assert!(sent[0]["reply_markup"].to_string().contains("\"url\""));
    assert!(!sent[1]["reply_markup"].to_string().contains("\"url\""));
}

#[tokio::test]
async fn a_digest_goes_out_as_bold_title_and_formatted_body() {
    let bot = Bot::start().await;
    bot.on("sendMessage", ok(&posted(50))).await;
    let msg = OutboundMessage::new(
        domovoi_core::ports::MessageKind::Digest,
        OutboundMessageId::new(),
        "Daily digest <today>",
        "- **nas**: all `quiet` <b>x</b>",
        Some(Severity::Info),
    );
    bot.gateway().send(&msg).await.unwrap();
    let sent = &bot.bodies("sendMessage").await[0];
    assert_eq!(
        sent["text"],
        "<b>Daily digest &lt;today&gt;</b>\n\n- <b>nas</b>: all <code>quiet</code> &lt;b&gt;x&lt;/b&gt;"
    );
    assert!(sent.get("reply_markup").is_none());
}

#[tokio::test]
async fn text_telegram_cannot_parse_is_sent_again_as_plain_text() {
    let bot = Bot::start().await;
    bot.on_times(
        "sendMessage",
        1,
        failed(
            400,
            "Bad Request: can't parse entities: Unsupported start tag",
            json!(null),
        ),
    )
    .await;
    bot.on("sendMessage", ok(&posted(51))).await;
    let msg = OutboundMessage::new(
        domovoi_core::ports::MessageKind::Test,
        OutboundMessageId::new(),
        "Test",
        "**hello**",
        None,
    );
    bot.gateway().send(&msg).await.unwrap();
    let sent = bot.bodies("sendMessage").await;
    assert_eq!(sent[1]["text"], "Test\n\n**hello**");
    assert!(sent[1].get("parse_mode").is_none());
}

#[tokio::test]
async fn the_login_check_distinguishes_a_refused_token_from_a_down_server() {
    let refused = Bot::start().await;
    refused
        .on("getMe", failed(401, "Unauthorized", json!(null)))
        .await;
    assert!(matches!(
        refused.gateway().verify_login().await,
        Err(ChatError::Rejected(_))
    ));
    let down = Bot::start().await;
    down.on("getMe", failed(502, "Bad Gateway", json!(null)))
        .await;
    assert!(matches!(
        down.gateway().verify_login().await,
        Err(ChatError::Transport(_))
    ));
    let fine = Bot::start().await;
    fine.on("getMe", ok(&json!({ "id": 1, "is_bot": true })))
        .await;
    fine.gateway().verify_login().await.unwrap();
}
