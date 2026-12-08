use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use vrcx_0_application::auth::{
    self, AuthenticatedRuntimeSession, AutoLoginStartInput, LoginSessionCancelInput,
    LoginSessionEnd, LoginSessionRespondInput, LoginSessionStartInput, LoginSessionState,
};
use vrcx_0_application::avatars::{
    get_my_avatar_by_id, get_my_avatars, MyAvatarByIdInput, MyAvatarsDeps, MyAvatarsInput,
};
use vrcx_0_application::favorites::{get_local_favorite_snapshot, FavoriteDetailsHydrateInput};
use vrcx_0_application::profile::{
    list_config_values, remove_config_value, set_config_values, DataDirMigrationRuntime,
    DataDirMigrationStatus,
};
use vrcx_0_application::remote::{
    deserialize_nonnegative_i32, GroupSearchParams, InventoryListParams, MediaFileListParams,
    ProfileDecorationEquipSlot, QueryOrder, ReleaseStatusFilter, WorldSearchSort,
};
use vrcx_0_application::social::{
    get_audit_log_types, get_bans, get_gallery, get_group, get_group_quick_moderation, get_invites,
    get_join_requests, get_logs, get_member_role_ids, get_members, get_membership_list,
    get_permissions, get_posts, get_roles, get_user_dialog_tab_counts, get_user_groups,
    get_user_groups_overview, get_user_instances, get_user_mutual_friends_list,
    load_group_calendar, refresh_player_moderations, search_members, sync_notifications,
    GroupApiDeps, GroupCalendarDeps, GroupCalendarInput, GroupQuickModerationDeps,
    GroupQuickModerationInput, ModerationSyncDeps, ModerationSyncRefreshInput,
    MutualGraphRequestDeps, NotificationSyncDeps, SavedGroupFavoritesRuntime,
    UserDialogTabCountsDeps, UserDialogTabCountsInput, UserGroupsOverviewDeps,
    UserGroupsOverviewInput, UserMutualFriendsListInput, VrchatGroupGalleryInput,
    VrchatGroupIdInput, VrchatGroupJoinRequestsInput, VrchatGroupLogsInput,
    VrchatGroupMembersInput, VrchatGroupMembersSearchInput, VrchatGroupMembershipListInput,
    VrchatGroupPagedInput, VrchatGroupProfileInput, VrchatGroupUserGroupsInput,
    VrchatGroupUserInput,
};
use vrcx_0_application_activity::activity_page::activity_page_view_build;
use vrcx_0_application_core::{RuntimeBackgroundJobs, RuntimeOperationStatus};
use vrcx_0_application_game::{
    game_log_sessions_query, instance_history_query, presence_automation_rules_get,
    GameLogSessionsQueryInput, InstanceHistoryQueryInput, PresenceAutomationRuleKind,
};
use vrcx_0_application_realtime::{
    build_favorites_baseline, build_synced_friend_roster_baseline, SocialFavoritesBaselineInput,
    SocialFriendRosterBaselineInput,
};
use vrcx_0_assistant::EndpointStore;
use vrcx_0_contracts::activity_page::{
    ActivityJourneyDayInput, ActivityJourneyDaysInput, ActivityPageBuildInput,
};
use vrcx_0_contracts::activity_view::{ActivityOverlapViewBuildInput, ActivityViewBuildInput};
use vrcx_0_contracts::browse_history::{
    BrowseHistoryEntityKind, BrowseHistoryQueryInput, BrowseHistoryRecordInput,
};
use vrcx_0_contracts::feed::{FeedLatestQueryInput, FeedRowsQueryInput, FeedSearchQueryInput};
use vrcx_0_contracts::friend_log::{FriendLogHistoryEntryInput, FriendLogHistoryQueryInput};
use vrcx_0_contracts::game_log_query::GameLogQuery;
use vrcx_0_contracts::notifications::NotificationListQueryInput;
use vrcx_0_contracts::{ConfigWriteEntry, DataDirCleanupPending};
use vrcx_0_core::{FavoriteEntityKind, OwnerId};
use vrcx_0_outbound_adapters::{
    LocalActivityPageStore, LocalAvatarApplicationAdapter, LocalFavoriteStore,
    LocalModerationSyncStore, LocalMutualGraphStore, LocalNotificationSyncAdapter,
    LocalSavedGroupFavoritesAdapter, VrchatAvatarRemote, VrchatGroupCalendarRemote,
    VrchatRequestAdapter,
};
use vrcx_0_platform::app_paths::{self, app_data_paths_match};
use vrcx_0_platform::error_log::append_error_log_entry;

use crate::assistant_adapters::{UnavailableAssistantLlmClientFactory, WebAssistantConfigAdapter};
use crate::capabilities::{
    feed_logger_probe, integration_api_status, system_culture, system_language, HostCapabilities,
    StartupBootstrapSnapshot,
};
use crate::context::{arg, from_args, run_blocking, to_value, CommandResult, WebContext};
use crate::error::WebError;
use crate::game_state_store::PersistenceGameStateStore;
use crate::{write_account, write_social, write_world_group};

// ---------------------------------------------------------------------------
// Input shapes that only exist in `src-tauri`; re-declared with identical JSON.
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatAuthFileAnalysisInput {
    #[serde(default)]
    file_id: String,
    #[serde(default)]
    version: i64,
    #[serde(default)]
    variant: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatUserIdInput {
    #[serde(default)]
    user_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatUserInput {
    #[serde(default)]
    user_id: String,
    #[serde(default)]
    force: bool,
    #[serde(default)]
    dialog: bool,
    #[serde(default)]
    is_friend: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatUserProfileInput {
    #[serde(default)]
    user_id: String,
    #[serde(default)]
    as_self: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WorldGetInput {
    #[serde(default)]
    world_id: String,
    #[serde(default)]
    force: bool,
    #[serde(default)]
    full: bool,
}

/// Same JSON as `RuntimeJobRecordInput` in `runtime-host-desktop`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RuntimeJobRecordInput {
    #[serde(default)]
    name: String,
    #[serde(default = "default_frontend_owner")]
    owner: String,
    #[serde(default)]
    cadence_seconds: Option<u64>,
    status: RuntimeOperationStatus,
    #[serde(default)]
    detail: String,
}

fn default_frontend_owner() -> String {
    "frontend".to_string()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyMigrationRequestInput {
    /// Accepted for parity with the desktop command. The web host cannot
    /// detect a legacy VRCX process, so nothing needs to be overridden.
    #[serde(default)]
    _allow_running_legacy_vrcx: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaInventoryItemsInput {
    #[serde(default)]
    params: InventoryListParams,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaInventoryTemplateInput {
    #[serde(default)]
    inventory_template_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaCosmeticsIndexInput {
    item_type: ProfileDecorationEquipSlot,
}

/// Same JSON as `VrchatFavoriteGroupsInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatFavoriteGroupsInput {
    #[serde(default, deserialize_with = "deserialize_nonnegative_i32")]
    n: i32,
    #[serde(default, deserialize_with = "deserialize_nonnegative_i32")]
    offset: i32,
    #[serde(default)]
    owner_id: String,
}

/// Same JSON as `VrchatSearchGroupsInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatSearchGroupsInput {
    #[serde(default)]
    params: GroupSearchParams,
}

/// Same JSON as `VrchatToolsCalendarGroupInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatToolsCalendarGroupInput {
    #[serde(default)]
    group_id: String,
}

/// Same JSON as `VrchatToolsCalendarEventInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatToolsCalendarEventInput {
    #[serde(default)]
    group_id: String,
    #[serde(default)]
    event_id: String,
}

/// Same JSON as `VrchatEconomyPageInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatEconomyPageInput {
    #[serde(default, deserialize_with = "deserialize_nonnegative_i32")]
    n: i32,
    #[serde(default, deserialize_with = "deserialize_nonnegative_i32")]
    offset: i32,
}

/// Same JSON as `VrchatFavoriteWorldsInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatFavoriteWorldsInput {
    #[serde(default, deserialize_with = "deserialize_nonnegative_i32")]
    n: i32,
    #[serde(default, deserialize_with = "deserialize_nonnegative_i32")]
    offset: i32,
    #[serde(default)]
    owner_id: String,
    #[serde(default)]
    user_id: String,
    #[serde(default)]
    tag: String,
}

/// Same JSON as `VrchatWorldListByUserInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatWorldListByUserInput {
    #[serde(default)]
    user_id: String,
    #[serde(default, deserialize_with = "deserialize_nonnegative_i32")]
    n: i32,
    #[serde(default, deserialize_with = "deserialize_nonnegative_i32")]
    offset: i32,
    sort: WorldSearchSort,
    order: QueryOrder,
    release_status: ReleaseStatusFilter,
}

/// Same JSON as `VrchatInstanceIdentityInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatInstanceIdentityInput {
    #[serde(default)]
    world_id: String,
    #[serde(default)]
    instance_id: String,
}

/// Same JSON as `VrchatEconomyUserInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatEconomyUserInput {
    user_id: String,
}

/// Same JSON as `AvatarGetInput` in `runtime-host-desktop`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AvatarGetInput {
    avatar_id: String,
    #[serde(default)]
    full: bool,
    #[serde(default)]
    fresh: bool,
}

/// Same JSON as `AppLauncherSnapshot` in `host-desktop`. The web host cannot
/// watch or launch game processes, so it always reports an empty launcher.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppLauncherSnapshot {
    enabled: bool,
    entries: Vec<Value>,
    active_session: Option<Value>,
    test_runs: Vec<Value>,
}

/// Same JSON as `McpServerStatus` in `vrcx-0-mcp`. The web host never runs the
/// MCP server, so every field is reported as disabled/empty.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct McpServerStatus {
    enabled: bool,
    allow_lan_connections: bool,
    allow_vrchat_writes: bool,
    state: &'static str,
    port: Option<u16>,
    token: String,
    active_connections: u32,
    last_error: Option<String>,
    client_config: Option<Value>,
}

/// Same JSON as `VrchatMediaFilesInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaFilesInput {
    #[serde(default)]
    params: MediaFileListParams,
}

/// Same JSON as `VrchatMediaPrintsInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaPrintsInput {
    #[serde(default)]
    user_id: String,
    #[serde(default, deserialize_with = "deserialize_nonnegative_i32")]
    n: i32,
}

/// Same JSON as `AppDataDirState` in `runtime-host-desktop`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppDataDirState {
    current_dir: String,
    default_dir: String,
    persisted_dir: Option<String>,
    cli_dir: Option<String>,
    source: app_paths::AppDataDirSource,
    cli_override: bool,
    pending_migration: bool,
    cleanup_pending: Option<DataDirCleanupPending>,
    migration_status: DataDirMigrationStatus,
}

pub async fn dispatch(context: &WebContext, command: &str, args: &Value) -> CommandResult {
    match command {
        // ----- storage ----------------------------------------------------
        "storage__set" => {
            let key: String = arg(args, "key")?;
            let value: String = arg(args, "value")?;
            context.storage().set(key, value);
            Ok(Value::Null)
        }
        "storage__remove" => {
            let key: String = arg(args, "key")?;
            to_value(context.storage().remove(&key))
        }
        "storage__flush" => {
            context.storage().save()?;
            Ok(Value::Null)
        }
        "storage__get_all" => to_value(context.storage().get_all()),

        // ----- host bootstrap --------------------------------------------
        "app__startup_bootstrap_snapshot_get" => {
            let store = context.state.desktop_assembly().profile_config();
            to_value(StartupBootstrapSnapshot {
                host_capabilities: HostCapabilities::current(),
                config_entries: list_config_values(store.as_ref())?,
                system_language: system_language(),
                system_culture: system_culture(),
            })
        }
        "app__get_host_capabilities" => to_value(HostCapabilities::current()),
        "app__system_language" => to_value(system_language()),
        "app__system_culture" => to_value(system_culture()),
        "app__backend_runtime_combined_snapshot_get" => {
            to_value(context.state.backend_runtime_combined_snapshot())
        }
        "app__feed_logger_status" => Ok(feed_logger_probe()),
        "app__integration_api_status" => Ok(integration_api_status()),
        "app__append_error_log" => {
            let entry: String = arg(args, "entry")?;
            append_error_log_entry(&context.state.paths().app_data, &entry);
            Ok(Value::Null)
        }
        // The web host does not collect telemetry; accept and drop the batch so
        // the frontend queue never errors.
        "app__telemetry_record_events" => Ok(Value::Null),

        // ----- auth -------------------------------------------------------
        "app__vrchat_auth_saved_snapshot_get" => {
            let store = context.state.desktop_assembly().auth_credentials();
            to_value(auth::saved_snapshot(store)?)
        }
        "app__vrchat_auth_saved_credential_delete" => {
            let input: VrchatUserIdInput = from_args(args)?;
            let store = context.state.desktop_assembly().auth_credentials();
            to_value(auth::delete_saved_credential(store, input.user_id)?)
        }
        "app__vrchat_auth_saved_password_clear" => {
            let input: VrchatUserIdInput = from_args(args)?;
            let store = context.state.desktop_assembly().auth_credentials();
            to_value(auth::clear_saved_password(store, input.user_id)?)
        }
        "app__vrchat_auth_session_start" => {
            let input: LoginSessionStartInput = arg(args, "input")?;
            to_value(context.state.start_login_session(input).await)
        }
        "app__vrchat_auth_auto_login_start" => {
            let input: AutoLoginStartInput = arg(args, "input")?;
            // Every browser tab that opens the page drives auto-login, and a
            // phone reloads far more often than a desktop window ever did.
            // Starting a fresh attempt tears down the live realtime session and
            // burns one of the three attempts per hour the shared auto-login
            // throttle allows — after which it clears the saved session and
            // signs the account out, which is the login page the user keeps
            // seeing. Answer with the session that is already live instead.
            if let Some(session) = context.state.authenticated_session_projection().session {
                let store = context.state.desktop_assembly().auth_credentials();
                let snapshot = auth::saved_snapshot(store)?;
                return to_value(LoginSessionState::Authenticated {
                    session: AuthenticatedRuntimeSession {
                        user_id: session.user_id,
                        display_name: session.display_name,
                        endpoint: session.endpoint,
                        websocket: session.websocket,
                        current_user: session.current_user_snapshot.as_value().clone().into(),
                    },
                    snapshot: Some(Box::new(snapshot)),
                });
            }
            to_value(context.state.start_auto_login(input).await?)
        }
        "app__vrchat_auth_session_respond" => {
            let input: LoginSessionRespondInput = arg(args, "input")?;
            to_value(context.state.respond_login_session(input).await)
        }
        "app__vrchat_auth_session_cancel" => {
            let input: LoginSessionCancelInput = arg(args, "input")?;
            to_value(context.state.cancel_login_session(input).await)
        }
        "app__vrchat_auth_session_end" => {
            let input: LoginSessionEnd = arg(args, "input")?;
            to_value(context.state.end_login_session(input).await?)
        }
        // The desktop host shows a native notification here. A browser tab has
        // none, and the frontend already raises its own toast, so accept and
        // drop the call instead of answering 501.
        "app__auth_failure_notification_show" => Ok(Value::Null),
        "app__vrchat_auth_config_get" => to_value(context.vrchat_config.get().await?),
        "app__vrchat_auth_config_refresh" => to_value(context.vrchat_config.refresh().await?),
        "app__vrchat_auth_current_user_get" => to_value(context.remote.current_user().await?),
        "app__vrchat_auth_visits_get" => to_value(context.remote.visits().await?),
        "app__vrchat_auth_file_analysis_get" => {
            let input: VrchatAuthFileAnalysisInput = from_args(args)?;
            to_value(
                context
                    .remote
                    .file_analysis(input.file_id, input.version, input.variant)
                    .await?,
            )
        }

        // ----- vrchat users / friends -------------------------------------
        "app__vrchat_user_get" => {
            let input: VrchatUserInput = arg(args, "input")?;
            to_value(
                context
                    .realtime
                    .get_user_via_cache(
                        context.default_endpoint(),
                        input.user_id,
                        input.force,
                        input.dialog,
                        input.is_friend,
                    )
                    .await?,
            )
        }
        "app__vrchat_users_get_cached" => {
            let user_ids: Vec<String> = arg(args, "userIds")?;
            to_value(
                context
                    .realtime
                    .get_users_via_cache(context.default_endpoint(), user_ids)
                    .await,
            )
        }
        "app__vrchat_user_profile_get" => {
            let input: VrchatUserProfileInput = arg(args, "input")?;
            to_value(
                context
                    .remote
                    .user_profile(input.user_id, input.as_self)
                    .await?,
            )
        }
        "app__vrchat_user_represented_group_get" => {
            let input: VrchatUserInput = arg(args, "input")?;
            to_value(context.remote.user_represented_group(input.user_id).await?)
        }
        "app__vrchat_current_user_account_standing_get" => {
            to_value(context.remote.account_standing().await?)
        }
        "app__vrchat_friend_status_get" => {
            let input: VrchatUserIdInput = arg(args, "input")?;
            to_value(context.remote.friend_status(input.user_id).await?)
        }

        // ----- vrchat media (read-only inventory) --------------------------
        "app__vrchat_media_inventory_items_get" => {
            let input: VrchatMediaInventoryItemsInput = arg(args, "input")?;
            to_value(context.remote.inventory_items(input.params).await?)
        }
        "app__vrchat_media_inventory_template_get" => {
            let input: VrchatMediaInventoryTemplateInput = arg(args, "input")?;
            to_value(
                context
                    .remote
                    .inventory_template(input.inventory_template_id)
                    .await?,
            )
        }
        "app__vrchat_media_cosmetics_index_get" => {
            let input: VrchatMediaCosmeticsIndexInput = arg(args, "input")?;
            to_value(context.remote.cosmetics_index(input.item_type).await?)
        }

        // ----- realtime ---------------------------------------------------
        "app__current_user_refresh" => {
            let applied = context
                .realtime
                .refresh_current_user_now(Value::Null)
                .await?;
            to_value(serde_json::json!({ "applied": applied }))
        }
        "app__realtime_retry_now" => {
            context.state.authenticated_runtime().retry_now();
            Ok(Value::Null)
        }
        "app__ingest_user_facts" => {
            let entries: Vec<Value> = arg(args, "entries")?;
            context.realtime.ingest_user_facts(entries);
            Ok(Value::Null)
        }
        "app__friend_profile_load_start" => {
            to_value(context.realtime.start_friend_profile_bulk_load()?)
        }
        "app__friend_profile_load_cancel" => {
            to_value(context.realtime.cancel_friend_profile_bulk_load()?)
        }

        // ----- social baseline --------------------------------------------
        "app__social_baseline_refresh" => {
            to_value(context.state.refresh_social_baseline_now().await?)
        }
        "app__social_favorites_baseline_get" => {
            let input: SocialFavoritesBaselineInput = arg(args, "input")?;
            let deps = context.state.authenticated_runtime().social_baseline_deps();
            let output = build_favorites_baseline(deps, input).await?;
            context
                .state
                .authenticated_runtime()
                .update_favorites_baseline(output.clone());
            to_value(output)
        }
        "app__social_friend_roster_baseline_get" => {
            let input: SocialFriendRosterBaselineInput = arg(args, "input")?;
            let deps = context.state.authenticated_runtime().social_baseline_deps();
            let baseline =
                build_synced_friend_roster_baseline(deps, &context.realtime, input).await?;
            to_value(baseline.output)
        }

        // ----- friend log -------------------------------------------------
        "app__friend_log_current_list" => {
            let user_id: String = arg(args, "userId")?;
            let store = context.store.clone();
            let rows = run_blocking("friend log current list", move || {
                store.friend_log_current_list(user_id)
            })
            .await?;
            to_value(rows)
        }
        "app__friend_log_history_query" => {
            let query: FriendLogHistoryQueryInput = arg(args, "query")?;
            let store = context.store.clone();
            let rows = run_blocking("friend log history query", move || {
                store.friend_log_history_query(query)
            })
            .await?;
            to_value(rows)
        }
        "app__friend_log_history_delete" => {
            let user_id: String = arg(args, "userId")?;
            let entry: FriendLogHistoryEntryInput = arg(args, "entry")?;
            let store = context.store.clone();
            let deleted = run_blocking("friend log history delete", move || {
                store.friend_log_history_delete(user_id, entry)
            })
            .await?;
            to_value(deleted)
        }
        "app__friend_profile_bio_list" => {
            let owner_user_id: OwnerId = arg(args, "ownerUserId")?;
            let store = context.store.clone();
            let rows = run_blocking("friend profile bio list", move || {
                store.profile_bio_list(owner_user_id)
            })
            .await?;
            to_value(rows)
        }

        // ----- feed -------------------------------------------------------
        "app__feed_persistence_set_disabled" => {
            let disabled: bool = arg(args, "disabled")?;
            context.realtime.set_feed_persistence_disabled(disabled)?;
            Ok(Value::Null)
        }
        "app__feed_latest_query" => {
            let query: FeedLatestQueryInput = arg(args, "query")?;
            let realtime = std::sync::Arc::clone(&context.realtime);
            let rows = run_blocking("feed latest query", move || {
                realtime.query_feed_latest(query)
            })
            .await?;
            to_value(rows)
        }
        "app__feed_search_query" => {
            let query: FeedSearchQueryInput = arg(args, "query")?;
            let realtime = std::sync::Arc::clone(&context.realtime);
            let rows = run_blocking("feed search query", move || {
                realtime.query_feed_search(query)
            })
            .await?;
            to_value(rows)
        }
        "app__feed_rows_query" => {
            let query: FeedRowsQueryInput = arg(args, "query")?;
            let store = context.store.clone();
            let rows =
                run_blocking("feed rows query", move || store.feed_rows_query(query)).await?;
            to_value(rows)
        }

        // ----- activity ---------------------------------------------------
        "app__activity_view" => {
            let input: ActivityViewBuildInput = arg(args, "input")?;
            let store = context.store.clone();
            let view = run_blocking("activity view", move || store.activity_view(input)).await?;
            to_value(view)
        }
        "app__activity_overlap_view" => {
            let input: ActivityOverlapViewBuildInput = arg(args, "input")?;
            let store = context.store.clone();
            let view = run_blocking("activity overlap view", move || {
                store.activity_overlap_view(input)
            })
            .await?;
            to_value(view)
        }
        "app__activity_journey_visits" => {
            let input: ActivityJourneyDayInput = arg(args, "input")?;
            let store = context.store.clone();
            let rows = run_blocking("activity journey visits", move || {
                store.activity_journey_visits(input)
            })
            .await?;
            to_value(rows)
        }
        "app__activity_journey_days" => {
            let input: ActivityJourneyDaysInput = arg(args, "input")?;
            let store = context.store.clone();
            let rows = run_blocking("activity journey days", move || {
                store.activity_journey_days(input)
            })
            .await?;
            to_value(rows)
        }
        "app__activity_page_view" => {
            let input: ActivityPageBuildInput = arg(args, "input")?;
            let db = std::sync::Arc::clone(context.state.database());
            let view = run_blocking("activity page view", move || {
                activity_page_view_build(&LocalActivityPageStore::new(db.as_ref()), input)
            })
            .await?;
            to_value(view)
        }

        // ----- notifications ----------------------------------------------
        "app__notification_sync" => {
            let expected_scope = require_active_scope(context, "Batch action")?;
            let port = LocalNotificationSyncAdapter::new(
                Arc::clone(context.state.database()),
                Arc::clone(context.state.web_client()),
            );
            let outcome = sync_notifications(&NotificationSyncDeps::new(
                &port,
                &context.auth_scope,
                expected_scope,
            ))
            .await?;
            to_value(outcome)
        }
        "app__notification_activity_filters_get" => to_value(
            context
                .state
                .desktop_assembly()
                .notification_activity_filter_profiles(),
        ),
        "app__notification_list_query" => {
            let query: NotificationListQueryInput = arg(args, "query")?;
            let store = context.store.clone();
            let rows = run_blocking("notification list query", move || {
                store.notification_list_query(query)
            })
            .await?;
            to_value(rows)
        }
        "app__notification_add_v1" => {
            let user_id: String = arg(args, "userId")?;
            let notification: Value = arg(args, "notification")?;
            let store = context.store.clone();
            run_blocking("notification add v1", move || {
                store.notification_add_v1(user_id, notification)
            })
            .await?;
            Ok(Value::Null)
        }
        "app__notification_delete" => {
            let user_id: String = arg(args, "userId")?;
            let id: String = arg(args, "id")?;
            let store = context.store.clone();
            run_blocking("notification delete", move || {
                store.notification_delete(user_id, id)
            })
            .await?;
            Ok(Value::Null)
        }
        "app__notification_expire" => {
            let user_id: String = arg(args, "userId")?;
            let id: String = arg(args, "id")?;
            let store = context.store.clone();
            run_blocking("notification expire", move || {
                store.notification_expire(user_id, id)
            })
            .await?;
            Ok(Value::Null)
        }
        "app__notification_update_expired" => {
            let user_id: String = arg(args, "userId")?;
            let id: String = arg(args, "id")?;
            let expired: bool = arg(args, "expired")?;
            let store = context.store.clone();
            run_blocking("notification update expired", move || {
                store.notification_update_expired(user_id, id, expired)
            })
            .await?;
            Ok(Value::Null)
        }
        "app__notification_v2_expire" => {
            let user_id: String = arg(args, "userId")?;
            let id: String = arg(args, "id")?;
            let store = context.store.clone();
            run_blocking("notification v2 expire", move || {
                store.notification_v2_expire(user_id, id)
            })
            .await?;
            Ok(Value::Null)
        }
        "app__notification_v2_mark_seen" => {
            let user_id: String = arg(args, "userId")?;
            let id: String = arg(args, "id")?;
            let store = context.store.clone();
            run_blocking("notification v2 mark seen", move || {
                store.notification_v2_mark_seen(user_id, id)
            })
            .await?;
            Ok(Value::Null)
        }

        // ----- browse history ---------------------------------------------
        "app__browse_history_record" => {
            let input: BrowseHistoryRecordInput = arg(args, "input")?;
            let store = context.store.clone();
            run_blocking("browse history record", move || {
                store.browse_history_record(input)
            })
            .await?;
            Ok(Value::Null)
        }
        "app__browse_history_query" => {
            let input: BrowseHistoryQueryInput = arg(args, "input")?;
            let store = context.store.clone();
            let page = run_blocking("browse history query", move || {
                store.browse_history_query(input)
            })
            .await?;
            to_value(page)
        }
        "app__browse_history_delete" => {
            let owner_user_id: OwnerId = arg(args, "ownerUserId")?;
            let entity_kind: BrowseHistoryEntityKind = arg(args, "entityKind")?;
            let entity_id: String = arg(args, "entityId")?;
            let store = context.store.clone();
            let deleted = run_blocking("browse history delete", move || {
                store.browse_history_delete(owner_user_id, entity_kind, entity_id)
            })
            .await?;
            to_value(deleted)
        }
        "app__browse_history_clear" => {
            let owner_user_id: OwnerId = arg(args, "ownerUserId")?;
            let entity_kind: Option<BrowseHistoryEntityKind> = arg(args, "entityKind")?;
            let store = context.store.clone();
            let deleted = run_blocking("browse history clear", move || {
                store.browse_history_clear(owner_user_id, entity_kind)
            })
            .await?;
            to_value(deleted)
        }
        "app__browse_history_retention_days_get" => {
            let store = context.store.clone();
            let days = run_blocking("browse history retention days get", move || {
                store.browse_history_retention_days_get()
            })
            .await?;
            to_value(days)
        }
        "app__browse_history_retention_days_set" => {
            let retention_days: i64 = arg(args, "retentionDays")?;
            let store = context.store.clone();
            let days = run_blocking("browse history retention days set", move || {
                store.browse_history_retention_days_set(retention_days)
            })
            .await?;
            to_value(days)
        }

        // ----- memos ------------------------------------------------------
        "app__memo_get_user" => {
            let user_id: String = arg(args, "userId")?;
            let store = context.store.clone();
            let memo = run_blocking("memo get user", move || store.memo_get_user(user_id)).await?;
            to_value(memo)
        }
        "app__memo_get_world" => {
            let world_id: String = arg(args, "worldId")?;
            let store = context.store.clone();
            let memo =
                run_blocking("memo get world", move || store.memo_get_world(world_id)).await?;
            to_value(memo)
        }
        "app__memo_get_avatar" => {
            let avatar_id: String = arg(args, "avatarId")?;
            let store = context.store.clone();
            let memo =
                run_blocking("memo get avatar", move || store.memo_get_avatar(avatar_id)).await?;
            to_value(memo)
        }
        "app__memo_list_users" => {
            let store = context.store.clone();
            let rows = run_blocking("memo list users", move || store.memo_list_users()).await?;
            to_value(rows)
        }
        "app__memo_list_user_notes" => {
            let owner_user_id: OwnerId = arg(args, "ownerUserId")?;
            let store = context.store.clone();
            let rows = run_blocking("memo list user notes", move || {
                store.memo_list_user_notes(owner_user_id)
            })
            .await?;
            to_value(rows)
        }
        "app__memo_save_user" => {
            let user_id: String = arg(args, "userId")?;
            let memo: String = arg(args, "memo")?;
            let store = context.store.clone();
            let result = run_blocking("memo save user", move || {
                store.memo_save_user(user_id, memo)
            })
            .await?;
            to_value(result)
        }
        "app__memo_save_world" => {
            let world_id: String = arg(args, "worldId")?;
            let memo: String = arg(args, "memo")?;
            let store = context.store.clone();
            let result = run_blocking("memo save world", move || {
                store.memo_save_world(world_id, memo)
            })
            .await?;
            to_value(result)
        }
        "app__memo_save_avatar" => {
            let avatar_id: String = arg(args, "avatarId")?;
            let memo: String = arg(args, "memo")?;
            let store = context.store.clone();
            let result = run_blocking("memo save avatar", move || {
                store.memo_save_avatar(avatar_id, memo)
            })
            .await?;
            to_value(result)
        }

        // ----- local moderation / mutual graph ----------------------------
        "app__local_moderation_get" => {
            let owner_user_id: OwnerId = arg(args, "ownerUserId")?;
            let user_id: String = arg(args, "userId")?;
            let store = context.store.clone();
            let row = run_blocking("local moderation get", move || {
                store.local_moderation_get(owner_user_id, user_id)
            })
            .await?;
            to_value(row)
        }
        "app__local_moderation_list" => {
            let owner_user_id: OwnerId = arg(args, "ownerUserId")?;
            let store = context.store.clone();
            let rows = run_blocking("local moderation list", move || {
                store.local_moderation_list(owner_user_id)
            })
            .await?;
            to_value(rows)
        }
        "app__mutual_graph_snapshot_get" => {
            let user_id: String = arg(args, "userId")?;
            let store = context.store.clone();
            let snapshot = run_blocking("mutual graph snapshot get", move || {
                store.mutual_graph_snapshot_get(user_id)
            })
            .await?;
            to_value(snapshot)
        }

        // ----- worlds -----------------------------------------------------
        "app__world_get" => {
            let input: WorldGetInput = arg(args, "input")?;
            to_value(
                context
                    .world_cache
                    .get(
                        &context.session_endpoint(),
                        &input.world_id,
                        input.force,
                        input.full,
                    )
                    .await?,
            )
        }
        "app__world_friend_visits" => {
            let world_id: String = arg(args, "worldId")?;
            let store = context.store.clone();
            let owner = context.current_owner();
            let rows = run_blocking("world friend visits", move || {
                store.world_friend_visits(&owner, world_id)
            })
            .await?;
            to_value(rows)
        }
        "app__world_recent_friend_counts" => {
            let world_ids: Vec<String> = arg(args, "worldIds")?;
            let store = context.store.clone();
            let owner = context.current_owner();
            let rows = run_blocking("world recent friend counts", move || {
                store.world_recent_friend_counts(&owner, world_ids)
            })
            .await?;
            to_value(rows)
        }

        // ----- profile config ---------------------------------------------
        "app__config_list_values" => {
            let store = context.state.desktop_assembly().profile_config();
            let entries = run_blocking("config list values", move || {
                list_config_values(store.as_ref())
            })
            .await?;
            to_value(entries)
        }
        "app__config_set_values" => {
            let entries: Vec<ConfigWriteEntry> = arg(args, "entries")?;
            let store = context.state.desktop_assembly().profile_config();
            run_blocking("config set values", move || {
                set_config_values(store.as_ref(), entries)
            })
            .await?;
            Ok(Value::Null)
        }
        "app__config_remove_value" => {
            let key: String = arg(args, "key")?;
            let store = context.state.desktop_assembly().profile_config();
            let removed = run_blocking("config remove value", move || {
                remove_config_value(store.as_ref(), key)
            })
            .await?;
            to_value(removed)
        }

        // ----- database upgrade -------------------------------------------
        // Startup calls `app__database_upgrade_preflight` first and rethrows on
        // failure, so the flow has to exist here rather than being skipped in
        // the frontend. Semantics match `src-tauri/src/commands/database.rs`;
        // only the desktop telemetry flush and window restart are dropped.
        "app__database_upgrade_preflight" => {
            let upgrade = context.database_upgrade.clone();
            let preflight =
                run_blocking("database upgrade preflight", move || upgrade.preflight()).await?;
            to_value(preflight)
        }
        "app__database_upgrade_run" => {
            let upgrade = context.database_upgrade.clone();
            let result = run_blocking("database upgrade run", move || {
                Ok::<_, WebError>(upgrade.run())
            })
            .await?;
            to_value(result)
        }
        "app__database_upgrade_progress" => to_value(context.database_upgrade.progress()),
        "app__database_upgrade_retry" => {
            let upgrade = context.database_upgrade.clone();
            let result = run_blocking("database upgrade retry", move || upgrade.retry()).await?;
            to_value(result)
        }
        "app__database_upgrade_failure_log_path" => {
            to_value(context.failure_log_path().to_string_lossy())
        }
        "app__database_upgrade_start_fresh" => {
            // The desktop host asks the window to restart after archiving the
            // old database. There is no window here, so the process is asked to
            // shut down gracefully and a supervisor is expected to bring it
            // back with the fresh database.
            let upgrade = context.database_upgrade.clone();
            let recovery_dir = run_blocking("database upgrade start fresh", move || {
                upgrade.start_fresh_database()
            })
            .await?;
            tracing::info!(
                recovery_dir = %recovery_dir.display(),
                "archived the previous database before starting fresh"
            );
            context.restart.notify_one();
            to_value(recovery_dir.to_string_lossy())
        }

        // ----- database maintenance ----------------------------------------
        "app__user_tables_ensure" => {
            let user_id: String = arg(args, "userId")?;
            let store = context.store.clone();
            let context_output = run_blocking("user tables ensure", move || {
                store.ensure_user_tables(user_id)
            })
            .await?;
            to_value(context_output)
        }
        "app__game_log_query" => {
            // The web host never ingests game logs, but the database rows of a
            // profile that was imported or previously fed still belong here.
            let query: GameLogQuery = arg(args, "query")?;
            let owner = context.current_owner();
            let store = context.store.clone();
            let rows = run_blocking("game log query", move || {
                store.game_log_query(&owner, query)
            })
            .await?;
            to_value(rows)
        }

        // ----- data directory ----------------------------------------------
        "app__get_app_data_dir_state" => {
            let resolution = context.state.app_data_dir().clone();
            let migration = context.state.data_dir_migration().clone();
            let state = run_blocking("data directory state", move || {
                app_data_dir_state(&resolution, &migration)
            })
            .await?;
            to_value(state)
        }

        // ----- legacy VRCX migration --------------------------------------
        "app__get_legacy_vrcx_migration_status" => {
            to_value(context.state.legacy_vrcx_migration_status().clone())
        }
        "app__is_legacy_vrcx_running" => {
            // Process detection lives in `vrcx-0-host-desktop`, which this host
            // does not link. A browser-only deployment has no VRCX process to
            // conflict with.
            Ok(Value::Bool(false))
        }
        "app__get_legacy_vrcx_force_migration_status" => {
            let discovery = run_blocking("legacy VRCX discovery", || {
                Ok::<_, WebError>(
                    vrcx_0_persistence::legacy_vrcx::discover_supported_legacy_source(),
                )
            })
            .await?;
            to_value(discovery.status)
        }
        "app__request_legacy_migration" | "app__request_legacy_vrcx_force_migration" => {
            let _input: LegacyMigrationRequestInput = from_args(args)?;
            let force = command == "app__request_legacy_vrcx_force_migration";
            let upgrade = context.database_upgrade.clone();
            let paths = context.legacy_migration_paths.clone();
            let discovery = run_blocking("legacy VRCX discovery", || {
                Ok::<_, WebError>(
                    vrcx_0_persistence::legacy_vrcx::discover_supported_legacy_source(),
                )
            })
            .await?;
            let source = discovery.importable_source.ok_or_else(|| {
                WebError::custom(
                    discovery
                        .status
                        .reason
                        .clone()
                        .unwrap_or_else(|| "Legacy VRCX migration is unavailable.".to_string()),
                )
            })?;
            // Release builds always prepare the snapshot and restart; the
            // desktop host additionally skips it in dev builds for
            // `Configured`. Keep the same behaviour here.
            let prepare_snapshot = force || !cfg!(debug_assertions);
            if prepare_snapshot {
                run_blocking("legacy VRCX migration prepare", move || {
                    upgrade.prepare_legacy_migration(&paths, &source)
                })
                .await?;
            }
            let restart = !cfg!(debug_assertions);
            if restart {
                context.restart.notify_one();
            } else {
                tracing::warn!(
                    command,
                    "dev mode did not auto-restart after preparing the legacy migration"
                );
            }
            Ok(Value::Bool(restart))
        }

        // ----- misc commands the frontend calls on every boot -------------
        "app__runtime_background_job_record" => {
            let input: RuntimeJobRecordInput = arg(args, "input")?;
            record_runtime_job(context.state.desktop_assembly().background_jobs(), input);
            Ok(Value::Null)
        }
        "app__open_link" => {
            // Opening a URL is a browser concern; the frontend handles it with
            // `window.open` when this returns null.
            Ok(Value::Null)
        }
        "app__open_vrcx_app_data_folder" => {
            // There is no file manager to open from a remote browser.
            Ok(Value::Bool(false))
        }

        // ----- desktop-shell commands with nothing to do in a browser ------
        "app__language_changed" => {
            // Only used to rebuild the macOS application menu.
            let _language: String = arg(args, "language")?;
            Ok(Value::Null)
        }
        "app__set_tray_icon_notification" => {
            // Tray icon and taskbar overlay are desktop shell surfaces.
            let _notify: Option<bool> = arg(args, "notify")?;
            Ok(Value::Null)
        }
        "app__set_taskbar_overlay_notification" => {
            let _notify: Option<bool> = arg(args, "notify")?;
            Ok(Value::Null)
        }
        "app__privacy_lock_setup_request_take" => {
            // The pending flag lives in the desktop process; a remote browser
            // never starts a setup request.
            Ok(Value::Bool(false))
        }
        "app__profile_restore_take_last_result" => {
            // Profile restore is a desktop-only flow; nothing was ever run.
            Ok(Value::Null)
        }
        "app__is_game_running" => {
            // The deployment machine is not a game PC, so there is never a
            // VRChat process to report.
            Ok(Value::Bool(false))
        }
        "app__get_linux_rendering" => {
            // WebView/GPU rendering settings do not exist for a browser host.
            Ok(Value::Null)
        }

        // ----- commands the frontend awaits during boot -------------------
        // These have no meaning without a desktop shell, but the frontend
        // awaits them while binding runtime events and fails the whole boot
        // when they reject, so they return an inert value instead.
        "app__shared_collection_import_status" => {
            to_value(context.state.shared_collection_import().status())
        }
        "app__take_pending_desktop_notification_activation" => Ok(Value::Null),
        "app__drain_pending_deep_links" => Ok(Value::Array(Vec::new())),
        // The ancillary snapshot is desktop-only state (themes, backups, data
        // dir migration, updater). The frontend treats `null` as "skip".
        "app__ancillary_runtime_snapshot_get" => Ok(Value::Null),
        "app__runtime_group_instances_refresh" => {
            context.state.refresh_runtime_group_instances().await;
            Ok(Value::Null)
        }
        "app__vrc_status_get" => to_value(context.state.desktop_assembly().vrc_status().snapshot()),
        "app__vrc_status_refresh" => {
            let snapshot = context
                .state
                .desktop_assembly()
                .vrc_status()
                .refresh()
                .await?;
            to_value(snapshot)
        }

        // ----- vrchat groups (read-only) -----------------------------------
        "app__vrchat_group_get" => {
            let input: VrchatGroupProfileInput = arg(args, "input")?;
            to_value(get_group(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_user_groups_get" => {
            let input: VrchatGroupUserGroupsInput = arg(args, "input")?;
            to_value(get_user_groups(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_user_instances_get" => {
            let input: VrchatGroupUserGroupsInput = arg(args, "input")?;
            to_value(get_user_instances(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_membership_list_get" => {
            let input: VrchatGroupMembershipListInput = arg(args, "input")?;
            to_value(get_membership_list(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_posts_get" => {
            let input: VrchatGroupPagedInput = arg(args, "input")?;
            to_value(get_posts(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_bans_get" => {
            let input: VrchatGroupPagedInput = arg(args, "input")?;
            to_value(get_bans(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_invites_get" => {
            let input: VrchatGroupPagedInput = arg(args, "input")?;
            to_value(get_invites(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_members_get" => {
            let input: VrchatGroupMembersInput = arg(args, "input")?;
            to_value(get_members(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_members_search" => {
            let input: VrchatGroupMembersSearchInput = arg(args, "input")?;
            to_value(search_members(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_gallery_get" => {
            let input: VrchatGroupGalleryInput = arg(args, "input")?;
            to_value(get_gallery(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_join_requests_get" => {
            let input: VrchatGroupJoinRequestsInput = arg(args, "input")?;
            to_value(get_join_requests(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_audit_log_types_get" => {
            let input: VrchatGroupIdInput = arg(args, "input")?;
            to_value(get_audit_log_types(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_logs_get" => {
            let input: VrchatGroupLogsInput = arg(args, "input")?;
            to_value(get_logs(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_roles_get" => {
            let input: VrchatGroupIdInput = arg(args, "input")?;
            to_value(get_roles(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_permissions_get" => {
            let input: VrchatGroupIdInput = arg(args, "input")?;
            to_value(get_permissions(group_api_deps(context), input).await?)
        }
        "app__vrchat_group_member_role_ids_get" => {
            let input: VrchatGroupUserInput = arg(args, "input")?;
            to_value(get_member_role_ids(group_api_deps(context), input).await?)
        }
        "app__user_groups_overview_get" => {
            let input: UserGroupsOverviewInput = arg(args, "input")?;
            let deps = UserGroupsOverviewDeps {
                groups: group_api_deps(context),
                auth_scope: context.auth_scope.clone(),
            };
            to_value(get_user_groups_overview(deps, input).await?)
        }
        "app__user_group_quick_moderation_get" => {
            let input: GroupQuickModerationInput = arg(args, "input")?;
            let deps = GroupQuickModerationDeps {
                groups: group_api_deps(context),
                auth_scope: context.auth_scope.clone(),
            };
            to_value(get_group_quick_moderation(deps, input).await?)
        }
        "app__group_calendar_snapshot_get" => {
            let input: GroupCalendarInput = arg(args, "input")?;
            let assembly = context.state.desktop_assembly();
            let deps = GroupCalendarDeps::new(
                Arc::new(VrchatGroupCalendarRemote::new(Arc::clone(
                    context.state.web_client(),
                ))),
                context.auth_scope.clone(),
                assembly.diagnostics().clone(),
                assembly.sync().clone(),
            );
            to_value(load_group_calendar(deps, input).await?)
        }
        "app__vrchat_favorite_groups_get" => {
            let input: VrchatFavoriteGroupsInput = arg(args, "input")?;
            to_value(
                context
                    .remote
                    .favorite_groups(input.n, input.offset, input.owner_id)
                    .await?,
            )
        }
        "app__vrchat_search_groups_get" => {
            let input: VrchatSearchGroupsInput = arg(args, "input")?;
            to_value(context.remote.search_groups(input.params).await?)
        }
        "app__vrchat_search_groups_strict_get" => {
            let input: VrchatSearchGroupsInput = arg(args, "input")?;
            to_value(context.remote.search_groups_strict(input.params).await?)
        }
        "app__vrchat_tools_group_calendar_get" => {
            let input: VrchatToolsCalendarGroupInput = arg(args, "input")?;
            to_value(context.remote.group_calendar(input.group_id).await?)
        }
        "app__vrchat_tools_group_calendar_event_get" => {
            let input: VrchatToolsCalendarEventInput = arg(args, "input")?;
            to_value(
                context
                    .remote
                    .group_calendar_event(input.group_id, input.event_id)
                    .await?,
            )
        }
        "app__vrchat_tools_group_calendar_ics_get" => {
            let input: VrchatToolsCalendarEventInput = arg(args, "input")?;
            to_value(
                context
                    .remote
                    .group_calendar_ics(input.group_id, input.event_id)
                    .await?,
            )
        }

        // ----- group / favorite import status ------------------------------
        "app__favorite_import_status" => to_value(context.state.favorite_import().status()),
        "app__group_ban_import_status" => to_value(context.state.group_ban_import().status()),
        "app__saved_group_favorites_get" => {
            let db = Arc::clone(context.state.database());
            let router = context.state.desktop_assembly().activity_router();
            let auth_scope = context.auth_scope.clone();
            let snapshot = run_blocking("saved group favorites", move || {
                SavedGroupFavoritesRuntime::new(
                    Arc::new(LocalSavedGroupFavoritesAdapter::new(db, router)),
                    auth_scope,
                )
                .snapshot()
            })
            .await?;
            to_value(snapshot)
        }
        "app__game_log_previous_instances_by_group_id" => {
            let group_id: String = arg(args, "groupId")?;
            let owner = context.current_owner();
            let store = context.store.clone();
            let rows = run_blocking("game log previous instances", move || {
                store.previous_instances_by_group_id(&owner, group_id)
            })
            .await?;
            to_value(rows)
        }

        // ----- data directory migration results ----------------------------
        "app__data_dir_migration_current_status" => {
            to_value(context.state.data_dir_migration().current_status())
        }
        "app__take_data_dir_migration_result" => {
            let migration = context.state.data_dir_migration().clone();
            let result = run_blocking("data directory result", move || {
                migration.take_last_result()
            })
            .await?;
            to_value(result)
        }
        "app__cleanup_migrated_data_dir" => {
            let migration = context.state.data_dir_migration().clone();
            let report = run_blocking("data directory cleanup", move || {
                migration.cleanup_migrated_data()
            })
            .await?;
            to_value(report)
        }
        "app__dismiss_data_dir_cleanup" => {
            let migration = context.state.data_dir_migration().clone();
            run_blocking("data directory cleanup", move || {
                migration.dismiss_cleanup()
            })
            .await?;
            Ok(Value::Null)
        }
        "app__mark_data_dir_cleanup_prompted" => {
            let prompted_at: String = arg(args, "promptedAt")?;
            let migration = context.state.data_dir_migration().clone();
            run_blocking("data directory cleanup", move || {
                migration.mark_cleanup_prompted(prompted_at)
            })
            .await?;
            Ok(Value::Null)
        }

        // ----- game log views (read-only, local database only) ------------
        "app__game_log_sessions_query" => {
            let input: GameLogSessionsQueryInput = arg(args, "input")?;
            let owner = context.current_owner();
            let store = PersistenceGameStateStore::new(Arc::clone(context.state.database()));
            let sessions = run_blocking("game log sessions", move || {
                game_log_sessions_query(&store, &owner, input)
            })
            .await?;
            to_value(sessions)
        }
        "app__instance_history_query" => {
            let input: InstanceHistoryQueryInput = arg(args, "input")?;
            let owner = context.current_owner();
            let store = PersistenceGameStateStore::new(Arc::clone(context.state.database()));
            let entries = run_blocking("instance history", move || {
                instance_history_query(&store, &owner, input)
            })
            .await?;
            to_value(entries)
        }
        "app__presence_automation_rules_get" => {
            let kind: PresenceAutomationRuleKind = arg(args, "kind")?;
            let rules = presence_automation_rules_get(
                context.state.desktop_assembly().config_store().as_ref(),
                kind,
            )?;
            to_value(rules)
        }

        // ----- avatars ----------------------------------------------------
        "app__my_avatars_get" => {
            let input: MyAvatarsInput = arg(args, "input")?;
            let expected_scope = require_active_scope(context, "My avatars query")?;
            let assembly = context.state.desktop_assembly();
            let store = LocalAvatarApplicationAdapter::new(Arc::clone(context.state.database()));
            let remote = VrchatAvatarRemote::new(
                Arc::clone(context.state.web_client()),
                assembly.diagnostics().clone(),
                assembly.sync().clone(),
            );
            let deps = MyAvatarsDeps::new(&store, &remote, &context.auth_scope, expected_scope);
            to_value(get_my_avatars(&deps, input).await?)
        }
        "app__vrchat_economy_licensed_avatars_get" => {
            let input: VrchatEconomyPageInput = arg(args, "input")?;
            to_value(
                context
                    .remote
                    .licensed_avatars(input.n, input.offset)
                    .await?,
            )
        }
        "app__vrchat_instances_active_get" => to_value(context.remote.active_instances().await?),

        // ----- desktop-only surfaces the web host reports as empty ---------
        "app__app_launcher_snapshot_get" => to_value(AppLauncherSnapshot {
            enabled: false,
            entries: Vec::new(),
            active_session: None,
            test_runs: Vec::new(),
        }),
        "app__host_tts_voices" => Ok(Value::Array(Vec::new())),
        "app__profile_backup_get_settings" => to_value(context.state.profile_backup().settings()),

        // ----- assistant --------------------------------------------------
        "app__llm_endpoint_list" => {
            let config = Arc::new(WebAssistantConfigAdapter::new(
                context.state.desktop_assembly().config_store(),
            ));
            let factory = Arc::new(UnavailableAssistantLlmClientFactory);
            let endpoints = run_blocking("llm endpoint list", move || {
                EndpointStore::new(config, factory, None)
                    .list()
                    .map_err(|error| WebError::custom(error.to_string()))
            })
            .await?;
            to_value(endpoints)
        }
        "app__assistant_runtime_status" => {
            let config = Arc::new(WebAssistantConfigAdapter::new(
                context.state.desktop_assembly().config_store(),
            ));
            let factory = Arc::new(UnavailableAssistantLlmClientFactory);
            let status = run_blocking("assistant runtime status", move || {
                EndpointStore::new(config, factory, None)
                    .runtime_status()
                    .map_err(|error| WebError::custom(error.to_string()))
            })
            .await?;
            to_value(status)
        }
        "app__llm_endpoint_follow_custom_proxy" => {
            let config = Arc::new(WebAssistantConfigAdapter::new(
                context.state.desktop_assembly().config_store(),
            ));
            let factory = Arc::new(UnavailableAssistantLlmClientFactory);
            let follow = run_blocking("llm endpoint proxy preference", move || {
                EndpointStore::new(config, factory, None)
                    .follow_custom_proxy()
                    .map_err(|error| WebError::custom(error.to_string()))
            })
            .await?;
            to_value(follow)
        }
        "app__mcp_server_status" => to_value(McpServerStatus {
            enabled: false,
            allow_lan_connections: false,
            allow_vrchat_writes: false,
            state: "disabled",
            port: None,
            token: String::new(),
            active_connections: 0,
            last_error: None,
            client_config: None,
        }),

        // ----- favorites --------------------------------------------------
        "app__favorite_local_snapshot" => {
            let kind: FavoriteEntityKind = arg(args, "kind")?;
            let owner = context.current_owner();
            let store = LocalFavoriteStore::new(Arc::clone(context.state.database()));
            let snapshot = run_blocking("favorite local snapshot", move || {
                get_local_favorite_snapshot(&store, &owner, kind)
            })
            .await?;
            to_value(snapshot)
        }
        "app__favorite_details_hydrate" => {
            let input: FavoriteDetailsHydrateInput = arg(args, "input")?;
            let expected_scope = require_active_scope(context, "Batch action")?;
            to_value(
                context
                    .favorite_details
                    .hydrate(input, expected_scope)
                    .await?,
            )
        }

        // ----- avatars (local cache) --------------------------------------
        "app__avatar_history_list" => {
            let user_id: String = arg(args, "userId")?;
            let limit: i64 = arg(args, "limit")?;
            let db = Arc::clone(context.state.database());
            let rows = run_blocking("avatar history list", move || {
                vrcx_0_persistence::avatars::avatar_history_list(db.as_ref(), user_id, limit)
            })
            .await?;
            to_value(rows)
        }

        // ----- moderation -------------------------------------------------
        "app__moderation_sync_refresh" => {
            let input: ModerationSyncRefreshInput = arg(args, "input")?;
            let assembly = context.state.desktop_assembly();
            let store = LocalModerationSyncStore::new(Arc::clone(context.state.database()));
            let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
            let deps = ModerationSyncDeps::new(
                &store,
                &remote,
                &context.auth_scope,
                assembly.remote_mutations().as_ref(),
            );
            to_value(refresh_player_moderations(assembly.moderation_sync(), deps, input).await?)
        }

        // ----- media ------------------------------------------------------
        "app__vrchat_media_files_get" => {
            let input: VrchatMediaFilesInput = arg(args, "input")?;
            to_value(context.remote.media_files(input.params).await?)
        }
        "app__vrchat_media_prints_get" => {
            let input: VrchatMediaPrintsInput = arg(args, "input")?;
            to_value(context.remote.prints(input.user_id, input.n).await?)
        }

        // ----- community themes -------------------------------------------
        "app__community_theme_catalog_get" => {
            to_value(context.community_theme.load_catalog().await?)
        }
        "app__community_theme_stats_get" => to_value(context.community_theme.load_stats().await?),

        // ----- notifications / desktop-only registration ------------------
        "app__webhook_delivery_snapshot_get" => {
            to_value(context.state.desktop_assembly().webhook_delivery_snapshot())
        }
        "app__deep_link_registration_status" => Ok(Value::Null),

        // ----- worlds / instances / favorites (remote reads) ---------------
        "app__vrchat_world_list_by_user_get" => {
            let input: VrchatWorldListByUserInput = arg(args, "input")?;
            to_value(
                context
                    .worlds
                    .list_by_user(
                        input.user_id,
                        input.n,
                        input.offset,
                        input.sort,
                        input.order,
                        input.release_status,
                    )
                    .await?,
            )
        }
        "app__vrchat_favorite_worlds_get" => {
            let input: VrchatFavoriteWorldsInput = arg(args, "input")?;
            to_value(
                context
                    .remote
                    .favorite_worlds(
                        input.n,
                        input.offset,
                        input.owner_id,
                        input.user_id,
                        input.tag,
                    )
                    .await?,
            )
        }
        "app__vrchat_instance_get" => {
            let input: VrchatInstanceIdentityInput = arg(args, "input")?;
            to_value(
                context
                    .remote
                    .instance_get(input.world_id, input.instance_id)
                    .await?,
            )
        }
        "app__vrchat_economy_balance_get" => {
            let input: VrchatEconomyUserInput = arg(args, "input")?;
            to_value(context.remote.economy_balance(input.user_id).await?)
        }

        // ----- user dialog tabs --------------------------------------------
        "app__user_dialog_tab_counts_get" => {
            let input: UserDialogTabCountsInput = arg(args, "input")?;
            let deps = UserDialogTabCountsDeps::new(
                Arc::clone(&context.user_dialog_tab_counts_source),
                context.auth_scope.clone(),
            );
            to_value(
                get_user_dialog_tab_counts(&context.user_dialog_tab_counts, deps, input).await?,
            )
        }
        "app__user_mutual_friends_list_get" => {
            let input: UserMutualFriendsListInput = arg(args, "input")?;
            let store = LocalMutualGraphStore::new(Arc::clone(context.state.database()));
            let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
            let deps = MutualGraphRequestDeps::new(&store, &remote, &context.auth_scope);
            to_value(get_user_mutual_friends_list(deps, context.realtime.as_ref(), input).await?)
        }

        // ----- avatars / files (local cache reads) --------------------------
        "app__avatar_get" => {
            let input: AvatarGetInput = arg(args, "input")?;
            let scope = context.auth_scope.snapshot();
            let avatar = context
                .state
                .desktop_assembly()
                .avatar_cache()
                .resolve(
                    &scope.current_user_id,
                    &context.session_endpoint(),
                    &input.avatar_id,
                    input.full,
                    input.fresh,
                )
                .await?;
            to_value(avatar.map(|value| value.as_ref().clone()))
        }
        "app__my_avatar_by_id_get" => {
            let input: MyAvatarByIdInput = arg(args, "input")?;
            let expected_scope = require_active_scope(context, "My avatar lookup")?;
            let assembly = context.state.desktop_assembly();
            let store = LocalAvatarApplicationAdapter::new(Arc::clone(context.state.database()));
            let remote = VrchatAvatarRemote::new(
                Arc::clone(context.state.web_client()),
                assembly.diagnostics().clone(),
                assembly.sync().clone(),
            );
            let deps = MyAvatarsDeps::new(&store, &remote, &context.auth_scope, expected_scope);
            to_value(get_my_avatar_by_id(&deps, input).await?)
        }
        "app__avatar_tags_get" => {
            let avatar_id: String = arg(args, "avatarId")?;
            let store = context.store.clone();
            let rows =
                run_blocking("avatar tags get", move || store.avatar_tags_get(avatar_id)).await?;
            to_value(rows)
        }
        "app__avatar_time_spent_get" => {
            let user_id: String = arg(args, "userId")?;
            let avatar_id: String = arg(args, "avatarId")?;
            let store = context.store.clone();
            let row = run_blocking("avatar time spent get", move || {
                store.avatar_time_spent_get(user_id, avatar_id)
            })
            .await?;
            to_value(row)
        }
        "app__file_metadata_get" => {
            let file_url_or_id: String = arg(args, "fileUrlOrId")?;
            let Some(file_id) = vrcx_0_core::files::extract_file_id(&file_url_or_id) else {
                return Ok(Value::Null);
            };
            let scope = context.auth_scope.snapshot();
            let metadata = context
                .state
                .desktop_assembly()
                .file_cache()
                .resolve(&scope.endpoint, &file_id)
                .await;
            to_value(metadata)
        }

        // ----- game-client-only surfaces ------------------------------------
        "app__get_vrchat_user_moderation" => {
            // Desktop reads the VRChat client's local moderation file. The web
            // host has no game client, so it reports "not moderated", which is
            // what an unreadable file reports on desktop too.
            let _current_user_id: String = arg(args, "currentUserId")?;
            let _user_id: String = arg(args, "userId")?;
            Ok(Value::from(0))
        }

        _ => {
            if let Some(result) = write_world_group::try_dispatch(context, command, args).await {
                return result;
            }
            if let Some(result) = write_social::try_dispatch(context, command, args).await {
                return result;
            }
            if let Some(result) = write_account::try_dispatch(context, command, args).await {
                return result;
            }
            Err(WebError::unavailable(command))
        }
    }
}

/// Port of `DesktopGroupRuntime::api_deps`.
pub(crate) fn group_api_deps(context: &WebContext) -> GroupApiDeps {
    let assembly = context.state.desktop_assembly();
    GroupApiDeps::new(
        Arc::new(VrchatRequestAdapter::new(Arc::clone(
            context.state.web_client(),
        ))),
        assembly.diagnostics().clone(),
        assembly.sync().clone(),
        context.auth_scope.clone(),
        Arc::clone(assembly.remote_mutations()),
    )
}

/// Port of `DesktopRuntimeHostState::require_active_scope`.
pub(crate) fn require_active_scope(
    context: &WebContext,
    requirement: &str,
) -> Result<vrcx_0_application_core::RuntimeAuthScopeSnapshot, WebError> {
    let scope = context.auth_scope.snapshot();
    if scope.active && !scope.current_user_id.trim().is_empty() {
        Ok(scope)
    } else {
        Err(WebError::custom(format!(
            "{requirement} requires an authenticated session."
        )))
    }
}

/// Port of `DesktopDataDirRuntime::state`.
fn app_data_dir_state(
    resolution: &app_paths::AppDataDirResolution,
    migration: &DataDirMigrationRuntime,
) -> Result<AppDataDirState, WebError> {
    let directory = app_paths::app_data_dir_state(resolution)?;
    let mut cleanup_pending = migration.cleanup_pending()?;
    if let Some(pending) = cleanup_pending.as_mut() {
        if let Ok(bytes) = vrcx_0_persistence::data_dir_migration::cleanup_manifest_size(Path::new(
            &pending.old_dir,
        )) {
            pending.bytes = bytes;
        }
    }
    let configured = directory
        .persisted_dir
        .as_deref()
        .unwrap_or(&directory.default_dir);
    let pending_migration =
        vrcx_0_persistence::data_dir_migration::has_pending_data_dir_migration(
            &resolution.default_dir,
        ) || !app_data_paths_match(Path::new(configured), Path::new(&directory.current_dir));
    Ok(AppDataDirState {
        current_dir: directory.current_dir,
        default_dir: directory.default_dir,
        persisted_dir: directory.persisted_dir,
        cli_dir: directory.cli_dir,
        source: directory.source,
        cli_override: directory.cli_override,
        pending_migration,
        cleanup_pending,
        migration_status: migration.current_status(),
    })
}

/// Port of `DesktopRuntimeHostState::record_runtime_job`.
fn record_runtime_job(jobs: &RuntimeBackgroundJobs, input: RuntimeJobRecordInput) {
    let name = input.name.trim();
    if name.is_empty() {
        return;
    }
    let detail = input.detail.trim();
    let owner = input.owner.trim();
    jobs.register_job(name, owner, input.cadence_seconds, input.status, detail);
    match input.status {
        RuntimeOperationStatus::Running => jobs.mark_running(name, detail),
        RuntimeOperationStatus::Completed | RuntimeOperationStatus::Idle => {
            jobs.mark_completed(name, detail)
        }
        RuntimeOperationStatus::Error => jobs.mark_failed(name, detail),
        status => jobs.register_job(name, owner, input.cadence_seconds, status, detail),
    }
}
