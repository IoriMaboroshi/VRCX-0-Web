use serde::Serialize;
use vrcx_0_contracts::ConfigReadEntry;
use vrcx_0_platform::host_capabilities::{current_host_architecture, current_host_platform};

/// Same JSON shape as `vrcx_0_host_desktop::host_capabilities::CapabilityStatus`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityStatus {
    pub supported: bool,
    pub enabled: bool,
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl CapabilityStatus {
    fn available() -> Self {
        Self {
            supported: true,
            enabled: true,
            available: true,
            reason: None,
        }
    }

    fn unsupported(reason: &str) -> Self {
        Self {
            supported: false,
            enabled: false,
            available: false,
            reason: Some(reason.into()),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LinuxPackageKind {
    Unknown,
}

/// The web host has no desktop shell, so every game/window/registry capability
/// reports itself unsupported and the frontend hides those surfaces.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostCapabilities {
    pub platform: vrcx_0_platform::host_capabilities::HostPlatform,
    pub arch: vrcx_0_platform::host_capabilities::HostArchitecture,
    pub linux_package_kind: LinuxPackageKind,
    pub local_database: CapabilityStatus,
    pub websocket_runtime: CapabilityStatus,
    pub game_log_watcher: CapabilityStatus,
    pub runtime_game_log_ingest: CapabilityStatus,
    pub runtime_game_log_side_effects: CapabilityStatus,
    pub runtime_game_client_lifecycle: CapabilityStatus,
    pub runtime_realtime_transport: CapabilityStatus,
    pub game_process_monitor: CapabilityStatus,
    pub vrchat_path_discovery: CapabilityStatus,
    pub steam_library_discovery: CapabilityStatus,
    pub steam_runtime_integration: CapabilityStatus,
    pub registry_prefs: CapabilityStatus,
    pub game_launch: CapabilityStatus,
    pub vrchat_launch_pipe: CapabilityStatus,
    pub screenshot_cache: CapabilityStatus,
}

const NO_DESKTOP: &str = "Not available in the web host.";

impl HostCapabilities {
    pub fn current() -> Self {
        Self {
            platform: current_host_platform(),
            arch: current_host_architecture(),
            linux_package_kind: LinuxPackageKind::Unknown,
            local_database: CapabilityStatus::available(),
            websocket_runtime: CapabilityStatus::available(),
            game_log_watcher: CapabilityStatus::unsupported(NO_DESKTOP),
            runtime_game_log_ingest: CapabilityStatus::unsupported(NO_DESKTOP),
            runtime_game_log_side_effects: CapabilityStatus::unsupported(NO_DESKTOP),
            runtime_game_client_lifecycle: CapabilityStatus::unsupported(NO_DESKTOP),
            runtime_realtime_transport: CapabilityStatus::available(),
            game_process_monitor: CapabilityStatus::unsupported(NO_DESKTOP),
            vrchat_path_discovery: CapabilityStatus::unsupported(NO_DESKTOP),
            steam_library_discovery: CapabilityStatus::unsupported(NO_DESKTOP),
            steam_runtime_integration: CapabilityStatus::unsupported(NO_DESKTOP),
            registry_prefs: CapabilityStatus::unsupported(NO_DESKTOP),
            game_launch: CapabilityStatus::unsupported(NO_DESKTOP),
            vrchat_launch_pipe: CapabilityStatus::unsupported(NO_DESKTOP),
            screenshot_cache: CapabilityStatus::unsupported(NO_DESKTOP),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupBootstrapSnapshot {
    pub host_capabilities: HostCapabilities,
    pub config_entries: Vec<ConfigReadEntry>,
    pub system_language: String,
    pub system_culture: String,
}

pub fn system_language() -> String {
    normalize_locale(sys_locale::get_locale().unwrap_or_else(|| "en".into()))
}

pub fn system_culture() -> String {
    normalize_locale(sys_locale::get_locale().unwrap_or_else(|| "en-US".into()))
}

fn normalize_locale(locale: String) -> String {
    locale.replace('_', "-")
}

/// `app__feed_logger_status` — the web host never pairs with a recorder.
pub fn feed_logger_probe() -> serde_json::Value {
    serde_json::json!({ "state": "notConfigured" })
}

/// `app__integration_api_status` — the desktop integration API is not served here.
pub fn integration_api_status() -> serde_json::Value {
    serde_json::json!({
        "enabled": false,
        "allowLanConnections": false,
        "state": "disabled",
        "port": 0,
        "token": "",
        "activeConnections": 0,
        "lastError": null
    })
}
