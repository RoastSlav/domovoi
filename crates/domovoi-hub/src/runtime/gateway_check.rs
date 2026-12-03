//! Checking that the chat gateways can log in, before a settings change is kept.

use domovoi_core::ports::ChatError;
use jiff::SignedDuration;

use super::{HubRuntime, RuntimeError};

/// How long the platform gets to answer a login check. A silent network is not a refusal.
const LOGIN_CHECK_SECS: i64 = 10;

impl HubRuntime {
    /// Asks every chat gateway whether its credentials log in. A platform that refuses them
    /// (a bad bot token) fails this with the platform's reason, so the supervisor can go back
    /// to the previous settings instead of running a gateway that can never connect. A slow
    /// or unreachable platform passes: the gateway retries by itself and the finding says so.
    pub async fn verify_gateways(&self) -> Result<(), RuntimeError> {
        for (gateway, _) in &self.gateways {
            let until = self
                .clock
                .now()
                .checked_add(SignedDuration::from_secs(LOGIN_CHECK_SECS))
                .unwrap_or_else(|_| self.clock.now());
            let verdict = tokio::select! {
                verdict = gateway.verify_login() => verdict,
                () = self.clock.sleep_until(until) => Ok(()),
            };
            match verdict {
                Err(ChatError::Rejected(reason)) => {
                    return Err(RuntimeError::GatewayLogin(format!(
                        "{} refused the login: {reason}",
                        gateway.platform()
                    )));
                }
                Err(err) => tracing::warn!(
                    %err,
                    platform = gateway.platform(),
                    "could not check the chat gateway login; the gateway keeps trying"
                ),
                Ok(()) => {}
            }
        }
        Ok(())
    }

    /// Records that this runtime came back with the settings a save restarted it for, so
    /// `last_apply` stops saying "restarting". The supervisor calls it after a restart
    /// that did not roll back.
    pub async fn record_applied(&self) {
        crate::settings::apply::applied(
            &*self.store,
            &*self.store,
            &*self.clock,
            self.settings_revision(),
        )
        .await;
    }

    /// Stops a runtime that was started but will not be used: its tasks end and its store
    /// closes, so the data directory is free again.
    pub async fn discard(self) {
        let stop = tokio_util::sync::CancellationToken::new();
        stop.cancel();
        if let Err(err) = self.run(stop).await {
            tracing::warn!(%err, "a hub that was not kept did not stop cleanly");
        }
    }
}
