use domovoi_core::IncidentId;
use domovoi_core::ports::{ChatError, ChatGateway, MessageRef, ThreadRef};
use serde_json::json;

use super::harness::{Bot, card, failed, ok};

fn posted(id: i64) -> serde_json::Value {
    json!({ "message_id": id, "chat": { "id": super::harness::CHAT } })
}

async fn card_in(bot: &Bot, gateway: &impl ChatGateway) -> MessageRef {
    bot.on("sendMessage", ok(&posted(41))).await;
    gateway
        .post_card(&card(IncidentId::new(), Vec::new()))
        .await
        .unwrap()
}

#[tokio::test]
async fn a_plain_group_threads_incidents_as_replies_to_the_card() {
    let bot = Bot::start().await;
    bot.on(
        "getChat",
        ok(&json!({ "id": super::harness::CHAT, "type": "supergroup" })),
    )
    .await;
    let gateway = bot.gateway();
    let message = card_in(&bot, &gateway).await;

    let thread = gateway.open_thread(&message, "Disk full").await.unwrap();
    assert_eq!(thread.id, "reply:41");
    let again = gateway.open_thread(&message, "Disk full").await.unwrap();
    assert_eq!(again, thread, "the same card keeps its thread");
    assert!(bot.bodies("createForumTopic").await.is_empty());

    gateway
        .reply(&thread, "Looking at it **now**")
        .await
        .unwrap();
    let sent = bot.bodies("sendMessage").await;
    let reply = sent.last().unwrap();
    assert_eq!(reply["reply_parameters"]["message_id"], 41);
    assert!(reply.get("message_thread_id").is_none());
    assert_eq!(reply["text"], "Looking at it <b>now</b>");
}

#[tokio::test]
async fn a_forum_group_gets_a_topic_per_incident() {
    let bot = Bot::start().await;
    bot.on(
        "getChat",
        ok(&json!({ "id": super::harness::CHAT, "type": "supergroup", "is_forum": true })),
    )
    .await;
    bot.on(
        "createForumTopic",
        ok(&json!({ "message_thread_id": 77, "name": "Disk full" })),
    )
    .await;
    let gateway = bot.gateway();
    let message = card_in(&bot, &gateway).await;

    let thread = gateway.open_thread(&message, " Disk full ").await.unwrap();
    assert_eq!(thread.id, "topic:77");
    let again = gateway.open_thread(&message, "Disk full").await.unwrap();
    assert_eq!(again, thread);
    let topics = bot.bodies("createForumTopic").await;
    assert_eq!(topics.len(), 1, "one topic per card");
    assert_eq!(topics[0]["name"], "Disk full");
    assert_eq!(
        bot.bodies("getChat").await.len(),
        1,
        "the chat is asked once"
    );

    gateway.reply(&thread, "Details").await.unwrap();
    let sent = bot.bodies("sendMessage").await;
    let reply = sent.last().unwrap();
    assert_eq!(reply["message_thread_id"], 77);
    assert!(reply.get("reply_parameters").is_none());
}

#[tokio::test]
async fn a_forum_the_bot_may_not_manage_falls_back_to_replies() {
    let bot = Bot::start().await;
    bot.on("getChat", ok(&json!({ "is_forum": true }))).await;
    bot.on(
        "createForumTopic",
        failed(
            400,
            "Bad Request: not enough rights to create a topic",
            json!(null),
        ),
    )
    .await;
    let gateway = bot.gateway();
    let message = card_in(&bot, &gateway).await;
    let thread = gateway.open_thread(&message, "Disk full").await.unwrap();
    assert_eq!(thread.id, "reply:41");
}

#[tokio::test]
async fn a_long_reply_is_split_into_several_messages() {
    let bot = Bot::start().await;
    bot.on("sendMessage", ok(&posted(60))).await;
    let thread = ThreadRef {
        platform: "telegram".to_owned(),
        id: "reply:41".to_owned(),
    };
    let text = vec!["x".repeat(99); 100].join("\n");
    bot.gateway().reply(&thread, &text).await.unwrap();
    let sent = bot.bodies("sendMessage").await;
    assert!(sent.len() >= 4, "{} messages", sent.len());
    assert!(
        sent.iter()
            .all(|b| b["text"].as_str().unwrap().chars().count() <= 4096)
    );
}

#[tokio::test]
async fn a_thread_from_another_platform_is_refused() {
    let bot = Bot::start().await;
    let foreign = ThreadRef {
        platform: "discord".to_owned(),
        id: "1111".to_owned(),
    };
    let err = bot.gateway().reply(&foreign, "hi").await.unwrap_err();
    assert!(matches!(err, ChatError::Rejected(_)));
    assert!(bot.bodies("sendMessage").await.is_empty());
}
