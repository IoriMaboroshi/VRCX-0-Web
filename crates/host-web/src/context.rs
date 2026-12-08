use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use vrcx_0_application::auth::VrchatConfigRuntime;
use vrcx_0_application::favorites::FavoriteDetailsRuntime;
use vrcx_0_application::profile::{
    BackgroundImageService, CommunityThemeService, DatabaseUpgradeRuntime,
    UnavailableBackgroundImageFileResolver,
};
use vrcx_0_application::remote::{VrchatApiRuntime, VrchatRemoteFacade, WorldRemoteRuntime};
use vrcx_0_application::social::{
    CurrentUserMutationRuntime, GroupMembershipBatchCoordinator, GroupModerationBatchCoordinator,
    UserDialogTabCountsRuntime, UserDialogTabCountsSource,
};
use vrcx_0_application_core::{RuntimeAuthScope, RuntimeAuthScopeObserver, WebClient, WorldCache};
use vrcx_0_application_realtime::RealtimeHostRuntime;
use vrcx_0_composition::RuntimeHostState;
use vrcx_0_contracts::LegacyMigrationPaths;
use vrcx_0_core::vrchat_endpoints::VRCHAT_API_DEFAULT_ENDPOINT;
use vrcx_0_outbound_adapters::{
    CachedWorldResponseProjection, ExternalBackgroundImageRemote, ExternalCommunityThemeRemote,
    LocalDataStore, LocalDatabaseUpgradeStore, LocalMediaUploadAdapter, LocalPrintAdapter,
    LocalProfileBioStore, LocalUserDialogTabCountsSource, VrchatApiRemote, VrchatConfigAdapter,
    VrchatCurrentUserMutationRemote, VrchatFavoriteRemote, VrchatWorldRemote,
};
use vrcx_0_persistence::storage::StorageService;

use crate::error::WebError;
use crate::privacy_lock::PrivacyLockRuntime;

pub type CommandResult = Result<serde_json::Value, WebError>;

/// Everything a command needs, assembled exactly like the desktop host
/// (`crates/runtime-host-desktop/src/state/assembly/remote.rs`) but using
/// only host-neutral crates.
pub struct WebContext {
    pub state: Arc<RuntimeHostState>,
    pub store: LocalDataStore,
    pub realtime: Arc<RealtimeHostRuntime>,
    pub world_cache: Arc<WorldCache>,
    pub auth_scope: RuntimeAuthScope,
    pub remote: VrchatRemoteFacade,
    /// Port of `DesktopWorldsRuntime`. `crates/composition` does not build one,
    /// so the web host assembles it the same way
    /// `runtime-host-desktop/src/state/assembly/remote.rs` does. Only the read
    /// operations are ever called from here.
    pub worlds: WorldRemoteRuntime,
    /// Port of `DesktopSocialOps::user_dialog_tab_counts`; keeps the TTL cache
    /// the desktop host holds.
    pub user_dialog_tab_counts: UserDialogTabCountsRuntime,
    pub user_dialog_tab_counts_source: Arc<dyn UserDialogTabCountsSource>,
    /// Port of the desktop batch coordinators (`DesktopSocialOps`). They are
    /// held here so their "already running" guard survives between requests.
    pub group_membership_batches: GroupMembershipBatchCoordinator,
    pub group_moderation_batches: GroupModerationBatchCoordinator,
    pub vrchat_config: VrchatConfigRuntime,
    /// Port of `DesktopRuntimeHostState::current_user_mutations()`: the only
    /// write path to the signed-in user's own VRChat profile.
    pub current_user_mutations: CurrentUserMutationRuntime,
    /// Port of the print adapter the desktop media runtime holds; backs the
    /// print favorite list.
    pub prints: LocalPrintAdapter,
    /// Mirrors `DesktopRuntimeHostState::database_upgrade()`, minus the desktop
    /// telemetry flush and restart handling.
    pub database_upgrade: DatabaseUpgradeRuntime,
    /// Port of `DesktopRuntimeHostState::favorite_details()`: pulls favorite
    /// world/avatar details from VRChat and fills the local caches.
    pub favorite_details: FavoriteDetailsRuntime,
    /// Port of the desktop community-theme service. Custom background sources
    /// stay unavailable, which is the only desktop-side file access it needs.
    pub community_theme: CommunityThemeService,
    pub legacy_migration_paths: LegacyMigrationPaths,
    /// Pushes `privacyLockState` whenever the session changes. The observer
    /// registration only keeps a weak reference, so this field is what keeps
    /// the runtime alive.
    pub privacy_lock: Arc<PrivacyLockRuntime>,
    /// Signalled when a command needs the process to come back up (fresh
    /// database, prepared legacy migration). `main` turns it into a graceful
    /// shutdown; a supervisor is expected to start the host again.
    pub restart: Arc<tokio::sync::Notify>,
}

impl WebContext {
    pub fn new(state: Arc<RuntimeHostState>, restart: Arc<tokio::sync::Notify>) -> Self {
        let assembly = state.desktop_assembly();
        let web: Arc<WebClient> = Arc::clone(state.web_client());
        let db = Arc::clone(state.database());
        let realtime = Arc::clone(state.realtime_runtime());
        let auth_scope = assembly.auth_scope().clone();

        // Registers the runtime as an auth-scope observer, which immediately
        // publishes the first `privacyLockState` for the restored session.
        let privacy_lock = Arc::new(PrivacyLockRuntime::new(
            assembly.auth_credentials(),
            assembly.event_bus().clone(),
        ));
        auth_scope.add_observer(Arc::clone(&privacy_lock) as Arc<dyn RuntimeAuthScopeObserver>);

        let vrchat_api = VrchatApiRuntime::new(
            auth_scope.clone(),
            Arc::clone(assembly.remote_mutations()),
            Arc::new(VrchatApiRemote::new(
                Arc::clone(&web),
                assembly.diagnostics().clone(),
                assembly.sync().clone(),
            )),
        );
        let remote = VrchatRemoteFacade::new(
            vrchat_api.clone(),
            Arc::new(LocalMediaUploadAdapter::new(Arc::clone(&web))),
            Arc::new(LocalPrintAdapter::new(Arc::clone(&db), Arc::clone(&web))),
            Arc::new(LocalProfileBioStore::new(Arc::clone(&db))),
            Arc::clone(&realtime),
            auth_scope.clone(),
        );
        let vrchat_config = VrchatConfigRuntime::new(
            VRCHAT_API_DEFAULT_ENDPOINT.into(),
            Arc::new(VrchatConfigAdapter::new(Arc::clone(&web), vrchat_api)),
        );
        let database_upgrade = DatabaseUpgradeRuntime::new(
            Arc::new(LocalDatabaseUpgradeStore::new(Arc::clone(&db))),
            assembly.diagnostics().clone(),
            assembly.background_jobs().clone(),
        );
        let legacy_migration_paths =
            LegacyMigrationPaths::from_app_data(state.paths().app_data.clone());

        let favorite_details = FavoriteDetailsRuntime::new(
            Arc::new(VrchatFavoriteRemote::new(
                Arc::clone(&web),
                assembly.diagnostics().clone(),
                assembly.sync().clone(),
                Arc::clone(assembly.world_cache()),
            )),
            auth_scope.clone(),
            Arc::clone(assembly.world_cache()),
            Arc::clone(assembly.avatar_cache()),
            assembly.tasks().clone(),
        );
        let profile_config = assembly.profile_config();
        let event_bus = assembly.event_bus().clone();
        let background_image = BackgroundImageService::new(
            Arc::clone(&profile_config),
            Arc::new(ExternalBackgroundImageRemote::new(Arc::clone(&web))),
            event_bus.clone(),
            Arc::new(UnavailableBackgroundImageFileResolver),
        );
        let community_theme = CommunityThemeService::new(
            profile_config,
            Arc::new(ExternalCommunityThemeRemote::new(Arc::clone(&web))),
            event_bus,
            background_image,
        );

        // Same construction as `runtime-host-desktop/src/state/assembly/remote.rs`.
        let current_user_mutations = CurrentUserMutationRuntime::new(
            auth_scope.clone(),
            Arc::clone(assembly.remote_mutations()),
            Arc::new(VrchatCurrentUserMutationRemote::new(
                Arc::clone(&web),
                assembly.diagnostics().clone(),
                assembly.sync().clone(),
                Arc::clone(&realtime),
            )),
        );
        let worlds = WorldRemoteRuntime::new(
            auth_scope.clone(),
            Arc::clone(assembly.remote_mutations()),
            Arc::new(VrchatWorldRemote::new(
                Arc::clone(&web),
                assembly.diagnostics().clone(),
                assembly.sync().clone(),
            )),
            Arc::new(CachedWorldResponseProjection::new(Arc::clone(
                assembly.world_cache(),
            ))),
        );
        let user_dialog_tab_counts_source: Arc<dyn UserDialogTabCountsSource> =
            Arc::new(LocalUserDialogTabCountsSource::new(Arc::clone(&web)));

        Self {
            store: LocalDataStore::new(Arc::clone(&db)),
            realtime,
            world_cache: Arc::clone(assembly.world_cache()),
            auth_scope,
            remote,
            worlds,
            user_dialog_tab_counts: UserDialogTabCountsRuntime::new(),
            user_dialog_tab_counts_source,
            group_membership_batches: GroupMembershipBatchCoordinator::default(),
            group_moderation_batches: GroupModerationBatchCoordinator::default(),
            vrchat_config,
            current_user_mutations,
            prints: LocalPrintAdapter::new(Arc::clone(&db), Arc::clone(&web)),
            database_upgrade,
            favorite_details,
            community_theme,
            legacy_migration_paths,
            privacy_lock,
            restart,
            state,
        }
    }

    pub fn storage(&self) -> &Arc<StorageService> {
        self.state.storage()
    }

    /// Where the desktop host writes `error-log.txt`; the same file backs the
    /// database upgrade failure log.
    pub fn failure_log_path(&self) -> PathBuf {
        self.state.paths().app_data.join("error-log.txt")
    }

    /// Endpoint used for cache-keyed VRChat lookups; the desktop host always
    /// uses the default endpoint for the user query cache.
    pub fn default_endpoint(&self) -> String {
        VRCHAT_API_DEFAULT_ENDPOINT.into()
    }

    /// Endpoint of the active session, falling back to the default endpoint.
    pub fn session_endpoint(&self) -> String {
        let snapshot = self.auth_scope.snapshot();
        if snapshot.endpoint.trim().is_empty() {
            VRCHAT_API_DEFAULT_ENDPOINT.into()
        } else {
            snapshot.endpoint
        }
    }

    pub fn current_owner(&self) -> vrcx_0_core::OwnerId {
        vrcx_0_core::OwnerId::new(self.auth_scope.snapshot().current_user_id)
    }
}

pub fn to_value<T: Serialize>(value: T) -> CommandResult {
    serde_json::to_value(value).map_err(WebError::from)
}

pub fn from_args<T: serde::de::DeserializeOwned>(args: &serde_json::Value) -> Result<T, WebError> {
    serde_json::from_value(args.clone()).map_err(WebError::from)
}

/// Reads one camelCase argument by its frontend name.
pub fn arg<T: serde::de::DeserializeOwned>(
    args: &serde_json::Value,
    name: &str,
) -> Result<T, WebError> {
    let value = args.get(name).cloned().unwrap_or(serde_json::Value::Null);
    serde_json::from_value(value)
        .map_err(|error| WebError::json(format!("Invalid `{name}` argument: {error}")))
}

/// Runs a blocking store query off the async runtime, matching the desktop
/// `run_blocking` behaviour (including its `"{label} task: {error}"` message).
pub async fn run_blocking<T, E>(
    label: &'static str,
    task: impl FnOnce() -> Result<T, E> + Send + 'static,
) -> Result<T, WebError>
where
    T: Send + 'static,
    E: Into<WebError> + Send + 'static,
{
    tokio::task::spawn_blocking(task)
        .await
        .map_err(|error| WebError::custom(format!("{label} task: {error}")))?
        .map_err(Into::into)
}
