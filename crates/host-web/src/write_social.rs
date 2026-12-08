//! Social commands that write to VRChat.
//!
//! Every arm is a thin port of the desktop command layer
//! (`src-tauri/src/commands/{application,vrchat}/…`) onto the host-neutral
//! application functions, which is what `crates/runtime-host-desktop` does in
//! between. The remote-mutation gate lives inside those functions, so most arms
//! only parse their arguments; the arms that are handed a bare port capture
//! `AuthenticatedMutationContext` themselves. The desktop commands end with a
//! tray refresh, which has no equivalent here and is dropped.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use vrcx_0_application::avatars::{
    execute_avatar_moderation_mutation, AvatarRemoteMutation, AvatarRemoteMutationDeps,
};
use vrcx_0_application::social::{
    accept_friend_request_notification, accept_request_invite_notification, cancel_friend_request,
    dismiss_boop_notifications, hide_and_expire_notification, mark_notifications_seen_batch,
    respond_and_expire_notification, send_boop_reply_notification, send_friend_request,
    send_instance_invite_notification, send_instance_invites_batch,
    send_invite_response_notification, unfriend, unfriend_selection, update_player_moderation,
    InstanceInviteBatchInput, ModerationSyncDeps, ModerationSyncMutationInput,
    NoteExportStartInput, NotificationBoopDismissInput, NotificationBoopReplyInput,
    NotificationHideExpireInput, NotificationInstanceInviteInput, NotificationInviteResponseInput,
    NotificationMarkSeenBatchInput, NotificationRequestInviteAcceptInput, NotificationRespondInput,
    SocialFriendMutationInput, SocialFriendRequestAcceptInput, SocialFriendRequestCancelInput,
    SocialMutationDeps, SocialUnfriendBatchInput, VrchatInstanceInviteBatchActions,
};
use vrcx_0_application_core::AuthenticatedMutationContext;
use vrcx_0_contracts::vrchat_requests::{InviteMessageType, RequestInviteRequest};
use vrcx_0_outbound_adapters::{
    CachedWorldNameResolver, LocalAvatarApplicationAdapter, LocalMediaUploadAdapter,
    LocalModerationSyncStore, LocalNotificationChainActions, LocalNotificationMarkSeenActions,
    PersistenceRealtimeStore, VrchatAvatarRemote, VrchatRequestAdapter,
};

use crate::context::{arg, to_value, CommandResult, WebContext};

/// Same JSON as `VrchatRequestInviteSendInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatRequestInviteSendInput {
    #[serde(default)]
    receiver_user_id: String,
    params: RequestInviteRequest,
}

/// Same JSON as `VrchatRequestInvitePhotoSendInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatRequestInvitePhotoSendInput {
    #[serde(default)]
    receiver_user_id: String,
    params: RequestInviteRequest,
    #[serde(default)]
    image_data: String,
}

/// Same JSON as `VrchatBoopInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatBoopInput {
    #[serde(default)]
    user_id: String,
    #[serde(default)]
    emoji_id: String,
    #[serde(default)]
    inventory_item_id: String,
}

/// Same JSON as `VrchatInstanceSelfInviteInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatInstanceSelfInviteInput {
    #[serde(default)]
    world_id: String,
    #[serde(default)]
    instance_id: String,
    #[serde(default)]
    short_name: String,
}

/// Same JSON as `VrchatToolsUserNoteSaveInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatToolsUserNoteSaveInput {
    #[serde(default)]
    target_user_id: String,
    #[serde(default)]
    note: String,
}

/// Same JSON as `VrchatToolsUserReportInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatToolsUserReportInput {
    user_id: String,
    category: String,
    reason: String,
    #[serde(default)]
    description: String,
}

/// Same JSON as `VrchatToolsInviteMessageEditInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatToolsInviteMessageEditInput {
    #[serde(default)]
    current_user_id: String,
    message_type: InviteMessageType,
    slot: i32,
    #[serde(default)]
    message: String,
}

/// Same JSON as `VrchatAvatarModerationInput` in `src-tauri`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VrchatAvatarModerationInput {
    #[serde(default)]
    avatar_id: String,
}

/// Returns `None` when this module does not serve `command`.
pub async fn try_dispatch(
    context: &WebContext,
    command: &str,
    args: &Value,
) -> Option<CommandResult> {
    let result: CommandResult = match command {
        // ----- player moderation -------------------------------------------
        "app__moderation_sync_update" => {
            async {
                let input: ModerationSyncMutationInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let store = LocalModerationSyncStore::new(Arc::clone(context.state.database()));
                let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
                let deps = ModerationSyncDeps::new(
                    &store,
                    &remote,
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                );
                to_value(update_player_moderation(assembly.moderation_sync(), deps, input).await?)
            }
            .await
        }

        // ----- friends -----------------------------------------------------
        "app__social_unfriend" => {
            async {
                let input: SocialFriendMutationInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let store = PersistenceRealtimeStore::new(Arc::clone(context.state.database()));
                let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
                let deps = SocialMutationDeps::new(
                    &store,
                    &remote,
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    &context.realtime,
                );
                to_value(unfriend(deps, input).await?)
            }
            .await
        }
        "app__social_friend_request_send" => {
            async {
                let input: SocialFriendMutationInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let store = PersistenceRealtimeStore::new(Arc::clone(context.state.database()));
                let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
                let deps = SocialMutationDeps::new(
                    &store,
                    &remote,
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    &context.realtime,
                );
                to_value(send_friend_request(deps, input).await?)
            }
            .await
        }
        "app__social_friend_request_cancel" => {
            async {
                let input: SocialFriendRequestCancelInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let store = PersistenceRealtimeStore::new(Arc::clone(context.state.database()));
                let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
                let deps = SocialMutationDeps::new(
                    &store,
                    &remote,
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    &context.realtime,
                );
                to_value(cancel_friend_request(deps, input).await?)
            }
            .await
        }
        "app__social_friend_request_notification_accept" => {
            async {
                let input: SocialFriendRequestAcceptInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let store = PersistenceRealtimeStore::new(Arc::clone(context.state.database()));
                let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
                let deps = SocialMutationDeps::new(
                    &store,
                    &remote,
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    &context.realtime,
                );
                to_value(accept_friend_request_notification(deps, input).await?)
            }
            .await
        }
        "app__social_unfriend_selection" => {
            async {
                let input: SocialUnfriendBatchInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let store = PersistenceRealtimeStore::new(Arc::clone(context.state.database()));
                let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
                let deps = SocialMutationDeps::new(
                    &store,
                    &remote,
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    &context.realtime,
                );
                to_value(unfriend_selection(deps, input).await?)
            }
            .await
        }

        // ----- notification chain actions ----------------------------------
        "app__notification_hide_and_expire" => {
            async {
                let input: NotificationHideExpireInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Notification action",
                )?;
                let media_upload =
                    LocalMediaUploadAdapter::new(Arc::clone(context.state.web_client()));
                let actions = LocalNotificationChainActions::new(
                    context.state.database().as_ref(),
                    context.state.web_client().as_ref(),
                    mutation,
                    assembly.event_bus(),
                    assembly.world_cache().as_ref(),
                    &media_upload,
                );
                to_value(hide_and_expire_notification(&actions, input).await?)
            }
            .await
        }
        "app__notification_request_invite_accept" => {
            async {
                let input: NotificationRequestInviteAcceptInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Notification action",
                )?;
                let media_upload =
                    LocalMediaUploadAdapter::new(Arc::clone(context.state.web_client()));
                let actions = LocalNotificationChainActions::new(
                    context.state.database().as_ref(),
                    context.state.web_client().as_ref(),
                    mutation,
                    assembly.event_bus(),
                    assembly.world_cache().as_ref(),
                    &media_upload,
                );
                to_value(accept_request_invite_notification(&actions, input).await?)
            }
            .await
        }
        "app__notification_instance_invite_send" => {
            async {
                let input: NotificationInstanceInviteInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Notification action",
                )?;
                let media_upload =
                    LocalMediaUploadAdapter::new(Arc::clone(context.state.web_client()));
                let actions = LocalNotificationChainActions::new(
                    context.state.database().as_ref(),
                    context.state.web_client().as_ref(),
                    mutation,
                    assembly.event_bus(),
                    assembly.world_cache().as_ref(),
                    &media_upload,
                );
                to_value(send_instance_invite_notification(&actions, input).await?)
            }
            .await
        }
        "app__notification_invite_response_send" => {
            async {
                let input: NotificationInviteResponseInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Notification action",
                )?;
                let media_upload =
                    LocalMediaUploadAdapter::new(Arc::clone(context.state.web_client()));
                let actions = LocalNotificationChainActions::new(
                    context.state.database().as_ref(),
                    context.state.web_client().as_ref(),
                    mutation,
                    assembly.event_bus(),
                    assembly.world_cache().as_ref(),
                    &media_upload,
                );
                to_value(send_invite_response_notification(&actions, input).await?)
            }
            .await
        }
        "app__notification_boop_dismiss" => {
            async {
                let input: NotificationBoopDismissInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Notification action",
                )?;
                let media_upload =
                    LocalMediaUploadAdapter::new(Arc::clone(context.state.web_client()));
                let actions = LocalNotificationChainActions::new(
                    context.state.database().as_ref(),
                    context.state.web_client().as_ref(),
                    mutation,
                    assembly.event_bus(),
                    assembly.world_cache().as_ref(),
                    &media_upload,
                );
                to_value(dismiss_boop_notifications(&actions, input).await?)
            }
            .await
        }
        "app__notification_boop_reply" => {
            async {
                let input: NotificationBoopReplyInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Notification action",
                )?;
                let media_upload =
                    LocalMediaUploadAdapter::new(Arc::clone(context.state.web_client()));
                let actions = LocalNotificationChainActions::new(
                    context.state.database().as_ref(),
                    context.state.web_client().as_ref(),
                    mutation,
                    assembly.event_bus(),
                    assembly.world_cache().as_ref(),
                    &media_upload,
                );
                to_value(send_boop_reply_notification(&actions, input).await?)
            }
            .await
        }
        "app__notification_respond_and_expire" => {
            async {
                let input: NotificationRespondInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Notification action",
                )?;
                let media_upload =
                    LocalMediaUploadAdapter::new(Arc::clone(context.state.web_client()));
                let actions = LocalNotificationChainActions::new(
                    context.state.database().as_ref(),
                    context.state.web_client().as_ref(),
                    mutation,
                    assembly.event_bus(),
                    assembly.world_cache().as_ref(),
                    &media_upload,
                );
                to_value(respond_and_expire_notification(&actions, input).await?)
            }
            .await
        }
        "app__notification_mark_seen_batch" => {
            async {
                let input: NotificationMarkSeenBatchInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    // The desktop label is part of the error text a logged-out
                    // caller sees ("Notification action requires an
                    // authenticated session."), so it has to match exactly.
                    "Notification action",
                )?;
                let actions = LocalNotificationMarkSeenActions::new(
                    context.state.database().as_ref(),
                    context.state.web_client().as_ref(),
                    mutation,
                );
                to_value(mark_notifications_seen_batch(&actions, input).await?)
            }
            .await
        }
        "app__instance_invite_batch" => {
            async {
                let input: InstanceInviteBatchInput = arg(args, "input")?;
                let assembly = context.state.desktop_assembly();
                let mutation = AuthenticatedMutationContext::capture(
                    &context.auth_scope,
                    assembly.remote_mutations().as_ref(),
                    "Batch action",
                )?;
                let remote = VrchatRequestAdapter::new(Arc::clone(context.state.web_client()));
                let world_names = CachedWorldNameResolver::new(Arc::clone(assembly.world_cache()));
                let actions =
                    VrchatInstanceInviteBatchActions::new(&remote, mutation, &world_names);
                to_value(send_instance_invites_batch(&actions, input).await?)
            }
            .await
        }

        // ----- request invite / boop / self invite -------------------------
        "app__vrchat_request_invite_send" => {
            async {
                let input: VrchatRequestInviteSendInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .request_invite(input.receiver_user_id, input.params)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_request_invite_photo_send" => {
            async {
                let input: VrchatRequestInvitePhotoSendInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .request_invite_photo(
                            input.receiver_user_id,
                            input.params,
                            input.image_data,
                        )
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_boop_send" => {
            async {
                let input: VrchatBoopInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .boop(input.user_id, input.emoji_id, input.inventory_item_id)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_instance_self_invite" => {
            async {
                let input: VrchatInstanceSelfInviteInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .instance_self_invite(input.world_id, input.instance_id, input.short_name)
                        .await?,
                )
            }
            .await
        }

        // ----- user note / report / invite message -------------------------
        "app__vrchat_tools_user_note_save" => {
            async {
                let input: VrchatToolsUserNoteSaveInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .save_user_note(input.target_user_id, input.note)
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_tools_user_report" => {
            async {
                let input: VrchatToolsUserReportInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .report_user(
                            input.user_id,
                            input.category,
                            input.reason,
                            input.description,
                        )
                        .await?,
                )
            }
            .await
        }
        "app__vrchat_tools_invite_message_edit" => {
            async {
                let input: VrchatToolsInviteMessageEditInput = arg(args, "input")?;
                to_value(
                    context
                        .remote
                        .edit_invite_message(
                            input.current_user_id,
                            input.message_type,
                            input.slot,
                            input.message,
                        )
                        .await?,
                )
            }
            .await
        }

        // ----- avatar moderation -------------------------------------------
        "app__vrchat_avatar_moderation_send" => {
            async {
                let input: VrchatAvatarModerationInput = arg(args, "input")?;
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
                to_value(
                    execute_avatar_moderation_mutation(
                        &deps,
                        command,
                        format!("Sending avatar moderation block for {avatar_id}."),
                        AvatarRemoteMutation::SendModeration { avatar_id },
                    )
                    .await?,
                )
            }
            .await
        }
        "app__vrchat_avatar_moderation_delete" => {
            async {
                let input: VrchatAvatarModerationInput = arg(args, "input")?;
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
                to_value(
                    execute_avatar_moderation_mutation(
                        &deps,
                        command,
                        format!("Deleting avatar moderation block for {avatar_id}."),
                        AvatarRemoteMutation::DeleteModeration { avatar_id },
                    )
                    .await?,
                )
            }
            .await
        }

        // ----- note export --------------------------------------------------
        "app__note_export_start" => {
            async {
                let input: NoteExportStartInput = arg(args, "input")?;
                to_value(context.state.note_export().start(input)?)
            }
            .await
        }
        "app__note_export_status" => to_value(context.state.note_export().status()),
        "app__note_export_cancel" => to_value(context.state.note_export().cancel()),

        _ => return None,
    };
    Some(result)
}
