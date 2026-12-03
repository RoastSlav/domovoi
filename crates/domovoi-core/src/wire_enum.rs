//! A fieldless enum with one stable text name per variant, for wire and storage vocabularies.

/// Defines an enum whose variants map one-to-one to text, with `as_str` and `parse`.
///
/// Attributes, derives included, are written by the caller. Each name is written once, so
/// `as_str` and `parse` cannot drift apart.
macro_rules! wire_enum {
    (
        $(#[$meta:meta])*
        $name:ident { $($(#[$vmeta:meta])* $variant:ident => $text:literal),+ $(,)? }
    ) => {
        $(#[$meta])*
        pub enum $name { $($(#[$vmeta])* $variant),+ }

        impl $name {
            /// Every variant, in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// Stable wire and storage name.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }

            /// Reads [`Self::as_str`] back; `None` for anything else.
            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

pub(crate) use wire_enum;

#[cfg(test)]
mod tests {
    use crate::ports::uow::{EffectKind, EffectStatus, JournalKind};

    #[test]
    fn stored_kind_and_status_names_stay_the_same_and_read_back() {
        let journal: Vec<&str> = JournalKind::ALL.iter().map(|k| k.as_str()).collect();
        assert_eq!(
            journal,
            [
                "incident.timeline",
                "action.transition",
                "operation.created",
                "operation.status",
                "operation.step_created",
                "operation.step_started",
                "operation.step_finished",
                "operation.execution",
                "incident.folded",
                "policy.published",
                "fact.changed",
                "relation.changed",
                "entity.changed",
                "operation.summary",
                "conversation.created",
                "conversation.message",
                "conversation.updated",
                "conversation.deleted",
                "install.target",
                "containment.phase",
            ]
        );
        let effects: Vec<&str> = EffectKind::ALL.iter().map(|k| k.as_str()).collect();
        assert_eq!(
            effects,
            [
                "build_context",
                "call_model",
                "collect_evidence",
                "evaluate_policy",
                "issue_permit",
                "dispatch",
                "reconcile",
                "verify",
                "notify",
                "wake",
                "draft_summary",
                "draft_resolution",
            ]
        );
        let statuses: Vec<&str> = EffectStatus::ALL.iter().map(|s| s.as_str()).collect();
        assert_eq!(
            statuses,
            ["pending", "claimed", "done", "dead", "cancelled"]
        );
        for kind in JournalKind::ALL {
            assert_eq!(JournalKind::parse(kind.as_str()), Some(*kind));
        }
        for kind in EffectKind::ALL {
            assert_eq!(EffectKind::parse(kind.as_str()), Some(*kind));
        }
        for status in EffectStatus::ALL {
            assert_eq!(EffectStatus::parse(status.as_str()), Some(*status));
        }
        assert_eq!(JournalKind::parse("incident"), None);
        assert_eq!(EffectStatus::parse("Pending"), None);
    }
}
