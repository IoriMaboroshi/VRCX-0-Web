//! Privacy-lock state for the web host.
//!
//! The desktop host keeps a `PrivacyLockRuntime` beside its window and pushes
//! `privacyLockState` whenever the auth scope or the stored lock changes. The
//! frontend derives its overlay phase from that snapshot
//! (`src/state/privacyLockPhase.ts`): while `snapshot.userId` does not match
//! the signed-in user the overlay covers the whole app with a spinner, so a
//! host that never sends the event leaves the browser spinning forever.
//!
//! Every privacy-lock write command is intentionally unserved here, so the web
//! host reports the stored password state but never reports a session as
//! locked — a browser would have no way to unlock it.

use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use vrcx_0_application::auth::{AuthCredentialStore, PrivacyLockStore};
use vrcx_0_application_core::{
    RuntimeAuthScopeObserver, RuntimeAuthScopeSnapshot, RuntimeEventBus,
};
use vrcx_0_contracts::RuntimeEventPayload;

/// Same JSON as `vrcx_0_host_desktop::privacy_lock::PrivacyLockSnapshot`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyLockSnapshot {
    pub revision: u64,
    pub user_id: String,
    pub locked: bool,
    pub has_password: bool,
}

impl RuntimeEventPayload for PrivacyLockSnapshot {
    const EVENT_NAME: &'static str = "privacyLockState";
}

struct PrivacyLockState {
    store: PrivacyLockStore,
    user_id: String,
    revision: u64,
}

impl PrivacyLockState {
    fn snapshot(&mut self) -> PrivacyLockSnapshot {
        let record = self.store.record(&self.user_id);
        // The frontend ignores a snapshot older than the one it holds, and a
        // browser tab can outlive a host restart, so the revision has to keep
        // increasing across processes too — hence wall-clock milliseconds
        // rather than the desktop counter.
        self.revision = unix_millis().max(self.revision.saturating_add(1));
        PrivacyLockSnapshot {
            revision: self.revision,
            user_id: self.user_id.clone(),
            locked: false,
            has_password: record.has_password,
        }
    }
}

pub struct PrivacyLockRuntime {
    state: Mutex<PrivacyLockState>,
    event_bus: RuntimeEventBus,
}

impl PrivacyLockRuntime {
    pub fn new(credentials: &dyn AuthCredentialStore, event_bus: RuntimeEventBus) -> Self {
        let store = match PrivacyLockStore::load(credentials) {
            Ok(store) => store,
            Err(error) => {
                tracing::warn!(
                    %error,
                    "failed to read privacy lock state; assuming no password is set"
                );
                PrivacyLockStore::default()
            }
        };
        Self {
            state: Mutex::new(PrivacyLockState {
                store,
                user_id: String::new(),
                revision: 0,
            }),
            event_bus,
        }
    }

    pub fn snapshot(&self) -> PrivacyLockSnapshot {
        self.lock_state().snapshot()
    }

    fn lock_state(&self) -> MutexGuard<'_, PrivacyLockState> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }
}

impl RuntimeAuthScopeObserver for PrivacyLockRuntime {
    fn runtime_auth_scope_changed(&self, scope: &RuntimeAuthScopeSnapshot) {
        let snapshot = {
            let mut state = self.lock_state();
            let user_id = if scope.active {
                scope.current_user_id.clone()
            } else {
                String::new()
            };
            if state.user_id == user_id {
                return;
            }
            state.user_id = user_id;
            state.snapshot()
        };
        self.event_bus.emit(snapshot);
    }
}

fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}
