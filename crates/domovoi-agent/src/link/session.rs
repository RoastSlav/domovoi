//! One connected session: handshake, then the select loop over the hub, the outbox, the
//! spool and the heartbeat.

use domovoi_proto::messages::{Signals, SkillsUpdate};
use domovoi_proto::{Message, Transport};
use tokio_util::sync::CancellationToken;

use super::handshake::{Announce, STEP_TIMEOUT, handshake, heartbeat};
use super::status::LinkStatus;
use super::ws::Connected;
use super::{
    Link, MISSED_PONGS, STATUS_PROBE_INTERVAL, SkillsNow, frame, report_refused_overrides,
    write_status,
};
use crate::error::LinkError;
use crate::facts::host_facts;
use crate::time::within;

impl Link {
    pub(super) async fn session(
        &mut self,
        connected: Connected,
        shutdown: &CancellationToken,
    ) -> Result<(), LinkError> {
        let clock = self.parts.clock.clone();
        let Connected {
            mut transport,
            session_hint,
        } = connected;
        let SkillsNow {
            skills,
            package_states,
            extensions,
        } = self.skills_now();
        let announce = Announce {
            facts: host_facts(&*self.parts.fs).await,
            skills: &skills,
            package_skills: &package_states,
            checks: &self.parts.checks,
            docker: self.parts.docker.as_ref(),
            extensions: &extensions,
        };
        let shake = handshake(
            transport.as_mut(),
            &self.parts.identity,
            &session_hint,
            announce,
        );
        let welcome = tokio::select! {
            () = shutdown.cancelled() => return Ok(()),
            welcome = within(&*clock, STEP_TIMEOUT, shake) => welcome.ok_or(LinkError::Timeout)??,
        };
        let now = clock.now();
        let hub = self.parts.connector.target();
        self.outage.log_connected(&hub, &welcome, now);
        write_status(
            self.parts.status_dir.as_deref(),
            &LinkStatus {
                state: "connected".to_owned(),
                updated_at: now,
                connected_since: Some(now),
                hub_protocol: None,
                agent_protocol: None,
                last_notice_at: None,
                detail: None,
            },
        );
        let mut beat = heartbeat(&welcome.config);
        if let Some(overrides) = &self.parts.overrides {
            let refused = overrides.apply_settings(&welcome.config);
            report_refused_overrides(&mut *transport, &refused).await?;
        }
        let mut sent = None;
        // The hub pings; the agent answers `pong`. A silent link for three intervals is dead.
        let mut last_activity = clock.now();
        let mut next_check = clock.now().saturating_add(beat).unwrap_or(clock.now());
        // Report the session's initial status, then only real changes. A status that cannot
        // be read is not sent: the hub must not receive fabricated values.
        let mut last_status = self.parts.status.current();
        if let Some(status) = &last_status {
            frame::send(
                transport.as_mut(),
                &Message::AgentStatus(status.clone()),
                None,
            )
            .await?;
        }
        let mut next_status = clock
            .now()
            .saturating_add(STATUS_PROBE_INTERVAL)
            .unwrap_or(clock.now());
        self.flush(transport.as_mut(), &mut sent).await?;
        let resync = self.parts.resync.clone();
        loop {
            tokio::select! {
                () = shutdown.cancelled() => return Ok(()),
                () = async {
                    match &resync {
                        Some(notify) => notify.notified().await,
                        None => std::future::pending().await,
                    }
                } => {
                    // The session stays open, so requests in flight keep their answers.
                    let now = self.skills_now();
                    let message = Message::SkillsUpdate(SkillsUpdate {
                        skills: now.skills,
                        package_skills: now.package_states,
                        catalog_hash: now.extensions.catalog_hash,
                    });
                    frame::send(transport.as_mut(), &message, None).await?;
                    tracing::info!("the package skills changed; told the hub on the open link");
                }
                frame = frame::recv(transport.as_mut()) => {
                    let Some(decoded) = frame? else {
                        return Err(LinkError::Lost("the hub closed the connection".to_owned()));
                    };
                    last_activity = clock.now();
                    self.handle(transport.as_mut(), decoded, &mut beat).await?;
                }
                Some(out) = self.outbox.recv() => {
                    frame::send(transport.as_mut(), &out.message, out.reply_to).await?;
                }
                () = self.parts.spool.pushed() => self.flush(transport.as_mut(), &mut sent).await?,
                // A probe changed the status: run the status check below on the next turn
                // instead of at the next interval.
                () = self.parts.status.changed() => next_status = clock.now(),
                () = clock.sleep_until(next_status) => {
                    if let Some(current) = self.parts.status.current()
                        && last_status.as_ref() != Some(&current)
                    {
                        frame::send(
                            transport.as_mut(),
                            &Message::AgentStatus(current.clone()),
                            None,
                        )
                        .await?;
                        last_status = Some(current);
                    }
                    next_status = next_status.saturating_add(STATUS_PROBE_INTERVAL).unwrap_or(next_status);
                }
                () = clock.sleep_until(next_check) => {
                    let silence = clock.now().duration_since(last_activity);
                    let limit = beat.saturating_mul(i32::try_from(MISSED_PONGS).unwrap_or(3));
                    if silence >= limit {
                        return Err(LinkError::Lost(
                            "the hub went silent for three heartbeat intervals".to_owned(),
                        ));
                    }
                    next_check = next_check.saturating_add(beat).unwrap_or(next_check);
                }
            }
        }
    }

    /// Sends every spooled batch the hub has not been sent on this connection.
    async fn flush(
        &self,
        transport: &mut dyn Transport,
        sent: &mut Option<u64>,
    ) -> Result<(), LinkError> {
        let pending = self.parts.spool.lock().await.pending_after(*sent);
        for batch in pending {
            let seq = batch.batch_seq;
            let message = Message::Signals(Signals {
                batch_seq: seq,
                signals: batch.signals,
            });
            frame::send(transport, &message, None).await?;
            *sent = Some(seq);
        }
        Ok(())
    }
}
