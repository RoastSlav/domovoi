//! What is said about an incident that follows its cause, and about the cause.

use domovoi_core::ports::MessageRef;
use domovoi_core::{ChatRefs, Incident, IncidentId, LinkVia, NotifyState, Severity};
use domovoi_engine::EventKind;
use domovoi_engine::notify::{NotifyAction, NotifySettings, plan, tick};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use crate::harness::{event, open, quiet, sofia, ts};

fn posted(at: Timestamp) -> NotifyState {
    let mut state = NotifyState::default();
    state.messages.insert(
        "discord".to_owned(),
        ChatRefs {
            message: MessageRef {
                platform: "discord".to_owned(),
                id: "m1".to_owned(),
            },
            thread: None,
        },
    );
    state.first_alert_at = Some(at);
    state
}

fn following(at: Timestamp) -> (Incident, IncidentId) {
    let mut child = open(Severity::Warning, at);
    let parent = IncidentId::new();
    assert!(child.follow(parent, LinkVia::Owner, at));
    (child, parent)
}

fn plain() -> NotifySettings {
    NotifySettings::new(TimeZone::UTC)
}

#[test]
fn a_following_incident_keeps_its_card_current_and_its_thread_silent() {
    let start = ts("2026-12-05T06:30:00Z");
    let (child, _) = following(start);
    for kind in [
        EventKind::IncidentEscalated {
            from: Severity::Warning,
            to: Severity::Critical,
            by: None,
        },
        EventKind::IncidentResolved,
        EventKind::IncidentGrouped {
            summary: "x".to_owned(),
        },
    ] {
        let out = plan(
            &event(kind.clone(), &child),
            &posted(start),
            &plain(),
            start,
        );
        assert_eq!(
            out.actions,
            [NotifyAction::UpdateCard {
                incident: child.id()
            }],
            "{kind:?}"
        );
        let unposted = plan(
            &event(kind, &child),
            &NotifyState::default(),
            &plain(),
            start,
        );
        assert!(unposted.actions.is_empty(), "no card is posted for it");
    }
    let opened = plan(
        &event(EventKind::IncidentOpened, &child),
        &NotifyState::default(),
        &plain(),
        start,
    );
    assert!(opened.actions.is_empty());
}

#[test]
fn a_question_still_reaches_a_person() {
    let start = ts("2026-12-05T06:30:00Z");
    let (child, _) = following(start);
    let asked = EventKind::QuestionAsked {
        text: "Is the driver pinned?".to_owned(),
    };
    let out = plan(&event(asked, &child), &posted(start), &plain(), start);
    assert!(matches!(
        out.actions[..],
        [NotifyAction::ThreadReply { .. }]
    ));
}

#[test]
fn linking_drops_a_finding_held_for_quiet_hours() {
    let night = ts("2026-12-05T21:30:00Z");
    let settings = quiet((22, 0), (7, 0), sofia());
    let plex = open(Severity::Warning, night);
    let held = plan(
        &event(EventKind::IncidentOpened, &plex),
        &NotifyState::default(),
        &settings,
        night,
    );
    assert!(held.state.is_held());
    let (mut child, parent) = (plex, IncidentId::new());
    assert!(child.follow(parent, LinkVia::Owner, night));
    let linked = EventKind::IncidentLinked {
        parent,
        parent_title: "nvidia-cdi-refresh.service failed".to_owned(),
        relation: None,
    };
    let out = plan(&event(linked, &child), &held.state, &settings, night);
    assert!(out.actions.is_empty());
    assert!(!out.state.is_held(), "its cause is released, not it");
}

#[test]
fn the_cause_names_who_follows_it_and_nobody_reminds_of_the_follower() {
    let start = ts("2026-12-05T06:30:00Z");
    let gpu = open(Severity::Warning, start);
    let affects = EventKind::IncidentAffects {
        child: IncidentId::new(),
        child_title: "plexmediaserver.service failed".to_owned(),
    };
    let out = plan(&event(affects, &gpu), &posted(start), &plain(), start);
    assert_eq!(
        out.actions,
        [
            NotifyAction::ThreadReply {
                incident: gpu.id(),
                text: "Also affected: plexmediaserver.service failed".to_owned(),
            },
            NotifyAction::UpdateCard { incident: gpu.id() },
        ]
    );
    let (child, _) = following(start);
    let day_later = start + SignedDuration::from_hours(25);
    let reminded = tick(&[(child, posted(start))], &plain(), day_later);
    assert!(reminded.actions.is_empty());
}

#[test]
fn an_incident_that_outlives_its_cause_says_so_under_its_card() {
    let start = ts("2026-12-05T06:30:00Z");
    let plex = open(Severity::Warning, start);
    let outlived = EventKind::IncidentOutlivedCause {
        parent: IncidentId::new(),
        parent_title: "nvidia-cdi-refresh.service failed".to_owned(),
    };
    let out = plan(
        &event(outlived.clone(), &plex),
        &posted(start),
        &plain(),
        start,
    );
    assert!(matches!(
        &out.actions[..],
        [NotifyAction::ThreadReply { text, .. }, NotifyAction::UpdateCard { .. }]
            if text == "Still failing after its cause resolved: nvidia-cdi-refresh.service failed"
    ));
    let first = plan(
        &event(outlived, &plex),
        &NotifyState::default(),
        &plain(),
        start,
    );
    assert_eq!(
        first.actions,
        [NotifyAction::PostCard {
            incident: plex.id()
        }]
    );
}

#[test]
fn the_cards_say_who_follows_whom() {
    use domovoi_engine::cards::{CardLinks, build_card};
    let start = ts("2026-12-05T06:30:00Z");
    let (child, _) = following(start);
    let links = CardLinks {
        follows: Some("nvidia-cdi-refresh.service failed".to_owned()),
        ..CardLinks::default()
    };
    let card = build_card(&child, None, &crate::harness::host(), &links, None);
    assert_eq!(
        card.bullets[0],
        "Follows: nvidia-cdi-refresh.service failed"
    );
    let gpu = open(Severity::Warning, start);
    let links = CardLinks {
        affected: vec!["plexmediaserver.service failed".to_owned()],
        ..CardLinks::default()
    };
    let card = build_card(&gpu, None, &crate::harness::host(), &links, None);
    assert_eq!(
        card.bullets[0],
        "Also affected: plexmediaserver.service failed"
    );
    assert!(card.validate().is_ok());
}

#[test]
fn an_unlinked_incident_says_so_or_gets_its_first_card() {
    let start = ts("2026-12-05T06:30:00Z");
    let child = open(Severity::Warning, start);
    let kind = EventKind::IncidentUnlinked {
        parent: IncidentId::new(),
        proposal: false,
    };
    let out = plan(
        &event(kind.clone(), &child),
        &posted(start),
        &plain(),
        start,
    );
    assert_eq!(
        out.actions,
        [
            NotifyAction::ThreadReply {
                incident: child.id(),
                text: "Unlinked: this is its own problem again".to_owned(),
            },
            NotifyAction::UpdateCard {
                incident: child.id()
            },
        ]
    );
    let first = plan(
        &event(kind, &child),
        &NotifyState::default(),
        &plain(),
        start,
    );
    assert!(
        first
            .actions
            .iter()
            .any(|a| matches!(a, NotifyAction::PostCard { .. })),
        "{:?}",
        first.actions
    );
}

#[test]
fn a_turned_down_proposal_only_changes_the_card() {
    let start = ts("2026-12-05T06:30:00Z");
    let child = open(Severity::Warning, start);
    let kind = EventKind::IncidentUnlinked {
        parent: IncidentId::new(),
        proposal: true,
    };
    let out = plan(&event(kind, &child), &posted(start), &plain(), start);
    assert_eq!(
        out.actions,
        [NotifyAction::UpdateCard {
            incident: child.id()
        }]
    );
}
