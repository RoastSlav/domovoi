//! Dispatch of one message from the hub: answer it, apply it or forward it as a request.

use domovoi_proto::messages::{Pong, Unsupported};
use domovoi_proto::{Decoded, Message, Transport};
use jiff::SignedDuration;
use tokio::sync::mpsc;

use super::handshake::heartbeat;
use super::{IncomingRequest, Link, RequestKind, TransferFrame, frame, report_refused_overrides};
use crate::error::LinkError;

impl Link {
    pub(super) async fn handle(
        &mut self,
        transport: &mut dyn Transport,
        decoded: Decoded,
        beat: &mut SignedDuration,
    ) -> Result<(), LinkError> {
        let id = decoded.id;
        let kind = match decoded.message {
            Message::Pong(_) => return Ok(()),
            Message::Ping(_) => {
                let pong = Message::Pong(Pong {
                    at: self.parts.clock.now(),
                });
                frame::send(transport, &pong, Some(id)).await?;
                return Ok(());
            }
            Message::SignalsAck(ack) => {
                if let Err(err) = self.parts.spool.lock().await.ack(ack.up_to_seq) {
                    tracing::warn!(%err, "could not truncate the spool");
                }
                return Ok(());
            }
            Message::ConfigUpdate(update) => {
                *beat = heartbeat(&update.config);
                if let Some(overrides) = &self.parts.overrides {
                    let refused = overrides.apply_settings(&update.config);
                    report_refused_overrides(transport, &refused).await?;
                }
                return Ok(());
            }
            Message::RunTool(run) => RequestKind::Tool(run),
            Message::RunSkill(run) => RequestKind::Skill(run),
            Message::RunCheck(run) => RequestKind::Check(run),
            Message::GetLogs(get) => RequestKind::Logs(get),
            Message::RunCapability(run) => RequestKind::Capability(run),
            Message::TransferBegin(m) => {
                return self.transfer(transport, id, TransferFrame::Begin(m)).await;
            }
            Message::TransferChunk(m) => {
                return self.transfer(transport, id, TransferFrame::Chunk(m)).await;
            }
            Message::TransferEnd(m) => {
                return self.transfer(transport, id, TransferFrame::End(m)).await;
            }
            Message::ActionStatus(query) => RequestKind::ActionStatus(query),
            Message::GetCatalog(get) => RequestKind::Catalog(get),
            Message::AttestSafety(challenge) => RequestKind::Attest(challenge),
            Message::Unknown { kind } => {
                let reply = Message::Unsupported(Unsupported { type_name: kind });
                frame::send(transport, &reply, Some(id)).await?;
                return Ok(());
            }
            // An older hub of this protocol version cannot take the update, so only a new
            // `hello` can tell it.
            Message::Unsupported(unsupported) if unsupported.type_name == "skills_update" => {
                tracing::warn!("this hub does not know skills_update; upgrade the hub");
                return Err(LinkError::Resync);
            }
            Message::Error(err) => {
                tracing::warn!(
                    code = err.code,
                    message = err.message,
                    "the hub reported an error"
                );
                return Ok(());
            }
            other => {
                tracing::debug!(kind = other.kind(), "ignoring a message");
                return Ok(());
            }
        };
        let request = IncomingRequest { id, kind };
        if let Err(mpsc::error::TrySendError::Full(request)) = self.requests.try_send(request) {
            let reply = crate::requests::busy_reply(&request.kind);
            frame::send(transport, &reply, Some(id)).await?;
        }
        Ok(())
    }
}
