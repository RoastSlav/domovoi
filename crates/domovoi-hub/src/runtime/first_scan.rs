//! What the hub does with the first things an agent reports.
//!
//! Known conditions (listeners, containers that were already there) become rules, listed on
//! the review page and never hidden. Every other finding of a host that has just enrolled is
//! stamped as found on the first scan, so it opens as a normal incident that a person has to
//! decide about. When an agent that was enrolled long ago reports its first run again (its
//! local state was empty or lost), the rules it would add are raised as an advisory too.

use std::collections::BTreeMap;

use domovoi_core::first_scan::{FIRST_RUN_AUTHOR, FIRST_RUN_NOTE, REBASELINE_AUTHOR};
use domovoi_core::ports::{AuditEvent, IngestError};
use domovoi_core::{
    AckRule, AckRuleId, Advisory, AdvisoryKind, FirstScanClass, HostId, Signal, SignalStatus,
    TargetPattern, first_scan_class, is_first_run, is_first_scan, stamp_first_scan,
};
use domovoi_engine::advisories::advisory_id;
use domovoi_engine::notify::JOIN_WINDOW;
use jiff::Timestamp;
use serde_json::json;

use super::first_run::FirstRunSink;

/// Whether `signal` is a first-run observation of a known-class check.
pub(super) fn is_known_first_run(signal: &Signal) -> bool {
    is_first_run(signal.evidence()) && first_scan_class(signal.check()) == FirstScanClass::Known
}

/// `signal` without a first-scan mark a sender put on it; only the hub marks signals.
pub(super) fn without_sender_mark(signal: Signal) -> Signal {
    if is_first_scan(signal.evidence()) {
        let evidence = stamp_first_scan(signal.evidence(), false);
        signal.with_evidence(evidence)
    } else {
        signal
    }
}

/// The words for what a re-baseline accepted, such as `3 listeners and 1 container`.
fn accepted_words(listeners: usize, containers: usize) -> String {
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    match (listeners, containers) {
        (0, c) => plural(c, "container", "containers"),
        (l, 0) => plural(l, "listener", "listeners"),
        (l, c) => format!(
            "{} and {}",
            plural(l, "listener", "listeners"),
            plural(c, "container", "containers")
        ),
    }
}

impl FirstRunSink {
    /// Whether `host` enrolled so recently that what it reports now is its first scan. A host
    /// the hub cannot look up counts as not being scanned, so a finding is never flagged on a
    /// guess; it still becomes an ordinary incident.
    async fn scanning(&self, host: HostId, now: Timestamp) -> bool {
        match self.hosts.live_agent(host).await {
            Ok(Some(agent)) => agent
                .enrolled_at
                .checked_add(JOIN_WINDOW)
                .is_ok_and(|end| now < end),
            Ok(None) => false,
            Err(err) => {
                tracing::warn!(%err, %host, "could not tell whether a host is still being scanned");
                false
            }
        }
    }

    /// Marks the firing findings of hosts that are still being scanned for the first time,
    /// except known conditions: those become rules and need no decision.
    pub(super) async fn stamp_first_scan(&self, signals: Vec<Signal>) -> Vec<Signal> {
        let now = self.clock.now();
        let mut scanning: BTreeMap<HostId, bool> = BTreeMap::new();
        let mut stamped = Vec::with_capacity(signals.len());
        for signal in signals {
            let candidate = signal.status() == SignalStatus::Firing
                && first_scan_class(signal.check()) != FirstScanClass::Known;
            if !candidate {
                stamped.push(signal);
                continue;
            }
            let host = signal.host();
            let on = match scanning.get(&host) {
                Some(on) => *on,
                None => {
                    let on = self.scanning(host, now).await;
                    scanning.insert(host, on);
                    on
                }
            };
            if on {
                let evidence = stamp_first_scan(signal.evidence(), true);
                stamped.push(signal.with_evidence(evidence));
            } else {
                stamped.push(signal);
            }
        }
        stamped
    }

    /// Adds a known condition for each first-run listener or container no rule covers yet,
    /// writes the audit rows, and raises the re-baseline advisory when the host was not new.
    pub(super) async fn record_known(&self, signals: &[Signal]) -> Result<(), IngestError> {
        let unavailable =
            |e: domovoi_core::ports::StoreError| IngestError::Unavailable(e.to_string());
        let now = self.clock.now();
        let existing = self.acks.list_rules().await.map_err(unavailable)?;
        let mut hosts: Vec<HostId> = signals.iter().map(Signal::host).collect();
        hosts.sort();
        hosts.dedup();
        for host in hosts {
            let rebaseline = !self.scanning(host, now).await;
            let author = if rebaseline {
                REBASELINE_AUTHOR
            } else {
                FIRST_RUN_AUTHOR
            };
            let mut added: Vec<(String, String)> = Vec::new();
            for signal in signals.iter().filter(|s| s.host() == host) {
                let Some(target) = signal.target() else {
                    continue;
                };
                if existing.iter().any(|rule| rule.matches(signal, now)) {
                    continue;
                }
                let Ok(pattern) = TargetPattern::parse(target.as_str()) else {
                    continue;
                };
                let rule = AckRule {
                    id: AckRuleId::new(),
                    host: Some(host),
                    check: signal.check().clone(),
                    target_pattern: Some(pattern),
                    predicates: Vec::new(),
                    note: FIRST_RUN_NOTE.to_owned(),
                    // Rules made from a first run never expire: an expiry would bring back
                    // every listener as an alert at once.
                    expires_at: None,
                    created_at: Some(now),
                    created_by: Some(author.to_owned()),
                };
                self.acks.put_rule(&rule).await.map_err(unavailable)?;
                added.push((
                    signal.check().as_str().to_owned(),
                    target.as_str().to_owned(),
                ));
            }
            if added.is_empty() {
                continue;
            }
            let targets: Vec<&str> = added.iter().map(|(_, t)| t.as_str()).collect();
            let checks: Vec<&str> = added.iter().map(|(c, _)| c.as_str()).collect();
            self.audit
                .append(&AuditEvent {
                    at: now,
                    actor: "agent:first-run".to_owned(),
                    kind: if rebaseline {
                        "ack_rule.rebaselined"
                    } else {
                        "ack_rule.first_run"
                    }
                    .to_owned(),
                    subject: format!("host:{host}"),
                    detail: json!({ "checks": checks, "count": added.len(), "targets": targets }),
                })
                .await
                .map_err(unavailable)?;
            if rebaseline {
                self.raise_rebaseline(host, &added, now).await;
            }
        }
        Ok(())
    }

    /// The advisory that says an agent started over and what the hub accepted again.
    async fn raise_rebaseline(&self, host: HostId, added: &[(String, String)], now: Timestamp) {
        let name = match self.hosts.get_host(host).await {
            Ok(Some(found)) => found.name.to_string(),
            _ => host.to_string(),
        };
        let listeners = added
            .iter()
            .filter(|(c, _)| c == "security.new_port")
            .count();
        let containers = added.len() - listeners;
        let words = accepted_words(listeners, containers);
        let shown: Vec<&str> = added.iter().take(10).map(|(_, t)| t.as_str()).collect();
        let more = added.len().saturating_sub(shown.len());
        let advisory = Advisory {
            id: advisory_id(AdvisoryKind::HostRebaselined, Some(host), ""),
            kind: AdvisoryKind::HostRebaselined,
            host: Some(host),
            title: format!("{name} re-baselined: {words} accepted; review them"),
            detail: format!(
                "The agent on {name} lost its local state and started over, so what it found \
                 was accepted as known conditions again: {}{}. Review them on the host's \
                 review page and delete the ones that should alert.",
                shown.join(", "),
                if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                }
            ),
            created_at: now,
            resolved_at: None,
        };
        if let Err(err) = self.advisories.upsert(&advisory).await {
            tracing::warn!(%err, "could not record the re-baseline finding");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use domovoi_core::ports::{
        AckRepo, AdvisoryRepo, AuditFilter, AuditLog, Clock, HostRepo, Page, SignalSink,
    };
    use domovoi_core::{
        AgentId, AgentIdentity, CheckKey, Evidence, EvidenceValue, Incident, Severity, SourceKind,
        TargetKey,
    };
    use domovoi_testkit::build::{T0, host};
    use domovoi_testkit::{FakeClock, InMemoryStore, RecordingSignalSink};
    use jiff::SignedDuration;

    use super::*;

    struct Rig {
        sink: FirstRunSink,
        store: Arc<InMemoryStore>,
        inner: Arc<RecordingSignalSink>,
        clock: Arc<FakeClock>,
        host: HostId,
    }

    /// A hub with one host whose agent enrolled that long before the test clock.
    async fn rig(enrolled_ago: SignedDuration) -> Rig {
        let store = Arc::new(InMemoryStore::new());
        let inner = Arc::new(RecordingSignalSink::new());
        let clock = Arc::new(FakeClock::new(T0));
        let dyn_clock: Arc<dyn Clock> = clock.clone();
        let kuker = host("kuker").unwrap();
        store.upsert_host(&kuker).await.unwrap();
        store
            .put_agent(&AgentIdentity {
                agent: AgentId::new(),
                host: kuker.id,
                public_key: [7; 32],
                version: "0.0.1".to_owned(),
                enrolled_at: T0.checked_sub(enrolled_ago).unwrap(),
                revoked_at: None,
            })
            .await
            .unwrap();
        let sink = FirstRunSink::new(inner.clone(), &store, &dyn_clock);
        Rig {
            sink,
            store,
            inner,
            clock,
            host: kuker.id,
        }
    }

    fn signal(host: HostId, check: &str, target: &str, first_run: bool) -> Signal {
        let mut evidence = Evidence::new();
        if first_run {
            evidence.insert("first_run", EvidenceValue::Bool(true));
        }
        Signal::firing(
            SourceKind::Agent,
            host,
            CheckKey::parse(check).unwrap(),
            Some(TargetKey::parse(target).unwrap()),
            Severity::Warning,
            "finding",
            T0,
        )
        .with_evidence(evidence)
    }

    fn passed_on(rig: &Rig) -> Vec<Signal> {
        rig.inner.batches().into_iter().flatten().collect()
    }

    #[tokio::test]
    async fn a_first_scan_with_a_failed_unit_creates_a_first_scan_incident_and_no_rule() {
        let rig = rig(SignedDuration::from_secs(30)).await;
        rig.sink
            .submit(vec![signal(
                rig.host,
                "unit.failed",
                "smartmontools.service",
                false,
            )])
            .await
            .unwrap();
        let signals = passed_on(&rig);
        assert_eq!(signals.len(), 1, "the finding goes on to the incidents");
        assert!(Incident::new_pending(&signals[0], T0).first_scan());
        assert!(
            rig.store.list_rules().await.unwrap().is_empty(),
            "a real finding is never covered by a first-run rule"
        );
    }

    #[tokio::test]
    async fn a_listener_on_the_first_scan_becomes_a_known_rule_that_is_listed_and_kept_for_ever() {
        let rig = rig(SignedDuration::from_secs(30)).await;
        rig.sink
            .submit(vec![signal(
                rig.host,
                "security.new_port",
                "0.0.0.0:22/tcp",
                true,
            )])
            .await
            .unwrap();
        let rules = rig.store.list_rules().await.unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].note, FIRST_RUN_NOTE);
        assert_eq!(
            rules[0].expires_at, None,
            "rules made from a first run never expire"
        );
        assert!(passed_on(&rig).is_empty(), "a listener opens no incident");
        let advisories = AdvisoryRepo::list_open(&*rig.store).await.unwrap();
        assert!(advisories.is_empty(), "a new host is not a re-baseline");
    }

    #[tokio::test]
    async fn a_container_that_was_already_there_becomes_a_known_rule() {
        let rig = rig(SignedDuration::from_secs(30)).await;
        rig.sink
            .submit(vec![signal(rig.host, "container.new", "plex", true)])
            .await
            .unwrap();
        let rules = rig.store.list_rules().await.unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].check.as_str(), "container.new");
        assert!(passed_on(&rig).is_empty());
    }

    #[tokio::test]
    async fn a_finding_after_the_join_window_is_an_ordinary_incident() {
        let rig = rig(SignedDuration::from_secs(30)).await;
        rig.clock
            .advance(JOIN_WINDOW + SignedDuration::from_mins(1));
        rig.sink
            .submit(vec![signal(rig.host, "disk.free", "/", false)])
            .await
            .unwrap();
        assert!(!Incident::new_pending(&passed_on(&rig)[0], T0).first_scan());
    }

    #[tokio::test]
    async fn a_sender_cannot_mark_its_own_signal_as_found_on_the_first_scan() {
        let rig = rig(SignedDuration::from_hours(24)).await;
        let mut forged = signal(rig.host, "disk.free", "/", false);
        let mut evidence = Evidence::new();
        evidence.insert("first_scan", EvidenceValue::Bool(true));
        forged = forged.with_evidence(evidence);
        rig.sink.submit(vec![forged]).await.unwrap();
        assert!(!Incident::new_pending(&passed_on(&rig)[0], T0).first_scan());
    }

    #[tokio::test]
    async fn a_rebaseline_raises_an_advisory_and_adds_only_the_listeners_no_rule_covers() {
        let rig = rig(SignedDuration::from_hours(48)).await;
        // A rule a person made already covers ssh.
        rig.store
            .put_rule(&AckRule {
                id: AckRuleId::new(),
                host: Some(rig.host),
                check: CheckKey::parse("security.new_port").unwrap(),
                target_pattern: Some(TargetPattern::parse("0.0.0.0:22/tcp").unwrap()),
                predicates: Vec::new(),
                note: "ssh is expected".to_owned(),
                expires_at: None,
                created_at: Some(T0),
                created_by: Some("raiko".to_owned()),
            })
            .await
            .unwrap();
        rig.sink
            .submit(vec![
                signal(rig.host, "security.new_port", "0.0.0.0:22/tcp", true),
                signal(rig.host, "security.new_port", "0.0.0.0:80/tcp", true),
                signal(rig.host, "security.new_port", "0.0.0.0:443/tcp", true),
            ])
            .await
            .unwrap();
        let rules = rig.store.list_rules().await.unwrap();
        assert_eq!(rules.len(), 3, "ssh stays as it was; two are new");
        assert!(rules.iter().all(|r| r.expires_at.is_none()));
        let advisories = AdvisoryRepo::list_open(&*rig.store).await.unwrap();
        assert_eq!(advisories.len(), 1);
        assert_eq!(advisories[0].kind, AdvisoryKind::HostRebaselined);
        assert_eq!(
            advisories[0].title,
            "kuker re-baselined: 2 listeners accepted; review them"
        );
        let rows = AuditLog::list(&*rig.store, &AuditFilter::default(), &Page::first(50))
            .await
            .unwrap();
        assert!(
            rows.items
                .iter()
                .any(|row| row.kind == "ack_rule.rebaselined")
        );
    }
}
