mod assistant_adapters;
mod capabilities;
mod commands;
mod context;
mod error;
mod events;
mod game_state_store;
mod privacy_lock;
mod server;
mod write_account;
mod write_social;
mod write_world_group;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio::sync::broadcast;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::Layer;
use vrcx_0_application_core::{
    format_runtime_output_event, recommended_tokio_max_blocking_threads,
    recommended_tokio_worker_threads, GuiRuntimeMode, RuntimeEventSink, RuntimeOutputLevel,
    RuntimeOutputMode, RuntimeTask, RuntimeTaskExecutor, RuntimeTaskHandle, TaskJoinFuture,
    TokioTaskHandle,
};
use vrcx_0_composition::{
    RuntimeHostComposition, RuntimeHostOptions, RuntimeHostProfile, RuntimeHostProfileExtension,
    RuntimeHostState, RuntimeHostStateBuilder, UnavailableGroupOrderSource,
};
use vrcx_0_platform::app_paths::resolve_app_data_dir;
use vrcx_0_platform::error_log::{
    append_headless_error_log, default_app_data_dir, ErrorLogWriter, HEADLESS_ERROR_LOG_FILE,
};

use crate::context::WebContext;
use crate::server::{build_router, log_startup, product_app_version, ServerState};

const DEFAULT_PORT: u16 = 8790;
const EVENT_BUFFER: usize = 256;
const HEALTHCHECK_FLAG: &str = "--healthcheck";

fn main() -> ExitCode {
    if std::env::args_os()
        .skip(1)
        .any(|argument| argument == HEALTHCHECK_FLAG)
    {
        return healthcheck();
    }
    build_adaptive_tokio_runtime().block_on(async_main())
}

/// Probes the host that is already listening on `VRCX0_WEB_PORT`.
///
/// Container health checks have no shell tool to call `/api/health` with, so
/// the binary asks itself. This must not start the runtime, bind a port or
/// print a token: it only opens one connection and reads the status line.
fn healthcheck() -> ExitCode {
    let port = std::env::var("VRCX0_WEB_PORT")
        .ok()
        .and_then(|value| value.trim().parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let outcome =
        TcpStream::connect_timeout(&address, Duration::from_secs(3)).and_then(|mut stream| {
            stream.set_read_timeout(Some(Duration::from_secs(3)))?;
            stream.set_write_timeout(Some(Duration::from_secs(3)))?;
            let request = format!(
                "GET /api/health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(request.as_bytes())?;
            let mut response = String::new();
            stream.read_to_string(&mut response)?;
            Ok(response)
        });
    match outcome {
        Ok(response) if response.starts_with("HTTP/1.1 200") => ExitCode::SUCCESS,
        Ok(response) => {
            let status = response.lines().next().unwrap_or_default();
            eprintln!("web host health check failed: unexpected response `{status}`");
            ExitCode::from(1)
        }
        Err(error) => {
            eprintln!("web host health check failed: {error}");
            ExitCode::from(1)
        }
    }
}

fn build_adaptive_tokio_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(recommended_tokio_worker_threads())
        .max_blocking_threads(recommended_tokio_max_blocking_threads())
        .thread_name("vrcx-0-web")
        .enable_all()
        .build()
        .expect("failed to build web host async runtime")
}

async fn async_main() -> ExitCode {
    init_tls_crypto_provider();

    let app_data_dir = match resolve_app_data_dir() {
        Ok(resolution) => {
            init_tracing(Some(resolution.current_dir.clone()));
            resolution
        }
        Err(error) => {
            let fallback_app_data = default_app_data_dir();
            init_tracing(fallback_app_data.clone());
            report_error(
                fallback_app_data.as_deref(),
                "web:data-dir",
                format!("web host data directory setup failed: {error}"),
            );
            return ExitCode::from(1);
        }
    };

    let config = match WebConfig::from_env() {
        Ok(config) => config,
        Err(message) => {
            report_error(
                Some(&app_data_dir.current_dir),
                "web:config",
                format!("web host configuration is invalid: {message}"),
            );
            return ExitCode::from(1);
        }
    };

    // Must run before `RuntimeHostState::new`: secrets-at-rest is a global
    // `OnceLock` and the first initializer wins.
    init_secrets_from_env();

    let state = match build_runtime_host_state(&config, app_data_dir.clone()) {
        Ok(state) => Arc::new(state),
        Err(error) => {
            report_error(
                Some(&app_data_dir.current_dir),
                "web:startup",
                format!("web host startup failed: {error}"),
            );
            return ExitCode::from(1);
        }
    };

    let (events, _) = broadcast::channel::<Arc<str>>(EVENT_BUFFER);
    state.set_event_sink(WebEventSink::new(events.clone()));

    // A missing stored session is expected on first run: the browser drives the
    // login through `app__vrchat_auth_session_*`.
    if let Err(error) = state
        .start_backend_runtime(GuiRuntimeMode::Foreground, None)
        .await
    {
        tracing::info!(%error, "backend runtime did not start authenticated; waiting for browser login");
    }

    let restart = Arc::new(tokio::sync::Notify::new());
    let context = Arc::new(WebContext::new(Arc::clone(&state), Arc::clone(&restart)));
    let listener =
        match vrcx_0_local_server::bind_listener(config.port, config.allow_lan_connections) {
            Ok(listener) => listener,
            Err(error) => {
                report_error(
                    Some(&app_data_dir.current_dir),
                    "web:listen",
                    format!("failed to bind port {}: {error}", config.port),
                );
                return ExitCode::from(1);
            }
        };

    let has_static = config.static_dir.is_some();
    let requires_token = config.token.is_some();
    let router = build_router(ServerState {
        context,
        events,
        token: Arc::new(std::sync::RwLock::new(
            config.token.as_deref().map(Arc::from),
        )),
        token_file: config.token_file.clone().map(Arc::new),
        static_dir: config.static_dir.map(Arc::new),
    });
    log_startup(
        config.port,
        config.allow_lan_connections,
        has_static,
        requires_token,
    );
    println!(
        "vrcx-0 web host is running on port {}. Press Ctrl+C to stop.",
        config.port
    );
    if let (true, Some(token)) = (config.generated_token, config.token.as_deref()) {
        match config.token_file.as_deref() {
            Some(path) => {
                println!(
                    "Access token (generated and saved to {}): {token}",
                    path.display()
                );
                println!("Keep that file: the settings page writes rotated tokens back to it.");
            }
            None => {
                println!("Access token (generated for this run): {token}");
                println!(
                    "Set VRCX0_WEB_TOKEN to keep it stable; without one a new token is \
                     generated on every start."
                );
            }
        }
    }

    let serve =
        axum::serve(listener, router).with_graceful_shutdown(shutdown_signal(Arc::clone(&restart)));
    if let Err(error) = serve.await {
        report_error(
            Some(&app_data_dir.current_dir),
            "web:serve",
            format!("web host server failed: {error}"),
        );
        state.stop_backend_runtime("serve-error");
        state.stop_runtime_tasks();
        return ExitCode::from(1);
    }

    state.stop_backend_runtime("shutdown");
    state.stop_runtime_tasks();
    ExitCode::SUCCESS
}

async fn shutdown_signal(restart: Arc<tokio::sync::Notify>) {
    tokio::select! {
        result = tokio::signal::ctrl_c() => {
            if let Err(error) = result {
                tracing::warn!(%error, "failed to wait for Ctrl+C");
            }
        }
        () = restart.notified() => {
            // A command (fresh database, prepared legacy migration) needs the
            // process to come back up with the new state on disk. Exit cleanly
            // and let the supervisor restart the host.
            tracing::info!("restart requested by a command; shutting down for a supervisor restart");
        }
    }
}

// ---------------------------------------------------------------------------
// Runtime host
// ---------------------------------------------------------------------------

/// The desktop shell's profile extension, reduced to nothing: there is no
/// window, tray, game log watcher or overlay to start here. Its presence is
/// what lets this host use the `Desktop` profile.
struct WebProfileExtension;

impl RuntimeHostProfileExtension for WebProfileExtension {}

/// Builds the runtime with the `Desktop` profile rather than `HeadlessData`.
///
/// `HeadlessData` would report `BackendRuntimeMode::Headless`, and the frontend
/// drops every realtime projection while the mode is headless
/// (`src/services/runtime-event-bridge/backendRealtimeProjection.ts`), so
/// friend, feed and notification updates would never reach the browser. The
/// desktop profile is also the one that encrypts stored secrets at rest.
///
/// The composition itself is host-neutral: game log, process monitor and
/// desktop services only exist inside the real desktop profile extension, so
/// nothing here reaches for them.
fn build_runtime_host_state(
    config: &WebConfig,
    app_data_dir: vrcx_0_platform::app_paths::AppDataDirResolution,
) -> Result<RuntimeHostState, vrcx_0_composition::Error> {
    RuntimeHostStateBuilder::new(RuntimeHostOptions {
        realtime_origin: config.realtime_origin.clone(),
        launched_from_autostart: false,
        app_data_dir,
        app_version: product_app_version(),
        profile: RuntimeHostProfile::Desktop,
        database_maintenance_cache_dir: None,
        task_executor: Some(Arc::new(TokioRuntimeTaskExecutor)),
    })?
    .finish(RuntimeHostComposition {
        local_game_context: Arc::new(vrcx_0_application_core::UnavailableLocalGameContextSource),
        group_order_source: Arc::new(UnavailableGroupOrderSource),
        friend_projection_observer: None,
        profile_extension: Some(Arc::new(WebProfileExtension)),
    })
}

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

struct WebConfig {
    port: u16,
    allow_lan_connections: bool,
    /// `None` when the operator asked for an open host: every request is
    /// accepted without a token. See `resolve_token`.
    token: Option<String>,
    /// True when no token was configured and the host generated one, so it
    /// has to be shown to the operator once at startup.
    generated_token: bool,
    /// The file the token was read from, when there is one. A rotation from the
    /// settings card is written back here, so it survives a restart.
    token_file: Option<PathBuf>,
    static_dir: Option<PathBuf>,
    realtime_origin: String,
}

impl WebConfig {
    fn from_env() -> Result<Self, String> {
        let port = match std::env::var("VRCX0_WEB_PORT") {
            Ok(value) => value
                .trim()
                .parse::<u16>()
                .map_err(|error| format!("VRCX0_WEB_PORT is not a valid port: {error}"))?,
            Err(_) => DEFAULT_PORT,
        };
        let allow_lan_connections = env_flag("VRCX0_WEB_ALLOW_LAN");
        let resolved = resolve_token()?;
        let static_dir = std::env::var("VRCX0_WEB_STATIC_DIR")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let realtime_origin = std::env::var("VRCX0_WEB_REALTIME_ORIGIN")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "http://localhost:9000".into());

        Ok(Self {
            port,
            allow_lan_connections,
            token: resolved.token,
            generated_token: resolved.generated,
            token_file: resolved.file,
            static_dir,
            realtime_origin,
        })
    }
}

/// The token the host starts with, where it came from, and whether it was
/// generated.
struct ResolvedToken {
    token: Option<String>,
    generated: bool,
    /// The file the token was read from, when the operator keeps it in one.
    file: Option<PathBuf>,
}

/// Resolves the shared bearer token, and whether the host generated it.
///
/// `VRCX0_WEB_TOKEN_FILE` wins over `VRCX0_WEB_TOKEN`. An explicitly empty
/// value in either one — or `VRCX0_WEB_NO_TOKEN=1` — turns authentication off
/// (`token: None`): useful behind a trusted LAN or an authenticating reverse
/// proxy. With none of them set a fresh token is generated; the caller prints
/// it once, because nothing else would ever reveal it. There is no minimum
/// length: the value is only ever compared.
///
/// A token read from a file is also written back to that file when the settings
/// card rotates it, so a rotation survives a restart instead of silently
/// reverting to whatever the file held before. That is also why a token file
/// that does not exist yet is created with a generated token rather than
/// refused: the first start is the normal case, and a file is the only place a
/// rotation can be saved.
fn resolve_token() -> Result<ResolvedToken, String> {
    if env_flag("VRCX0_WEB_NO_TOKEN") {
        return Ok(ResolvedToken {
            token: None,
            generated: false,
            file: None,
        });
    }

    if let Ok(path) = std::env::var("VRCX0_WEB_TOKEN_FILE") {
        let path = path.trim();
        if !path.is_empty() {
            let contents = match std::fs::read_to_string(path) {
                Ok(contents) => contents,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    let token = vrcx_0_local_server::generate_token()
                        .map_err(|error| format!("failed to generate a web token: {error}"))?;
                    write_new_token_file(path, &token)?;
                    return Ok(ResolvedToken {
                        token: Some(token),
                        generated: true,
                        file: Some(PathBuf::from(path)),
                    });
                }
                Err(error) => {
                    return Err(format!("failed to read VRCX0_WEB_TOKEN_FILE: {error}"));
                }
            };
            let token = contents.trim().to_string();
            return Ok(ResolvedToken {
                token: (!token.is_empty()).then_some(token),
                generated: false,
                file: Some(PathBuf::from(path)),
            });
        }
    }

    match std::env::var("VRCX0_WEB_TOKEN") {
        Ok(value) => {
            let token = value.trim().to_string();
            Ok(ResolvedToken {
                token: (!token.is_empty()).then_some(token),
                generated: false,
                file: None,
            })
        }
        Err(_) => vrcx_0_local_server::generate_token()
            .map(|token| ResolvedToken {
                token: Some(token),
                generated: true,
                file: None,
            })
            .map_err(|error| format!("failed to generate a web token: {error}")),
    }
}

/// Writes a freshly generated token to a token file that did not exist yet.
///
/// The file is created private to the current user, because it is the
/// credential for the whole account. Failing to create it is an error rather
/// than a fallback to a token nobody can see: without the file the next
/// rotation would have nowhere to go.
fn write_new_token_file(path: &str, token: &str) -> Result<(), String> {
    use std::io::Write;

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|error| format!("failed to create VRCX0_WEB_TOKEN_FILE {path}: {error}"))?;
    file.write_all(format!("{token}\n").as_bytes())
        .map_err(|error| format!("failed to write VRCX0_WEB_TOKEN_FILE {path}: {error}"))
}

fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

/// Overrides the machine-id derived secrets key with a stable, portable one so
/// the profile database keeps working when the container moves.
fn init_secrets_from_env() {
    let Some(secret) = std::env::var("VRCX0_WEB_SECRETS_KEY")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    else {
        return;
    };

    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(b"vrcx-0-web-secrets-v1");
    hasher.update(secret.as_bytes());
    let key: [u8; 32] = hasher.finalize().into();
    vrcx_0_persistence::secrets::init_secrets(Some(key), true);
}

// ---------------------------------------------------------------------------
// Runtime plumbing
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct WebEventSink {
    events: broadcast::Sender<Arc<str>>,
}

impl WebEventSink {
    fn new(events: broadcast::Sender<Arc<str>>) -> Self {
        Self { events }
    }
}

impl RuntimeEventSink for WebEventSink {
    fn emit(&self, event: &str, payload: Value) {
        if let Some(output) =
            format_runtime_output_event(RuntimeOutputMode::Headless, event, &payload)
        {
            match output.level {
                RuntimeOutputLevel::Info => tracing::info!("{}", output.message),
                RuntimeOutputLevel::Warn => tracing::warn!("{}", output.message),
                RuntimeOutputLevel::Error => tracing::error!("{}", output.message),
            }
        }

        let frame = serde_json::json!({ "event": event, "payload": payload });
        match serde_json::to_string(&frame) {
            Ok(frame) => {
                // A send error only means no browser is connected.
                let _ = self.events.send(Arc::from(frame));
            }
            Err(error) => tracing::warn!(%error, event, "failed to encode runtime event"),
        }
    }
}

#[derive(Clone)]
struct TokioRuntimeTaskExecutor;

impl RuntimeTaskExecutor for TokioRuntimeTaskExecutor {
    fn spawn(&self, task: RuntimeTask) -> Box<dyn RuntimeTaskHandle> {
        Box::new(TokioTaskHandle::new(
            tokio::spawn(task),
            block_on_runtime_task,
        ))
    }
}

fn block_on_runtime_task(future: TaskJoinFuture<'_>) -> Option<bool> {
    match tokio::runtime::Handle::try_current() {
        Ok(handle) if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => {
            Some(tokio::task::block_in_place(|| handle.block_on(future)))
        }
        Ok(_) => None,
        Err(_) => None,
    }
}

fn init_tls_crypto_provider() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

fn init_tracing(app_data: Option<PathBuf>) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "vrcx_0=info".into());
    let Some(app_data) = app_data else {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(false)
            .init();
        return;
    };

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_target(false)
                .with_filter(filter),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(move || {
                    ErrorLogWriter::with_file_name(app_data.clone(), HEADLESS_ERROR_LOG_FILE)
                })
                .with_filter(LevelFilter::ERROR),
        )
        .init();
}

fn report_error(app_data: Option<&std::path::Path>, source: &str, message: impl AsRef<str>) {
    let message = message.as_ref();
    eprintln!("{message}");
    if let Some(app_data) = app_data {
        append_headless_error_log(app_data, source, message);
    }
}
