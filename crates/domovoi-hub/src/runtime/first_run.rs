//! Records the listeners an agent finds on its first run as one reviewable group of expected
//! listeners, instead of one incident each.
//!
//! The `security.new_port` check marks its first run's observations with `first_run`. This
//! sink sits in front of the incident manager: for each such signal it adds a known
//! condition (an ack rule) for that listener on that host, unless one is there already, and
//! it does not pass the signal on. Everything else goes through untouched. The entries carry
//! [`FIRST_RUN_NOTE`] until a person edits their note, which is how the Known conditions
//! page counts the ones that are not reviewed yet. This is the one place where entries are
//! made without a person dismissing an incident.

use std::sync::Arc;

use async_trait::async_trait;
use domovoi_core::ports::{AckRepo, AuditEvent, AuditLog, Clock, IngestError, SignalSink};
use domovoi_core::{AckRule, AckRuleId, EvidenceValue, HostId, Signal, TargetPattern};
use serde_json::json;

/// The note of an entry made from a first run; editing the note marks the entry reviewed.
pub const FIRST_RUN_NOTE: &str = "Found on first run (not reviewed)";

/// The check whose first run is recorded.
const CHECK: &str = "security.new_port";

/// How many targets one `ack_rule.matched` row lists; the row's `rules` and `signals` give
/// the full counts.
const MAX_TARGETS_LISTED: usize = 10;

/// A [`SignalSink`] that turns first-run listeners into known conditions.
pub struct FirstRunSink {
    /// The day (UTC date text) each known condition last wrote its audit row, per host.
    audited: std::sync::Mutex<std::collections::HashMap<(AckRuleId, HostId), String>>,
    inner: Arc<dyn SignalSink>,
    acks: Arc<dyn AckRepo>,
    audit: Arc<dyn AuditLog>,
    clock: Arc<dyn Clock>,
    /// Whether first-run listeners are turned into known conditions. Off for the webhook
    /// path: a sender there is not an enrolled agent and must not be able to create rules.
    records_first_runs: bool,
}

/// The sink for the webhook path: it only writes the `ack_rule.matched` audit row when a
/// known condition explains a signal, as the agent path does, and creates no rules.
#[must_use]
pub fn for_webhooks<S>(
    manager: &domovoi_engine::ManagerHandle,
    store: &Arc<S>,
    clock: &Arc<dyn Clock>,
) -> Arc<dyn SignalSink>
where
    S: AckRepo + AuditLog + 'static,
{
    let mut sink = FirstRunSink::new(
        Arc::new(manager.clone()),
        store.clone(),
        store.clone(),
        clock.clone(),
    );
    sink.records_first_runs = false;
    Arc::new(sink)
}

impl FirstRunSink {
    /// A sink in front of `inner`.
    #[must_use]
    pub fn new(
        inner: Arc<dyn SignalSink>,
        acks: Arc<dyn AckRepo>,
        audit: Arc<dyn AuditLog>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            audited: std::sync::Mutex::default(),
            inner,
            acks,
            audit,
            clock,
            records_first_runs: true,
        }
    }
}

fn is_first_run(signal: &Signal) -> bool {
    signal.check().as_str() == CHECK
        && matches!(
            signal.evidence().get("first_run"),
            Some(EvidenceValue::Bool(true))
        )
}

impl FirstRunSink {
    /// Writes one audit row per host and day for the event signals that known conditions
    /// explain, however many conditions and signals that is (the row carries the counts and
    /// the first targets). The manager stores those signals without an incident; this row is
    /// how a person sees, in the audit log, that known conditions were used. A restart may
    /// write one extra row per host for the day.
    async fn audit_expected(&self, signals: &[Signal]) -> Result<(), IngestError> {
        let candidates: Vec<&Signal> = signals
            .iter()
            .filter(|s| {
                s.status() == domovoi_core::SignalStatus::Firing
                    && domovoi_core::is_expected_history_check(s.check())
            })
            .collect();
        if candidates.is_empty() {
            return Ok(());
        }
        let now = self.clock.now();
        let rules = self
            .acks
            .list_rules()
            .await
            .map_err(|e| IngestError::Unavailable(e.to_string()))?;
        let day = now.to_string().chars().take(10).collect::<String>();
        // One entry per (rule, host): how many signals it explained and on which target.
        let mut counts: Vec<(AckRule, HostId, u32, String)> = Vec::new();
        for signal in candidates {
            let Some(rule) = rules.iter().find(|rule| rule.matches(signal, now)) else {
                continue;
            };
            match counts
                .iter_mut()
                .find(|(r, h, _, _)| r.id == rule.id && *h == signal.host())
            {
                Some(entry) => entry.2 += 1,
                None => counts.push((
                    rule.clone(),
                    signal.host(),
                    1,
                    signal
                        .target()
                        .map(|t| t.as_str().to_owned())
                        .unwrap_or_default(),
                )),
            }
        }
        // Only matches that have not been written today; a restart forgets the day, so the
        // first run after one writes again, but as one row per host and not one per rule.
        let fresh: Vec<(AckRule, HostId, u32, String)> = {
            let mut seen = self.audited.lock().unwrap_or_else(|e| e.into_inner());
            counts
                .into_iter()
                .filter(|(rule, host, _, _)| {
                    if seen.get(&(rule.id, *host)) == Some(&day) {
                        return false;
                    }
                    seen.insert((rule.id, *host), day.clone());
                    true
                })
                .collect()
        };
        let mut hosts: Vec<HostId> = Vec::new();
        for (_, host, _, _) in &fresh {
            if !hosts.contains(host) {
                hosts.push(*host);
            }
        }
        for host in hosts {
            let group: Vec<&(AckRule, HostId, u32, String)> =
                fresh.iter().filter(|(_, h, _, _)| *h == host).collect();
            let mut checks: Vec<&str> = group.iter().map(|(r, _, _, _)| r.check.as_str()).collect();
            checks.sort_unstable();
            checks.dedup();
            let signals: u32 = group.iter().map(|(_, _, n, _)| n).sum();
            let targets: Vec<&str> = group
                .iter()
                .take(MAX_TARGETS_LISTED)
                .map(|(_, _, _, t)| t.as_str())
                .collect();
            self.audit
                .append(&AuditEvent {
                    at: now,
                    actor: "hub:known-condition".to_owned(),
                    kind: "ack_rule.matched".to_owned(),
                    subject: format!("host:{host}"),
                    detail: json!({
                        "checks": checks,
                        "rules": group.len(),
                        "signals": signals,
                        "targets": targets,
                        "targets_listed": targets.len(),
                    }),
                })
                .await
                .map_err(|e| IngestError::Unavailable(e.to_string()))?;
        }
        Ok(())
    }
}

#[async_trait]
impl SignalSink for FirstRunSink {
    async fn submit(&self, signals: Vec<Signal>) -> Result<(), IngestError> {
        let (first, rest): (Vec<_>, Vec<_>) = if self.records_first_runs {
            signals.into_iter().partition(is_first_run)
        } else {
            (Vec::new(), signals)
        };
        if !first.is_empty() {
            let now = self.clock.now();
            let existing = self
                .acks
                .list_rules()
                .await
                .map_err(|e| IngestError::Unavailable(e.to_string()))?;
            let mut added = Vec::new();
            for signal in &first {
                let Some(target) = signal.target() else {
                    continue;
                };
                let known = existing.iter().any(|rule| {
                    rule.host == Some(signal.host())
                        && rule.check.as_str() == CHECK
                        && rule
                            .target_pattern
                            .as_ref()
                            .is_some_and(|p| p.to_string() == target.as_str())
                });
                if known {
                    continue;
                }
                let Ok(pattern) = TargetPattern::parse(target.as_str()) else {
                    continue;
                };
                let rule = AckRule {
                    id: AckRuleId::new(),
                    host: Some(signal.host()),
                    check: signal.check().clone(),
                    target_pattern: Some(pattern),
                    predicates: Vec::new(),
                    note: FIRST_RUN_NOTE.to_owned(),
                    expires_at: None,
                    created_at: Some(now),
                    created_by: Some("agent first run".to_owned()),
                };
                self.acks
                    .put_rule(&rule)
                    .await
                    .map_err(|e| IngestError::Unavailable(e.to_string()))?;
                added.push(target.as_str().to_owned());
            }
            if !added.is_empty() {
                let host = first[0].host();
                self.audit
                    .append(&AuditEvent {
                        at: now,
                        actor: "agent:first-run".to_owned(),
                        kind: "ack_rule.first_run".to_owned(),
                        subject: format!("host:{host}"),
                        detail: json!({ "check": CHECK, "count": added.len(), "targets": added }),
                    })
                    .await
                    .map_err(|e| IngestError::Unavailable(e.to_string()))?;
            }
        }
        if rest.is_empty() {
            return Ok(());
        }
        self.audit_expected(&rest).await?;
        self.inner.submit(rest).await
    }
}

#[cfg(test)]
mod tests {
    use domovoi_core::ports::AckRepo;
    use domovoi_core::{CheckKey, HostId, Severity, SourceKind, TargetKey};
    use domovoi_testkit::build::T0;
    use domovoi_testkit::{FakeClock, InMemoryStore, RecordingSignalSink};

    use super::*;

    fn listener(host: HostId, target: &str, first_run: bool) -> Signal {
        let mut evidence = domovoi_core::Evidence::new();
        if first_run {
            evidence.insert("first_run", EvidenceValue::Bool(true));
        }
        Signal::firing(
            SourceKind::Agent,
            host,
            CheckKey::parse(CHECK).unwrap(),
            Some(TargetKey::parse(target).unwrap()),
            Severity::Warning,
            "new listener",
            T0,
        )
        .with_evidence(evidence)
    }

    fn rig() -> (FirstRunSink, Arc<InMemoryStore>, Arc<RecordingSignalSink>) {
        let store = Arc::new(InMemoryStore::new());
        let inner = Arc::new(RecordingSignalSink::new());
        let sink = FirstRunSink::new(
            inner.clone(),
            store.clone(),
            store.clone(),
            Arc::new(FakeClock::new(T0)),
        );
        (sink, store, inner)
    }

    #[tokio::test]
    async fn first_run_listeners_become_one_reviewable_group_and_no_incidents() {
        let (sink, store, inner) = rig();
        let host = HostId::new();
        let batch = vec![
            listener(host, "0.0.0.0:22/tcp", true),
            listener(host, "0.0.0.0:80/tcp", true),
        ];
        sink.submit(batch.clone()).await.unwrap();
        let rules = store.list_rules().await.unwrap();
        assert_eq!(rules.len(), 2);
        assert!(rules.iter().all(|r| r.note == FIRST_RUN_NOTE));
        assert!(
            inner.batches().is_empty(),
            "no signal reaches the incidents"
        );
        // The same group again adds nothing.
        sink.submit(batch).await.unwrap();
        assert_eq!(store.list_rules().await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn later_listeners_pass_through_as_signals() {
        let (sink, store, inner) = rig();
        let host = HostId::new();
        sink.submit(vec![listener(host, "0.0.0.0:4324/tcp", false)])
            .await
            .unwrap();
        assert!(store.list_rules().await.unwrap().is_empty());
        assert_eq!(inner.batches().len(), 1);
    }

    #[tokio::test]
    async fn a_known_condition_writes_one_audit_row_per_day_however_many_runs_match() {
        use domovoi_core::ports::{AuditFilter, AuditLog, Page};
        let (sink, store, _inner) = rig();
        let host = HostId::new();
        sink.submit(vec![listener(host, "0.0.0.0:22/tcp", true)])
            .await
            .unwrap();
        for _ in 0..5 {
            sink.submit(vec![listener(host, "0.0.0.0:22/tcp", false)])
                .await
                .unwrap();
        }
        let rows = AuditLog::list(&*store, &AuditFilter::default(), &Page::first(100))
            .await
            .unwrap();
        let matched = rows
            .items
            .iter()
            .filter(|row| row.kind == "ack_rule.matched")
            .count();
        assert_eq!(matched, 1);
    }

    #[tokio::test]
    async fn many_known_conditions_matching_at_once_write_one_row_per_host_with_counts() {
        use domovoi_core::ports::{AuditFilter, AuditLog, Page};
        let (sink, store, _inner) = rig();
        let (nas, web) = (HostId::new(), HostId::new());
        let targets = ["0.0.0.0:22/tcp", "0.0.0.0:80/tcp", "0.0.0.0:443/tcp"];
        let firsts: Vec<Signal> = targets
            .iter()
            .map(|t| listener(nas, t, true))
            .chain([listener(web, "0.0.0.0:22/tcp", true)])
            .collect();
        sink.submit(firsts).await.unwrap();
        // A reconnect: every listener of both hosts is reported again.
        let again: Vec<Signal> = targets
            .iter()
            .map(|t| listener(nas, t, false))
            .chain([listener(web, "0.0.0.0:22/tcp", false)])
            .collect();
        sink.submit(again).await.unwrap();
        let rows = AuditLog::list(&*store, &AuditFilter::default(), &Page::first(100))
            .await
            .unwrap();
        let matched: Vec<_> = rows
            .items
            .iter()
            .filter(|row| row.kind == "ack_rule.matched")
            .collect();
        assert_eq!(matched.len(), 2, "one row per host, not one per rule");
        let nas_row = matched
            .iter()
            .find(|row| row.subject == format!("host:{nas}"))
            .unwrap();
        assert_eq!(nas_row.detail["rules"], 3);
        assert_eq!(nas_row.detail["signals"], 3);
        assert_eq!(nas_row.detail["checks"], json!([CHECK]));
    }

    #[tokio::test]
    async fn the_webhook_sink_audits_a_matching_rule_but_never_creates_one() {
        use domovoi_core::ports::{AuditFilter, AuditLog, Page};
        let store = Arc::new(InMemoryStore::new());
        let inner = Arc::new(RecordingSignalSink::new());
        let host = HostId::new();
        // A rule a person made.
        let agent = FirstRunSink::new(
            inner.clone(),
            store.clone(),
            store.clone(),
            Arc::new(FakeClock::new(T0)),
        );
        agent
            .submit(vec![listener(host, "0.0.0.0:22/tcp", true)])
            .await
            .unwrap();
        let mut hook = FirstRunSink::new(
            inner.clone(),
            store.clone(),
            store.clone(),
            Arc::new(FakeClock::new(T0)),
        );
        hook.records_first_runs = false;
        // A sender forging `first_run` must not make a rule; a matching signal is audited.
        hook.submit(vec![listener(host, "0.0.0.0:9999/tcp", true)])
            .await
            .unwrap();
        assert_eq!(store.list_rules().await.unwrap().len(), 1, "no new rule");
        hook.submit(vec![listener(host, "0.0.0.0:22/tcp", false)])
            .await
            .unwrap();
        let rows = AuditLog::list(&*store, &AuditFilter::default(), &Page::first(100))
            .await
            .unwrap();
        assert_eq!(
            rows.items
                .iter()
                .filter(|row| row.kind == "ack_rule.matched")
                .count(),
            1
        );
    }
}
