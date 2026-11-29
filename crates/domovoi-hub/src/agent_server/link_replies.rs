//! Turning the agent's replies to a skill run and a catalogue read into the engine's answers.

use domovoi_core::HostId;
use domovoi_core::capability::{CatalogPageData, CatalogQuery};
use domovoi_core::ports::{CATALOGUE_UNSUPPORTED, LinkError, SkillHandoff, SkillOutput};
use domovoi_proto::Message;
use domovoi_proto::messages::{GetCatalog, SkillOutcome};
use jiff::Timestamp;

use super::{PendingRequest, WsAgentLink, failure_text, unexpected};
use crate::agent_server::link_answers::{MAX_CATALOG_PAGE, implementation_of};

impl WsAgentLink {
    /// Waits for the answer to a skill run that `start_skill` queued.
    pub(super) async fn skill_answer(
        &self,
        host: HostId,
        handoff: SkillHandoff,
        deadline: Timestamp,
    ) -> Result<SkillOutput, LinkError> {
        let id = handoff.request();
        let Some(answer) = self.sends().remove(&(host, id)) else {
            return Err(LinkError::Indeterminate(
                "the request was no longer awaited".to_owned(),
            ));
        };
        let _pending = PendingRequest {
            registry: &self.registry,
            host,
            id,
        };
        let reply = tokio::select! {
            reply = answer => reply.map_err(|_| {
                LinkError::Indeterminate(
                    "the agent disconnected before answering".to_owned(),
                )
            }),
            () = self.clock.sleep_until(deadline) => Err(LinkError::Timeout),
        };
        match reply? {
            Message::SkillResult(result) => match result.outcome {
                SkillOutcome::Ok(out) => Ok(out.into()),
                // A terminal answer from the agent: it refused the run or reported that the
                // run failed. The code and the message are both kept.
                SkillOutcome::Err(f) => Err(LinkError::Rejected(failure_text(
                    &format!("{:?}", f.code),
                    &f.message,
                ))),
            },
            Message::Refused(refused) => Err(LinkError::Rejected(format!(
                "{}: {}",
                refused.code.raw(),
                refused.detail
            ))),
            // Anything else is not a result: the run may have happened, so the caller must
            // not read this as a failure.
            other => Err(LinkError::Indeterminate(format!(
                "the agent answered with {}",
                other.kind()
            ))),
        }
    }

    /// One page of the host's capability catalogue.
    pub(super) async fn catalog_page(
        &self,
        host: HostId,
        query: CatalogQuery,
        deadline: Timestamp,
    ) -> Result<CatalogPageData, LinkError> {
        // Zero asks for the default page: 100 entries.
        let page_size = if query.page_size == 0 {
            MAX_CATALOG_PAGE
        } else {
            query.page_size.clamp(1, MAX_CATALOG_PAGE)
        };
        let message = Message::GetCatalog(GetCatalog {
            page: query.page,
            page_size,
        });
        match self.request(host, &message, deadline).await? {
            Message::CatalogPage(page) => {
                let mut entries = Vec::with_capacity(page.entries.len());
                for entry in page.entries {
                    entries.push(implementation_of(entry).map_err(|text| {
                        // The page arrived but cannot be read: the walk reports it as a
                        // malformed page rather than a failed one.
                        LinkError::Indeterminate(text)
                    })?);
                }
                Ok(CatalogPageData {
                    entries,
                    next_page: page.next_page,
                })
            }
            Message::Unsupported(_) => Err(LinkError::Rejected(CATALOGUE_UNSUPPORTED.to_owned())),
            Message::Error(err) => Err(LinkError::Rejected(err.message)),
            other => Err(unexpected(&other)),
        }
    }
}
