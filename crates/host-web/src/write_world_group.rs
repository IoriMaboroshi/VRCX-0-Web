//! World and group commands that write to VRChat.
//!
//! Every arm here is a thin port of the desktop command layer
//! (`src-tauri/src/commands/vrchat/{worlds,groups,tools,favorites,media}/` and
//! `src-tauri/src/commands/application/frontend_batch.rs`) onto the
//! host-neutral runtimes, which is exactly what `crates/runtime-host-desktop`
//! does in between. The remote-mutation gate lives in those runtimes, so the
//! arms only parse their arguments; the three arms that are handed a bare port
//! capture `AuthenticatedMutationContext` themselves.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use vrcx_0_application::collections::{
    register_world_open_share, share_collection_create, ShareCollectionCreateInput,
    ShareCollectionDeps, SharedCollectionImportStartInput,
};
use vrcx_0_application::favorites::{FavoriteRemoteGroupClearInput, FavoriteRemoteGroupSaveInput};
use vrcx_0_application::media::{
    upload_legacy_entity_image, LegacyEntityImageKind, LegacyEntityImageUploadInput,
    LegacyMediaUploadDeps,
};
use vrcx_0_application::remote::{
    GroupCalendarEventMutation, InstanceCreateRequest, WorldRatingValue, WorldUpdateRequest,
};
use vrcx_0_application::social::{
    add_gallery_image, add_member_role, ban_member, block_group, cancel_request, create_gallery,
    create_post, create_role, decline_invite, delete_gallery, delete_gallery_image, delete_group,
    delete_invite, delete_post, delete_role, edit_gallery, edit_post, join_group, kick_member,
    leave_group, remove_member_role, respond_join_request, run_group_membership_batch,
    run_group_moderation_batch, run_group_quick_moderation_action, send_invite, set_member_props,
    set_representation, unban_member, unblock_group, update_group, update_role,
    GroupBanImportStartInput, GroupQuickModerationDeps, VrchatGroupGalleryCreateInput,
    VrchatGroupGalleryDeleteInput, VrchatGroupGalleryEditInput, VrchatGroupGalleryImageAddInput,
    VrchatGroupGalleryImageDeleteInput, VrchatGroupIdInput, VrchatGroupJoinRequestRespondInput,
    VrchatGroupMemberPropsInput, VrchatGroupMemberRoleInput, VrchatGroupMembershipBatchActions,
    VrchatGroupModerationBatchActions, VrchatGroupPostCreateInput, VrchatGroupPostDeleteInput,
    VrchatGroupPostEditInput, VrchatGroupRepresentationInput, VrchatGroupRoleCreateInput,
    VrchatGroupRoleInput, VrchatGroupRoleUpdateInput, VrchatGroupUpdateInput, VrchatGroupUserInput,
};
use vrcx_0_application_core::AuthenticatedMutationContext;
use vrcx_0_contracts::VrchatFavoriteType;
use vrcx_0_core::FavoriteGroupVisibility;
use vrcx_0_outbound_adapters::{
    LocalMediaUploadAdapter, LocalWorldCollectionAdapter, VrchatRequestAdapter,
};

use crate::commands::group_api_deps;
use crate::context::{arg, to_value, CommandResult, WebContext};

/// Same JSON as `VrchatInstanceCreateInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatInstanceCreateInput {
    params: InstanceCreateRequest,
}

/// Same JSON as `VrchatInstanceDisplayNameInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatInstanceDisplayNameInput {
    location: String,
    display_name: Option<String>,
}

/// Same JSON as `VrchatInstanceCalendarLinkInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatInstanceCalendarLinkInput {
    location: String,
    calendar_entry_id: Option<String>,
}

/// Same JSON as `VrchatInstanceCloseInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatInstanceCloseInput {
    #[serde(default)]
    location: String,
    #[serde(default)]
    hard_close: bool,
}

/// Same JSON as `VrchatWorldIdInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatWorldIdInput {
    #[serde(default)]
    world_id: String,
}

/// Same JSON as `VrchatWorldRatingSetInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatWorldRatingSetInput {
    #[serde(default)]
    world_id: String,
    value: Option<WorldRatingValue>,
}

/// Same JSON as `VrchatWorldSaveInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatWorldSaveInput {
    #[serde(default)]
    world_id: String,
    params: WorldUpdateRequest,
}

/// Same JSON as `VrchatWorldPersistentDataDeleteInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatWorldPersistentDataDeleteInput {
    #[serde(default)]
    user_id: String,
    #[serde(default)]
    world_id: String,
}

/// Same JSON as `VrchatToolsFollowGroupEventInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatToolsFollowGroupEventInput {
    #[serde(default)]
    group_id: String,
    #[serde(default)]
    event_id: String,
    #[serde(default)]
    is_following: bool,
}

/// Same JSON as `VrchatToolsGroupEventCreateInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatToolsGroupEventCreateInput {
    group_id: String,
    event: GroupCalendarEventMutation,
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

/// Same JSON as `VrchatToolsGroupEventUpdateInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatToolsGroupEventUpdateInput {
    group_id: String,
    event_id: String,
    event: GroupCalendarEventMutation,
}

/// Same JSON as `VrchatFavoriteGroupSaveInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatFavoriteGroupSaveInput {
    #[serde(rename = "type")]
    type_name: VrchatFavoriteType,
    #[serde(default)]
    group: String,
    display_name: Option<String>,
    visibility: Option<FavoriteGroupVisibility>,
}

/// Same JSON as `VrchatFavoriteGroupClearInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatFavoriteGroupClearInput {
    #[serde(rename = "type")]
    type_name: VrchatFavoriteType,
    #[serde(default)]
    group: String,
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

/// Returns `None` when this module does not serve `command`.
pub async fn try_dispatch(
    context: &WebContext,
    command: &str,
    args: &Value,
) -> Option<CommandResult> {
    let result: CommandResult = match command {
        // ----- worlds ------------------------------------------------------
        "app__vrchat_world_save" => {
            async {
                let input: VrchatWorldSaveInput = arg(args, "input")?;
                to_value(context.worlds.save(input.world_id, input.params).await?)
            }
            .await
        }
        "app__vrchat_world_publish" => {
            async {
                let input: VrchatWorldIdInput = arg(args, "input")?;
                to_value(context.worlds.publish(input.world_id).await?)
            }
            .await
        }
        "app__vrchat_world_unpublish" => {
            async {
                let input: VrchatWorldIdInput = arg(args, "input")?;
                to_value(context.worlds.unpublish(input.world_id).await?)
            }
            .await
        }
        "app__vrchat_world_delete" => {
            async {
                let input: VrchatWorldIdInput = arg(args, "input")?;
                to_value(context.worlds.delete(input.world_id).await?)
            }
            .await
        }
        "app__vrchat_world_persistent_data_delete" => {
            async {
                let input: VrchatWorldPersistentDataDeleteInput = arg(args, "input")?;
                to_value(
                    context
                        .worlds
                        .persistent_data_delete(input.user_id, input.world_id)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_world_rating_set" => {
            async {
                let input: VrchatWorldRatingSetInput = arg(args, "input")?;
                to_value(
                    context
                        .worlds
                        .rating_set(input.world_id, input.value)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_world_rating_get" => {
            async {
                let input: VrchatWorldIdInput = arg(args, "input")?;
                to_value(context.worlds.rating_get(input.world_id).await?)
            }
            .await
        }
        "app__vrchat_world_persistent_data_exists" => {
            async {
                let input: VrchatWorldPersistentDataDeleteInput = arg(args, "input")?;
                to_value(
                    context
                        .worlds
                        .persistent_data_exists(input.user_id, input.world_id)
                        .await?,
                )
            }
            .await
        }

        // ----- group membership and moderation -----------------------------
        "app__vrchat_group_join" => {
            async {
                let input: VrchatGroupIdInput = arg(args, "input")?;
                to_value(join_group(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_leave" => {
            async {
                let input: VrchatGroupIdInput = arg(args, "input")?;
                to_value(leave_group(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_request_cancel" => {
            async {
                let input: VrchatGroupIdInput = arg(args, "input")?;
                to_value(cancel_request(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_block" => {
            async {
                let input: VrchatGroupIdInput = arg(args, "input")?;
                to_value(block_group(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_unblock" => {
            async {
                let input: VrchatGroupUserInput = arg(args, "input")?;
                to_value(unblock_group(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_invite_send" => {
            async {
                let input: VrchatGroupUserInput = arg(args, "input")?;
                to_value(send_invite(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_invite_delete" => {
            async {
                let input: VrchatGroupUserInput = arg(args, "input")?;
                to_value(delete_invite(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_invite_decline" => {
            async {
                let input: VrchatGroupUserInput = arg(args, "input")?;
                to_value(decline_invite(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_member_kick" => {
            async {
                let input: VrchatGroupUserInput = arg(args, "input")?;
                to_value(kick_member(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_member_ban" => {
            async {
                let input: VrchatGroupUserInput = arg(args, "input")?;
                to_value(ban_member(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_member_unban" => {
            async {
                let input: VrchatGroupUserInput = arg(args, "input")?;
                to_value(unban_member(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_member_role_add" => {
            async {
                let input: VrchatGroupMemberRoleInput = arg(args, "input")?;
                to_value(add_member_role(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_member_role_remove" => {
            async {
                let input: VrchatGroupMemberRoleInput = arg(args, "input")?;
                to_value(remove_member_role(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_member_props_set" => {
            async {
                let input: VrchatGroupMemberPropsInput = arg(args, "input")?;
                to_value(set_member_props(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_join_request_respond" => {
            async {
                let input: VrchatGroupJoinRequestRespondInput = arg(args, "input")?;
                to_value(respond_join_request(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_representation_set" => {
            async {
                let input: VrchatGroupRepresentationInput = arg(args, "input")?;
                to_value(set_representation(group_api_deps(context), input).await?)
            }
            .await
        }

        // ----- group profile, posts, galleries, roles -----------------------
        "app__vrchat_group_update" => {
            async {
                let input: VrchatGroupUpdateInput = arg(args, "input")?;
                to_value(update_group(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_delete" => {
            async {
                let input: VrchatGroupIdInput = arg(args, "input")?;
                to_value(delete_group(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_post_create" => {
            async {
                let input: VrchatGroupPostCreateInput = arg(args, "input")?;
                to_value(create_post(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_post_edit" => {
            async {
                let input: VrchatGroupPostEditInput = arg(args, "input")?;
                to_value(edit_post(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_post_delete" => {
            async {
                let input: VrchatGroupPostDeleteInput = arg(args, "input")?;
                to_value(delete_post(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_gallery_create" => {
            async {
                let input: VrchatGroupGalleryCreateInput = arg(args, "input")?;
                to_value(create_gallery(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_gallery_edit" => {
            async {
                let input: VrchatGroupGalleryEditInput = arg(args, "input")?;
                to_value(edit_gallery(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_gallery_delete" => {
            async {
                let input: VrchatGroupGalleryDeleteInput = arg(args, "input")?;
                to_value(delete_gallery(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_gallery_image_add" => {
            async {
                let input: VrchatGroupGalleryImageAddInput = arg(args, "input")?;
                to_value(add_gallery_image(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_gallery_image_delete" => {
            async {
                let input: VrchatGroupGalleryImageDeleteInput = arg(args, "input")?;
                to_value(delete_gallery_image(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_role_create" => {
            async {
                let input: VrchatGroupRoleCreateInput = arg(args, "input")?;
                to_value(create_role(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_role_update" => {
            async {
                let input: VrchatGroupRoleUpdateInput = arg(args, "input")?;
                to_value(update_role(group_api_deps(context), input).await?)
            }
            .await
        }
        "app__vrchat_group_role_delete" => {
            async {
                let input: VrchatGroupRoleInput = arg(args, "input")?;
                to_value(delete_role(group_api_deps(context), input).await?)
            }
            .await
        }

        // ----- group calendar events ---------------------------------------
        "app__vrchat_tools_group_event_follow" => {
            async {
                let input: VrchatToolsFollowGroupEventInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .follow_group_event(input.group_id, input.event_id, input.is_following)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_tools_group_event_create" => {
            async {
                let input: VrchatToolsGroupEventCreateInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .create_group_event(input.group_id, input.event)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_tools_group_event_update" => {
            async {
                let input: VrchatToolsGroupEventUpdateInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .update_group_event(input.group_id, input.event_id, input.event)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_tools_group_event_delete" => {
            async {
                let input: VrchatToolsCalendarEventInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .delete_group_event(input.group_id, input.event_id)
                        .await?,
                )
            }
            .await
        }

        // ----- quick moderation and batches --------------------------------
        "app__user_group_quick_moderation_action" => {
            async {
                let input = arg(args, "input")?;
                let deps = GroupQuickModerationDeps {
                    groups: group_api_deps(context),
                    auth_scope: context.auth_scope.clone(),
                };
                to_value(run_group_quick_moderation_action(deps, input).await?)
            }
            .await
        }
        "app__group_membership_batch" => {
            async {
                let input = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Group membership batch",
                )?;
                let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
                let actions = VrchatGroupMembershipBatchActions::new(
                    &remote,
                    mutation,
                    assembly.event_bus().clone(),
                );
                to_value(
                    run_group_membership_batch(&context.group_membership_batches, &actions, input)
                        .await?,
                )
            }
            .await
        }
        "app__group_moderation_batch" => {
            async {
                let input = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Group moderation batch",
                )?;
                let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
                let actions = VrchatGroupModerationBatchActions::new(
                    &remote,
                    mutation,
                    assembly.event_bus().clone(),
                );
                to_value(
                    run_group_moderation_batch(&context.group_moderation_batches, &actions, input)
                        .await?,
                )
            }
            .await
        }
        "app__group_ban_import_start" => {
            async {
                let input: GroupBanImportStartInput = arg(args, "input")?;
                to_value(context.state.group_ban_import().start(input)?)
            }
            .await
        }
        "app__group_ban_import_cancel" => {
            async { to_value(context.state.group_ban_import().cancel()) }.await
        }

        // ----- remote favorite groups --------------------------------------
        "app__vrchat_favorite_group_save" => {
            async {
                let input: VrchatFavoriteGroupSaveInput = arg(args, "input")?;
                to_value(
                    context
                        .state
                        .desktop_assembly()
                        .favorite_mutations()
                        .save_remote_group(
                            "Remote favorite mutation",
                            FavoriteRemoteGroupSaveInput {
                                kind: input.type_name,
                                group: input.group,
                                display_name: input.display_name,
                                visibility: input.visibility,
                            },
                        )
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_favorite_group_clear" => {
            async {
                let input: VrchatFavoriteGroupClearInput = arg(args, "input")?;
                to_value(
                    context
                        .state
                        .desktop_assembly()
                        .favorite_mutations()
                        .clear_remote_group(
                            "Remote favorite mutation",
                            FavoriteRemoteGroupClearInput {
                                kind: input.type_name,
                                group: input.group,
                            },
                        )
                        .await?,
                )
            }
            .await
        }

        // ----- world image --------------------------------------------------
        "app__vrchat_media_world_image_upload_legacy" => {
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
                        LegacyEntityImageKind::World,
                    )
                    .await?,
                )
            }
            .await
        }
        "app__world_open_register" => {
            async {
                // Not a VRChat write: publishes the world to the shared
                // `worlds.vrcx-0.dev` directory. The adapter is built here so it
                // only exists for this one best-effort call.
                //
                // Best-effort on purpose, like
                // `runtime-host-desktop/src/state/collections.rs`: the desktop
                // command returns `Ok(())` whether or not the registration
                // worked, and `src/repositories/worldProfileRepository.ts`
                // swallows the rejection anyway. There is no scope gate here
                // either; the "requires an authenticated user" decision belongs
                // to `register_world_open_share`.
                let world_id: String = arg(args, "worldId")?;
                let adapter =
                    LocalWorldCollectionAdapter::new(Arc::clone(context.state.database()));
                let current_user_id = context.auth_scope.snapshot().current_user_id;
                if let Err(error) =
                    register_world_open_share(&adapter, &adapter, &current_user_id, &world_id).await
                {
                    tracing::warn!(
                        error = %error,
                        "app__world_open_register: best-effort registration failed"
                    );
                }
                to_value(())
            }
            .await
        }
        "app__vrchat_instance_create" => {
            async {
                // `instance_create` validates the request locally before any
                // HTTP call (worldId must be non-empty and start with `wrld_`,
                // the owner must match the instance type), so the gate is in
                // the protocol builder, exactly as on the desktop.
                let input: VrchatInstanceCreateInput = arg(args, "input")?;
                to_value(context.remote.instance_create(input.params).await?)
            }
            .await
        }
        "app__vrchat_instance_close" => {
            async {
                let input: VrchatInstanceCloseInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .instance_close(input.location, input.hard_close)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_instance_calendar_link_set" => {
            async {
                let input: VrchatInstanceCalendarLinkInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .instance_calendar_link(input.location, input.calendar_entry_id)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_instance_display_name_set" => {
            async {
                let input: VrchatInstanceDisplayNameInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .instance_display_name(input.location, input.display_name)
                        .await?,
                )
            }
            .await
        }
        "app__share_collection_create" => {
            async {
                // Not a VRChat write: this publishes a list of worlds to the
                // shared `worlds.vrcx-0.dev` directory and mints an owner token
                // for the account on first use.
                let input: ShareCollectionCreateInput = arg(args, "input")?;
                let adapter =
                    LocalWorldCollectionAdapter::new(Arc::clone(context.state.database()));
                let identity = context.auth_scope.identity();
                to_value(
                    share_collection_create(
                        ShareCollectionDeps::new(
                            &adapter,
                            &adapter,
                            &identity.user_id,
                            &identity.display_name,
                        ),
                        input,
                    )
                    .await?,
                )
            }
            .await
        }
        "app__shared_collection_import_start" => {
            async {
                // Local write only: the runtime creates a local world-favorite
                // group and fills it with the given worlds.
                let input: SharedCollectionImportStartInput = arg(args, "input")?;
                to_value(context.state.shared_collection_import().start(input)?)
            }
            .await
        }

        _ => return None,
    };
    Some(result)
}
