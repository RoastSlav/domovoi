//! An incident can follow the incident that caused it, for one episode, and knows which
//! units and containers it is about.

use domovoi_core::knowledge::SubjectRef;
use domovoi_core::{
    CheckKey, HostId, Incident, IncidentEvent, IncidentId, IncidentPolicy, LinkProposal, LinkVia,
    RelationId, Severity, Signal, SignalClass, SourceKind, TargetKey, apply,
};
use jiff::{SignedDuration, Timestamp};

#[cfg(test)]
fn at(secs: i64) -> Timestamp {
    Timestamp::UNIX_EPOCH + SignedDuration::from_secs(secs)
}

#[cfg(test)]
fn signal(host: HostId, check: &str, target: Option<&str>) -> Signal {
    Signal::firing(
        SourceKind::Agent,
        host,
        CheckKey::parse(check).unwrap(),
        target.map(|t| TargetKey::parse(t).unwrap()),
        Severity::Warning,
        format!("{check} firing"),
        at(0),
    )
}

#[cfg(test)]
fn open(signal: &Signal) -> Incident {
    let mut incident = Incident::new_pending(signal, at(0));
    let firing = IncidentEvent::Firing {
        severity: Severity::Warning,
        class: SignalClass::Immediate,
        observed_at: at(0),
        value: None,
    };
    apply(&mut incident, firing, &IncidentPolicy::default(), at(0)).unwrap();
    incident
}

#[cfg(test)]
fn plex(host: HostId) -> Incident {
    open(&signal(
        host,
        "unit.failed",
        Some("plexmediaserver.service"),
    ))
}

#[test]
fn an_incident_follows_one_parent_and_is_not_relinked_after_the_link_ends() {
    let mut child = plex(HostId::new());
    let parent = IncidentId::new();
    let via = LinkVia::Relation {
        relation: RelationId::new(),
    };
    assert!(child.follow(parent, via, at(10)));
    assert_eq!(child.follows(), Some(parent));
    assert!(
        !child.follow(IncidentId::new(), LinkVia::Owner, at(11)),
        "one parent at a time"
    );
    assert_eq!(child.end_link().map(|l| l.parent), Some(parent));
    assert!(!child.may_follow(parent), "not again in this episode");
    assert!(child.may_follow(IncidentId::new()));
    assert!(!child.may_follow(child.id()), "never itself");
}

#[test]
fn a_reopened_incident_starts_its_links_over() {
    let mut child = plex(HostId::new());
    let parent = IncidentId::new();
    assert!(child.follow(parent, LinkVia::Owner, at(10)));
    child.end_link();
    apply(
        &mut child,
        IncidentEvent::Resolved {
            observed_at: at(20),
        },
        &IncidentPolicy::default(),
        at(20),
    )
    .unwrap();
    let again = IncidentEvent::Firing {
        severity: Severity::Warning,
        class: SignalClass::Immediate,
        observed_at: at(60),
        value: None,
    };
    apply(&mut child, again, &IncidentPolicy::default(), at(60)).unwrap();
    assert!(child.may_follow(parent));
}

#[test]
fn a_security_incident_never_follows_anything() {
    let mut login = open(&signal(
        HostId::new(),
        "security.ssh_login",
        Some("root@203.0.113.9"),
    ));
    assert!(!login.follow(IncidentId::new(), LinkVia::Owner, at(1)));
    let proposal = LinkProposal {
        parent: IncidentId::new(),
        relation: None,
        why: "x".to_owned(),
        at: at(1),
    };
    assert!(!login.propose(proposal));
}

#[test]
fn a_proposal_is_settled_by_following_its_parent_or_refused_for_the_episode() {
    let mut child = plex(HostId::new());
    let parent = IncidentId::new();
    let proposal = LinkProposal {
        parent,
        relation: None,
        why: "Plex needs the NVIDIA driver".to_owned(),
        at: at(5),
    };
    assert!(child.propose(proposal.clone()));
    assert!(child.follow(parent, LinkVia::Owner, at(6)));
    assert!(child.proposal().is_none());

    let mut other = plex(HostId::new());
    assert!(other.propose(proposal));
    assert!(other.refuse_proposal().is_some());
    assert!(!other.may_follow(parent));
}

#[test]
fn an_incident_is_about_its_units_and_containers_members_included() {
    let host = HostId::new();
    let cdi = signal(host, "unit.failed", Some("nvidia-cdi-refresh.service"));
    let exporter = signal(host, "container.restart_loop", Some("plex-exporter"));
    let alert = signal(host, "prometheus.target_down", Some("plex"));
    let mut incident = open(&cdi);
    for member in [&exporter, &alert, &cdi] {
        incident.relate(member.fingerprint(), true);
        incident.describe_member(member);
    }
    assert_eq!(
        incident.subjects(),
        [
            SubjectRef::Unit {
                host,
                name: "nvidia-cdi-refresh.service".to_owned()
            },
            SubjectRef::Container {
                host,
                name: "plex-exporter".to_owned()
            },
        ]
    );
    // A disk or a host is never a subject a link can hang on.
    assert!(
        open(&signal(host, "disk.free", Some("/")))
            .subjects()
            .is_empty()
    );
}

#[test]
fn incidents_stored_before_links_still_load() {
    let incident = plex(HostId::new());
    let json = serde_json::to_value(&incident).unwrap();
    for key in [
        "link",
        "proposal",
        "unlinked",
        "untriaged",
        "member_targets",
    ] {
        assert!(json.get(key).is_none(), "{key} is not written when empty");
    }
    let back: Incident = serde_json::from_value(json).unwrap();
    assert_eq!(back, incident);
}
