//! Constant-time webhook authentication, and the timestamp that makes a signed request
//! good for one window only.

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use domovoi_config::hub::{WebhookAuth, WebhookConfig};
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use secrecy::{ExposeSecret, SecretString};
use sha2::Sha256;

use crate::auth::bearer::verify_bearer;

/// The header carrying `sha256=<hex>`, for `auth = "hmac"`. With a timestamp it signs
/// `<timestamp>.<body>`; without one, the body alone.
pub const SIGNATURE_HEADER: &str = "x-domovoi-signature";

/// The header carrying the Unix time in seconds that the signature covers.
pub const TIMESTAMP_HEADER: &str = "x-domovoi-timestamp";

/// How far a signed timestamp may be from the hub's clock, either way.
pub const WINDOW: SignedDuration = SignedDuration::from_mins(5);

/// A verified request that carried a timestamp: it may be accepted once, until `expires`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Signed {
    /// The signature, which names this exact request.
    pub mac: [u8; 32],
    /// When the request would be refused as stale anyway, so it need not be remembered.
    pub expires: Timestamp,
}

/// Why a request was refused: the status to answer and a sentence for the log that never
/// repeats what the sender supplied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Refusal {
    /// The HTTP status.
    pub status: StatusCode,
    /// The reason, for the log.
    pub reason: &'static str,
}

const fn unauthorized(reason: &'static str) -> Refusal {
    Refusal {
        status: StatusCode::UNAUTHORIZED,
        reason,
    }
}

/// Checks the request's credentials at `now`. A timestamped HMAC request returns
/// [`Signed`], which the caller must accept only once.
pub(super) fn check(
    config: &WebhookConfig,
    headers: &HeaderMap,
    body: &[u8],
    now: Timestamp,
) -> Result<Option<Signed>, Refusal> {
    let secret = config.secret.value();
    match config.auth {
        WebhookAuth::Bearer => {
            if verify_bearer(secret, headers.get(header::AUTHORIZATION)) {
                Ok(None)
            } else if headers.contains_key(header::AUTHORIZATION) {
                Err(unauthorized(
                    "the bearer token does not match the hook secret",
                ))
            } else {
                Err(unauthorized("the request has no Authorization header"))
            }
        }
        WebhookAuth::Hmac => check_hmac(config, secret, headers, body, now),
    }
}

fn check_hmac(
    config: &WebhookConfig,
    secret: &SecretString,
    headers: &HeaderMap,
    body: &[u8],
    now: Timestamp,
) -> Result<Option<Signed>, Refusal> {
    let Some(signature) = headers.get(SIGNATURE_HEADER) else {
        return Err(unauthorized(
            "the request has no x-domovoi-signature header",
        ));
    };
    let Some(stamp) = headers.get(TIMESTAMP_HEADER) else {
        if config.require_timestamp {
            return Err(unauthorized(
                "the request has no x-domovoi-timestamp header, and this webhook requires one",
            ));
        }
        return if verify(secret, &[body], signature).is_some() {
            Ok(None)
        } else {
            Err(unauthorized(
                "the signature does not match the body and the hook secret",
            ))
        };
    };
    let Some(mac) = verify(secret, &[stamp.as_bytes(), b".", body], signature) else {
        return Err(unauthorized(
            "the signature does not match the timestamp, the body and the hook secret",
        ));
    };
    let Some(signed_at) = stamp
        .to_str()
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .and_then(|s| Timestamp::from_second(s).ok())
    else {
        return Err(unauthorized(
            "the x-domovoi-timestamp header is not a Unix time in seconds",
        ));
    };
    if now.duration_since(signed_at).abs() > WINDOW {
        return Err(unauthorized(
            "the signed timestamp is more than five minutes from the hub's clock",
        ));
    }
    let expires = signed_at.checked_add(WINDOW).unwrap_or(signed_at);
    Ok(Some(Signed { mac, expires }))
}

/// Verifies `signature` over the concatenated `parts` and returns the signature bytes.
fn verify(secret: &SecretString, parts: &[&[u8]], signature: &HeaderValue) -> Option<[u8; 32]> {
    let encoded = signature
        .to_str()
        .ok()
        .and_then(|value| value.strip_prefix("sha256="))
        .and_then(|value| hex::decode(value).ok())?;
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.expose_secret().as_bytes()).ok()?;
    for part in parts {
        mac.update(part);
    }
    mac.verify_slice(&encoded).ok()?;
    encoded.try_into().ok()
}
