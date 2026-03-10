//! Auth routes.
//!
//! Authentication is handled by self-hosted GoTrue (Supabase Auth).
//! The frontend communicates with GoTrue directly via @supabase/auth-js.
//! This server only validates the JWTs issued by GoTrue.
//!
//! These routes expose metadata (available providers) and optionally
//! proxy auth requests to GoTrue for clients that prefer a single base URL.

use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{any, get},
    Router,
};
use serde::Serialize;

use crate::AppState;

/// HTTP client for GoTrue proxy — must NOT follow redirects so that
/// 302s (OAuth authorize → Google/GitHub) are returned to the browser.
static GOTRUE_CLIENT: std::sync::LazyLock<reqwest::Client> = std::sync::LazyLock::new(|| {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .expect("Failed to build GoTrue proxy HTTP client")
});

/// Auth providers response — tells the frontend which providers GoTrue has enabled.
#[derive(Debug, Serialize)]
pub struct AuthProvidersResponse {
    pub google: bool,
    pub github: bool,
    pub email: bool,
    pub gotrue_url: String,
}

/// GET /auth/providers
async fn get_providers(State(state): State<AppState>) -> axum::Json<AuthProvidersResponse> {
    axum::Json(AuthProvidersResponse {
        google: state.config.has_google_oauth(),
        github: state.config.has_github_oauth(),
        email: state.config.has_email(),
        gotrue_url: state.config.gotrue_url.clone(),
    })
}

/// ANY /auth/gotrue/* — Reverse-proxy all GoTrue endpoints.
///
/// The frontend can call `/auth/gotrue/token`, `/auth/gotrue/user`, etc.
/// and this handler forwards the request to the configured GoTrue instance.
async fn proxy_gotrue(
    State(state): State<AppState>,
    req: axum::extract::Request,
) -> impl IntoResponse {
    let gotrue_url = &state.config.gotrue_url;
    // nest("/auth", ...) strips the "/auth" prefix, so the handler sees "/gotrue/..."
    let path = req
        .uri()
        .path()
        .trim_start_matches("/gotrue");
    let query = req.uri().query().map(|q| format!("?{q}")).unwrap_or_default();
    let target = format!("{gotrue_url}{path}{query}");

    let method = req.method().clone();
    let headers = req.headers().clone();
    let body = axum::body::to_bytes(req.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap_or_default();

    let mut proxy_req = GOTRUE_CLIENT.request(method, &target);
    for (name, value) in &headers {
        if name != axum::http::header::HOST {
            if let Ok(v) = value.to_str() {
                proxy_req = proxy_req.header(name, v);
            }
        }
    }
    let proxy_req = proxy_req.body(body);

    match proxy_req.send().await {
        Ok(resp) => {
            let status = StatusCode::from_u16(resp.status().as_u16())
                .unwrap_or(StatusCode::BAD_GATEWAY);
            let mut builder = Response::builder().status(status);
            // Forward all response headers (Location for redirects, Set-Cookie, etc.)
            for (name, value) in resp.headers() {
                builder = builder.header(name, value);
            }
            let body = resp.bytes().await.unwrap_or_default();
            builder
                .body(axum::body::Body::from(body))
                .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response())
        }
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            format!("GoTrue proxy error: {e}"),
        )
            .into_response(),
    }
}

/// Build auth routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/providers", get(get_providers))
        .route("/gotrue/{*path}", any(proxy_gotrue))
}
