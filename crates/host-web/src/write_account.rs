//! Account, favorite, media and avatar commands that write to VRChat or to the
//! local database.
//!
//! Every arm is a thin port of the desktop command layer
//! (`src-tauri/src/commands/{application,vrchat,local}/…`) onto the host-neutral
//! application functions, which is what `crates/runtime-host-desktop` does in
//! between. The remote-mutation gate lives inside those functions, so most arms
//! only parse their arguments; the arms that are handed a bare port capture
//! `AuthenticatedMutationContext` themselves.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use vrcx_0_application::avatars::{
    cleanup_avatar_feed_history, delete_avatar, execute_avatar_remote_mutation, save_avatar,
    select_avatar, AvatarRemoteMutation, AvatarRemoteMutationDeps,
};
use vrcx_0_application::favorites::{
    persist_favorite_cache_snapshot, refresh_local_world_details, FavoriteBulkRemoveInput,
    FavoriteCacheKind, FavoriteCacheSnapshotInput, FavoriteImportStartInput,
    FavoriteRemoteAddInput, FavoriteRemoteDeleteInput, FavoriteTransferSelectionInput,
};
use vrcx_0_application::media::{
    collect_inventory_items, upload_legacy_entity_image, InventoryItemsCollectDeps,
    InventoryItemsCollectInput, LegacyEntityImageKind, LegacyEntityImageUploadInput,
    LegacyMediaUploadDeps,
};
use vrcx_0_application::remote::{
    AvatarUpdateRequest, EmojiUploadParams, InventoryItemUpdateRequest, MediaAssetUploadRequest,
    PrintUploadParams, ProfileDecorationEquipSlot,
};
use vrcx_0_application::social::{
    favorite_state, run_avatar_content_tags_batch, set_print_favorite, set_print_favorites,
    AvatarContentTagsBatchInput, SavedGroupFavoritesRuntime, VrchatBatchMutationActions,
    VrchatCurrentUserBadgeInput, VrchatCurrentUserProfileUpdateInput, VrchatCurrentUserTagsInput,
    VrchatCurrentUserUpdateInput,
};
use vrcx_0_application_core::vrchat_api::require_text;
use vrcx_0_application_core::AuthenticatedMutationContext;
use vrcx_0_application_game::{
    presence_automation_rule_enabled_set, presence_automation_rules_set, PresenceAutomationRuleKind,
};
use vrcx_0_contracts::{
    AvatarTagInput, AvatarTagsPatchInput, SavedGroupCollectionCreateInput,
    SavedGroupCollectionDeleteInput, SavedGroupFavoriteAddInput, SavedGroupFavoriteRemoveInput,
    VrchatFavoriteType,
};
use vrcx_0_core::json::RawJson;
use vrcx_0_core::{FavoriteEntityKind, OwnerId};
use vrcx_0_outbound_adapters::{
    CachedLocalWorldDetailsRemote, LocalAvatarApplicationAdapter, LocalFavoriteStore,
    LocalMediaUploadAdapter, LocalSavedGroupFavoritesAdapter, VrchatAvatarRemote,
    VrchatRequestAdapter,
};

use crate::commands::require_active_scope;
use crate::context::{arg, run_blocking, to_value, CommandResult, WebContext};

/// Same JSON as `VrchatFavoriteAddInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatFavoriteAddInput {
    #[serde(rename = "type")]
    type_name: VrchatFavoriteType,
    #[serde(default)]
    favorite_id: String,
    #[serde(default)]
    tags: String,
}

/// Same JSON as `VrchatFavoriteDeleteInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatFavoriteDeleteInput {
    #[serde(default)]
    object_id: String,
}

/// Same JSON as `LocalFavoriteInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocalFavoriteInput {
    kind: FavoriteEntityKind,
    #[serde(default)]
    entity_id: String,
    group_id: i64,
}

/// Same JSON as `LocalFavoriteGroupCreateInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocalFavoriteGroupCreateInput {
    kind: FavoriteEntityKind,
    #[serde(default)]
    name: String,
}

/// Same JSON as `LocalFavoriteGroupInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocalFavoriteGroupInput {
    kind: FavoriteEntityKind,
    group_id: i64,
}

/// Same JSON as `LocalFavoriteGroupRenameInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocalFavoriteGroupRenameInput {
    kind: FavoriteEntityKind,
    group_id: i64,
    #[serde(default)]
    name: String,
}

/// Same JSON as `LocalFavoriteGroupReorderInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocalFavoriteGroupReorderInput {
    kind: FavoriteEntityKind,
    group_ids: Vec<i64>,
}

/// Same JSON as `LocalFavoriteReorderInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocalFavoriteReorderInput {
    kind: FavoriteEntityKind,
    group_id: i64,
    entity_ids: Vec<String>,
}

/// Same JSON as `VrchatMediaFileIdInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaFileIdInput {
    #[serde(default)]
    file_id: String,
}

/// Same JSON as `VrchatMediaImageUploadInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaImageUploadInput {
    #[serde(default)]
    image_data: String,
}

/// Same JSON as `VrchatMediaEmojiUploadInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaEmojiUploadInput {
    #[serde(default)]
    image_data: String,
    params: EmojiUploadParams,
}

/// Same JSON as `VrchatMediaAvatarGalleryImageUploadInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaAvatarGalleryImageUploadInput {
    #[serde(default)]
    image_data: String,
    avatar_id: String,
}

/// Same JSON as `VrchatMediaAvatarGalleryOrderInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaAvatarGalleryOrderInput {
    avatar_id: String,
    file_ids: Vec<String>,
}

/// Same JSON as `VrchatMediaPrintUploadInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaPrintUploadInput {
    #[serde(default)]
    image_data: String,
    #[serde(default)]
    crop_white_border: bool,
    params: PrintUploadParams,
}

/// Same JSON as `VrchatMediaPrintIdInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaPrintIdInput {
    #[serde(default)]
    print_id: String,
}

/// Same JSON as `VrchatPrintFavoriteSetInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatPrintFavoriteSetInput {
    #[serde(default)]
    print_id: String,
    #[serde(default)]
    favorite: bool,
}

/// Same JSON as `VrchatPrintFavoritesSetInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatPrintFavoritesSetInput {
    #[serde(default)]
    print_ids: Vec<String>,
    #[serde(default)]
    favorite: bool,
}

/// Same JSON as `VrchatMediaInventoryItemInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaInventoryItemInput {
    #[serde(default)]
    inventory_id: String,
}

/// Same JSON as `VrchatMediaInventoryItemUpdateInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaInventoryItemUpdateInput {
    #[serde(default)]
    inventory_id: String,
    params: InventoryItemUpdateRequest,
}

/// Same JSON as `VrchatMediaProfileDecorationEquipInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaProfileDecorationEquipInput {
    #[serde(default)]
    inventory_id: String,
    equip_slot: ProfileDecorationEquipSlot,
}

/// Same JSON as `VrchatMediaProfileDecorationUnequipInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaProfileDecorationUnequipInput {
    equip_slot: ProfileDecorationEquipSlot,
}

/// Same JSON as `VrchatMediaRewardRedeemInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaRewardRedeemInput {
    #[serde(default)]
    code: String,
}

/// Same JSON as `VrchatMediaLegacyImageUploadInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatMediaLegacyImageUploadInput {
    #[serde(default)]
    entity_id: String,
    #[serde(default)]
    image_url: String,
    #[serde(default)]
    base64_file: String,
    #[serde(default)]
    file_size_in_bytes: Option<i64>,
}

/// Same JSON as `VrchatAvatarIdInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatAvatarIdInput {
    #[serde(default)]
    avatar_id: String,
}

/// Same JSON as `VrchatAvatarSaveInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatAvatarSaveInput {
    #[serde(default)]
    avatar_id: String,
    params: AvatarUpdateRequest,
}

/// Returns `None` when this module does not serve `command`.
pub async fn try_dispatch(
    context: &WebContext,
    command: &str,
    args: &Value,
) -> Option<CommandResult> {
    let result: CommandResult = match command {
        // ----- current user -------------------------------------------------
        "app__vrchat_current_user_profile_update" => {
            async {
                let input: VrchatCurrentUserProfileUpdateInput = arg(args, "input")?;
                to_value(context.current_user_mutations.update_profile(input).await?)
            }
            .await
        }
        "app__vrchat_current_user_update" => {
            async {
                let input: VrchatCurrentUserUpdateInput = arg(args, "input")?;
                to_value(context.current_user_mutations.update_user(input).await?)
            }
            .await
        }
        "app__vrchat_current_user_badge_update" => {
            async {
                let input: VrchatCurrentUserBadgeInput = arg(args, "input")?;
                to_value(context.current_user_mutations.update_badge(input).await?)
            }
            .await
        }
        "app__vrchat_current_user_tags_add" => {
            async {
                let input: VrchatCurrentUserTagsInput = arg(args, "input")?;
                to_value(context.current_user_mutations.add_tags(input).await?)
            }
            .await
        }
        "app__vrchat_current_user_tags_remove" => {
            async {
                let input: VrchatCurrentUserTagsInput = arg(args, "input")?;
                to_value(context.current_user_mutations.remove_tags(input).await?)
            }
            .await
        }

        // ----- remote favorites ---------------------------------------------
        "app__vrchat_favorite_add" => {
            async {
                let input: VrchatFavoriteAddInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                to_value(
                    assembly
                        .favorite_mutations()
                        .add_remote(
                            "Remote favorite mutation",
                            FavoriteRemoteAddInput {
                                kind: input.type_name,
                                entity_id: input.favorite_id,
                                tags: input.tags,
                            },
                        )
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_favorite_delete" => {
            async {
                let input: VrchatFavoriteDeleteInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                to_value(
                    assembly
                        .favorite_mutations()
                        .delete_remote(
                            "Remote favorite mutation",
                            FavoriteRemoteDeleteInput {
                                object_id: input.object_id,
                            },
                        )
                        .await?,
                )
            }
            .await
        }

        // ----- local favorites ----------------------------------------------
        "app__local_favorite_add" => {
            async {
                let input: LocalFavoriteInput = arg(args, "input")?;
                let kind = input.kind;
                let entity_id =
                    require_text(input.entity_id, "LocalFavoriteAdd requires entityId.")?;
                let group_id = input.group_id;
                let mutations = context
                    .state
                    .desktop_assembly()
                    .favorite_mutations()
                    .clone();
                let affected = run_blocking("local favorite add", move || {
                    mutations.add_local(kind, entity_id, group_id)
                })
                .await?;
                to_value(affected)
            }
            .await
        }
        "app__local_favorite_remove" => {
            async {
                let input: LocalFavoriteInput = arg(args, "input")?;
                let kind = input.kind;
                let entity_id =
                    require_text(input.entity_id, "LocalFavoriteRemove requires entityId.")?;
                let group_id = input.group_id;
                let mutations = context
                    .state
                    .desktop_assembly()
                    .favorite_mutations()
                    .clone();
                let affected = run_blocking("local favorite remove", move || {
                    mutations.remove_local(kind, entity_id, group_id)
                })
                .await?;
                to_value(affected)
            }
            .await
        }
        "app__local_favorite_group_create" => {
            async {
                let input: LocalFavoriteGroupCreateInput = arg(args, "input")?;
                let kind = input.kind;
                let name = require_text(input.name, "LocalFavoriteGroupCreate requires name.")?;
                let mutations = context
                    .state
                    .desktop_assembly()
                    .favorite_mutations()
                    .clone();
                let created = run_blocking("local favorite group create", move || {
                    mutations.create_local_group(kind, name)
                })
                .await?;
                to_value(created)
            }
            .await
        }
        "app__local_favorite_group_rename" => {
            async {
                let input: LocalFavoriteGroupRenameInput = arg(args, "input")?;
                let kind = input.kind;
                let group_id = input.group_id;
                let name = require_text(input.name, "LocalFavoriteGroupRename requires name.")?;
                let mutations = context
                    .state
                    .desktop_assembly()
                    .favorite_mutations()
                    .clone();
                let affected = run_blocking("local favorite group rename", move || {
                    mutations.rename_local_group(kind, group_id, name)
                })
                .await?;
                to_value(affected)
            }
            .await
        }
        "app__local_favorite_group_delete" => {
            async {
                let input: LocalFavoriteGroupInput = arg(args, "input")?;
                let kind = input.kind;
                let group_id = input.group_id;
                let mutations = context
                    .state
                    .desktop_assembly()
                    .favorite_mutations()
                    .clone();
                let affected = run_blocking("local favorite group delete", move || {
                    mutations.delete_local_group(kind, group_id)
                })
                .await?;
                to_value(affected)
            }
            .await
        }
        "app__local_favorite_group_reorder" => {
            async {
                let input: LocalFavoriteGroupReorderInput = arg(args, "input")?;
                let kind = input.kind;
                let group_ids = input.group_ids;
                let mutations = context
                    .state
                    .desktop_assembly()
                    .favorite_mutations()
                    .clone();
                let groups = run_blocking("local favorite group reorder", move || {
                    mutations.reorder_local_groups(kind, group_ids)
                })
                .await?;
                to_value(groups)
            }
            .await
        }
        "app__local_favorite_reorder" => {
            async {
                let input: LocalFavoriteReorderInput = arg(args, "input")?;
                let kind = input.kind;
                let group_id = input.group_id;
                let entity_ids = input.entity_ids;
                let mutations = context
                    .state
                    .desktop_assembly()
                    .favorite_mutations()
                    .clone();
                let affected = run_blocking("local favorite reorder", move || {
                    mutations.reorder_local(kind, group_id, entity_ids)
                })
                .await?;
                to_value(affected)
            }
            .await
        }

        // ----- favorite batches, transfer and caches -------------------------
        "app__favorites_transfer_selection" => {
            async {
                let input: FavoriteTransferSelectionInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                to_value(
                    assembly
                        .favorite_mutations()
                        .transfer_selection(input)
                        .await?,
                )
            }
            .await
        }
        "app__favorites_remove_selection" => {
            async {
                let input: FavoriteBulkRemoveInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                to_value(
                    assembly
                        .favorite_mutations()
                        .remove_selection(input)
                        .await?,
                )
            }
            .await
        }
        "app__favorite_cache_snapshot" => {
            async {
                let input: FavoriteCacheSnapshotInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let scope = context.auth_scope.snapshot();
                let entity = input.entity.clone();
                let refreshes_world_card = matches!(input.kind, FavoriteCacheKind::World);
                let written = persist_favorite_cache_snapshot(
                    assembly.world_cache(),
                    assembly.avatar_cache(),
                    &scope.current_user_id,
                    &scope.endpoint,
                    input,
                )?;
                if written && refreshes_world_card {
                    context
                        .favorite_details
                        .refresh_world_card(entity.as_value())
                        .await;
                }
                to_value(written)
            }
            .await
        }
        "app__favorite_local_world_details_refresh" => {
            async {
                let scope = context.auth_scope.snapshot();
                let db = Arc::clone(context.state.database());
                let world_cache = Arc::clone(context.state.desktop_assembly().world_cache());
                let endpoint = context.session_endpoint();
                let store = LocalFavoriteStore::new(db);
                let remote = CachedLocalWorldDetailsRemote::new(&world_cache);
                let output = refresh_local_world_details(
                    &store,
                    &OwnerId::new(scope.current_user_id),
                    &remote,
                    &endpoint,
                )
                .await?;
                context.favorite_details.invalidate_world_cards().await;
                to_value(output)
            }
            .await
        }

        // ----- favorite import ----------------------------------------------
        "app__favorite_import_start" => {
            async {
                let input: FavoriteImportStartInput = arg(args, "input")?;
                to_value(context.state.favorite_import().start(input)?)
            }
            .await
        }
        "app__favorite_import_cancel" => to_value(context.state.favorite_import().cancel()),
        "app__favorite_import_dismiss" => {
            async {
                let run_id: String = arg(args, "runId")?;
                to_value(context.state.favorite_import().dismiss(&run_id))
            }
            .await
        }

        // ----- saved group favorites ----------------------------------------
        "app__saved_group_collection_create" => {
            async {
                let input: SavedGroupCollectionCreateInput = arg(args, "input")?;
                let db = Arc::clone(context.state.database());
                let router = context.state.desktop_assembly().activity_router();
                let auth_scope = context.auth_scope.clone();
                let created = run_blocking("saved group collection create", move || {
                    SavedGroupFavoritesRuntime::new(
                        Arc::new(LocalSavedGroupFavoritesAdapter::new(db, router)),
                        auth_scope,
                    )
                    .create_collection(input)
                })
                .await?;
                to_value(created)
            }
            .await
        }
        "app__saved_group_collection_delete" => {
            async {
                let input: SavedGroupCollectionDeleteInput = arg(args, "input")?;
                let db = Arc::clone(context.state.database());
                let router = context.state.desktop_assembly().activity_router();
                let auth_scope = context.auth_scope.clone();
                let affected = run_blocking("saved group collection delete", move || {
                    SavedGroupFavoritesRuntime::new(
                        Arc::new(LocalSavedGroupFavoritesAdapter::new(db, router)),
                        auth_scope,
                    )
                    .delete_collection(input)
                })
                .await?;
                to_value(affected)
            }
            .await
        }
        "app__saved_group_favorite_add" => {
            async {
                let input: SavedGroupFavoriteAddInput = arg(args, "input")?;
                let db = Arc::clone(context.state.database());
                let router = context.state.desktop_assembly().activity_router();
                let auth_scope = context.auth_scope.clone();
                let affected = run_blocking("saved group favorite add", move || {
                    SavedGroupFavoritesRuntime::new(
                        Arc::new(LocalSavedGroupFavoritesAdapter::new(db, router)),
                        auth_scope,
                    )
                    .add_group(input)
                })
                .await?;
                to_value(affected)
            }
            .await
        }
        "app__saved_group_favorite_remove" => {
            async {
                let input: SavedGroupFavoriteRemoveInput = arg(args, "input")?;
                let db = Arc::clone(context.state.database());
                let router = context.state.desktop_assembly().activity_router();
                let auth_scope = context.auth_scope.clone();
                let affected = run_blocking("saved group favorite remove", move || {
                    SavedGroupFavoritesRuntime::new(
                        Arc::new(LocalSavedGroupFavoritesAdapter::new(db, router)),
                        auth_scope,
                    )
                    .remove_group(input)
                })
                .await?;
                to_value(affected)
            }
            .await
        }

        // ----- media --------------------------------------------------------
        "app__vrchat_media_file_delete" => {
            async {
                let input: VrchatMediaFileIdInput = arg(args, "input")?;
                to_value(context.remote.delete_media_file(input.file_id).await?)
            }
            .await
        }
        "app__vrchat_media_gallery_image_upload" => {
            async {
                let input: VrchatMediaImageUploadInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .upload_gallery_image(input.image_data)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_media_avatar_gallery_image_upload" => {
            async {
                let input: VrchatMediaAvatarGalleryImageUploadInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .upload_avatar_gallery_image(input.image_data, input.avatar_id)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_media_avatar_gallery_order_set" => {
            async {
                let input: VrchatMediaAvatarGalleryOrderInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .set_avatar_gallery_order(input.avatar_id, input.file_ids)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_media_vrc_plus_icon_upload" => {
            async {
                let input: VrchatMediaImageUploadInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .upload_vrc_plus_icon(input.image_data)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_media_emoji_upload" => {
            async {
                let input: VrchatMediaEmojiUploadInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .upload_emoji(input.image_data, input.params)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_media_sticker_upload" => {
            async {
                let input: VrchatMediaImageUploadInput = arg(args, "input")?;
                to_value(context.remote.upload_sticker(input.image_data).await?)
            }
            .await
        }
        "app__vrchat_media_print_upload" => {
            async {
                let input: VrchatMediaPrintUploadInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .upload_print(input.image_data, input.crop_white_border, input.params)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_media_asset_upload" => {
            async {
                let input: MediaAssetUploadRequest = arg(args, "input")?;
                to_value(context.remote.upload_media_asset(input).await?)
            }
            .await
        }
        "app__vrchat_media_print_delete" => {
            async {
                let input: VrchatMediaPrintIdInput = arg(args, "input")?;
                to_value(context.remote.delete_print(input.print_id).await?)
            }
            .await
        }
        "app__vrchat_media_avatar_image_upload_legacy" => {
            async {
                let input: VrchatMediaLegacyImageUploadInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Legacy media mutation",
                )?;
                let adapter = LocalMediaUploadAdapter::new(Arc::clone(context.state.web_client()));
                to_value(
                    upload_legacy_entity_image(
                        LegacyMediaUploadDeps::new(&adapter, mutation),
                        LegacyEntityImageUploadInput {
                            entity_id: input.entity_id,
                            image_url: input.image_url,
                            base64_file: input.base64_file,
                            file_size_in_bytes: input.file_size_in_bytes,
                        },
                        LegacyEntityImageKind::Avatar,
                    )
                    .await?,
                )
            }
            .await
        }

        // ----- inventory, profile decorations and VRC+ ----------------------
        "app__vrchat_media_profile_decoration_equip" => {
            async {
                let input: VrchatMediaProfileDecorationEquipInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .equip_profile_decoration(input.inventory_id, input.equip_slot)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_media_profile_decoration_unequip" => {
            async {
                let input: VrchatMediaProfileDecorationUnequipInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .unequip_profile_decoration(input.equip_slot)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_media_inventory_item_update" => {
            async {
                let input: VrchatMediaInventoryItemUpdateInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .update_inventory_item(input.inventory_id, input.params)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_media_inventory_bundle_consume" => {
            async {
                let input: VrchatMediaInventoryItemInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .consume_inventory_bundle(input.inventory_id)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_media_reward_redeem" => {
            async {
                let input: VrchatMediaRewardRedeemInput = arg(args, "input")?;
                to_value(context.remote.redeem_reward(input.code).await?)
            }
            .await
        }
        "app__vrchat_media_inventory_items_collect" => {
            async {
                let input: InventoryItemsCollectInput = arg(args, "input")?;
                let expected_scope = require_active_scope(context, "Inventory collect")?;
                let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
                to_value(
                    collect_inventory_items(
                        &InventoryItemsCollectDeps::new(
                            &remote,
                            &context.auth_scope,
                            expected_scope,
                        ),
                        input,
                    )
                    .await?,
                )
            }
            .await
        }

        // ----- print favorites ----------------------------------------------
        "app__vrchat_prints_favorites_list" => {
            async {
                let user_id = context.auth_scope.snapshot().current_user_id;
                to_value(favorite_state(&context.prints, &user_id)?)
            }
            .await
        }
        "app__vrchat_prints_favorite_set" => {
            async {
                let input: VrchatPrintFavoriteSetInput = arg(args, "input")?;
                let user_id = context.auth_scope.snapshot().current_user_id;
                to_value(set_print_favorite(
                    &context.prints,
                    &user_id,
                    &input.print_id,
                    input.favorite,
                )?)
            }
            .await
        }
        "app__vrchat_prints_favorites_set" => {
            async {
                let input: VrchatPrintFavoritesSetInput = arg(args, "input")?;
                let user_id = context.auth_scope.snapshot().current_user_id;
                to_value(set_print_favorites(
                    &context.prints,
                    &user_id,
                    &input.print_ids,
                    input.favorite,
                )?)
            }
            .await
        }

        // ----- avatar tags and history (local database) ---------------------
        "app__avatar_history_clear" => {
            async {
                let user_id: String = arg(args, "userId")?;
                let store = context.store.clone();
                run_blocking("avatar history clear", move || {
                    store.avatar_history_clear(user_id)
                })
                .await?;
                Ok(Value::Null)
            }
            .await
        }
        "app__avatar_tag_add" => {
            async {
                let avatar_id: String = arg(args, "avatarId")?;
                let tag: Value = arg(args, "tag")?;
                let color: Value = arg(args, "color")?;
                let store = context.store.clone();
                let affected = run_blocking("avatar tag add", move || {
                    store.avatar_tag_add(avatar_id, tag, color)
                })
                .await?;
                to_value(affected)
            }
            .await
        }
        "app__avatar_tag_update_color" => {
            async {
                let avatar_id: String = arg(args, "avatarId")?;
                let tag: Value = arg(args, "tag")?;
                let color: Value = arg(args, "color")?;
                let store = context.store.clone();
                let affected = run_blocking("avatar tag update color", move || {
                    store.avatar_tag_update_color(avatar_id, tag, color)
                })
                .await?;
                to_value(affected)
            }
            .await
        }
        "app__avatar_tag_remove" => {
            async {
                let avatar_id: String = arg(args, "avatarId")?;
                let tag: Value = arg(args, "tag")?;
                let store = context.store.clone();
                let affected = run_blocking("avatar tag remove", move || {
                    store.avatar_tag_remove(avatar_id, tag)
                })
                .await?;
                to_value(affected)
            }
            .await
        }
        "app__avatar_tags_remove_all" => {
            async {
                let avatar_id: String = arg(args, "avatarId")?;
                let store = context.store.clone();
                let affected = run_blocking("avatar tags remove all", move || {
                    store.avatar_tags_remove_all(avatar_id)
                })
                .await?;
                to_value(affected)
            }
            .await
        }
        "app__avatar_tags_replace" => {
            async {
                let avatar_id: String = arg(args, "avatarId")?;
                let entries: Vec<AvatarTagInput> = arg(args, "entries")?;
                let store = context.store.clone();
                run_blocking("avatar tags replace", move || {
                    store.avatar_tags_replace(avatar_id, entries)
                })
                .await?;
                Ok(Value::Null)
            }
            .await
        }
        "app__avatar_tags_patch" => {
            async {
                let avatar_id: String = arg(args, "avatarId")?;
                let patch: AvatarTagsPatchInput = arg(args, "patch")?;
                let store = context.store.clone();
                run_blocking("avatar tags patch", move || {
                    store.avatar_tags_patch(avatar_id, patch)
                })
                .await?;
                Ok(Value::Null)
            }
            .await
        }
        "app__avatar_feed_history_cleanup" => {
            async {
                let cutoff_date: Option<String> = arg(args, "cutoffDate")?;
                let db = Arc::clone(context.state.database());
                let user_id = context.auth_scope.snapshot().current_user_id;
                let outcome = run_blocking("avatar feed history cleanup", move || {
                    cleanup_avatar_feed_history(
                        &LocalAvatarApplicationAdapter::new(db),
                        user_id,
                        cutoff_date,
                    )
                })
                .await?;
                to_value(outcome)
            }
            .await
        }
        "app__avatar_content_tags_batch" => {
            async {
                let input: AvatarContentTagsBatchInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Batch mutation",
                )?;
                let actions = VrchatBatchMutationActions::new(&remote, mutation);
                to_value(run_avatar_content_tags_batch(&actions, input).await?)
            }
            .await
        }

        // ----- avatar remote mutations --------------------------------------
        "app__vrchat_avatar_select" => {
            async {
                let input: VrchatAvatarIdInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let store =
                    LocalAvatarApplicationAdapter::new(Arc::clone(context.state.database()));
                let remote = VrchatAvatarRemote::new(
                    Arc::clone(context.state.web_client()),
                    assembly.diagnostics().clone(),
                    assembly.sync().clone(),
                );
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Avatar mutation",
                )?;
                let deps = AvatarRemoteMutationDeps::new(
                    &store,
                    &remote,
                    &context.realtime,
                    assembly.avatar_cache(),
                    assembly.avatar_moderation(),
                    mutation,
                );
                // The desktop runtime trims here (runtime-host-desktop/src/avatar.rs);
                // the application layer does not re-trim.
                let avatar_id = input.avatar_id.trim().to_string();
                let detail = format!("Selecting avatar {avatar_id}.");
                to_value(
                    select_avatar(
                        &deps,
                        "app__vrchat_avatar_select",
                        detail,
                        AvatarRemoteMutation::Select {
                            avatar_id,
                            fallback: false,
                        },
                    )
                    .await?,
                )
            }
            .await
        }
        "app__vrchat_avatar_select_fallback" => {
            async {
                let input: VrchatAvatarIdInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let store =
                    LocalAvatarApplicationAdapter::new(Arc::clone(context.state.database()));
                let remote = VrchatAvatarRemote::new(
                    Arc::clone(context.state.web_client()),
                    assembly.diagnostics().clone(),
                    assembly.sync().clone(),
                );
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Avatar mutation",
                )?;
                let deps = AvatarRemoteMutationDeps::new(
                    &store,
                    &remote,
                    &context.realtime,
                    assembly.avatar_cache(),
                    assembly.avatar_moderation(),
                    mutation,
                );
                let avatar_id = input.avatar_id.trim().to_string();
                let detail = format!("Selecting fallback avatar {avatar_id}.");
                to_value(
                    select_avatar(
                        &deps,
                        "app__vrchat_avatar_select_fallback",
                        detail,
                        AvatarRemoteMutation::Select {
                            avatar_id,
                            fallback: true,
                        },
                    )
                    .await?,
                )
            }
            .await
        }
        "app__vrchat_avatar_save" => {
            async {
                let input: VrchatAvatarSaveInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let store =
                    LocalAvatarApplicationAdapter::new(Arc::clone(context.state.database()));
                let remote = VrchatAvatarRemote::new(
                    Arc::clone(context.state.web_client()),
                    assembly.diagnostics().clone(),
                    assembly.sync().clone(),
                );
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Avatar mutation",
                )?;
                let deps = AvatarRemoteMutationDeps::new(
                    &store,
                    &remote,
                    &context.realtime,
                    assembly.avatar_cache(),
                    assembly.avatar_moderation(),
                    mutation,
                );
                let avatar_id = input.avatar_id.trim().to_string();
                let detail = format!("Saving avatar {avatar_id}.");
                to_value(
                    save_avatar(
                        &deps,
                        "app__vrchat_avatar_save",
                        detail,
                        AvatarRemoteMutation::Save {
                            avatar_id,
                            params: input.params,
                        },
                    )
                    .await?,
                )
            }
            .await
        }
        "app__vrchat_avatar_delete" => {
            async {
                let input: VrchatAvatarIdInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let store =
                    LocalAvatarApplicationAdapter::new(Arc::clone(context.state.database()));
                let remote = VrchatAvatarRemote::new(
                    Arc::clone(context.state.web_client()),
                    assembly.diagnostics().clone(),
                    assembly.sync().clone(),
                );
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Avatar mutation",
                )?;
                let deps = AvatarRemoteMutationDeps::new(
                    &store,
                    &remote,
                    &context.realtime,
                    assembly.avatar_cache(),
                    assembly.avatar_moderation(),
                    mutation,
                );
                let avatar_id = input.avatar_id.trim().to_string();
                let detail = format!("Deleting avatar {avatar_id}.");
                to_value(
                    delete_avatar(
                        &deps,
                        avatar_id.clone(),
                        "app__vrchat_avatar_delete",
                        detail,
                        AvatarRemoteMutation::Delete { avatar_id },
                    )
                    .await?,
                )
            }
            .await
        }
        "app__vrchat_avatar_impostor_create" => {
            async {
                let input: VrchatAvatarIdInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let store =
                    LocalAvatarApplicationAdapter::new(Arc::clone(context.state.database()));
                let remote = VrchatAvatarRemote::new(
                    Arc::clone(context.state.web_client()),
                    assembly.diagnostics().clone(),
                    assembly.sync().clone(),
                );
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Avatar mutation",
                )?;
                let deps = AvatarRemoteMutationDeps::new(
                    &store,
                    &remote,
                    &context.realtime,
                    assembly.avatar_cache(),
                    assembly.avatar_moderation(),
                    mutation,
                );
                let avatar_id = input.avatar_id.trim().to_string();
                let detail = format!("Creating avatar impostor for {avatar_id}.");
                to_value(
                    execute_avatar_remote_mutation(
                        &deps,
                        "app__vrchat_avatar_impostor_create",
                        detail,
                        AvatarRemoteMutation::CreateImpostor { avatar_id },
                    )
                    .await?,
                )
            }
            .await
        }
        "app__vrchat_avatar_impostor_delete" => {
            async {
                let input: VrchatAvatarIdInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let store =
                    LocalAvatarApplicationAdapter::new(Arc::clone(context.state.database()));
                let remote = VrchatAvatarRemote::new(
                    Arc::clone(context.state.web_client()),
                    assembly.diagnostics().clone(),
                    assembly.sync().clone(),
                );
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Avatar mutation",
                )?;
                let deps = AvatarRemoteMutationDeps::new(
                    &store,
                    &remote,
                    &context.realtime,
                    assembly.avatar_cache(),
                    assembly.avatar_moderation(),
                    mutation,
                );
                let avatar_id = input.avatar_id.trim().to_string();
                let detail = format!("Deleting avatar impostor for {avatar_id}.");
                to_value(
                    execute_avatar_remote_mutation(
                        &deps,
                        "app__vrchat_avatar_impostor_delete",
                        detail,
                        AvatarRemoteMutation::DeleteImpostor { avatar_id },
                    )
                    .await?,
                )
            }
            .await
        }

        // ----- presence automation rules ------------------------------------
        // The rules are stored so the desktop and web UIs stay in sync, but only
        // the desktop background tick applies them and it requires a running
        // game client, so nothing is ever triggered from here.
        "app__presence_automation_rules_set" => {
            async {
                let kind: PresenceAutomationRuleKind = arg(args, "kind")?;
                let rules: Vec<RawJson> = arg(args, "rules")?;
                let rules = presence_automation_rules_set(
                    context.state.desktop_assembly().config_store().as_ref(),
                    kind,
                    rules,
                )?;
                to_value(rules)
            }
            .await
        }
        "app__presence_automation_rule_enabled_set" => {
            async {
                let kind: PresenceAutomationRuleKind = arg(args, "kind")?;
                let rule_id: String = arg(args, "ruleId")?;
                let enabled: bool = arg(args, "enabled")?;
                let rules = presence_automation_rule_enabled_set(
                    context.state.desktop_assembly().config_store().as_ref(),
                    kind,
                    &rule_id,
                    enabled,
                )?;
                to_value(rules)
            }
            .await
        }

        _ => return None,
    };
    Some(result)
}
