//! A host's status as every transport shows it: presence, protocol state and open incidents.

use std::sync::Arc;

use domovoi_core::ports::{HostRepo, IncidentFilter, IncidentRepo, Page, Presence, StoreError};
use domovoi_core::{AgentReport, Host, HostIcon, HostId, HostKind, HostName};

use super::Caller;
use jiff::Timestamp;

use crate::agent_server::{AgentAdmin, ProtocolState, protocol_state};
use crate::version::{HUB_VERSION, is_older};

/// The most unresolved incidents counted per host.
pub const OPEN_COUNT_CAP: u16 = 200;

/// One host as a person sees it: what the hub knows of its agent right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostStatus {
    /// The host.
    pub id: HostId,
    /// Its name.
    pub name: HostName,
    /// Where it runs relative to the hub.
    pub kind: HostKind,
    /// Whether the live agent reports that it runs in a container.
    pub in_container: bool,
    /// Whether its agent is connected.
    pub connected: bool,
    /// Whether an agent is enrolled for it.
    pub agent_enrolled: bool,
    /// The connected agent's version.
    pub version: Option<String>,
    /// When the agent connected.
    pub connected_since: Option<Timestamp>,
    /// When it was last seen, while disconnected.
    pub last_seen: Option<Timestamp>,
    /// Whether the connected agent is older than the hub.
    pub outdated: bool,
    /// The wire name of the protocol state.
    pub protocol_state: &'static str,
    /// The protocol the agent reported.
    pub reported_protocol: Option<String>,
    /// The release the agent reported.
    pub reported_release: Option<String>,
    /// Since when the agent has been incompatible.
    pub incompatible_since: Option<Timestamp>,
    /// The protocol this hub speaks.
    pub hub_protocol: String,
    /// Unresolved incidents, capped at [`OPEN_COUNT_CAP`].
    pub open_incidents: u32,
    /// Findings of the host's first scan that nobody has decided about yet.
    pub first_scan_waiting: u32,
    /// The icon the owner chose; `None` means the hub guesses.
    pub icon_choice: Option<HostIcon>,
}

/// Builds host statuses.
#[derive(Clone)]
pub struct HostService {
    pub(super) incidents: Arc<dyn IncidentRepo>,
    pub(super) hosts: Arc<dyn HostRepo>,
    pub(super) agents: Arc<dyn AgentAdmin>,
}

impl HostService {
    /// Sets the icon the owner chose for `host`, or clears it with `None` so the hub guesses
    /// again. [`StoreError::NotFound`] when the host does not exist. The caller audits the
    /// change.
    pub async fn set_icon(
        &self,
        caller: &Caller,
        host: HostId,
        icon: Option<HostIcon>,
    ) -> Result<(), StoreError> {
        tracing::info!(%host, actor = ?caller.user(), icon = icon.map(HostIcon::as_str), "host icon set");
        self.hosts.set_host_icon(host, icon).await
    }

    /// The status of `host`, with its agent's presence and its count of unresolved incidents.
    pub async fn status(&self, host: &Host) -> Result<HostStatus, StoreError> {
        let filter = IncidentFilter {
            host: Some(host.id),
            active: Some(true),
            ..IncidentFilter::default()
        };
        let page = Page {
            cursor: None,
            limit: OPEN_COUNT_CAP,
        };
        let open = self.incidents.list(&filter, &page).await?.items.len();
        let presence = self.agents.presence(host.id);
        let connected = matches!(presence, Presence::Connected { .. });
        let agent = self.hosts.live_agent(host.id).await?;
        let report = match &agent {
            Some(agent) => self.hosts.agent_report(agent.agent).await?,
            None => None,
        };
        let state_name = if connected {
            "compatible"
        } else {
            protocol_name(&report)
        };
        let mut status = HostStatus {
            id: host.id,
            name: host.name.clone(),
            kind: host.kind,
            in_container: connected && self.agents.in_container(host.id),
            connected,
            agent_enrolled: agent.is_some(),
            version: None,
            connected_since: None,
            last_seen: None,
            outdated: false,
            protocol_state: state_name,
            reported_protocol: report.as_ref().map(|report| report.protocol.to_string()),
            reported_release: report.as_ref().map(|report| report.release.clone()),
            incompatible_since: report.as_ref().and_then(|report| report.incompatible_since),
            hub_protocol: domovoi_proto::PROTOCOL_VERSION.to_string(),
            open_incidents: u32::try_from(open).unwrap_or(u32::MAX),
            first_scan_waiting: super::first_scan::waiting_count(&*self.incidents, host.id).await?,
            icon_choice: self.hosts.host_icon(host.id).await?,
        };
        match presence {
            Presence::Connected { since, version } => {
                status.outdated = is_older(&version, HUB_VERSION);
                status.version = Some(version);
                status.connected_since = Some(since);
            }
            Presence::Disconnected { last_seen } => status.last_seen = last_seen,
        }
        Ok(status)
    }
}

/// The wire name of a host's protocol state.
fn protocol_name(report: &Option<AgentReport>) -> &'static str {
    match protocol_state(report.as_ref(), domovoi_proto::PROTOCOL_VERSION) {
        ProtocolState::Unknown => "unknown",
        ProtocolState::Compatible => "compatible",
        ProtocolState::Incompatible { .. } => "incompatible",
        ProtocolState::ExpectedIncompatible { .. } => "expected_incompatible",
    }
}
