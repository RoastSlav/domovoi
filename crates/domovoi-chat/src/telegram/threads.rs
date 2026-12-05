//! What the gateway remembers about messages and threads: which incident a message belongs
//! to, and which thread a card already has. It lives in memory; what a restart forgets can be
//! read again from the card's title link (see [`super::updates`]).

use std::collections::BTreeMap;
use std::sync::Mutex;

use domovoi_core::IncidentId;
use domovoi_core::ports::ThreadRef;

use super::gateway::PLATFORM;

/// The most entries each table keeps; the oldest go first.
pub const REMEMBERED: usize = 2048;

/// A thread reference's id says which kind of thread it is.
const TOPIC: &str = "topic:";
const REPLY: &str = "reply:";

/// Where a thread's messages go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A forum topic, by its `message_thread_id`.
    Topic(i64),
    /// Replies to this message.
    Reply(i64),
}

impl Target {
    /// The thread reference for this target.
    #[must_use]
    pub fn thread_ref(self) -> ThreadRef {
        let id = match self {
            Self::Topic(id) => format!("{TOPIC}{id}"),
            Self::Reply(id) => format!("{REPLY}{id}"),
        };
        ThreadRef {
            platform: PLATFORM.to_owned(),
            id,
        }
    }

    /// The target `thread` stands for, if it is one of ours.
    #[must_use]
    pub fn of(thread: &ThreadRef) -> Option<Self> {
        if thread.platform != PLATFORM {
            return None;
        }
        if let Some(id) = thread.id.strip_prefix(TOPIC) {
            return id.parse().ok().map(Self::Topic);
        }
        thread.id.strip_prefix(REPLY)?.parse().ok().map(Self::Reply)
    }
}

#[derive(Default)]
struct Tables {
    /// Messages the bot sent, by id: the card, and each reply in a thread.
    messages: BTreeMap<i64, IncidentId>,
    /// Forum topics opened for incidents, by `message_thread_id`.
    topics: BTreeMap<i64, IncidentId>,
    /// The thread each card already has, by the card's message id.
    threads: BTreeMap<i64, Target>,
    /// Whether the chat is a forum supergroup, once asked.
    forum: Option<bool>,
}

fn remember<V>(table: &mut BTreeMap<i64, V>, key: i64, value: V) {
    if table.len() >= REMEMBERED && !table.contains_key(&key) {
        table.pop_first();
    }
    table.insert(key, value);
}

/// The gateway's memory of cards and threads.
#[derive(Default)]
pub struct Threads {
    tables: Mutex<Tables>,
}

impl Threads {
    fn tables(&self) -> std::sync::MutexGuard<'_, Tables> {
        self.tables
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Notes that message `id` was sent for `incident`.
    pub fn message(&self, id: i64, incident: IncidentId) {
        remember(&mut self.tables().messages, id, incident);
    }

    /// The incident message `id` was sent for.
    #[must_use]
    pub fn incident_of_message(&self, id: i64) -> Option<IncidentId> {
        self.tables().messages.get(&id).copied()
    }

    /// The incident forum topic `id` was opened for.
    #[must_use]
    pub fn incident_of_topic(&self, id: i64) -> Option<IncidentId> {
        self.tables().topics.get(&id).copied()
    }

    /// The incident `target` belongs to.
    #[must_use]
    pub fn incident_of(&self, target: Target) -> Option<IncidentId> {
        match target {
            Target::Topic(id) => self.incident_of_topic(id),
            Target::Reply(id) => self.incident_of_message(id),
        }
    }

    /// The thread the card `card` already has.
    #[must_use]
    pub fn thread_of(&self, card: i64) -> Option<Target> {
        self.tables().threads.get(&card).copied()
    }

    /// Records the thread opened on `card`.
    pub fn opened(&self, card: i64, target: Target, incident: Option<IncidentId>) {
        let mut tables = self.tables();
        remember(&mut tables.threads, card, target);
        if let (Target::Topic(id), Some(incident)) = (target, incident) {
            remember(&mut tables.topics, id, incident);
        }
    }

    /// Whether the chat is a forum, if already known.
    #[must_use]
    pub fn forum(&self) -> Option<bool> {
        self.tables().forum
    }

    /// Records whether the chat is a forum.
    pub fn set_forum(&self, forum: bool) {
        self.tables().forum = Some(forum);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_refs_round_trip_and_foreign_ones_are_refused() {
        for target in [Target::Topic(7), Target::Reply(99)] {
            assert_eq!(Target::of(&target.thread_ref()), Some(target));
        }
        let foreign = ThreadRef {
            platform: "discord".to_owned(),
            id: "topic:7".to_owned(),
        };
        assert_eq!(Target::of(&foreign), None);
        let bare = ThreadRef {
            platform: PLATFORM.to_owned(),
            id: "7".to_owned(),
        };
        assert_eq!(Target::of(&bare), None);
    }

    #[test]
    fn a_card_remembers_its_thread_and_a_topic_its_incident() {
        let threads = Threads::default();
        let incident = IncidentId::new();
        threads.message(10, incident);
        assert_eq!(threads.incident_of_message(10), Some(incident));
        threads.opened(10, Target::Topic(55), Some(incident));
        assert_eq!(threads.thread_of(10), Some(Target::Topic(55)));
        assert_eq!(threads.incident_of(Target::Topic(55)), Some(incident));
        assert_eq!(threads.thread_of(11), None);
    }

    #[test]
    fn the_oldest_entries_are_dropped_first() {
        let threads = Threads::default();
        let incident = IncidentId::new();
        for id in 0..=i64::try_from(REMEMBERED).unwrap() {
            threads.message(id, incident);
        }
        assert_eq!(threads.incident_of_message(0), None);
        assert_eq!(threads.incident_of_message(1), Some(incident));
    }
}
