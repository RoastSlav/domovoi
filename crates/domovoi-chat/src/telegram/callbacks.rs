//! Button callback data. Telegram allows 64 bytes, which holds an incident id and a verb but
//! not an approval's token. The plain buttons are therefore stateless, and an approval or
//! denial is a short id the gateway maps back to the button it was made for.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use domovoi_core::{CardButton, IncidentId};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// The longest callback data Telegram accepts, in bytes.
pub const MAX_DATA: usize = 64;

/// The most approval buttons remembered. Older ones answer "expired".
pub const REMEMBERED: usize = 1024;

/// How many bytes of the hash an approval id keeps.
const ID_BYTES: usize = 6;

fn incident_text(incident: IncidentId) -> String {
    URL_SAFE_NO_PAD.encode(incident.as_uuid().as_bytes())
}

fn incident_of(text: &str) -> Option<IncidentId> {
    let bytes = URL_SAFE_NO_PAD.decode(text).ok()?;
    Uuid::from_slice(&bytes).ok().map(IncidentId::from_uuid)
}

#[derive(Default)]
struct Remembered {
    buttons: BTreeMap<String, (IncidentId, CardButton)>,
    order: VecDeque<String>,
}

/// Makes callback data for card buttons and reads it back.
#[derive(Default)]
pub struct Callbacks {
    remembered: Mutex<Remembered>,
}

impl std::fmt::Debug for Callbacks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Callbacks").finish_non_exhaustive()
    }
}

impl Callbacks {
    /// The callback data of `button` on `incident`'s card, or `None` for a link button. An
    /// approval or denial is remembered so a press can be turned back into the button; the
    /// same button always gets the same data, so redrawing a card keeps old presses valid.
    #[must_use]
    pub fn data(&self, incident: IncidentId, button: &CardButton) -> Option<String> {
        let inc = incident_text(incident);
        let data = match button {
            CardButton::Ack => format!("k:{inc}"),
            CardButton::Mute1h => format!("m:{inc}"),
            CardButton::Unmute => format!("u:{inc}"),
            CardButton::Details => format!("d:{inc}"),
            CardButton::ConfirmLink => format!("l:{inc}"),
            CardButton::NotRelated => format!("x:{inc}"),
            CardButton::Approve { .. } => format!("a:{}", self.remember(incident, button)?),
            CardButton::Deny { .. } => format!("n:{}", self.remember(incident, button)?),
            CardButton::OpenInWeb { .. } => return None,
        };
        (data.len() <= MAX_DATA).then_some(data)
    }

    fn remember(&self, incident: IncidentId, button: &CardButton) -> Option<String> {
        let mut hash = Sha256::new();
        hash.update(incident.as_uuid().as_bytes());
        hash.update(serde_json::to_vec(button).ok()?);
        let digest = hash.finalize();
        let id = URL_SAFE_NO_PAD.encode(&digest[..ID_BYTES]);
        let mut remembered = self
            .remembered
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !remembered.buttons.contains_key(&id) {
            if remembered.order.len() >= REMEMBERED
                && let Some(oldest) = remembered.order.pop_front()
            {
                remembered.buttons.remove(&oldest);
            }
            remembered.order.push_back(id.clone());
            remembered
                .buttons
                .insert(id.clone(), (incident, button.clone()));
        }
        Some(id)
    }

    /// The incident and button `data` stands for. `None` for anything not made here, and for
    /// an approval the gateway no longer remembers (the hub restarted since the card was
    /// drawn).
    #[must_use]
    pub fn resolve(&self, data: &str) -> Option<(IncidentId, CardButton)> {
        let (verb, rest) = data.split_once(':')?;
        let plain = |button| incident_of(rest).map(|incident| (incident, button));
        match verb {
            "k" => plain(CardButton::Ack),
            "m" => plain(CardButton::Mute1h),
            "u" => plain(CardButton::Unmute),
            "d" => plain(CardButton::Details),
            "l" => plain(CardButton::ConfirmLink),
            "x" => plain(CardButton::NotRelated),
            "a" | "n" => {
                let found = self
                    .remembered
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .buttons
                    .get(rest)
                    .cloned()?;
                let right_verb = matches!(
                    (&found.1, verb),
                    (CardButton::Approve { .. }, "a") | (CardButton::Deny { .. }, "n")
                );
                right_verb.then_some(found)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use domovoi_core::ExecutionId;

    use super::*;

    fn approve(execution: ExecutionId) -> CardButton {
        CardButton::Approve {
            execution,
            token: "ab".repeat(32),
            plan_prefix: Some("01ffab".to_owned()),
        }
    }

    #[test]
    fn every_button_fits_telegrams_limit_and_round_trips() {
        let callbacks = Callbacks::default();
        let incident = IncidentId::new();
        let execution = ExecutionId::new();
        let buttons = [
            CardButton::Ack,
            CardButton::Mute1h,
            CardButton::Unmute,
            CardButton::Details,
            CardButton::ConfirmLink,
            CardButton::NotRelated,
            approve(execution),
            CardButton::Deny {
                execution,
                token: "cd".repeat(32),
            },
        ];
        for button in buttons {
            let data = callbacks.data(incident, &button).unwrap();
            assert!(data.len() <= MAX_DATA, "{data} is {} bytes", data.len());
            assert_eq!(callbacks.resolve(&data), Some((incident, button)));
        }
        assert_eq!(
            callbacks.data(incident, &CardButton::OpenInWeb { execution }),
            None
        );
    }

    #[test]
    fn the_same_approval_keeps_its_data_when_the_card_is_redrawn() {
        let callbacks = Callbacks::default();
        let incident = IncidentId::new();
        let button = approve(ExecutionId::new());
        assert_eq!(
            callbacks.data(incident, &button),
            callbacks.data(incident, &button)
        );
    }

    #[test]
    fn approval_data_is_opaque_and_never_carries_the_token() {
        let callbacks = Callbacks::default();
        let data = callbacks
            .data(IncidentId::new(), &approve(ExecutionId::new()))
            .unwrap();
        assert!(!data.contains("abab"), "{data}");
        assert_eq!(data.len(), 10);
    }

    #[test]
    fn unknown_forged_and_forgotten_data_resolves_to_nothing() {
        let callbacks = Callbacks::default();
        let incident = IncidentId::new();
        let button = approve(ExecutionId::new());
        let data = callbacks.data(incident, &button).unwrap();
        let id = data.strip_prefix("a:").unwrap();
        for bad in [
            "",
            "x",
            "z:abc",
            "a:",
            "a:zzzzzzzz",
            "k:not-base64!",
            &format!("n:{id}"),
        ] {
            assert_eq!(callbacks.resolve(bad), None, "{bad:?}");
        }
        let restarted = Callbacks::default();
        assert_eq!(
            restarted.resolve(&data),
            None,
            "a new process forgets approvals"
        );
    }

    #[test]
    fn only_the_newest_approvals_are_remembered() {
        let callbacks = Callbacks::default();
        let incident = IncidentId::new();
        let first = callbacks
            .data(incident, &approve(ExecutionId::new()))
            .unwrap();
        for _ in 0..REMEMBERED {
            callbacks
                .data(incident, &approve(ExecutionId::new()))
                .unwrap();
        }
        assert_eq!(callbacks.resolve(&first), None);
    }
}
