use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use serde_json::json;
use tokio::sync::broadcast::Receiver;
use tracing::debug;
use vrcx_0_application_core::RealtimeProjectionSync;
use vrcx_0_application_realtime::{FriendProjection, FriendProjectionPatch};

use crate::context::WebContext;

/// One frame per runtime event: `{"event": name, "payload": value}`, matching
/// what `src/platform/tauri/events.ts` expects from Tauri's event channel.
fn frame<T: Serialize>(event: &str, payload: &T) -> String {
    json!({ "event": event, "payload": payload }).to_string()
}

/// `{"type":"resync"}` from the browser asks for [`opening_frames`] again.
fn is_resync_request(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|value| value.get("type")?.as_str().map(|kind| kind == "resync"))
        .unwrap_or(false)
}

/// State the browser would otherwise be missing after every (re)connect.
///
/// The desktop host never replays anything because its webview is always live;
/// a browser that drops its WebSocket loses every broadcast in between. The
/// frames are ordered the way the frontend applies them:
///
/// 1. `authenticatedSessionProjection` — the session everything else is scoped
///    to; a no-op for a browser that is already signed in.
/// 2. `privacyLockState` — the overlay covers the whole app with a spinner
///    until this snapshot names the signed-in user.
/// 3. `authenticatedRuntimePhase` — carries `realtimeTransport.generation`,
///    which every projection event is checked against.
/// 4. `realtimeProjectionSync` — the backend runtime snapshot.
/// 5. `realtimeFriendProjection` — the whole roster as patches, so presence is
///    current without waiting for the next VRChat push.
fn opening_frames(context: &WebContext) -> Vec<String> {
    let state = &context.state;
    let mut frames = Vec::with_capacity(5);

    frames.push(frame(
        "authenticatedSessionProjection",
        &state.authenticated_session_projection(),
    ));
    frames.push(frame("privacyLockState", &context.privacy_lock.snapshot()));
    let phase = state.authenticated_runtime().snapshot();
    frames.push(frame("authenticatedRuntimePhase", &phase));
    frames.push(frame(
        "realtimeProjectionSync",
        &RealtimeProjectionSync {
            snapshot: state.snapshot_backend_runtime(),
        },
    ));

    if let Some(roster) = context.realtime.friend_snapshot() {
        // A projection is dropped unless its generation equals the transport
        // the browser currently tracks, so follow the live transport.
        let generation = phase
            .realtime_transport
            .as_ref()
            .map(|transport| transport.generation)
            .unwrap_or(roster.generation);
        let patches = roster
            .friends_by_id
            .into_iter()
            .filter_map(|(user_id, record)| {
                let presence = roster.presence_by_id.get(&user_id)?.clone();
                Some(FriendProjectionPatch {
                    user_id,
                    record,
                    presence,
                })
            })
            .collect();
        let mut projection = FriendProjection::new(generation, roster.baseline_revision);
        projection.patches = patches;
        projection.location_time_snapshot =
            Some(state.desktop_assembly().instance_dwell().snapshot());
        frames.push(frame("realtimeFriendProjection", &projection));
    }

    frames
}

pub async fn run_session(
    socket: WebSocket,
    mut receiver: Receiver<Arc<str>>,
    context: Arc<WebContext>,
) {
    let (mut sink, mut stream) = socket.split();

    // `receiver` was subscribed before the upgrade, so nothing is lost between
    // the resync frames and the live stream that follows them.
    let mut opening = vec![frame("webHostHello", &json!({ "protocol": 1 }))];
    opening.extend(opening_frames(&context));
    for text in opening {
        if sink.send(Message::Text(text.into())).await.is_err() {
            return;
        }
    }

    loop {
        tokio::select! {
            incoming = stream.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if is_resync_request(&text) {
                            // The browser asks for the resync burst again once
                            // every handler is registered: the frames sent on
                            // connect can land before their listener exists.
                            for frame in opening_frames(&context) {
                                if sink.send(Message::Text(frame.into())).await.is_err() {
                                    return;
                                }
                            }
                        } else {
                            debug!(%text, "web events client message");
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if sink.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    Some(Ok(_)) => {}
                }
            }
            event = receiver.recv() => {
                match event {
                    Ok(frame) => {
                        if sink.send(Message::Text(frame.to_string().into())).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                        let notice = json!({
                            "event": "webHostEventsLagged",
                            "payload": { "skipped": skipped }
                        });
                        if sink.send(Message::Text(notice.to_string().into())).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }
}
