//! The finding the owner sees when a host's firewall self-test fails, and its removal when a
//! later run passes. A running or waiting test raises nothing: the host page says so, and only
//! the firewall actions wait.

use std::sync::Arc;

use async_trait::async_trait;
use domovoi_core::containment::FirewallSelftestState;
use domovoi_core::ports::{AdvisoryRepo, Clock, HostReconciler, HostRepo};
use domovoi_core::{Advisory, AdvisoryKind, HostId};
use domovoi_engine::advisories::advisory_id;

use crate::agent_server::AgentServer;

/// The title and detail of the advisory a failed test raises on `host`; `None` for any other
/// state.
fn wanted(host: &str, state: &FirewallSelftestState) -> Option<(String, String)> {
    let FirewallSelftestState::Failed { reason, .. } = state else {
        return None;
    };
    Some((
        format!("The firewall self-test failed on {host}"),
        format!(
            "{reason}. Firewall blocks stay off on this host; checks, reads and skills work as \
             before. Run `sudo domovoi helper nft-selftest` on the host to try again."
        ),
    ))
}

/// Raises the advisory when a host's agent reports a failed self-test and resolves it when the
/// state is anything else.
pub(super) struct SelftestAdvisory {
    server: AgentServer,
    hosts: Arc<dyn HostRepo>,
    advisories: Arc<dyn AdvisoryRepo>,
    clock: Arc<dyn Clock>,
}

impl SelftestAdvisory {
    /// A listener that reads `server` and writes findings to `advisories`.
    pub(super) fn new(
        server: AgentServer,
        hosts: Arc<dyn HostRepo>,
        advisories: Arc<dyn AdvisoryRepo>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            server,
            hosts,
            advisories,
            clock,
        }
    }
}

#[async_trait]
impl HostReconciler for SelftestAdvisory {
    async fn reconcile_host(&self, host: HostId) {
        let Some(state) = self.server.reported_firewall_selftest(host) else {
            return;
        };
        let id = advisory_id(AdvisoryKind::FirewallSelftestFailed, Some(host), "");
        let now = self.clock.now();
        let name = match self.hosts.get_host(host).await {
            Ok(Some(found)) => found.name.to_string(),
            _ => host.to_string(),
        };
        if let Some((title, detail)) = wanted(&name, &state) {
            let advisory = Advisory {
                id,
                kind: AdvisoryKind::FirewallSelftestFailed,
                host: Some(host),
                title,
                detail,
                created_at: now,
                resolved_at: None,
            };
            if let Err(err) = self.advisories.upsert(&advisory).await {
                tracing::warn!(%err, %host, "could not save the firewall self-test finding");
            }
        } else if let Ok(open) = self.advisories.list_open().await
            && open.iter().any(|a| a.id == id)
            && let Err(err) = self.advisories.resolve(id, now).await
        {
            tracing::warn!(%err, %host, "could not resolve the firewall self-test finding");
        }
    }
}

/// Tells each listener in turn about a host.
pub(super) struct Both(pub(super) Vec<Arc<dyn HostReconciler>>);

#[async_trait]
impl HostReconciler for Both {
    async fn reconcile_host(&self, host: HostId) {
        for listener in &self.0 {
            listener.reconcile_host(host).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    use super::*;

    #[test]
    fn only_a_failed_test_raises_a_finding() {
        let at = Timestamp::UNIX_EPOCH;
        let failed = FirewallSelftestState::Failed {
            at,
            reason: "the test could not settle (exposure_not_reached)".to_owned(),
        };
        let (title, detail) = wanted("kuker", &failed).expect("a finding");
        assert_eq!(title, "The firewall self-test failed on kuker");
        assert!(detail.contains("exposure_not_reached"));
        assert!(detail.contains("sudo domovoi helper nft-selftest"));
        for quiet in [
            FirewallSelftestState::NotStarted,
            FirewallSelftestState::Running {
                since: at,
                expected_minutes: 2,
            },
            FirewallSelftestState::Passed { at },
        ] {
            assert!(wanted("kuker", &quiet).is_none(), "{quiet:?}");
        }
    }
}
