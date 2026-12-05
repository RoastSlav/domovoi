use std::sync::Arc;

use domovoi_core::ports::{ChatError, ChatGateway};
use domovoi_core::{CardButton, IncidentId, Interaction, InteractionKind, InteractionReply};
use jiff::SignedDuration;
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::harness::{
    Bot, CHAT, RecordingSink, RecordingStatus, accepting, callback_update, card, clock, failed,
    gateway_on, message_update, ok, script_updates,
};

fn from(id: i64) -> Value {
    json!({ "id": id, "is_bot": false })
}

fn text_message(id: i64, user: i64, text: &str) -> Value {
    json!({ "message_id": id, "from": from(user), "chat": { "id": CHAT }, "text": text })
}

fn command(name: &str, args: &[&str]) -> InteractionKind {
    InteractionKind::Command {
        name: name.to_owned(),
        args: args.iter().map(|a| (*a).to_owned()).collect(),
    }
}

async fn refused(bot: &Bot, sink: Arc<RecordingSink>) {
    let err = bot.gateway().run(sink).await.unwrap_err();
    assert!(matches!(err, ChatError::Rejected(_)), "{err:?}");
}

/// The interactions that arrive until `count` have, as they came.
async fn take(seen: &mut UnboundedReceiver<Interaction>, count: usize) -> Vec<Interaction> {
    let mut all = Vec::new();
    for _ in 0..count {
        all.push(seen.recv().await.unwrap());
    }
    all
}

#[tokio::test]
async fn a_pressed_button_reaches_the_sink_and_its_answer_is_shown() {
    let bot = Bot::start().await;
    bot.on(
        "sendMessage",
        ok(&json!({ "message_id": 41, "chat": { "id": CHAT } })),
    )
    .await;
    let gateway = bot.gateway();
    let incident = IncidentId::new();
    gateway
        .post_card(&card(incident, vec![CardButton::Ack, CardButton::Mute1h]))
        .await
        .unwrap();
    let posted = &bot.bodies("sendMessage").await[0];
    let data = posted["reply_markup"]["inline_keyboard"][0][0]["callback_data"]
        .as_str()
        .unwrap()
        .to_owned();
    script_updates(&bot, vec![json!([callback_update(101, 42, &data)])]).await;
    let mut answers = bot.on("answerCallbackQuery", ok(&json!(true))).await;
    let (sink, mut seen) = RecordingSink::new(InteractionReply::Accepted {
        message: Some("Acknowledged".to_owned()),
    });

    let err = gateway.run(sink).await.unwrap_err();
    assert!(matches!(err, ChatError::Rejected(_)));

    let pressed = seen.recv().await.unwrap();
    assert_eq!(pressed.platform, "telegram");
    assert_eq!(pressed.platform_user, "42");
    assert_eq!(
        pressed.kind,
        InteractionKind::Button {
            button: CardButton::Ack,
            incident
        }
    );
    let answer = answers.recv().await.unwrap();
    assert_eq!(answer["callback_query_id"], "cb101");
    assert_eq!(answer["text"], "Acknowledged");

    // The backlog before the start is skipped, and each poll asks from after the last update.
    let polls = bot.bodies("getUpdates").await;
    assert_eq!(polls[0]["offset"], -1);
    assert_eq!(polls[1]["offset"], 101);
    assert_eq!(polls[1]["timeout"], 50);
    assert_eq!(polls[2]["offset"], 102);
}

#[tokio::test]
async fn an_approval_press_is_turned_back_into_the_button_it_was_made_for() {
    let bot = Bot::start().await;
    bot.on(
        "sendMessage",
        ok(&json!({ "message_id": 41, "chat": { "id": CHAT } })),
    )
    .await;
    let gateway = bot.gateway();
    let incident = IncidentId::new();
    let approve = CardButton::Approve {
        execution: domovoi_core::ExecutionId::new(),
        token: "ab".repeat(32),
        plan_prefix: Some("01ffab".to_owned()),
    };
    gateway
        .post_card(&card(incident, vec![approve.clone()]))
        .await
        .unwrap();
    let data = bot.bodies("sendMessage").await[0]["reply_markup"]["inline_keyboard"][0][0]
        ["callback_data"]
        .as_str()
        .unwrap()
        .to_owned();
    script_updates(&bot, vec![json!([callback_update(101, 42, &data)])]).await;
    bot.on("answerCallbackQuery", ok(&json!(true))).await;
    let (sink, mut seen) = accepting();
    let _ = gateway.run(sink).await;
    let pressed = seen.recv().await.unwrap();
    assert_eq!(
        pressed.kind,
        InteractionKind::Button {
            button: approve,
            incident
        }
    );
}

#[tokio::test]
async fn a_refusal_from_the_sink_is_what_the_user_sees() {
    let bot = Bot::start().await;
    let data = format!("k:{}", "A".repeat(22));
    script_updates(&bot, vec![json!([callback_update(101, 999, &data)])]).await;
    let mut answers = bot.on("answerCallbackQuery", ok(&json!(true))).await;
    let (sink, mut seen) = RecordingSink::new(InteractionReply::Rejected {
        reason: "Not allowed".to_owned(),
    });
    refused(&bot, sink).await;
    assert_eq!(seen.recv().await.unwrap().platform_user, "999");
    assert_eq!(answers.recv().await.unwrap()["text"], "Not allowed");
}

#[tokio::test]
async fn a_button_the_gateway_does_not_know_expires_without_reaching_the_sink() {
    let bot = Bot::start().await;
    script_updates(
        &bot,
        vec![json!([
            callback_update(101, 42, "a:AbCdEfGh"),
            callback_update(102, 42, "garbage"),
        ])],
    )
    .await;
    let mut answers = bot.on("answerCallbackQuery", ok(&json!(true))).await;
    let (sink, mut seen) = accepting();
    refused(&bot, sink).await;
    for _ in 0..2 {
        let text = answers.recv().await.unwrap()["text"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(text.contains("expired"), "{text}");
    }
    assert!(seen.try_recv().is_err(), "the sink was not asked");
}

#[tokio::test]
async fn a_press_from_another_chat_is_refused_without_reaching_the_sink() {
    let bot = Bot::start().await;
    let mut elsewhere = callback_update(101, 42, &format!("k:{}", "A".repeat(22)));
    elsewhere["callback_query"]["message"]["chat"]["id"] = json!(555);
    script_updates(&bot, vec![json!([elsewhere])]).await;
    let mut answers = bot.on("answerCallbackQuery", ok(&json!(true))).await;
    let (sink, mut seen) = accepting();
    refused(&bot, sink).await;
    assert_eq!(answers.recv().await.unwrap()["text"], "Not allowed");
    assert!(seen.try_recv().is_err());
}

#[tokio::test]
async fn commands_in_the_chat_reach_the_sink_and_are_answered_as_replies() {
    let bot = Bot::start().await;
    script_updates(
        &bot,
        vec![json!([
            message_update(101, &text_message(7, 42, "/status nas")),
            message_update(102, &text_message(8, 42, "/mute@domovoi_bot ab12cd34 1h")),
            message_update(103, &text_message(9, 42, "/status@other_bot")),
            message_update(104, &text_message(10, 42, "/settings")),
            message_update(
                105,
                &json!({ "message_id": 11, "from": from(42), "chat": { "id": 555 }, "text": "/incidents" }),
            ),
            message_update(
                106,
                &json!({ "message_id": 12, "from": { "id": 3, "is_bot": true }, "chat": { "id": CHAT }, "text": "/incidents" }),
            ),
        ])],
    )
    .await;
    let mut sent = bot
        .on(
            "sendMessage",
            ok(&json!({ "message_id": 90, "chat": { "id": CHAT } })),
        )
        .await;
    let (sink, mut seen) = accepting();
    refused(&bot, sink).await;

    let mut kinds: Vec<InteractionKind> = take(&mut seen, 2)
        .await
        .into_iter()
        .map(|i| i.kind)
        .collect();
    kinds.sort_by_key(|k| format!("{k:?}"));
    assert_eq!(
        kinds,
        [
            command("mute", &["ab12cd34", "1h"]),
            command("status", &["nas"])
        ]
    );
    let mut replies = [sent.recv().await.unwrap(), sent.recv().await.unwrap()];
    replies.sort_by_key(|r| r["reply_parameters"]["message_id"].as_i64());
    assert_eq!(replies[0]["reply_parameters"]["message_id"], 7);
    assert_eq!(replies[0]["text"], "Done.");
    assert_eq!(replies[1]["reply_parameters"]["message_id"], 8);
    assert!(
        seen.try_recv().is_err(),
        "other bots, other chats and bots are ignored"
    );
    let registered = &bot.bodies("setMyCommands").await[0];
    assert_eq!(registered["scope"]["chat_id"], CHAT);
    assert_eq!(registered["commands"].as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn a_reply_to_a_card_is_a_thread_message_found_by_the_cards_link() {
    let bot = Bot::start().await;
    let incident = IncidentId::new();
    let card_message = json!({
        "message_id": 41,
        "chat": { "id": CHAT },
        "entities": [
            { "type": "bold", "offset": 0, "length": 4 },
            { "type": "text_link", "offset": 0, "length": 4,
              "url": format!("https://domovoi.example.net/incidents/{incident}") },
        ],
    });
    let mut reply = text_message(20, 42, "why is it full?");
    reply["reply_to_message"] = card_message;
    let mut unrelated = text_message(21, 42, "lunch?");
    unrelated["reply_to_message"] = json!({ "message_id": 3, "chat": { "id": CHAT } });
    script_updates(
        &bot,
        vec![json!([
            message_update(101, &reply),
            message_update(102, &unrelated),
            message_update(103, &text_message(22, 42, "just chatting")),
        ])],
    )
    .await;
    let (sink, mut seen) = accepting();
    refused(&bot, sink).await;
    let asked = seen.recv().await.unwrap();
    assert_eq!(
        asked.kind,
        InteractionKind::ThreadMessage {
            incident,
            text: "why is it full?".to_owned()
        }
    );
    assert_eq!(asked.platform_user, "42");
    assert!(seen.try_recv().is_err());
    assert!(
        bot.bodies("sendMessage").await.is_empty(),
        "the hub posts its own answer"
    );
}

#[tokio::test]
async fn a_message_in_an_incident_topic_is_a_thread_message() {
    let bot = Bot::start().await;
    let incident = IncidentId::new();
    bot.on(
        "sendMessage",
        ok(&json!({ "message_id": 41, "chat": { "id": CHAT } })),
    )
    .await;
    bot.on("getChat", ok(&json!({ "is_forum": true }))).await;
    bot.on("createForumTopic", ok(&json!({ "message_thread_id": 77 })))
        .await;
    let gateway = bot.gateway();
    let message = gateway
        .post_card(&card(incident, Vec::new()))
        .await
        .unwrap();
    gateway.open_thread(&message, "Disk full").await.unwrap();

    let mut inside = text_message(30, 42, "any news?");
    inside["message_thread_id"] = json!(77);
    inside["is_topic_message"] = json!(true);
    let mut other_topic = text_message(31, 42, "other");
    other_topic["message_thread_id"] = json!(78);
    other_topic["is_topic_message"] = json!(true);
    script_updates(
        &bot,
        vec![json!([
            message_update(101, &inside),
            message_update(102, &other_topic)
        ])],
    )
    .await;
    let (sink, mut seen) = accepting();
    let _ = gateway.run(sink).await;
    assert_eq!(
        seen.recv().await.unwrap().kind,
        InteractionKind::ThreadMessage {
            incident,
            text: "any news?".to_owned()
        }
    );
    assert!(seen.try_recv().is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn connection_trouble_is_reported_and_retried_after_a_pause() {
    let bot = Bot::start().await;
    bot.on_times("getMe", 1, failed(502, "Bad Gateway", json!(null)))
        .await;
    script_updates(&bot, Vec::new()).await;
    let clock = clock();
    let gateway = Arc::new(gateway_on(bot.settings(), clock.clone()));
    let (connected, mut connected_rx) = unbounded_channel();
    let (trouble, mut trouble_rx) = unbounded_channel();
    gateway.set_status(Arc::new(RecordingStatus { connected, trouble }));
    let (sink, _seen) = accepting();
    let run = tokio::spawn({
        let gateway = gateway.clone();
        async move { gateway.run(sink).await }
    });

    let reason = trouble_rx.recv().await.unwrap();
    assert!(reason.starts_with("telegram: "), "{reason}");
    while connected_rx.try_recv().is_err() {
        clock.advance(SignedDuration::from_secs(2));
        tokio::task::yield_now().await;
    }
    let ended = run.await.unwrap().unwrap_err();
    assert!(matches!(ended, ChatError::Rejected(_)));
}
