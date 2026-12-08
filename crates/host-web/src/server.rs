use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use axum::extract::{DefaultBodyLimit, Request, State, WebSocketUpgrade};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::broadcast;
use tracing::{info, warn};

use crate::commands;
use crate::context::WebContext;

pub const EVENTS_SUBPROTOCOL: &str = "vrcx0.web.v1";
/// Upper bound for a `/api/command` body. Prints and gallery images arrive as
/// base64 inside the JSON envelope, so the limit has to sit well above their
/// VRChat size cap; anything larger is refused before it is buffered.
const MAX_COMMAND_BODY_BYTES: usize = 32 * 1024 * 1024;
const EVENTS_TOKEN_PREFIX: &str = "vrcx0.web.token.";
/// Cookie the frontend sets after its token prompt, so `<img src>` and the
/// WebSocket handshake (which cannot send an Authorization header) authenticate.
pub const WEB_TOKEN_COOKIE: &str = "vrcx0_web_token";

/// The custom protocols `convertFileSrc` is called with in the frontend.
const MEDIA_PROTOCOLS: [&str; 4] = ["asset", "vrcx-0-img", "vrcx-0-thumb", "vrcx-0-bg-img"];

/// Not a Tauri command: the web build's settings card rotates the shared token
/// through this, and the host applies it in-process.
pub const ROTATE_TOKEN_COMMAND: &str = "web__rotate_token";

#[derive(Debug, Deserialize)]
struct RotateTokenRequest {
    /// The new token; an empty value turns the host open.
    #[serde(default)]
    token: String,
}

/// Applies a token rotation requested by an already-authenticated client.
///
/// Deliberately not reachable without the current token: `authorize_request`
/// runs first, so the caller has proved it may change the credential.
///
/// The new token is also written back to the file it was read from, so it
/// survives a restart. Without that, the next start would silently revert to
/// the token the file still holds.
fn rotate_token(state: &ServerState, args: &Value) -> Response {
    let request: RotateTokenRequest = match serde_json::from_value(args.clone()) {
        Ok(request) => request,
        Err(error) => {
            return (
                StatusCode::BAD_REQUEST,
                axum::Json(json!({
                    "code": "custom",
                    "message": format!("Invalid rotate token request: {error}")
                })),
            )
                .into_response();
        }
    };

    let token = request.token.trim().to_string();
    let open = token.is_empty();
    // Persist before swapping anything in: a failed write must leave both the
    // running host and the file on the old token, rather than a token that
    // works now and is gone after a restart.
    let persisted = match persist_token(state, &token) {
        Ok(persisted) => persisted,
        Err(message) => {
            warn!(%message, "refused to rotate the web host token");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(json!({ "code": "custom", "message": message })),
            )
                .into_response();
        }
    };
    replace_token(state, Some(token));
    if open {
        warn!(
            "web host token cleared at runtime; anyone who can reach this port reads the account"
        );
    } else if persisted {
        info!("web host token rotated at runtime and saved to the token file");
    } else {
        warn!(
            "web host token rotated at runtime only; it is not stored in a token file, so a restart reverts it"
        );
    }

    axum::Json(json!({
        "ok": true,
        "requiresToken": !open,
        "persisted": persisted,
    }))
    .into_response()
}

/// Writes `token` to the token file, reporting whether anything was stored.
///
/// `Ok(false)` means the host was started without a token file (`VRCX0_WEB_TOKEN`
/// or a generated token), so there is nowhere to keep the rotation.
fn persist_token(state: &ServerState, token: &str) -> Result<bool, String> {
    let Some(path) = state.token_file.as_deref() else {
        return Ok(false);
    };
    std::fs::write(path, format!("{token}\n")).map_err(|error| {
        format!(
            "failed to save the new token to {}: {error}",
            path.display()
        )
    })?;
    Ok(true)
}

#[derive(Clone)]
pub struct ServerState {
    pub context: Arc<WebContext>,
    pub events: broadcast::Sender<Arc<str>>,
    /// `None` when the host was started without a token: every request is
    /// accepted, which only makes sense on a trusted network.
    ///
    /// Wrapped in a lock so the settings card can rotate it at runtime; the
    /// middleware reads it on every request.
    pub token: Arc<std::sync::RwLock<Option<Arc<str>>>>,
    /// The file the token was read from, if any. Rotations are saved here so
    /// they outlive the process.
    pub token_file: Option<Arc<PathBuf>>,
    pub static_dir: Option<Arc<PathBuf>>,
}

pub fn build_router(state: ServerState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/command", post(command))
        .route("/api/events", get(events))
        .route("/media/{protocol}/{*path}", get(media_handler))
        // The command endpoint carries base64 image uploads (gallery images,
        // VRC+ icons, prints, emoji), which axum's 2 MiB default would reject
        // long before the request reaches the VRChat API.
        .layer(DefaultBodyLimit::max(MAX_COMMAND_BODY_BYTES))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            authorize_request,
        ))
        .fallback(static_handler)
        .with_state(state)
}

// ---------------------------------------------------------------------------
// Auth
// ---------------------------------------------------------------------------

async fn authorize_request(
    State(state): State<ServerState>,
    headers: HeaderMap,
    request: Request,
    next: Next,
) -> Response {
    // `/api/health` stays unauthenticated so container probes work; it exposes
    // no account data.
    let path = request.uri().path();
    if path == "/api/health" {
        return next.run(request).await;
    }
    // The frontend bundle itself carries no account data, and a browser cannot
    // attach an `Authorization` header to the very first navigation — so the
    // static assets must be reachable before the token prompt can appear.
    // Everything that touches account state (`/api/*`, `/media/*`) is below.
    if !path.starts_with("/api/") && !path.starts_with("/media/") {
        return next.run(request).await;
    }

    // An open host (no token configured) skips the check entirely.
    let expected = {
        let guard = state
            .token
            .read()
            .unwrap_or_else(|error| error.into_inner());
        guard.clone()
    };
    let Some(expected) = expected else {
        return next.run(request).await;
    };

    let authorization =
        vrcx_0_local_server::header_to_str(&headers, header::AUTHORIZATION.as_str());
    let subprotocols =
        vrcx_0_local_server::header_to_str(&headers, "sec-websocket-protocol").unwrap_or_default();
    let supplied = authorization
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(ToOwned::to_owned)
        .or_else(|| {
            subprotocols
                .split(',')
                .map(str::trim)
                .find_map(|value| value.strip_prefix(EVENTS_TOKEN_PREFIX))
                .map(ToOwned::to_owned)
        })
        // `<img src>` and the WebSocket handshake cannot carry an
        // Authorization header, so read-only GETs also accept the cookie the
        // frontend sets after the first token prompt.
        .or_else(|| {
            (request.method() == axum::http::Method::GET)
                .then(|| cookie_token(&headers))
                .flatten()
        })
        // Same reason, for clients that cannot set cookies.
        .or_else(|| query_token(request.uri().query()));

    match supplied {
        Some(token) if vrcx_0_local_server::tokens_match(&token, &expected) => {
            next.run(request).await
        }
        _ => (StatusCode::UNAUTHORIZED, "unauthorized").into_response(),
    }
}

/// Replaces the token every subsequent request must present.
///
/// An empty value turns the host open, matching `VRCX0_WEB_NO_TOKEN`.
pub fn replace_token(state: &ServerState, token: Option<String>) {
    let mut guard = state
        .token
        .write()
        .unwrap_or_else(|error| error.into_inner());
    *guard = token
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(Arc::from);
}

fn query_token(query: Option<&str>) -> Option<String> {
    let raw = query?
        .split('&')
        .find_map(|pair| pair.strip_prefix("token="))?;
    percent_encoding::percent_decode_str(raw)
        .decode_utf8()
        .ok()
        .map(|value| value.into_owned())
}

fn cookie_token(headers: &HeaderMap) -> Option<String> {
    let cookies = vrcx_0_local_server::header_to_str(headers, header::COOKIE.as_str())?;
    cookies.split(';').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name.trim() == WEB_TOKEN_COOKIE).then(|| value.trim().to_owned())
    })
}

// ---------------------------------------------------------------------------
// Routes
// ---------------------------------------------------------------------------

async fn health(State(state): State<ServerState>) -> impl IntoResponse {
    let snapshot = state.context.state.snapshot_backend_runtime();
    let requires_token = state
        .token
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .is_some();
    axum::Json(json!({
        "ok": true,
        "protocol": 1,
        // The upstream release this host was built from. It is deliberately not
        // the web host's own version: `app_version` is also the VRChat user
        // agent, the profile backup manifest version and the database upgrade
        // log's `appVersion`, so it has to keep meaning "which VRCX-0".
        "appVersion": product_app_version(),
        // Version of this web host build (the `vrcx-0-host-web` crate).
        "webVersion": env!("CARGO_PKG_VERSION"),
        // Lets the frontend skip its token prompt on an open host.
        "requiresToken": requires_token,
        // The token prompt appears before the app can boot (the first invoke
        // gets a 401), so it cannot read the interface language from the app.
        // This endpoint is unauthenticated and exposes no account data.
        "language": configured_language(&state),
        "backendRuntime": snapshot,
    }))
}

/// The stored `appLanguage` preference, if any.
fn configured_language(state: &ServerState) -> Option<String> {
    let store = state.context.state.desktop_assembly().profile_config();
    store
        .get_raw("appLanguage")
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

#[derive(Debug, Deserialize)]
struct CommandRequest {
    command: String,
    #[serde(default)]
    args: Value,
}

async fn command(
    State(state): State<ServerState>,
    axum::Json(request): axum::Json<CommandRequest>,
) -> Response {
    let command = request.command.as_str();
    // The settings card rotates the shared token, which has to take effect for
    // the very next request — so it is handled here, where the token lives.
    if command == ROTATE_TOKEN_COMMAND {
        return rotate_token(&state, &request.args);
    }
    match commands::dispatch(&state.context, command, &request.args).await {
        Ok(value) => axum::Json(value).into_response(),
        Err(error) => {
            if error.is_unavailable() {
                // The browser asks for the whole desktop surface; a one-line log
                // keeps the gap visible without drowning in 501s.
                warn!(command, "command is not served by the web host");
            }
            let status = if error.is_unavailable() {
                StatusCode::NOT_IMPLEMENTED
            } else {
                StatusCode::BAD_REQUEST
            };
            (status, axum::Json(error.payload().clone())).into_response()
        }
    }
}

async fn events(State(state): State<ServerState>, upgrade: WebSocketUpgrade) -> Response {
    // Subscribe before the upgrade so no event is lost while the browser is
    // still receiving its resync frames.
    let receiver = state.events.subscribe();
    let context = Arc::clone(&state.context);
    upgrade
        .protocols([EVENTS_SUBPROTOCOL])
        .on_upgrade(move |socket| crate::events::run_session(socket, receiver, context))
}

// ---------------------------------------------------------------------------
// Media
// ---------------------------------------------------------------------------

/// HTTP stand-in for the desktop `vrcx-0-img` / `vrcx-0-thumb` /
/// `vrcx-0-bg-img` custom protocols, which the frontend reaches through
/// `convertFileSrc(filePath, protocol)` — hence `/media/<protocol>/<path>`.
/// The guards mirror `src-tauri/src/bootstrap/protocol.rs`, minus the roots
/// that only exist on a gaming PC (VRChat's own directories): this host may
/// only serve files under its own profile paths.
async fn media_handler(
    State(state): State<ServerState>,
    axum::extract::Path((protocol, raw_path)): axum::extract::Path<(String, String)>,
) -> Response {
    if !MEDIA_PROTOCOLS.contains(&protocol.as_str()) {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }

    let path = match percent_encoding::percent_decode_str(&raw_path).decode_utf8() {
        Ok(path) => PathBuf::from(path.as_ref()),
        Err(_) => return (StatusCode::BAD_REQUEST, "invalid path").into_response(),
    };

    let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    };
    let content_type = if extension.eq_ignore_ascii_case("png") {
        "image/png"
    } else if extension.eq_ignore_ascii_case("webp") {
        "image/webp"
    } else if extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg") {
        "image/jpeg"
    } else {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    };

    let paths = state.context.state.paths();
    let allowed = vrcx_0_platform::path_utils::is_path_inside_directory(&path, &paths.app_data)
        || vrcx_0_platform::path_utils::is_path_inside_directory(&path, &paths.image_cache)
        || vrcx_0_platform::path_utils::is_path_inside_directory(&path, &paths.screenshot_thumbs);
    if !allowed {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }

    match tokio::fs::read(&path).await {
        Ok(bytes) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, content_type)],
            bytes,
        )
            .into_response(),
        Err(_) => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}

async fn static_handler(State(state): State<ServerState>, request: Request) -> Response {
    let Some(static_dir) = state.static_dir.clone() else {
        return (
            StatusCode::NOT_FOUND,
            "Static frontend is not configured (set VRCX0_WEB_STATIC_DIR).",
        )
            .into_response();
    };

    let path = request.uri().path().trim_start_matches('/');
    let candidate = match sanitize_relative_path(path) {
        Some(candidate) => candidate,
        None => return (StatusCode::BAD_REQUEST, "invalid path").into_response(),
    };

    let file_path = static_dir.join(candidate);
    match tokio::fs::read(&file_path).await {
        Ok(bytes) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, content_type(&file_path))],
            bytes,
        )
            .into_response(),
        Err(_) => match tokio::fs::read(static_dir.join("index.html")).await {
            // SPA fallback: client-side routes must resolve to index.html.
            Ok(bytes) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                bytes,
            )
                .into_response(),
            Err(_) => (StatusCode::NOT_FOUND, "not found").into_response(),
        },
    }
}

fn sanitize_relative_path(path: &str) -> Option<PathBuf> {
    let mut sanitized = PathBuf::new();
    for component in Path::new(path).components() {
        match component {
            Component::Normal(part) => sanitized.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(sanitized)
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|value| value.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("wasm") => "application/wasm",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

pub fn product_app_version() -> String {
    const TAURI_CONFIG: &str = include_str!("../../../src-tauri/tauri.conf.json");
    serde_json::from_str::<Value>(TAURI_CONFIG)
        .ok()
        .and_then(|value| {
            value
                .get("version")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|version| !version.is_empty())
                .map(ToOwned::to_owned)
        })
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").into())
}

pub fn log_startup(port: u16, allow_lan_connections: bool, has_static: bool, requires_token: bool) {
    if !requires_token {
        warn!(
            port,
            allow_lan_connections, "vrcx-0 web host listening WITHOUT a token; anyone who can reach this port reads the account"
        );
    }
    info!(
        port,
        allow_lan_connections, has_static, requires_token, "vrcx-0 web host listening"
    );
}
