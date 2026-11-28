//! The first frames of a connection: enrollment, or hello, challenge and welcome.
//!
//! Nothing reaches the session loop, and so the [`AgentLink`](domovoi_core::ports::AgentLink),
//! until the agent has signed a fresh challenge with its enrolled key over this
//! connection's channel binding (INV-10).

use domovoi_core::ports::{AuditEvent, StoreError};
use domovoi_core::{AgentId, AgentIdentity, AuthenticatedReport, ReportedProtocol, RequestId};
use domovoi_proto::messages::{
    Challenge, Enroll, Enrolled, Hello, Reject, RejectReason, SessionId, Welcome,
};
use domovoi_proto::{
    CertFingerprint, Message, Nonce, PROTOCOL_VERSION, Transport, challenge_message, compatible,
};
use ed25519_dalek::{Signature, VerifyingKey};
use jiff::SignedDuration;

use super::Inner;
use super::conn::{ConnError, expect, send, within};
use super::describe::{Peer, host_name};
use super::tokens::token_hash;

/// How long a new connection may take to send `enroll` or `hello` once TLS and the WebSocket
/// upgrade are done. Short on purpose: until the handshake ends the connection counts against
/// the cap on connections that have not finished it, and an idle socket must not hold a place.
pub const FIRST_FRAME_TIMEOUT: SignedDuration = SignedDuration::from_secs(5);

/// How long a new TCP connection may take to finish TLS and the WebSocket upgrade.
pub const UPGRADE_TIMEOUT: SignedDuration = SignedDuration::from_secs(5);

/// How many connections may be between accept and the end of the handshake at once.
pub const PREAUTH_LIMITS: super::conn_gate::ConnLimits = super::conn_gate::ConnLimits {
    total: 64,
    per_source: 8,
};

/// How long the agent may take to answer the challenge.
pub const STEP_TIMEOUT: SignedDuration = SignedDuration::from_secs(10);

/// How long a wrong token waits before it is refused, to slow down guessing.
pub const BAD_TOKEN_DELAY: SignedDuration = SignedDuration::from_secs(1);

/// An agent that proved who it is.
pub(crate) struct Accepted {
    pub agent: AgentIdentity,
    pub hello: Hello,
    pub session: SessionId,
    /// The hub's choice for the container runtime that the welcome carried.
    pub docker_choice: Option<bool>,
}

/// How the handshake ended.
pub(crate) enum Shaken {
    /// A new agent enrolled; the connection closes.
    Enrolled,
    /// An enrolled agent authenticated; the session starts.
    Session(Box<Accepted>),
}

/// Runs the handshake on a fresh connection whose channel binding is `binding`.
pub(crate) async fn handshake(
    inner: &Inner,
    transport: &mut dyn Transport,
    binding: &str,
    peer: &mut Peer,
) -> Result<Shaken, ConnError> {
    let clock = &*inner.deps.clock;
    let first = within(clock, FIRST_FRAME_TIMEOUT, expect(transport))
        .await
        .ok_or(ConnError::Timeout)??;
    match first.message {
        Message::Enroll(enroll) => {
            enroll_agent(inner, transport, first.id, enroll, peer).await?;
            Ok(Shaken::Enrolled)
        }
        Message::Hello(hello) => authenticate(inner, transport, first.id, hello, binding, peer)
            .await
            .map(|accepted| Shaken::Session(Box::new(accepted))),
        other => Err(ConnError::Protocol(format!(
            "the first frame must be enroll or hello, not {}",
            other.kind()
        ))),
    }
}

async fn reject(
    transport: &mut dyn Transport,
    reason: RejectReason,
    reply_to: RequestId,
) -> ConnError {
    let message = Message::Reject(Reject { reason });
    // The connection closes either way; a failed send changes nothing.
    let _ = send(transport, &message, Some(reply_to)).await;
    ConnError::Rejected(reason)
}

async fn enroll_agent(
    inner: &Inner,
    transport: &mut dyn Transport,
    id: RequestId,
    enroll: Enroll,
    peer: &mut Peer,
) -> Result<(), ConnError> {
    let clock = &*inner.deps.clock;
    let hosts = &*inner.deps.hosts;
    let now = clock.now();
    // The token is looked up by its SHA-256, so the time taken says nothing about how
    // close a guess was.
    let host = match hosts
        .consume_enrollment_token(&token_hash(enroll.token.expose()), now)
        .await
    {
        Ok(host) => host,
        Err(StoreError::NotFound) => {
            // For the log only; the agent hears the same refusal whatever the cause.
            peer.token_problem = hosts
                .enrollment_token_problem(&token_hash(enroll.token.expose()), now)
                .await
                .ok();
            let until = now.saturating_add(BAD_TOKEN_DELAY).unwrap_or(now);
            clock.sleep_until(until).await;
            return Err(reject(transport, RejectReason::BadToken, id).await);
        }
        Err(err) => return Err(err.into()),
    };
    peer.host = Some(host);
    if VerifyingKey::from_bytes(&enroll.public_key.0).is_err() {
        return Err(reject(transport, RejectReason::Unknown, id).await);
    }
    // The token is the operator's say-so for this host: a new enrollment replaces the
    // host's agent, as after a reinstall.
    if let Some(old) = hosts.live_agent(host).await? {
        hosts.revoke_agent(old.agent, now).await?;
        inner.registry.retire(old.agent, now);
        let name = host_name(inner, host).await;
        tracing::info!(
            host = %name,
            host_id = %host,
            agent_id = %old.agent,
            "re-enrolled; the previous agent is revoked"
        );
    }
    let agent = AgentIdentity {
        agent: AgentId::new(),
        host,
        public_key: enroll.public_key.0,
        version: enroll.agent_version,
        enrolled_at: now,
        revoked_at: None,
    };
    hosts.put_agent(&agent).await?;
    let name = host_name(inner, host).await;
    tracing::info!(
        host = %name,
        host_id = %host,
        agent_id = %agent.agent,
        version = %agent.version,
        "agent enrolled"
    );
    let event = AuditEvent {
        at: now,
        actor: "system:agent_server".to_owned(),
        kind: "agent.enrolled".to_owned(),
        subject: format!("host:{host}"),
        detail: serde_json::json!({
            "agent": agent.agent.to_string(),
            "release": agent.version,
        }),
    };
    if let Err(err) = inner.deps.audit.append(&event).await {
        tracing::error!(%err, %host, "could not record the enrollment");
    }
    let enrolled = Message::Enrolled(Enrolled {
        agent_id: agent.agent,
        host_id: host,
        hub_cert_sha256: CertFingerprint(inner.tls.fingerprint()),
    });
    send(transport, &enrolled, Some(id)).await
}

async fn authenticate(
    inner: &Inner,
    transport: &mut dyn Transport,
    id: RequestId,
    hello: Hello,
    binding: &str,
    peer: &mut Peer,
) -> Result<Accepted, ConnError> {
    let clock = &*inner.deps.clock;
    let hosts = &*inner.deps.hosts;
    peer.agent = Some(hello.agent_id);
    let Some(mut agent) = hosts.get_agent(hello.agent_id).await? else {
        return Err(reject(transport, RejectReason::UnknownAgent, id).await);
    };
    peer.host = Some(agent.host);
    if agent.revoked_at.is_some() {
        return Err(reject(transport, RejectReason::Revoked, id).await);
    }
    let nonce = Nonce(rand::random());
    send(
        transport,
        &Message::Challenge(Challenge { nonce }),
        Some(id),
    )
    .await?;
    let answer = within(clock, STEP_TIMEOUT, expect(transport))
        .await
        .ok_or(ConnError::Timeout)??;
    let Message::ChallengeResponse(response) = answer.message else {
        return Err(reject(transport, RejectReason::BadSignature, answer.id).await);
    };
    let signed = challenge_message(&nonce, agent.agent, binding);
    let valid = VerifyingKey::from_bytes(&agent.public_key).is_ok_and(|key| {
        key.verify_strict(&signed, &Signature::from_bytes(&response.signature.0))
            .is_ok()
    });
    if !valid {
        return Err(reject(transport, RejectReason::BadSignature, answer.id).await);
    }
    // The agent answered with a valid signature, but it may have been revoked or replaced
    // while it waited. A retired identity must not finish authenticating, even when the
    // signature is genuine and the journal would survive the reconnection.
    let Some(current) = hosts.get_agent(agent.agent).await? else {
        return Err(reject(transport, RejectReason::Revoked, answer.id).await);
    };
    // The identity used to verify the signature must still be the same enrollment. A version
    // change is expected and allowed; a changed host, key or AgentId is not.
    if current.revoked_at.is_some()
        || current.agent != agent.agent
        || current.host != agent.host
        || current.public_key != agent.public_key
    {
        return Err(reject(transport, RejectReason::Revoked, answer.id).await);
    }
    let enrolled = hosts.live_agent(current.host).await?;
    if enrolled.as_ref().map(|live| live.agent) != Some(current.agent) {
        return Err(reject(transport, RejectReason::Revoked, answer.id).await);
    }
    agent = current;
    // The exact protocol rule is decided only once the agent proved its key: an
    // unauthenticated client that knows an agent id must not be able to record anything.
    let compatible = compatible(hello.protocol, PROTOCOL_VERSION);
    let now = clock.now();
    let seen = AuthenticatedReport {
        protocol: ReportedProtocol {
            major: hello.protocol.major,
            minor: hello.protocol.minor,
        },
        release: hello.agent_version.clone(),
        compatible,
    };
    let outcome = hosts.record_agent_report(agent.agent, &seen, now).await?;
    if outcome.changed {
        let previous = outcome.previous.as_ref();
        let event = AuditEvent {
            at: now,
            actor: "system:agent_server".to_owned(),
            kind: "agent.protocol_reported".to_owned(),
            subject: format!("agent:{}", agent.agent),
            detail: serde_json::json!({
                "host": agent.host.to_string(),
                "reported_protocol": seen.protocol.to_string(),
                "reported_release": seen.release,
                "hub_protocol": PROTOCOL_VERSION.to_string(),
                "compatible": compatible,
                "previous_protocol": previous.map(|report| report.protocol.to_string()),
                "previous_release": previous.map(|report| report.release.clone()),
            }),
        };
        if let Err(err) = inner.deps.audit.append(&event).await {
            tracing::error!(
                %err,
                host = %agent.host,
                "could not record the agent's protocol report"
            );
        }
    }
    if !compatible {
        if outcome.changed {
            tracing::warn!(
                host = %agent.host,
                agent = %hello.agent_version,
                reported = %hello.protocol,
                hub = %PROTOCOL_VERSION,
                "agent protocol differs from the hub's; update that agent"
            );
        } else {
            tracing::debug!(
                host = %agent.host,
                reported = %hello.protocol,
                hub = %PROTOCOL_VERSION,
                "agent protocol still differs from the hub's"
            );
        }
        let reason = RejectReason::Incompatible {
            hub: PROTOCOL_VERSION,
        };
        return Err(reject(transport, reason, answer.id).await);
    }
    if agent.version != hello.agent_version {
        agent.version.clone_from(&hello.agent_version);
        hosts.put_agent(&agent).await?;
    }
    let session = SessionId::new();
    let config = super::overrides::agent_settings(inner, agent.host).await;
    let docker_choice = config.docker;
    let welcome = Message::Welcome(Welcome {
        session_id: session,
        hub_version: env!("CARGO_PKG_VERSION").to_owned(),
        config,
    });
    send(transport, &welcome, Some(answer.id)).await?;
    Ok(Accepted {
        agent,
        hello,
        session,
        docker_choice,
    })
}
