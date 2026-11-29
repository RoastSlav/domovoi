//! The unit and container operations on the helper socket: the three typed calls, and nothing
//! else.

use domovoi_core::helper::read::ContainerRef;
use domovoi_core::helper::{
    CONTAINER_RESTART_EXCHANGE_SECS, HelperGroup, HelperRequest, HelperResponse,
};
use domovoi_core::ports::Clock;
use domovoi_core::unit::UnitCall;
use jiff::SignedDuration;

use super::{GroupsInfo, HelperClient, HelperClientError, HelperRelay};

impl GroupsInfo {
    /// The operation names this helper offers beyond its group names: `unit.identity` when
    /// `systemd.read` is served, and `unit.restart` or `container.restart` when `systemd.write`
    /// or `docker.write` is configured and the platform tier gate passes.
    #[must_use]
    pub fn unit_ops(&self) -> Vec<&'static str> {
        let mut ops = Vec::new();
        if self.enabled.contains(&HelperGroup::SystemdRead) {
            ops.push("unit.identity");
        }
        let gate = domovoi_core::helper::write_tier_gate(
            self.platform_record,
            self.platform_tier,
            self.write_opt_in,
        );
        if self.ignored.contains(&HelperGroup::SystemdWrite) && gate.is_ok() {
            ops.push("unit.restart");
        }
        if self.ignored.contains(&HelperGroup::DockerWrite) && gate.is_ok() {
            ops.push("container.restart");
        }
        ops
    }
}

impl HelperClient {
    /// Sends one unit call and returns the helper's answer as it came.
    pub async fn unit_call(
        &self,
        call: &UnitCall,
        clock: &dyn Clock,
    ) -> Result<HelperResponse, HelperClientError> {
        let request = match call {
            UnitCall::Identity { name } => HelperRequest::UnitIdentity { name: name.clone() },
            UnitCall::Restart { id, identity_hash } => HelperRequest::UnitRestart {
                id: id.clone(),
                identity_hash: *identity_hash,
            },
            UnitCall::ContainerRestart { container } => {
                // `docker restart` gives the container 10 seconds to stop, so this one answer
                // may take longer than the usual 10 seconds the other calls get.
                let container = ContainerRef::parse(container.as_str())
                    .map_err(|_| HelperClientError::Unexpected)?;
                let deadline = SignedDuration::from_secs(
                    i64::try_from(CONTAINER_RESTART_EXCHANGE_SECS).unwrap_or(40),
                );
                return self
                    .exchange_within(
                        HelperRequest::ContainerRestart { container },
                        clock,
                        deadline,
                    )
                    .await;
            }
        };
        self.exchange(request, clock).await
    }
}

impl HelperRelay {
    /// Which groups the helper serves and what its platform allows, for what it offers.
    pub async fn groups(&self, clock: &dyn Clock) -> Result<GroupsInfo, HelperClientError> {
        self.client.groups(clock).await
    }

    /// Sends one unit call. The relay can send these two calls and nothing else of a unit.
    pub async fn unit(
        &self,
        call: &UnitCall,
        clock: &dyn Clock,
    ) -> Result<HelperResponse, HelperClientError> {
        self.client.unit_call(call, clock).await
    }
}
