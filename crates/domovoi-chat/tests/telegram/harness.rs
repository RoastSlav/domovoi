//! A local Bot API, a gateway pointed at it, and a sink that records what it is given.

use std::sync::{Arc, Mutex, Once};

use async_trait::async_trait;
use domovoi_chat::telegram::{TelegramGateway, TelegramSettings};
use domovoi_core::ports::InteractionSink;
use domovoi_core::{
    Card, CardBadge, CardButton, HostName, IncidentId, Interaction, InteractionReply, Severity,
};
use domovoi_testkit::FakeClock;
use secrecy::SecretString;
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use url::Url;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

/// A bot token shaped like a real one.
pub const TOKEN: &str = "123456789:AAH-secret_TOKEN-value0123456789abcde";

/// A supergroup's chat id.
pub const CHAT: i64 = -1_001_234_567_890;

/// The hub's public address in cards.
pub const WEB: &str = "https://domovoi.example.net";

/// Log text captured from every test in this binary.
static LOGS: Mutex<Vec<u8>> = Mutex::new(Vec::new());

struct LogWriter;

impl std::io::Write for LogWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        LOGS.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Starts capturing every log event at every level, from this crate and from the HTTP stack
/// beneath it. Safe to call from every test.
pub fn capture_logs() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_ansi(false)
            .with_writer(|| LogWriter)
            .finish();
        let _ = tracing::subscriber::set_global_default(subscriber);
    });
}

/// Everything logged so far by any test in this binary.
pub fn captured_logs() -> String {
    String::from_utf8_lossy(&LOGS.lock().unwrap()).into_owned()
}

/// Passes each request body to a channel, then answers with `response`.
struct Recording {
    sent: UnboundedSender<Value>,
    response: ResponseTemplate,
}

impl Respond for Recording {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let body = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
        let _ = self.sent.send(body);
        self.response.clone()
    }
}

/// The answer to a Bot API call that worked.
pub fn ok(result: &Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({ "ok": true, "result": result }))
}

/// The answer to a Bot API call that failed.
pub fn failed(status: u16, description: &str, parameters: Value) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_json(json!({
        "ok": false,
        "error_code": status,
        "description": description,
        "parameters": parameters,
    }))
}

/// A mock Bot API.
pub struct Bot {
    /// The server.
    pub server: MockServer,
}

impl Bot {
    /// A server with no methods yet.
    pub async fn start() -> Self {
        capture_logs();
        Self {
            server: MockServer::start().await,
        }
    }

    /// Answers `method` with `response` from now on, and returns what it is sent.
    pub async fn on(&self, name: &str, response: ResponseTemplate) -> UnboundedReceiver<Value> {
        self.mount(name, response, None).await
    }

    /// Answers the next `times` calls to `name` with `response`.
    pub async fn on_times(
        &self,
        name: &str,
        times: u64,
        response: ResponseTemplate,
    ) -> UnboundedReceiver<Value> {
        self.mount(name, response, Some(times)).await
    }

    async fn mount(
        &self,
        name: &str,
        response: ResponseTemplate,
        times: Option<u64>,
    ) -> UnboundedReceiver<Value> {
        let (sent, received) = unbounded_channel();
        let mock = Mock::given(method("POST"))
            .and(path(format!("/bot{TOKEN}/{name}")))
            .respond_with(Recording { sent, response });
        let mock = match times {
            Some(n) => mock.up_to_n_times(n),
            None => mock,
        };
        mock.mount(&self.server).await;
        received
    }

    /// The settings that point a gateway at this server.
    pub fn settings(&self) -> TelegramSettings {
        let mut settings = TelegramSettings::new(CHAT, Url::parse(WEB).unwrap());
        settings.api_base = Some(Url::parse(&self.server.uri()).unwrap());
        settings
    }

    /// A gateway for this server.
    pub fn gateway(&self) -> TelegramGateway {
        gateway_for(self.settings())
    }

    /// Every body sent to `name`, oldest first.
    pub async fn bodies(&self, name: &str) -> Vec<Value> {
        let suffix = format!("/{name}");
        self.server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|r| r.url.path().ends_with(&suffix))
            .map(|r| serde_json::from_slice(&r.body).unwrap())
            .collect()
    }
}

/// A gateway with the test token and a fixed clock.
pub fn gateway_for(settings: TelegramSettings) -> TelegramGateway {
    gateway_on(settings, clock())
}

/// A clock the test can move.
pub fn clock() -> Arc<FakeClock> {
    Arc::new(FakeClock::new("2026-12-05T08:00:00Z".parse().unwrap()))
}

/// A gateway with the test token and `clock`.
pub fn gateway_on(settings: TelegramSettings, clock: Arc<FakeClock>) -> TelegramGateway {
    TelegramGateway::new(
        "telegram-gateway",
        SecretString::from(TOKEN.to_owned()),
        settings,
        clock,
    )
    .unwrap()
}

/// A card with the given buttons.
pub fn card(incident: IncidentId, buttons: Vec<CardButton>) -> Card {
    Card {
        incident,
        host: HostName::parse("nas").unwrap(),
        badge: CardBadge::Severity(Severity::Warning),
        headline: "Disk /srv is 93% <full> & rising".to_owned(),
        bullets: vec!["93% used, 70 GB free".to_owned()],
        next_step: Some("Prune old snapshots".to_owned()),
        buttons,
        plans: Vec::new(),
        details: None,
        resolved: false,
        status: None,
    }
}

/// A sink that records every interaction and answers with a fixed reply.
pub struct RecordingSink {
    reply: Mutex<InteractionReply>,
    seen: UnboundedSender<Interaction>,
}

impl RecordingSink {
    /// A sink answering `reply`, and the channel the interactions arrive on.
    pub fn new(reply: InteractionReply) -> (Arc<Self>, UnboundedReceiver<Interaction>) {
        let (seen, received) = unbounded_channel();
        (
            Arc::new(Self {
                reply: Mutex::new(reply),
                seen,
            }),
            received,
        )
    }
}

#[async_trait]
impl InteractionSink for RecordingSink {
    async fn deliver(&self, i: Interaction) -> InteractionReply {
        let _ = self.seen.send(i);
        self.reply.lock().unwrap().clone()
    }
}

/// A sink answering "Done." to everyone.
pub fn accepting() -> (Arc<RecordingSink>, UnboundedReceiver<Interaction>) {
    RecordingSink::new(InteractionReply::Accepted {
        message: Some("Done.".to_owned()),
    })
}

/// A private update as Telegram sends it.
pub fn message_update(id: i64, message: &Value) -> Value {
    json!({ "update_id": id, "message": message })
}

/// A callback-query update.
pub fn callback_update(id: i64, from: i64, data: &str) -> Value {
    json!({
        "update_id": id,
        "callback_query": {
            "id": format!("cb{id}"),
            "from": { "id": from, "is_bot": false },
            "message": { "message_id": 1, "chat": { "id": CHAT } },
            "data": data,
        },
    })
}

/// What `getUpdates` answers: first the backlog probe, then `batches` one by one, and then
/// the token being refused, which ends the gateway's run.
pub async fn script_updates(bot: &Bot, batches: Vec<Value>) {
    bot.on(
        "getMe",
        ok(&json!({ "id": 1, "is_bot": true, "username": "domovoi_bot" })),
    )
    .await;
    bot.on("setMyCommands", ok(&json!(true))).await;
    let _ = bot
        .on_times(
            "getUpdates",
            1,
            ok(&json!([{ "update_id": 100, "message": { "message_id": 1, "chat": { "id": CHAT } } }])),
        )
        .await;
    for batch in batches {
        let _ = bot.on_times("getUpdates", 1, ok(&batch)).await;
    }
    let _ = bot
        .on("getUpdates", failed(401, "Unauthorized", json!(null)))
        .await;
}

/// What the gateway told the hub about its connection.
pub struct RecordingStatus {
    /// `connected` calls, as `connected`.
    pub connected: UnboundedSender<String>,
    /// `trouble` calls, with the reason.
    pub trouble: UnboundedSender<String>,
}

#[async_trait]
impl domovoi_core::ports::GatewayStatus for RecordingStatus {
    async fn connected(&self, platform: &str) {
        let _ = self.connected.send(platform.to_owned());
    }

    async fn trouble(&self, platform: &str, reason: &str) {
        let _ = self.trouble.send(format!("{platform}: {reason}"));
    }
}
