//! What a connection in the reserve lane may ask for.
//!
//! The lane exists so a health probe and a signed-in person get through when the normal
//! places are taken. It serves `GET /healthz`, `GET /readyz` and any request that carries a
//! session cookie (the session itself is still checked by the handler); everything else is
//! answered with a short 503 and the connection is closed.

use axum::Router;
use axum::extract::Request;
use axum::http::{Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};

use crate::auth::session::COOKIE;

/// `app`, limited to health probes and requests with a session cookie.
pub(super) fn only_probes_and_sessions(app: Router) -> Router {
    app.layer(middleware::from_fn(filter))
}

async fn filter(request: Request, next: Next) -> Response {
    let probe =
        request.method() == Method::GET && matches!(request.uri().path(), "/healthz" | "/readyz");
    let prefix = format!("{COOKIE}=");
    let session = request
        .headers()
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|v| v.split(';').any(|pair| pair.trim().starts_with(&prefix)));
    if probe || session {
        return next.run(request).await;
    }
    (
        StatusCode::SERVICE_UNAVAILABLE,
        [(header::CONNECTION, "close"), (header::RETRY_AFTER, "10")],
        "the hub has too many open connections from this address; try again shortly",
    )
        .into_response()
}
