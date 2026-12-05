//! What an incident is about, as subjects of the knowledge graph, so a relation between two
//! subjects can link the incidents about them.

use super::state::Incident;
use crate::id::HostId;
use crate::knowledge::SubjectRef;
use crate::signal::{CheckKey, TargetKey};

/// The subject a check about `target` on `host` is about: a systemd unit for `unit.*` checks,
/// a container for `container.*` checks, and nothing otherwise. A whole host is never one:
/// it is too broad to say one problem caused another.
#[must_use]
pub fn subject_of(
    host: HostId,
    check: &CheckKey,
    target: Option<&TargetKey>,
) -> Option<SubjectRef> {
    let name = target?.as_str().to_owned();
    let family = check
        .as_str()
        .split_once('.')
        .map_or("", |(family, _)| family);
    match family {
        "unit" => Some(SubjectRef::Unit { host, name }),
        "container" => Some(SubjectRef::Container { host, name }),
        _ => None,
    }
}

impl Incident {
    /// Every subject this incident is about: its own target's, then each described member's,
    /// without repeats.
    #[must_use]
    pub fn subjects(&self) -> Vec<SubjectRef> {
        let own = subject_of(self.host, &self.check, self.target.as_ref());
        let members = self
            .members
            .keys()
            .filter_map(|fp| self.member_targets.get(fp))
            .filter_map(|(check, target)| subject_of(self.host, check, target.as_ref()));
        let mut subjects: Vec<SubjectRef> = Vec::new();
        for subject in own.into_iter().chain(members) {
            if !subjects.contains(&subject) {
                subjects.push(subject);
            }
        }
        subjects
    }
}
