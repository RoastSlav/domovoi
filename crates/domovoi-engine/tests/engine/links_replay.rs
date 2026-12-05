//! The GPU outage again, with Plex failing far enough from the GPU unit that no burst gathers
//! them: once the owner has said Plex depends on the GPU helper unit, Plex follows it quietly,
//! whichever fails first.

use domovoi_core::knowledge::{FactSource, KnowledgeStatus, Relation, RelationKind, SubjectRef};
use domovoi_core::{Actor, HostId, RelationId, Severity, UserId};
use domovoi_engine::manager::Command;
use domovoi_engine::notify::NotifySettings;
use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::harness::Sim;
use crate::outage_replay::{Chat, Feed, Spec, hub_policy};

fn depends_on(host: HostId) -> Relation {
    let unit = |name: &str| SubjectRef::Unit {
        host,
        name: name.to_owned(),
    };
    Relation {
        id: RelationId::new(),
        from: Some(unit("plexmediaserver.service")),
        kind: RelationKind::DependsOn,
        to: Some(unit("nvidia-cdi-refresh.service")),
        source: FactSource::User,
        status: KnowledgeStatus::Current,
        observed_at: Timestamp::UNIX_EPOCH,
        evidence: None,
        actor: Actor::User(UserId::new()),
        created_at: Timestamp::UNIX_EPOCH,
        retracted_at: None,
        retracted_by: None,
        content_purged_at: None,
    }
}

/// When each unit fails and recovers, in seconds from the start.
struct Timing {
    gpu: (i64, i64),
    plex: (i64, i64),
}

fn replay(name: &str, timing: &Timing, known: bool) -> Chat {
    let feed = Feed {
        host: HostId::new(),
    };
    let mut sim = Sim::new(hub_policy());
    if known {
        sim.state.relations.push(depends_on(feed.host));
    }
    let settings = NotifySettings::new(TimeZone::UTC);
    let mut chat = Chat::default();
    let gpu = Spec::agent(
        "unit.failed",
        "nvidia-cdi-refresh.service",
        "nvidia-cdi-refresh.service failed",
        Severity::Warning,
    );
    let plex = Spec::agent(
        "unit.failed",
        "plexmediaserver.service",
        "plexmediaserver.service failed",
        Severity::Warning,
    );
    let end = timing.gpu.1.max(timing.plex.1) + 1800;
    for secs in (20..=end).step_by(60) {
        let mut batch = Vec::new();
        for (spec, (from, until)) in [(&gpu, timing.gpu), (&plex, timing.plex)] {
            if secs >= from {
                batch.push(feed.signal(spec, secs, secs < until));
            }
        }
        if !batch.is_empty() {
            let decision = sim.run(Command::Ingest(batch), secs);
            chat.deliver(&decision, &settings, secs);
        }
        if (secs - 20) % 1800 == 0 {
            chat.tick(&sim, &settings, secs);
        }
    }
    chat.print(name);
    chat
}

fn lines(chat: &Chat, text: &str) -> usize {
    chat.transcript.iter().filter(|l| l.contains(text)).count()
}

const SEVEN_HOURS: i64 = 7 * 3600;

#[test]
fn plex_failing_first_follows_the_gpu_unit_once_that_fails() {
    let timing = Timing {
        plex: (0, SEVEN_HOURS + 60),
        gpu: (20 * 60, SEVEN_HOURS),
    };
    let before = replay(
        "Plex first, GPU 20 minutes later, nothing known",
        &timing,
        false,
    );
    let chat = replay(
        "Plex first, GPU 20 minutes later, Plex depends on GPU",
        &timing,
        true,
    );
    assert_eq!(before.cards, 2);
    assert_eq!(lines(&before, "Resolved after"), 2);
    assert_eq!(chat.cards, 2, "Plex's card was out already");
    assert_eq!(
        lines(&chat, "Also affected: plexmediaserver.service failed"),
        1
    );
    assert_eq!(
        lines(&chat, "Resolved after"),
        1,
        "only the cause says it is over"
    );
    assert_eq!(chat.replies, 2, "{:#?}", chat.transcript);
}

#[test]
fn plex_failing_after_the_gpu_unit_never_gets_a_card() {
    let timing = Timing {
        gpu: (0, SEVEN_HOURS),
        plex: (25 * 60, SEVEN_HOURS + 60),
    };
    let chat = replay(
        "GPU first, Plex 25 minutes later, Plex depends on GPU",
        &timing,
        true,
    );
    assert_eq!(chat.cards, 1, "{:#?}", chat.transcript);
    assert_eq!(lines(&chat, "Also affected"), 1);
    assert_eq!(chat.replies, 2, "{:#?}", chat.transcript);
}

#[test]
fn plex_still_failing_after_the_gpu_unit_recovers_speaks_once() {
    let timing = Timing {
        gpu: (0, 3600),
        plex: (25 * 60, SEVEN_HOURS),
    };
    let chat = replay("GPU fixed after an hour, Plex keeps failing", &timing, true);
    assert_eq!(lines(&chat, "Still failing after its cause resolved"), 0);
    assert_eq!(
        chat.cards, 2,
        "Plex gets its card when it outlives its cause"
    );
    assert_eq!(lines(&chat, "Resolved after"), 2);
}
