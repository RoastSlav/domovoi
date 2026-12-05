//! Real outages replayed minute by minute through the incident manager and the notification
//! policy, counting what would reach the chat: the measure of "no alert spam".
//!
//! Run with `--nocapture` to read the chat transcript each replay produces.

use std::collections::BTreeMap;

use domovoi_core::ports::MessageRef;
use domovoi_core::{
    AckRule, AckRuleId, ChatRefs, CheckKey, HostId, IncidentId, NotifyState, Severity, Signal,
    SignalClass, SourceKind, TargetKey,
};
use domovoi_engine::manager::{Command, Decision};
use domovoi_engine::notify::{NotifyAction, NotifySettings, plan, tick};
use domovoi_engine::{DomainEvent, EnginePolicy};
use domovoi_testkit::build::at;
use jiff::SignedDuration;
use jiff::tz::TimeZone;

use crate::harness::Sim;

/// The hub's defaults: bursts on, gathered within 10 minutes.
pub(crate) fn hub_policy() -> EnginePolicy {
    EnginePolicy {
        burst_window: Some(SignedDuration::from_mins(10)),
        ..EnginePolicy::default()
    }
}

/// What a chat platform would have shown.
#[derive(Default)]
pub(crate) struct Chat {
    states: BTreeMap<IncidentId, NotifyState>,
    pub(crate) cards: u32,
    pub(crate) replies: u32,
    pub(crate) edits: u32,
    pub(crate) transcript: Vec<String>,
}

impl Chat {
    fn clock(secs: i64) -> String {
        // The replays start at 06:28 or 16:57 local time; minutes are what matter.
        format!("+{:>4}m", secs / 60)
    }

    fn act(&mut self, secs: i64, title: &str, id: IncidentId, actions: Vec<NotifyAction>) {
        for action in actions {
            match action {
                NotifyAction::PostCard { .. } => {
                    self.cards += 1;
                    let state = self.states.entry(id).or_default();
                    state.messages.insert(
                        "discord".to_owned(),
                        ChatRefs {
                            message: MessageRef {
                                platform: "discord".to_owned(),
                                id: id.to_string(),
                            },
                            thread: None,
                        },
                    );
                    self.transcript
                        .push(format!("{} CARD    {title}", Self::clock(secs)));
                }
                NotifyAction::ThreadReply { text, .. } => {
                    self.replies += 1;
                    self.transcript
                        .push(format!("{}   └ thread: {text}", Self::clock(secs)));
                }
                NotifyAction::UpdateCard { .. } => self.edits += 1,
                NotifyAction::Hold { .. } => {}
            }
        }
    }

    pub(crate) fn deliver(&mut self, decision: &Decision, settings: &NotifySettings, secs: i64) {
        for event in &decision.events {
            self.event(event, settings, secs);
        }
    }

    fn event(&mut self, event: &DomainEvent, settings: &NotifySettings, secs: i64) {
        let id = event.incident.id();
        let base = self.states.get(&id).cloned().unwrap_or_default();
        let out = plan(event, &base, settings, at(secs));
        self.states.insert(id, out.state);
        self.act(secs, event.incident.title(), id, out.actions);
    }

    pub(crate) fn tick(&mut self, sim: &Sim, settings: &NotifySettings, secs: i64) {
        let items: Vec<_> = sim
            .state
            .active
            .iter()
            .filter_map(|i| Some((i.as_ref().clone(), self.states.get(&i.id())?.clone())))
            .collect();
        let out = tick(&items, settings, at(secs));
        for (id, state) in out.states {
            self.states.insert(id, state);
        }
        for action in out.actions {
            let id = match &action {
                NotifyAction::PostCard { incident }
                | NotifyAction::UpdateCard { incident }
                | NotifyAction::ThreadReply { incident, .. }
                | NotifyAction::Hold { incident, .. } => *incident,
            };
            self.act(secs, "(reminder)", id, vec![action]);
        }
    }

    pub(crate) fn print(&self, name: &str) {
        eprintln!(
            "\n=== {name}: {} cards, {} thread lines, {} card edits ===",
            self.cards, self.replies, self.edits
        );
        for line in &self.transcript {
            eprintln!("{line}");
        }
    }
}

/// What a check says, apart from when.
pub(crate) struct Spec<'a> {
    source: SourceKind,
    check: &'a str,
    target: &'a str,
    severity: Severity,
    class: SignalClass,
    summary: &'a str,
}

impl<'a> Spec<'a> {
    pub(crate) fn agent(
        check: &'a str,
        target: &'a str,
        summary: &'a str,
        severity: Severity,
    ) -> Self {
        Self {
            source: SourceKind::Agent,
            check,
            target,
            severity,
            class: SignalClass::Normal,
            summary,
        }
    }
}

pub(crate) struct Feed {
    pub(crate) host: HostId,
}

impl Feed {
    pub(crate) fn signal(&self, spec: &Spec<'_>, observed: i64, firing: bool) -> Signal {
        let check = CheckKey::parse(spec.check).unwrap();
        let target = Some(TargetKey::parse(spec.target).unwrap());
        let summary = spec.summary.to_owned();
        if firing {
            Signal::firing(
                spec.source.clone(),
                self.host,
                check,
                target,
                spec.severity,
                summary,
                at(observed),
            )
            .with_class(spec.class)
        } else {
            Signal::resolved(
                spec.source.clone(),
                self.host,
                check,
                target,
                summary,
                at(observed),
            )
        }
    }

    fn gone(&self, port: &str, secs: i64) -> Signal {
        let summary = format!("expected listener {port} is gone");
        let spec = Spec {
            class: SignalClass::Immediate,
            ..Spec::agent("security.listener_gone", port, &summary, Severity::Warning)
        };
        self.signal(&spec, secs, true)
    }

    fn expected(&self, port: &str) -> AckRule {
        AckRule {
            id: AckRuleId::new(),
            host: Some(self.host),
            check: CheckKey::parse("security.new_port").unwrap(),
            target_pattern: Some(domovoi_core::TargetPattern::parse(port).unwrap()),
            predicates: Vec::new(),
            note: "in the host profile".to_owned(),
            expires_at: None,
            created_at: None,
            created_by: None,
        }
    }
}

const PLEX_PORTS: [&str; 7] = [
    "0.0.0.0:1901/udp",
    "0.0.0.0:32410/udp",
    "0.0.0.0:32412/udp",
    "0.0.0.0:32413/udp",
    "0.0.0.0:32414/udp",
    "0.0.0.0:32400/tcp",
    "[::]:32400/tcp",
];

/// 2026-12-05 on tyron, from 06:28: an unattended NVIDIA upgrade leaves the kernel module
/// behind, the GPU helper unit fails, Plex segfaults in `cuInit` and gives up, its listeners
/// go, its exporter crash-loops and Prometheus reports the exporter target down. Nothing is
/// fixed for seven hours; then a reboot brings everything back.
fn tyron_gpu_outage(policy: EnginePolicy) -> Chat {
    let mut sim = Sim::new(policy);
    let feed = Feed {
        host: HostId::new(),
    };
    for port in PLEX_PORTS {
        sim.state.acks.push(feed.expected(port));
    }
    let settings = NotifySettings::new(TimeZone::UTC);
    let mut chat = Chat::default();
    let gpu = [
        Spec::agent(
            "unit.failed",
            "nvidia-cdi-refresh.service",
            "nvidia-cdi-refresh.service failed",
            Severity::Warning,
        ),
        Spec::agent(
            "unit.failed",
            "nvidia-cdi-refresh.path",
            "nvidia-cdi-refresh.path failed",
            Severity::Warning,
        ),
    ];
    let plex = [
        Spec::agent(
            "unit.failed",
            "plexmediaserver.service",
            "plexmediaserver.service failed",
            Severity::Warning,
        ),
        Spec::agent(
            "container.restart_loop",
            "plex-exporter",
            "plex-exporter restarted 8 times in the last hour",
            Severity::Warning,
        ),
        Spec::agent(
            "container.expected_down",
            "plex-exporter",
            "expected container plex-exporter is restarting",
            Severity::Critical,
        ),
    ];
    let target_down = Spec {
        source: SourceKind::Webhook {
            kind: "alertmanager".to_owned(),
        },
        ..Spec::agent(
            "alertmanager.targetdown",
            "192.168.88.254:9594",
            "plex target 192.168.88.254:9594 has been down for 5 minutes",
            Severity::Warning,
        )
    };
    let fixed = 7 * 3600;
    for secs in 140..=fixed + 300 {
        let up = secs >= fixed;
        let mut batch = Vec::new();
        // The agent runs its checks every minute, at 20 seconds past.
        if secs % 60 == 20 {
            batch.extend(gpu.iter().map(|spec| feed.signal(spec, secs, !up)));
            if secs >= 260 {
                batch.extend(plex.iter().map(|spec| feed.signal(spec, secs, !up)));
            }
            if secs == 320 {
                batch.extend(PLEX_PORTS.iter().map(|port| feed.gone(port, secs)));
            }
        }
        // Prometheus noticed the exporter target down at 06:38; Alertmanager resends the
        // same alert (same `startsAt`) every five minutes until it resolves.
        if secs >= 604 && (secs - 604) % 300 == 0 {
            let observed = if up { secs } else { 600 };
            batch.push(feed.signal(&target_down, observed, !up));
        }
        if !batch.is_empty() {
            let decision = sim.run(Command::Ingest(batch), secs);
            chat.deliver(&decision, &settings, secs);
        }
        if secs % 1800 == 0 {
            chat.tick(&sim, &settings, secs);
        }
    }
    chat
}

/// 2026-12-04 on tyron, from 16:57: the monitoring stack (grafana and prometheus) is removed,
/// and its listeners on 3000 and 9090 go with it. Nobody brings it back for twenty hours.
fn tyron_monitoring_removed(policy: EnginePolicy) -> Chat {
    let mut sim = Sim::new(policy);
    let feed = Feed {
        host: HostId::new(),
    };
    let ports = [
        "0.0.0.0:3000/tcp",
        "[::]:3000/tcp",
        "0.0.0.0:9090/tcp",
        "[::]:9090/tcp",
    ];
    for port in ports {
        sim.state.acks.push(feed.expected(port));
    }
    let settings = NotifySettings::new(TimeZone::UTC);
    let mut chat = Chat::default();
    let stack = [
        Spec::agent(
            "container.expected_down",
            "grafana",
            "expected container grafana is exited",
            Severity::Warning,
        ),
        Spec::agent(
            "container.expected_down",
            "prometheus",
            "expected container prometheus is exited",
            Severity::Warning,
        ),
    ];
    for minute in 0..20 * 60 {
        let secs = minute * 60;
        let mut batch: Vec<Signal> = stack
            .iter()
            .map(|spec| feed.signal(spec, secs, true))
            .collect();
        if minute == 1 {
            batch.extend(ports.iter().map(|port| feed.gone(port, secs)));
        }
        let decision = sim.run(Command::Ingest(batch), secs);
        chat.deliver(&decision, &settings, secs);
        if secs % 1800 == 0 {
            chat.tick(&sim, &settings, secs);
        }
    }
    chat
}

fn back_after(chat: &Chat) -> usize {
    chat.transcript
        .iter()
        .filter(|line| line.contains("Back after"))
        .count()
}

#[test]
fn the_gpu_outage_is_two_cards_and_a_few_lines_not_eleven_cards() {
    let chat = tyron_gpu_outage(hub_policy());
    chat.print("tyron GPU outage, 7 hours");
    // One card for the outage, one for the listeners that went with it (a security check
    // keeps its own incident).
    assert_eq!(chat.cards, 2, "{:#?}", chat.transcript);
    // Seven hours of a condition that simply went on say nothing more.
    assert_eq!(back_after(&chat), 0);
    assert!(chat.replies <= 10, "{:#?}", chat.transcript);
}

#[test]
fn the_gpu_outage_without_bursts_is_a_card_per_symptom() {
    let chat = tyron_gpu_outage(EnginePolicy::default());
    chat.print("tyron GPU outage, 7 hours, bursts off");
    assert!(chat.cards >= 9, "{}", chat.cards);
    // Even then nothing repeats while it goes on.
    assert_eq!(back_after(&chat), 0);
}

#[test]
fn twenty_hours_without_monitoring_is_two_cards_and_no_repeats() {
    let chat = tyron_monitoring_removed(hub_policy());
    chat.print("monitoring stack removed, 20 hours");
    assert_eq!(chat.cards, 2, "{:#?}", chat.transcript);
    assert_eq!(back_after(&chat), 0);
    assert!(chat.replies <= 4, "{:#?}", chat.transcript);
}
