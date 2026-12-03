//! The review of what a new host's first scan found: which findings wait for a person, which
//! known conditions were accepted for it, and which findings were left undecided too long.

use domovoi_core::first_scan::{DECIDED_KIND, FIRST_RUN_AUTHOR, FIRST_RUN_NOTE, REBASELINE_AUTHOR};
use domovoi_core::ports::{AckRepo, IncidentFilter, IncidentRepo, Page, StoreError};
use domovoi_core::{AckRule, FirstScanClass, HostId, Incident, IncidentStatus, first_scan_class};
use jiff::{SignedDuration, Timestamp};

/// How long a first-scan finding may wait for a decision before the digest lists it again.
pub const UNREVIEWED_AFTER: SignedDuration = SignedDuration::from_hours(24);

/// What a person decided about a first-scan finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// It is a real problem: it stays an incident and is triaged as usual.
    Problem,
    /// It is expected: it became a known condition and the incident closed.
    Expected,
}

/// One finding of a host's first scan.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// The incident.
    pub incident: Incident,
    /// How the check treats first-scan findings.
    pub class: FirstScanClass,
    /// What was decided, once someone has.
    pub decision: Option<Decision>,
    /// The user id of who decided.
    pub decided_by: Option<String>,
    /// When it was decided.
    pub decided_at: Option<Timestamp>,
    /// The reason given with an "expected" decision.
    pub note: Option<String>,
}

impl Finding {
    /// Whether it still needs a decision: nobody has decided and the incident is not over.
    #[must_use]
    pub fn waiting(&self) -> bool {
        self.decision.is_none() && self.incident.status() != IncidentStatus::Resolved
    }
}

/// The first-scan findings of `host`, real ones before history, worst first, then oldest.
/// Decided and resolved ones are included so the review page keeps showing them.
pub async fn findings(
    incidents: &dyn IncidentRepo,
    host: HostId,
) -> Result<Vec<Finding>, StoreError> {
    let filter = IncidentFilter {
        host: Some(host),
        ..IncidentFilter::default()
    };
    let page = incidents
        .list(&filter, &Page::first(Page::MAX_LIMIT))
        .await?;
    let scanned: Vec<Incident> = page
        .items
        .into_iter()
        .filter(Incident::first_scan)
        .collect();
    let ids: Vec<_> = scanned.iter().map(Incident::id).collect();
    let mut timelines = incidents.timelines(&ids).await?;
    let mut found = Vec::new();
    for incident in scanned {
        let timeline = timelines.remove(&incident.id()).unwrap_or_default();
        let mut finding = Finding {
            class: first_scan_class(incident.check()),
            incident,
            decision: None,
            decided_by: None,
            decided_at: None,
            note: None,
        };
        for entry in &timeline {
            let by = entry.detail["by"].as_str().map(str::to_owned);
            match entry.kind.as_str() {
                DECIDED_KIND => {
                    finding.decision = Some(Decision::Problem);
                    finding.decided_by = by;
                    finding.decided_at = Some(entry.at);
                }
                "human.dismissed" => {
                    finding.decision = Some(Decision::Expected);
                    finding.decided_by = by;
                    finding.decided_at = Some(entry.at);
                    finding.note = entry.detail["reason"].as_str().map(str::to_owned);
                }
                _ => {}
            }
        }
        found.push(finding);
    }
    found.sort_by(|a, b| {
        (
            a.class,
            std::cmp::Reverse(a.incident.severity()),
            a.incident.opened_at(),
        )
            .cmp(&(
                b.class,
                std::cmp::Reverse(b.incident.severity()),
                b.incident.opened_at(),
            ))
    });
    Ok(found)
}

/// How many findings of `host` wait for a decision.
pub async fn waiting_count(incidents: &dyn IncidentRepo, host: HostId) -> Result<u32, StoreError> {
    let waiting = findings(incidents, host)
        .await?
        .iter()
        .filter(|finding| finding.waiting())
        .count();
    Ok(u32::try_from(waiting).unwrap_or(u32::MAX))
}

/// The findings of `host` that have waited longer than [`UNREVIEWED_AFTER`] at `now`.
pub async fn overdue(
    incidents: &dyn IncidentRepo,
    host: HostId,
    now: Timestamp,
) -> Result<Vec<Finding>, StoreError> {
    Ok(findings(incidents, host)
        .await?
        .into_iter()
        .filter(|finding| {
            finding.waiting()
                && finding
                    .incident
                    .opened_at()
                    .checked_add(UNREVIEWED_AFTER)
                    .is_ok_and(|due| due <= now)
        })
        .collect())
}

/// Whether `rule` is a known condition the hub made from a first run or a re-baseline.
#[must_use]
pub fn is_first_run_rule(rule: &AckRule) -> bool {
    matches!(
        rule.created_by.as_deref(),
        Some(FIRST_RUN_AUTHOR | REBASELINE_AUTHOR)
    )
}

/// The known conditions the hub made for `host` from a first run or a re-baseline, never
/// hidden once reviewed: the review page lists them all.
pub async fn known_conditions(
    acks: &dyn AckRepo,
    host: HostId,
) -> Result<Vec<AckRule>, StoreError> {
    Ok(acks
        .list_rules()
        .await?
        .into_iter()
        .filter(|rule| rule.host == Some(host) && is_first_run_rule(rule))
        .collect())
}

/// Whether a known condition made from a first run still has the note it was made with, so
/// nobody has reviewed it.
#[must_use]
pub fn unreviewed(rule: &AckRule) -> bool {
    rule.note == FIRST_RUN_NOTE
}

#[cfg(test)]
mod tests {
    use domovoi_core::ports::IncidentTimelineEntry;
    use domovoi_core::{CheckKey, Evidence, Severity, Signal, SourceKind, stamp_first_scan};
    use domovoi_testkit::InMemoryStore;
    use domovoi_testkit::build::T0;

    use super::*;

    async fn store_with_finding(host: HostId, opened: Timestamp) -> (InMemoryStore, Incident) {
        let store = InMemoryStore::new();
        let signal = Signal::firing(
            SourceKind::Agent,
            host,
            CheckKey::parse("unit.failed").unwrap(),
            None,
            Severity::Warning,
            "smartmontools.service failed",
            opened,
        )
        .with_evidence(stamp_first_scan(&Evidence::new(), true));
        let incident = Incident::new_pending(&signal, opened);
        IncidentRepo::insert(&store, &incident).await.unwrap();
        (store, incident)
    }

    #[tokio::test]
    async fn a_finding_still_undecided_after_a_day_is_listed_again_for_the_digest() {
        let host = HostId::new();
        let (store, _) = store_with_finding(host, T0).await;
        let just_before = T0
            .checked_add(SignedDuration::from_hours(24))
            .unwrap()
            .checked_sub(SignedDuration::from_mins(1))
            .unwrap();
        assert!(overdue(&store, host, just_before).await.unwrap().is_empty());
        let due = T0.checked_add(SignedDuration::from_hours(24)).unwrap();
        assert_eq!(overdue(&store, host, due).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_decided_finding_is_not_listed_again() {
        let host = HostId::new();
        let (store, incident) = store_with_finding(host, T0).await;
        IncidentRepo::append_event(
            &store,
            &IncidentTimelineEntry {
                incident: incident.id(),
                at: T0,
                kind: DECIDED_KIND.to_owned(),
                summary: "reviewed".to_owned(),
                detail: serde_json::json!({ "decision": "problem", "by": "u" }),
            },
        )
        .await
        .unwrap();
        let due = T0.checked_add(SignedDuration::from_hours(24)).unwrap();
        assert!(overdue(&store, host, due).await.unwrap().is_empty());
        assert_eq!(waiting_count(&store, host).await.unwrap(), 0);
    }
}
