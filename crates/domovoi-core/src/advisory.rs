//! Advisories: low-priority hygiene findings that appear in the digest and never notify.

use jiff::Timestamp;

use crate::id::{AdvisoryId, HostId};

/// The kind of hygiene finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdvisoryKind {
    /// An agent stopped sending heartbeats.
    HeartbeatMissing,
    /// Triage keeps failing and falls back to raw cards.
    TriageDegraded,
    /// A container runs an old image.
    StaleImage,
    /// A compose stack has no source copy.
    StackWithoutSource,
    /// A secret was marked as exposed.
    SecretExposed,
    /// A baseline entry expired because it was not seen.
    BaselineEntryExpired,
    /// An agent runs an older version than the hub.
    AgentOutdated,
    /// A chat gateway or notifier could not accept a delivery after every retry.
    DeliveryFailed,
    /// Secrets saved in the web UI could not be decrypted (the key file is missing or
    /// different), so those settings are off until they are entered again.
    StoredSecretUnreadable,
    /// Saved settings could not be applied; the hub went back to the previous ones.
    SettingsApplyFailed,
    /// The nightly backup failed or did not verify; the newest good backup is older than
    /// expected.
    BackupFailed,
    /// A background effect failed permanently and was dead-lettered.
    EffectDead,
    /// A chat gateway is not connected: it is retrying after a transport error, or it
    /// closed for good (bad token, missing intent) and needs a person.
    ChatGatewayDown,
    /// The firewall self-test found a leak or could not settle, so the helper's firewall
    /// actions stay off on that host.
    FirewallSelftestFailed,
    /// The web address is not set, so links in cards and summaries point at the hub's own
    /// loopback address, which nobody else can open.
    PublicUrlUnset,
    /// An agent that lost its local state started over and its listeners were accepted as
    /// known conditions again; a person should look at what was accepted.
    HostRebaselined,
    /// A webhook refused requests with 429 because its rate limit was spent, so senders that
    /// do not retry lost those alerts.
    WebhookRateLimited,
    /// An agent's spool was full while the hub was unreachable and it dropped signals.
    SpoolDropped,
    /// A check opened and cleared again and again without ever staying failed long enough
    /// to be confirmed, so no alert went out for it.
    Flapping,
}

/// One hygiene finding.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Advisory {
    /// Unique id.
    pub id: AdvisoryId,
    /// What kind of finding.
    pub kind: AdvisoryKind,
    /// The host it is about, if any.
    pub host: Option<HostId>,
    /// One-line title.
    pub title: String,
    /// What to do about it.
    pub detail: String,
    /// When it was raised.
    pub created_at: Timestamp,
    /// When it cleared.
    pub resolved_at: Option<Timestamp>,
}
