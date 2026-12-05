//! What the registry reports about a host's live session: what the agent announced, the
//! words the capability rows use, and sending a message without waiting.

use std::collections::BTreeMap;

use domovoi_core::helper::SkillsTierRefusal;
use domovoi_core::ports::{HelperState, HostView, HostWords, RunnerState};
use domovoi_core::{HostId, JournalEpoch, RequestId};
use domovoi_proto::messages::{
    CheckInfo, DockerReport, HelperStatus, HostFacts, SkillRunnerStatus,
};
use domovoi_proto::{Message, encode};

use super::Registry;

impl Registry {
    /// The checks the host's agent reported when it connected; `None` while offline.
    pub fn checks(&self, host: HostId) -> Option<Vec<CheckInfo>> {
        self.lock()
            .get(&host)
            .and_then(|e| e.live.as_ref())
            .map(|l| l.checks.clone())
    }

    /// What the host's agent said about its machine when it connected; `None` while offline.
    pub fn facts(&self, host: HostId) -> Option<HostFacts> {
        self.lock()
            .get(&host)
            .and_then(|e| e.live.as_ref())
            .map(|l| l.facts.clone())
    }

    /// What the host's agent reported about its container runtime when it connected.
    /// `None` while offline; `Some(None)` from an agent too old to report it.
    pub fn docker(&self, host: HostId) -> Option<Option<DockerReport>> {
        self.lock()
            .get(&host)
            .and_then(|e| e.live.as_ref())
            .map(|l| l.docker.clone())
    }

    /// What identifies the agent of the live session and what it can do, each under the
    /// name a log can say changed. The runtime parts are the latest `agent_status`, else
    /// `hello`. Reasons in words are left out: only a change of state counts. `None` while
    /// offline.
    pub fn runtime_basis(&self, host: HostId) -> Option<BTreeMap<String, String>> {
        let hosts = self.lock();
        let live = hosts.get(&host)?.live.as_ref()?;
        let status = live.agent_status.as_ref();
        let helper = status.map_or(&live.helper_status, |s| &s.helper_status);
        let runner = status.map_or(&live.skill_runner_status, |s| &s.skill_runner_status);
        let helper_key = status.map_or(live.helper_identity, |s| {
            s.helper_identity
                .as_ref()
                .map(|identity| *identity.public_key.as_bytes())
        });
        let ceiling = status.map_or_else(
            || live.ceiling_hash.clone(),
            |s| s.ceiling_hash.map(|hash| hex::encode(hash.as_bytes())),
        );
        let helper = match helper {
            HelperStatus::Absent => "absent".to_owned(),
            HelperStatus::Error { .. } => "error".to_owned(),
            HelperStatus::Ok { ops } => {
                let mut ops = ops.clone();
                ops.sort();
                format!("ok: {}", ops.join(", "))
            }
        };
        let runner = match runner {
            SkillRunnerStatus::Absent => "absent".to_owned(),
            SkillRunnerStatus::Unsupported { .. } => "unsupported".to_owned(),
            SkillRunnerStatus::Error { .. } => "error".to_owned(),
            SkillRunnerStatus::Ok { version } => format!("ok {version}"),
        };
        let docker = live.docker.as_ref().map_or_else(
            || "not reported".to_owned(),
            |d| {
                format!(
                    "engine {:?}, available {}, enabled {}",
                    d.engine, d.available, d.enabled
                )
            },
        );
        let words = [
            ("agent identity", live.agent.to_string()),
            ("agent build", live.build.clone().unwrap_or_default()),
            (
                "agent capabilities",
                format!(
                    "catalogue {}, root {}, container {}, ceiling {}",
                    live.catalog_hash.as_deref().unwrap_or("none"),
                    status.map_or(live.runs_as_root, |s| s.runs_as_root),
                    live.in_container,
                    ceiling.as_deref().unwrap_or("none"),
                ),
            ),
            ("Docker", docker),
            (
                "helper",
                format!(
                    "{helper}, key {}",
                    helper_key.map_or_else(|| "none".to_owned(), hex::encode)
                ),
            ),
            ("skill runner", runner),
        ];
        Some(
            words
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
        )
    }

    /// Sends `message` to the host's agent without waiting for an answer. False when the
    /// agent is offline or its queue is full.
    pub fn push(&self, host: HostId, message: &Message) -> bool {
        let hosts = self.lock();
        let Some(live) = hosts.get(&host).and_then(|e| e.live.as_ref()) else {
            return false;
        };
        encode(message, RequestId::new(), None)
            .is_ok_and(|frame| live.outbox.try_send(frame).is_ok())
    }

    /// The journal epoch the host's live session announced, or `None` when it has none.
    pub fn journal_epoch(&self, host: HostId) -> Option<JournalEpoch> {
        self.lock()
            .get(&host)
            .and_then(|e| e.live.as_ref())
            .map(|live| JournalEpoch::from_uuid(live.journal_epoch))
    }

    /// The catalogue hash the host's live session announced, or `None` when it has none.
    pub fn catalog_hash(&self, host: HostId) -> Option<String> {
        self.lock()
            .get(&host)
            .and_then(|e| e.live.as_ref())
            .and_then(|live| live.catalog_hash.clone())
    }

    /// The words and skills the host's live session announced, read together under one lock,
    /// or `None` when it has none.
    pub fn host_view(&self, host: HostId) -> Option<HostView> {
        let hosts = self.lock();
        let live = hosts.get(&host)?.live.as_ref()?;
        // The latest `agent_status` says what the runner and the platform gate allow now; the
        // hello's answer is only the first one.
        let runner_status = live
            .agent_status
            .as_ref()
            .map_or(&live.skill_runner_status, |s| &s.skill_runner_status);
        Some(HostView {
            words: HostWords {
                runs_as_root: live.runs_as_root,
                in_container: live.in_container,
                runner: match runner_status {
                    SkillRunnerStatus::Absent => RunnerState::Absent,
                    SkillRunnerStatus::Unsupported { reason } => {
                        match SkillsTierRefusal::from_code(reason) {
                            Some(SkillsTierRefusal::PlatformBlocked) => {
                                RunnerState::PlatformBlocked
                            }
                            Some(SkillsTierRefusal::NeedsAcknowledgement) => {
                                RunnerState::PlatformUntested
                            }
                            None => RunnerState::Unsupported,
                        }
                    }
                    SkillRunnerStatus::Ok { .. } => RunnerState::Ready,
                    SkillRunnerStatus::Error { .. } => RunnerState::Failed,
                },
                helper: match live.helper_status {
                    HelperStatus::Absent => HelperState::Absent,
                    HelperStatus::Ok { .. } => HelperState::Ready,
                    HelperStatus::Error { .. } => HelperState::Failed,
                },
                helper_ops: match &live.helper_status {
                    HelperStatus::Ok { ops } => ops.clone(),
                    _ => Vec::new(),
                },
                ceiling_summary: live.ceiling_summary.clone(),
                ceiling_hash: live.ceiling_hash.clone(),
                // Usable now: an engine answered, `agent.toml` has not fixed it off and the
                // hub's own choice has not switched it off.
                container_runtime: live.docker.as_ref().is_some_and(|report| {
                    report.available
                        && if report.locked {
                            report.enabled
                        } else {
                            live.docker_choice != Some(false)
                        }
                }),
                missing_tools: live.missing_tools.clone(),
                firewall_selftest: live.firewall_selftest(),
            },
            skills: live.skills.clone(),
        })
    }
}
