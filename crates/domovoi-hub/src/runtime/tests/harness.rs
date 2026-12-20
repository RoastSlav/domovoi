use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{HeaderValue, Request, StatusCode};
use domovoi_config::{HubConfig, MapEnv};
use domovoi_core::ports::{
    AdvisoryRepo, ChatGateway, Clock, IncidentFilter, IncidentRepo, LlmProvider, LlmRequest,
    LlmResponse, Notifier, NotifyStateRepo, Page, Part, SignalRepo, StopReason, Usage,
};
use domovoi_core::{Advisory, Incident, IncidentId, NotifyState};
use domovoi_testkit::{FakeClock, RecordingGateway, RecordingNotifier, ScriptedLlm};
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use sha2::Sha256;
use tempfile::TempDir;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tower::ServiceExt;

use super::super::{AdapterOverrides, HubDeps, HubRuntime};

pub const SECRET: &str = "runtime-test-secret";
pub const REPORT: &str = r#"{
  "headline": "Backup needs attention",
  "summary": "The nightly backup failed.",
  "cause": "The backup destination rejected the run.",
  "verdict": "ACTION_NEEDED",
  "next_step": "Inspect the backup destination."
}"#;

pub struct Harness {
    pub clock: Arc<FakeClock>,
    pub gateway: Arc<RecordingGateway>,
    pub notifier: Arc<RecordingNotifier>,
    pub runtime: Option<HubRuntime>,
    config: HubConfig,
    primary: Arc<dyn LlmProvider>,
    gateways: Vec<Arc<dyn ChatGateway>>,
    bus_capacity: usize,
    /// Whether the webhook notifier is configured; without it, only chat cards go out.
    notifier_on: bool,
    /// Notifiers added after the recording one, such as JSON webhooks.
    extra_notifiers: Vec<Arc<dyn Notifier>>,
    tasks: Vec<JoinHandle<()>>,
    _dir: TempDir,
}

impl Harness {
    pub async fn new(extra: &str, start: Timestamp) -> Self {
        let llm = Arc::new(ScriptedLlm::new());
        Self::with_adapters(extra, start, llm, Vec::new(), 4096).await
    }

    pub async fn with_heartbeat(extra: &str, start: Timestamp, url: &str) -> Self {
        let llm = Arc::new(ScriptedLlm::new());
        Self::with_all(
            extra,
            start,
            llm,
            Vec::new(),
            4096,
            MapEnv::new().with("HEARTBEAT_URL", url),
            Some(RecordingNotifier::new("webhook")),
        )
        .await
    }

    /// A hub with the chat gateway only: no notifier for digests or quiet-hours summaries.
    pub async fn without_notifier(extra: &str, start: Timestamp) -> Self {
        let llm = Arc::new(ScriptedLlm::new());
        Self::with_all(extra, start, llm, Vec::new(), 4096, MapEnv::new(), None).await
    }

    /// A hub whose only notifier is the chat bot, as with Discord and no webhook.
    pub async fn with_bot_notifier(extra: &str, start: Timestamp) -> Self {
        let llm = Arc::new(ScriptedLlm::new());
        let bot = Some(RecordingNotifier::chat_bot("discord-gateway"));
        Self::with_all(extra, start, llm, Vec::new(), 4096, MapEnv::new(), bot).await
    }

    pub async fn with_adapters(
        extra: &str,
        start: Timestamp,
        primary: Arc<dyn LlmProvider>,
        gateways: Vec<Arc<RecordingGateway>>,
        bus_capacity: usize,
    ) -> Self {
        Self::with_all(
            extra,
            start,
            primary,
            gateways
                .into_iter()
                .map(|gateway| gateway as Arc<dyn ChatGateway>)
                .collect(),
            bus_capacity,
            MapEnv::new(),
            Some(RecordingNotifier::new("webhook")),
        )
        .await
    }

    /// A hub whose chat gateways are `gateways`, whatever their type.
    pub async fn with_gateways(
        extra: &str,
        start: Timestamp,
        gateways: Vec<Arc<dyn ChatGateway>>,
    ) -> Self {
        let llm = Arc::new(ScriptedLlm::new());
        Self::with_all(
            extra,
            start,
            llm,
            gateways,
            4096,
            MapEnv::new(),
            Some(RecordingNotifier::new("webhook")),
        )
        .await
    }

    async fn with_all(
        extra: &str,
        start: Timestamp,
        primary: Arc<dyn LlmProvider>,
        gateways: Vec<Arc<dyn ChatGateway>>,
        bus_capacity: usize,
        env: MapEnv,
        notifier: Option<RecordingNotifier>,
    ) -> Self {
        // The binary installs the process-wide provider; tests stand in for it.
        let _ = domovoi_testkit::ring_provider().install_default();
        let _ = tracing_subscriber::fmt().with_test_writer().try_init();
        let dir = tempfile::tempdir().unwrap();
        // The gateway a test reaches for directly. It is the hub's only one unless the test
        // passed its own, in which case callers use those.
        let gateway = Arc::new(RecordingGateway::new("discord"));
        let mut gateways = gateways;
        if gateways.is_empty() {
            gateways.push(gateway.clone() as Arc<dyn ChatGateway>);
        }
        let config_text = format!(
            r#"
[hub]
name = "testhub"
data_dir = '{}'
timezone = "UTC"

[web]
bind = "127.0.0.1:0"
public_url = "http://127.0.0.1:7420"

[agent_server]
bind = "127.0.0.1:0"
public_url = "wss://testhub:7421"

[incidents]
confirm_runs = {confirm_runs}
group_bursts = {group_bursts}

[llm.primary]
kind = "cli"
cli = {{ preset = "claude" }}

[webhooks.alerts]
kind = "generic"
auth = "hmac"
secret = {{ env = "TEST_SECRET" }}

{extra}
"#,
            dir.path().display(),
            confirm_runs = extra
                .lines()
                .find_map(|line| line.strip_prefix("#confirm_runs="))
                .unwrap_or("1"),
            // The webhooks here stand in for unrelated findings, often an agent's first scan,
            // which never gathers into a burst; a test of bursts asks for them.
            group_bursts = extra.lines().any(|line| line == "#group_bursts"),
        );
        let env = env.with("TEST_SECRET", SECRET);
        let (config, _) = domovoi_config::parse(&config_text, &env).unwrap();
        let clock = Arc::new(FakeClock::new(start));
        let notifier_on = notifier.is_some();
        let mut harness = Self {
            clock,
            gateway,
            notifier: Arc::new(notifier.unwrap_or_else(|| RecordingNotifier::new("webhook"))),
            runtime: None,
            config,
            primary,
            gateways,
            bus_capacity,
            notifier_on,
            extra_notifiers: Vec::new(),
            tasks: Vec::new(),
            _dir: dir,
        };
        harness.assemble().await;
        harness
    }

    async fn assemble(&mut self) {
        let gateways = self.gateways.clone();
        let runtime = HubRuntime::build_with(
            self.config.clone(),
            HubDeps {
                clock: self.clock.clone(),
                process_executor: None,
                metrics: None,
                apply: None,
                logs: None,
            },
            AdapterOverrides {
                primary: Some(self.primary.clone()),
                secondary: None,
                gateways: Some(gateways),
                notifiers: Some({
                    let mut notifiers: Vec<Arc<dyn Notifier>> = Vec::new();
                    if self.notifier_on {
                        notifiers.push(self.notifier.clone());
                    }
                    notifiers.extend(self.extra_notifiers.iter().cloned());
                    notifiers
                }),
                bus_capacity: Some(self.bus_capacity),
            },
        )
        .await
        .unwrap();
        self.runtime = Some(runtime);
    }

    pub fn start_dispatcher(&mut self) {
        let runtime = self.runtime.as_mut().unwrap();
        let events = std::mem::replace(&mut runtime.events, runtime.bus.subscribe());
        let task = tokio::spawn(
            runtime
                .dispatcher
                .clone()
                .run(events, runtime.delivery_shutdown.clone()),
        );
        self.tasks.push(task);
    }

    pub fn start_schedulers(&mut self) {
        let runtime = self.runtime.as_ref().unwrap();
        self.tasks.extend(
            runtime
                .schedulers
                .clone()
                .spawn(runtime.intake_shutdown.clone()),
        );
    }

    pub async fn webhook(&self, body: &str) -> StatusCode {
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(SECRET.as_bytes()).unwrap();
        mac.update(body.as_bytes());
        let signature = format!("sha256={}", hex::encode(mac.finalize().into_bytes()));
        self.webhook_signed(body, &signature).await
    }

    /// Sends `body` to the alerts hook with `signature` as given, right or not.
    pub async fn webhook_signed(&self, body: &str, signature: &str) -> StatusCode {
        let mut request = Request::post("/hooks/alerts")
            .body(Body::from(body.to_owned()))
            .unwrap();
        request.headers_mut().insert(
            "x-domovoi-signature",
            HeaderValue::from_str(signature).unwrap(),
        );
        self.runtime
            .as_ref()
            .unwrap()
            .app
            .clone()
            .oneshot(request)
            .await
            .unwrap()
            .status()
    }

    pub async fn incidents(&self) -> Vec<Incident> {
        IncidentRepo::list(
            &*self.runtime.as_ref().unwrap().store,
            &IncidentFilter::default(),
            &Page::first(Page::MAX_LIMIT),
        )
        .await
        .unwrap()
        .items
    }

    pub async fn signals(&self, incident: IncidentId) -> usize {
        self.runtime
            .as_ref()
            .unwrap()
            .store
            .list_for_incident(incident, 100)
            .await
            .unwrap()
            .len()
    }

    pub async fn advisories(&self) -> Vec<Advisory> {
        self.runtime
            .as_ref()
            .unwrap()
            .store
            .list_open()
            .await
            .unwrap()
    }

    pub async fn put_notify_state(&self, incident: IncidentId, state: &NotifyState) {
        NotifyStateRepo::put(
            &*self.runtime.as_ref().unwrap().store,
            incident,
            state,
            self.clock.now(),
        )
        .await
        .unwrap();
    }

    /// The same hub with its web address unset, as on a fresh install.
    pub async fn without_public_url(mut self) -> Self {
        self.config.web.public_url = None;
        self.restart().await
    }

    /// The same hub with `notifiers` after the recording one.
    pub async fn with_extra_notifiers(mut self, notifiers: Vec<Arc<dyn Notifier>>) -> Self {
        self.extra_notifiers = notifiers;
        self.restart().await
    }

    pub async fn restart(mut self) -> Self {
        self.stop_inner().await;
        self.assemble().await;
        self
    }

    pub async fn stop(mut self) {
        self.stop_inner().await;
    }

    async fn stop_inner(&mut self) {
        let Some(runtime) = self.runtime.take() else {
            return;
        };
        runtime.intake_shutdown.cancel();
        runtime.agent_server.shutdown();
        runtime.worker_shutdown.cancel();
        runtime.manager_shutdown.cancel();
        runtime.delivery_shutdown.cancel();
        guard(async {
            for task in &mut self.tasks {
                let _ = task.await;
            }
            let _ = runtime.manager_task.await;
            if let Some(task) = runtime.triage_task {
                let _ = task.await;
            }
            let _ = runtime.conversation_task.await;
            if let Some(task) = runtime.operations_task {
                let _ = task.await;
            }
            runtime.store.close().await;
        })
        .await;
        self.tasks.clear();
    }
}

pub struct BlockingLlm {
    pub started: Arc<Notify>,
    release: Arc<Notify>,
    completed: Arc<Mutex<bool>>,
}

impl BlockingLlm {
    pub fn new() -> Self {
        Self {
            started: Arc::new(Notify::new()),
            release: Arc::new(Notify::new()),
            completed: Arc::new(Mutex::new(false)),
        }
    }

    pub fn completed(&self) -> bool {
        *self.completed.lock().unwrap()
    }

    pub fn releaser(&self) -> Arc<Notify> {
        self.release.clone()
    }
}

#[async_trait]
impl LlmProvider for BlockingLlm {
    fn id(&self) -> &str {
        "blocking"
    }

    fn supports_tools(&self) -> bool {
        false
    }

    async fn complete(
        &self,
        _req: LlmRequest,
    ) -> Result<LlmResponse, domovoi_core::ports::LlmError> {
        self.started.notify_one();
        self.release.notified().await;
        *self.completed.lock().unwrap() = true;
        Ok(LlmResponse {
            parts: vec![Part::Text(REPORT.to_owned())],
            stop: StopReason::EndTurn,
            usage: Usage::default(),
        })
    }
}

pub async fn guard<F: Future>(future: F) -> F::Output {
    tokio::time::timeout(Duration::from_secs(10), future)
        .await
        .expect("runtime test timed out")
}

/// Like `guard`, for tests that drive real work through the fake clock: the work itself is
/// instant, but on a loaded runner the wall time to pump it through can stretch well past
/// the ten seconds a plain guard allows.
pub async fn guard_slow<F: Future>(future: F) -> F::Output {
    tokio::time::timeout(Duration::from_secs(60), future)
        .await
        .expect("runtime test timed out")
}

pub async fn until(mut condition: impl FnMut() -> bool) {
    guard(async {
        while !condition() {
            tokio::task::yield_now().await;
        }
    })
    .await;
}
