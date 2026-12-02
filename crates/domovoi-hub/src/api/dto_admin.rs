//! What the API returns for auth, hosts, skills, notes, settings, advisories, the digest
//! and events.

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

/// The logged-in user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct UserDto {
    /// User id.
    pub id: String,
    /// Login name.
    pub username: String,
}

/// The current session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct SessionDto {
    /// Who is logged in.
    pub user: UserDto,
    /// Send as `X-CSRF-Token` on every `POST`, `PUT`, `PATCH` and `DELETE`.
    pub csrf_token: String,
}

/// Logging in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, ToSchema)]
pub struct LoginRequest {
    /// Login name.
    pub username: String,
    /// Password.
    pub password: String,
}

/// Creating the admin account on first run.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, ToSchema)]
pub struct SetupRequest {
    /// The token from the setup link the hub logged.
    pub token: String,
    /// Login name, 1 to 64 characters without spaces.
    pub username: String,
    /// Password, at least 12 characters.
    pub password: String,
}

/// A host and its agent's presence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct HostDto {
    /// Host id.
    pub id: String,
    /// Host name.
    pub name: String,
    /// `local`, `remote`, `container_agent` (a remote host whose live agent reports that it
    /// runs in a container) or `external`.
    pub kind: String,
    /// Whether the agent is connected now.
    pub connected: bool,
    /// Whether the host has an enrolled, not revoked agent. The hub loses sight of agents
    /// when it restarts, so this is what tells the UI an agent exists at all.
    pub agent_enrolled: bool,
    /// The agent's version, while connected.
    pub version: Option<String>,
    /// Since when it is connected.
    pub connected_since: Option<String>,
    /// When it was last seen, while disconnected.
    pub last_seen: Option<String>,
    /// Whether the connected agent is older than the hub.
    pub outdated: bool,
    /// `compatible`, `incompatible`, `expected_incompatible` or `unknown`.
    pub protocol_state: String,
    /// The protocol the agent last reported, such as `1.1`; absent when it never did.
    pub reported_protocol: Option<String>,
    /// The protocol this hub speaks.
    pub hub_protocol: String,
    /// The release the agent last reported; absent when it never did.
    pub reported_release: Option<String>,
    /// When this hub first rejected the agent's protocol, as RFC 3339; absent otherwise.
    pub incompatible_since: Option<String>,
    /// Incidents not yet resolved (pending, open, acked or muted), counted up to 200.
    pub open_incidents: u32,
    /// Findings of the host's first scan nobody has decided about yet; the host's review
    /// page (`GET /api/v1/hosts/{name}/first-scan`) lists them.
    pub first_scan_waiting: u32,
    /// When the host's profile was collected; absent while the hub has none, and then
    /// `GET /api/v1/hosts/{name}/profile` answers 404.
    pub profile_collected_at: Option<String>,
    /// The icon to show: the owner's choice, or else the hub's guess. One of `server`,
    /// `rack`, `nas`, `board`, `mini_pc`, `desktop`, `laptop`, `gpu`, `vm`, `container`,
    /// `cloud`, `router`, `firewall` or `media`.
    pub icon: String,
    /// The icon the owner chose; null means the hub guesses (automatic).
    pub icon_choice: Option<String>,
}

/// The body of an icon change.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, ToSchema)]
pub struct HostIconRequest {
    /// The icon to use; null returns to the automatic guess.
    pub icon: Option<String>,
}

/// One digest fact about a host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct FactDto {
    /// Stable key, for example `zfs.tank.used_pct`.
    pub key: String,
    /// Label for people.
    pub label: String,
    /// The value as text.
    pub value: String,
    /// Unit, for example `%`.
    pub unit: Option<String>,
    /// When it was observed.
    pub observed_at: String,
}

/// A host with its latest digest facts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct HostDetailDto {
    /// The host and its agent.
    pub host: HostDto,
    /// The latest value of each fact seen in the last 24 hours, sorted by key. A fact whose
    /// agent said its check no longer reports it is not here but in `retired_facts`.
    pub facts: Vec<FactDto>,
    /// Facts a check stopped reporting: the last value seen and when the agent said so. They
    /// stay searchable in the history; a new sample of the key makes it current again.
    pub retired_facts: Vec<RetiredFactDto>,
}

/// A fact its check no longer reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct RetiredFactDto {
    /// The last value the host reported.
    pub fact: FactDto,
    /// When the agent said the check no longer reports it.
    pub retired_at: String,
}

/// A file a notes import left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct SkippedFileDto {
    /// The file name as uploaded.
    pub name: String,
    /// Why it was left out.
    pub reason: String,
}

/// What a notes import did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ImportResultDto {
    /// Notes created.
    pub created: u32,
    /// Files left out.
    pub skipped: u32,
    /// Each file left out, and why.
    pub skipped_files: Vec<SkippedFileDto>,
}

/// An enrollment invite. Shown once; the token is not stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct InviteDto {
    /// The host it is for.
    pub host_id: String,
    /// The one-time enrollment token.
    pub token: String,
    /// When the token stops working.
    pub expires_at: String,
    /// The hub's certificate fingerprint the agent pins.
    pub fingerprint: String,
    /// The command to run on the host.
    pub command: String,
    /// Set when the hub address in the command is probably not reachable from other hosts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

/// The body of a revoke: the host's name typed again, as the web page asks for.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, ToSchema)]
pub struct RevokeRequest {
    /// Must equal the host name in the path.
    pub confirm: String,
}

/// Whether an agent was revoked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct RevokeDto {
    /// `false` when the host had no live agent.
    pub revoked: bool,
}

/// One declared skill parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ParamDto {
    /// Parameter name.
    pub name: String,
    /// What it means.
    pub description: String,
    /// Whether it must be given.
    pub required: bool,
    /// The type and its limits as JSON, for example `{"type":"integer","min":1,"max":10}`.
    pub kind: serde_json::Value,
}

/// How the hub checks that a write skill worked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct VerifyDto {
    /// Whether the hub re-runs the originating check.
    pub recheck: bool,
    /// How long to wait before re-running it, in seconds.
    pub delay_secs: i64,
}

/// A skill on a host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct SkillDto {
    /// Skill name.
    pub name: String,
    /// What it does.
    pub description: String,
    /// `read`, `write` or `destructive`.
    pub risk: String,
    /// Declared parameters.
    pub params: Vec<ParamDto>,
    /// Checks it is relevant to.
    pub applies_to: Vec<String>,
    /// How long one run may take, in seconds.
    pub timeout_secs: i64,
    /// Hash of the full manifest the agent has, as hex.
    pub manifest_hash: String,
    /// How the hub verifies a write skill, when it declares one.
    pub verify: Option<VerifyDto>,
    /// The skill folder's README.md, at most 8 KiB; absent when there is none.
    pub readme: Option<String>,
    /// Whether the hub may run and suggest this skill on the host and it can really run
    /// there: the owner's switch and `available` both hold.
    pub enabled: bool,
    /// Whether the host can run it now. `false` with a reason when, for example, the agent has
    /// no skill runner or the skill belongs to a stored package nobody enabled.
    pub available: bool,
    /// Why it cannot run, in words; absent when it can.
    pub unavailable_reason: Option<String>,
    /// The package it came from; absent for the owner's own skills.
    pub package: Option<String>,
    /// The version of that package.
    pub package_version: Option<String>,
    /// Whether a person enabled that package, as its agent says now or said when it was
    /// last connected; absent for the owner's own skills.
    pub package_enabled: Option<bool>,
}

/// A note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct NoteDto {
    /// Note id.
    pub id: String,
    /// The host it is about, by id; absent for global notes.
    pub host_id: Option<String>,
    /// Title.
    pub title: String,
    /// Body in Markdown.
    pub body_markdown: String,
    /// Tags.
    pub tags: Vec<String>,
    /// When it last changed.
    pub updated_at: String,
}

/// Creating or replacing a note.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, ToSchema)]
pub struct NoteInput {
    /// The host it is about, by name; absent for a global note.
    pub host: Option<String>,
    /// Title, 1 to 200 characters.
    pub title: String,
    /// Body in Markdown, at most 256 KiB.
    pub body_markdown: String,
    /// Tags.
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Which notes to list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct NoteListQuery {
    /// Only notes about this host, by name; absent for global notes.
    pub host: Option<String>,
}

/// A note search.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct NoteSearchQuery {
    /// Words to look for.
    pub q: String,
    /// Also search this host's notes, by name.
    pub host: Option<String>,
}

/// One search hit.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct NoteHitDto {
    /// The note.
    pub note: NoteDto,
    /// The matching text.
    pub snippet: String,
    /// Relevance; higher is better.
    pub score: f64,
}

/// An open advisory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct AdvisoryDto {
    /// Advisory id.
    pub id: String,
    /// The kind, for example `stale_image`.
    pub kind: String,
    /// The host it is about, if any.
    pub host_id: Option<String>,
    /// One line.
    pub title: String,
    /// What to do.
    pub detail: String,
    /// When it was raised.
    pub created_at: String,
}

/// One host's part of the daily digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct DigestHostDto {
    /// The host's name.
    pub host: String,
    /// True when nothing changed on the host and no incident or advisory is open for it.
    pub quiet: bool,
    /// What changed on the host, one plain sentence each.
    pub lines: Vec<String>,
}

/// The daily digest as it would be sent now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct DigestPreview {
    /// The day it is for.
    pub date: String,
    /// The rendered Markdown.
    pub markdown: String,
    /// When the digest is next sent (RFC 3339); null when the digest is disabled.
    pub next_send_at: Option<String>,
    /// The same digest as one entry per host, in name order, for showing each host as its
    /// own section. `markdown` holds the same content as one document.
    pub hosts: Vec<DigestHostDto>,
}

/// One tool output in a host profile: its title and whether it answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ProfileSectionDto {
    /// What the tool was asked for, for example `Containers`.
    pub title: String,
    /// Whether the tool answered; a failed one shows in the profile as a gap.
    pub ok: bool,
}

/// What the hub knows about one machine, as its agent reported it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ProfileDto {
    /// When the collection started.
    pub collected_at: String,
    /// The profile text: the summary, then every tool output.
    pub markdown: String,
    /// One entry per tool output, in the order the tools ran.
    pub sections: Vec<ProfileSectionDto>,
}
