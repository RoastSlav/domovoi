//! The bot token is part of every request URL. It must not reach an error, a log line, a
//! `Debug` rendering or anything else the gateway lets out.

use std::sync::Arc;

use domovoi_chat::telegram::TelegramSettings;
use domovoi_core::ports::{
    ChatError, ChatGateway, MessageRef, Notifier, OutboundMessage, ThreadRef,
};
use domovoi_core::{CardButton, IncidentId, OutboundMessageId};
use serde_json::json;
use tokio::sync::mpsc::unbounded_channel;
use url::Url;
use wiremock::ResponseTemplate;

use super::harness::{
    Bot, CHAT, RecordingStatus, TOKEN, accepting, captured_logs, card, failed, gateway_for, ok,
    script_updates,
};

fn assert_clean(what: &str, text: &str) {
    assert!(!text.contains(TOKEN), "{what} shows the token: {text}");
    assert!(
        !text.contains("AAH-secret"),
        "{what} shows part of the token: {text}"
    );
}

fn shown(err: &ChatError) -> String {
    format!("{err} | {err:?}")
}

fn msg() -> MessageRef {
    MessageRef {
        platform: "telegram".to_owned(),
        id: "41".to_owned(),
    }
}

fn thread() -> ThreadRef {
    ThreadRef {
        platform: "telegram".to_owned(),
        id: "reply:41".to_owned(),
    }
}

fn message() -> OutboundMessage {
    OutboundMessage::new(
        domovoi_core::ports::MessageKind::Test,
        OutboundMessageId::new(),
        "Test",
        "hello",
        None,
    )
}

/// Every call the gateway makes, run once against `bot`; returns each error's text.
async fn every_error(bot: &Bot, run: bool) -> Vec<String> {
    let gateway = bot.gateway();
    let card = card(IncidentId::new(), vec![CardButton::Ack]);
    let mut errors = Vec::new();
    errors.extend(gateway.post_card(&card).await.err());
    errors.extend(gateway.update_card(&msg(), &card).await.err());
    errors.extend(gateway.open_thread(&msg(), "t").await.err());
    errors.extend(gateway.reply(&thread(), "hi").await.err());
    errors.extend(gateway.verify_login().await.err());
    errors.extend(gateway.send(&message()).await.err());
    let mut texts: Vec<String> = errors.iter().map(shown).collect();
    if run {
        texts.push(run_outcome(bot).await);
    }
    texts
}

/// How a polling run ends or what it reports: a refused token ends it, any other failure is
/// reported as trouble and retried, so the run is stopped after its first report.
async fn run_outcome(bot: &Bot) -> String {
    let (connected, _connected) = unbounded_channel();
    let (trouble, mut reports) = unbounded_channel();
    let gateway = Arc::new(bot.gateway());
    gateway.set_status(Arc::new(RecordingStatus { connected, trouble }));
    let mut run = tokio::spawn({
        let gateway = gateway.clone();
        async move { gateway.run(accepting().0).await }
    });
    tokio::select! {
        ended = &mut run => format!("{:?}", ended.unwrap()),
        report = reports.recv() => {
            run.abort();
            format!("{report:?}")
        }
    }
}

#[tokio::test]
async fn errors_never_contain_the_token_whatever_telegram_answers() {
    let answers = [
        failed(401, "Unauthorized", json!(null)),
        failed(404, "Not Found", json!(null)),
        failed(400, "Bad Request: chat not found", json!(null)),
        failed(
            403,
            "Forbidden: bot was kicked from the supergroup chat",
            json!(null),
        ),
        failed(
            409,
            "Conflict: terminated by other getUpdates request",
            json!(null),
        ),
        failed(
            429,
            "Too Many Requests: retry after 3",
            json!({ "retry_after": 3 }),
        ),
        failed(500, "Internal Server Error", json!(null)),
        // A proxy or a misbehaving server that repeats the request line back.
        failed(
            400,
            &format!("Bad Request: bad url /bot{TOKEN}/sendMessage"),
            json!(null),
        ),
        ResponseTemplate::new(502)
            .set_body_string(format!("<html>upstream /bot{TOKEN}/x failed</html>")),
        ResponseTemplate::new(200).set_body_string(format!("not json /bot{TOKEN}/x")),
    ];
    // The sixth answer is the rate limit.
    for (n, answer) in answers.into_iter().enumerate() {
        let run = n != 5;
        let bot = Bot::start().await;
        for method in [
            "sendMessage",
            "editMessageText",
            "getChat",
            "createForumTopic",
            "getMe",
            "setMyCommands",
            "getUpdates",
        ] {
            bot.on(method, answer.clone()).await;
        }
        // A rate-limited poll only waits, which says nothing, so it is left out of the run.
        for text in every_error(&bot, run).await {
            assert_clean("an error", &text);
        }
    }
}

#[tokio::test]
async fn an_unreachable_server_does_not_put_the_url_in_the_error() {
    let _ = Bot::start().await;
    let mut settings =
        TelegramSettings::new(CHAT, Url::parse("https://domovoi.example.net").unwrap());
    // Nothing listens on port 1.
    settings.api_base = Some(Url::parse("http://127.0.0.1:1").unwrap());
    let gateway = gateway_for(settings);
    let err = gateway
        .post_card(&card(IncidentId::new(), Vec::new()))
        .await
        .unwrap_err();
    assert!(matches!(err, ChatError::Transport(_)), "{err:?}");
    assert_clean("a connection error", &shown(&err));
}

#[tokio::test]
async fn a_redirect_is_not_followed_and_does_not_leak_the_token() {
    let elsewhere = Bot::start().await;
    elsewhere
        .on("sendMessage", ok(&json!({ "message_id": 1 })))
        .await;
    let bot = Bot::start().await;
    bot.on(
        "sendMessage",
        ResponseTemplate::new(302).insert_header(
            "location",
            format!("{}/bot{TOKEN}/sendMessage", elsewhere.server.uri()).as_str(),
        ),
    )
    .await;
    let err = bot
        .gateway()
        .post_card(&card(IncidentId::new(), Vec::new()))
        .await
        .unwrap_err();
    assert_clean("a redirect error", &shown(&err));
    assert!(
        elsewhere
            .server
            .received_requests()
            .await
            .unwrap()
            .is_empty(),
        "the token was not sent on"
    );
}

#[tokio::test]
async fn debug_output_of_the_gateway_and_its_settings_never_shows_the_token() {
    let bot = Bot::start().await;
    let gateway = bot.gateway();
    assert_clean("the gateway", &format!("{gateway:?} {:#?}", gateway));
    assert_clean("the settings", &format!("{:?}", bot.settings()));
}

#[tokio::test]
async fn nothing_logged_while_polling_and_failing_contains_the_token() {
    let bot = Bot::start().await;
    bot.on("sendMessage", ok(&json!({ "message_id": 41 })))
        .await;
    bot.on("answerCallbackQuery", ok(&json!(true))).await;
    script_updates(
        &bot,
        vec![json!([super::harness::callback_update(
            101,
            42,
            "a:AbCdEfGh"
        )])],
    )
    .await;
    let gateway = bot.gateway();
    gateway
        .post_card(&card(IncidentId::new(), vec![CardButton::Ack]))
        .await
        .unwrap();
    let _ = gateway.run(accepting().0).await;
    let failing = Bot::start().await;
    failing
        .on("sendMessage", failed(500, "boom", json!(null)))
        .await;
    let _ = failing
        .gateway()
        .post_card(&card(IncidentId::new(), Vec::new()))
        .await;
    let _ = every_error(&failing, true).await;

    let logs = captured_logs();
    assert!(!logs.is_empty(), "the capture works");
    assert_clean("the logs", &logs);
}
