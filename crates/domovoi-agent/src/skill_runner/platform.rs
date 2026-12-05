//! The platform tier gate for skills under the privilege boundary: the agent asks the helper
//! what tier the installer's self-test recorded and refuses every skill the tier does not
//! allow. Never consulted by a root agent or a container agent.

use domovoi_core::helper::{SkillsTierRefusal, skills_tier_gate};
use domovoi_core::ports::Clock;

use crate::helper_client::HelperRelay;

/// Where the agent learns the platform tier, and whether the owner acknowledged an untested one.
#[derive(Debug, Clone)]
pub struct PlatformGate {
    helper: HelperRelay,
    acknowledged: bool,
}

impl PlatformGate {
    /// A gate that reads the tier from `helper`; `acknowledged` is
    /// `[platform] acknowledge_untested` from `agent.toml`.
    #[must_use]
    pub fn new(helper: HelperRelay, acknowledged: bool) -> Self {
        Self {
            helper,
            acknowledged,
        }
    }

    /// Whether skills may run now. A helper that does not answer, or a record that is missing
    /// or stale, counts as a blocked platform.
    ///
    /// # Errors
    /// The refusal the current tier calls for.
    pub async fn check(&self, clock: &dyn Clock) -> Result<(), SkillsTierRefusal> {
        let groups = self
            .helper
            .groups(clock)
            .await
            .map_err(|_| SkillsTierRefusal::PlatformBlocked)?;
        skills_tier_gate(
            groups.platform_record,
            groups.platform_tier,
            self.acknowledged,
        )
    }
}
