//! Read-only access to the audit log with its hash-chain fields, for the audit page.

use async_trait::async_trait;
use jiff::Timestamp;

use super::{AuditEvent, AuditFilter, Page, Paged, StoreError};
use crate::audit_chain::{AuditAnchor, ChainRow, Hash, VerifyReport, VerifyScope};

/// Who did something, by the form of the audit actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorClass {
    /// The signed-in person: `user:<id>`.
    Person,
    /// The person through a chat platform: `chat:<platform>:<user>`.
    Chat,
    /// Domovoi itself: every other actor (`system:…`, `hub:…`, `agent:…`).
    Domovoi,
}

impl ActorClass {
    /// Whether `actor` is of this class.
    #[must_use]
    pub fn matches(self, actor: &str) -> bool {
        let person = actor.starts_with("user:");
        let chat = actor.starts_with("chat:");
        match self {
            Self::Person => person,
            Self::Chat => chat,
            Self::Domovoi => !person && !chat,
        }
    }
}

/// Which audit rows a listing returns: the event filters of `AuditLog::list` plus the audit
/// page's own. Set fields must all match; the default returns everything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuditRowFilter {
    /// The event filters shared with `AuditLog::list`.
    pub events: AuditFilter,
    /// Only kinds in this group: the kind itself or any kind under `<group>.`.
    pub kind_group: Option<String>,
    /// Only rows whose actor is of this class.
    pub who: Option<ActorClass>,
    /// Only rows before this instant.
    pub until: Option<Timestamp>,
    /// Only rows about this host id: its `host:<id>` subject, the id in the detail, or (where
    /// the store knows executions) an operation that ran a step on it.
    pub host: Option<String>,
    /// Only rows whose kind, subject or detail contains this text, ignoring ASCII case.
    pub text: Option<String>,
}

impl AuditRowFilter {
    /// Whether `event` passes the filters a store can judge from the event alone: everything
    /// except the operation side of `host`.
    #[must_use]
    pub fn matches_event(&self, event: &AuditEvent) -> bool {
        let e = &self.events;
        let detail = event.detail.to_string();
        e.actor.as_ref().is_none_or(|a| *a == event.actor)
            && e.kind.as_ref().is_none_or(|k| *k == event.kind)
            && e.subject.as_ref().is_none_or(|s| *s == event.subject)
            && e.since.is_none_or(|t| event.at >= t)
            && self.until.is_none_or(|t| event.at < t)
            && self
                .kind_group
                .as_ref()
                .is_none_or(|g| in_group(&event.kind, g))
            && self.who.is_none_or(|w| w.matches(&event.actor))
            && self
                .host
                .as_ref()
                .is_none_or(|h| event.subject == format!("host:{h}") || detail.contains(h.as_str()))
            && self.text.as_ref().is_none_or(|t| {
                let t = t.to_ascii_lowercase();
                [event.kind.as_str(), event.subject.as_str(), detail.as_str()]
                    .iter()
                    .any(|f| f.to_ascii_lowercase().contains(&t))
            })
    }
}

/// Whether `kind` is `group` or lies under `group.`.
#[must_use]
pub fn in_group(kind: &str, group: &str) -> bool {
    kind.strip_prefix(group)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// Read-only access to the audit log with its hash-chain fields, for the audit page. Nothing
/// here writes.
#[async_trait]
pub trait AuditInspect: Send + Sync {
    /// One page of rows matching `filter`, highest sequence number first, with `prev_hash` and
    /// `hash`.
    async fn rows(
        &self,
        filter: &AuditRowFilter,
        page: &Page,
    ) -> Result<Paged<ChainRow>, StoreError>;
    /// The chain's anchor; `None` only if the store was not opened through
    /// `Store::open`.
    async fn anchor(&self) -> Result<Option<AuditAnchor>, StoreError>;
    /// The newest row's sequence number and hash, `None` before the first row.
    async fn head(&self) -> Result<Option<(u64, Hash)>, StoreError>;
    /// Verifies the history as `Store::verify_audit` does; an unreadable or edited anchor is an
    /// error, never a pass.
    async fn verify(&self, scope: VerifyScope) -> Result<VerifyReport, StoreError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(second).expect("timestamp")
    }

    fn event(actor: &str, kind: &str, subject: &str, detail: Value) -> AuditEvent {
        AuditEvent {
            at: at(100),
            actor: actor.to_owned(),
            kind: kind.to_owned(),
            subject: subject.to_owned(),
            detail,
        }
    }

    #[test]
    fn kind_groups_match_whole_segments() {
        assert!(in_group("knowledge.fact.asserted", "knowledge"));
        assert!(in_group("knowledge.fact.asserted", "knowledge.fact"));
        assert!(in_group("policy", "policy"));
        assert!(!in_group("policyx.saved", "policy"));
    }

    #[test]
    fn actor_classes_split_every_actor() {
        assert!(ActorClass::Person.matches("user:1"));
        assert!(ActorClass::Chat.matches("chat:discord:9"));
        for a in ["system:backups", "hub:known-condition", "agent:first-run"] {
            assert!(ActorClass::Domovoi.matches(a));
            assert!(!ActorClass::Person.matches(a));
            assert!(!ActorClass::Chat.matches(a));
        }
    }

    #[test]
    fn row_filter_judges_host_text_and_time() {
        let e = event(
            "user:1",
            "package.installed",
            "package:p",
            json!({"host": "h1", "package": "Nginx"}),
        );
        let host = |h: &str| AuditRowFilter {
            host: Some(h.to_owned()),
            ..AuditRowFilter::default()
        };
        assert!(host("h1").matches_event(&e));
        assert!(!host("h2").matches_event(&e));
        let by_subject = event("system:x", "host.icon_set", "host:h2", Value::Null);
        assert!(host("h2").matches_event(&by_subject));
        let text = AuditRowFilter {
            text: Some("nGINX".to_owned()),
            ..AuditRowFilter::default()
        };
        assert!(text.matches_event(&e));
        let until = |s| AuditRowFilter {
            until: Some(at(s)),
            ..AuditRowFilter::default()
        };
        assert!(!until(100).matches_event(&e));
        assert!(until(101).matches_event(&e));
    }
}
