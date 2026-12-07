//! Persistence-backed game log query ports.
//!
//! `crates/runtime-host-desktop/src/game_state_store.rs` owns the desktop
//! implementation of the `vrcx_0_application_game` query ports. The web host
//! never ingests game logs, so it only needs the two read-only traits. This is
//! the same forwarding, kept local because the desktop crate depends on
//! `vrcx_0_host_desktop` and `vrcx_0_application_game` cannot be reached from
//! there.

use std::sync::Arc;

use vrcx_0_application_core::Result;
use vrcx_0_application_game::{GameLogSessionQueries, InstanceHistoryQueries};
use vrcx_0_contracts::game_log::{
    PreviousInstanceEventRow, SessionEventRow, SessionLocationSegmentRow, SessionPlayerDurationRow,
};
use vrcx_0_core::OwnerId;
use vrcx_0_persistence::{game_log, DatabaseService};

pub(crate) struct PersistenceGameStateStore {
    db: Arc<DatabaseService>,
}

impl PersistenceGameStateStore {
    pub(crate) fn new(db: Arc<DatabaseService>) -> Self {
        Self { db }
    }
}

impl GameLogSessionQueries for PersistenceGameStateStore {
    fn session_location_segments(
        &self,
        owner: &OwnerId,
        before_id: Option<i64>,
        limit: i64,
    ) -> Result<Vec<SessionLocationSegmentRow>> {
        Ok(game_log::get_session_location_segments(
            self.db.as_ref(),
            owner,
            before_id,
            limit,
        )?)
    }

    fn session_location_segments_by_date_range(
        &self,
        owner: &OwnerId,
        after_date: &str,
        before_date: &str,
        limit: i64,
    ) -> Result<Vec<SessionLocationSegmentRow>> {
        Ok(game_log::get_session_location_segments_by_date_range(
            self.db.as_ref(),
            owner,
            after_date,
            before_date,
            limit,
        )?)
    }

    fn session_events_for_range(
        &self,
        owner: &OwnerId,
        after_date: &str,
        before_date: &str,
    ) -> Result<Vec<SessionEventRow>> {
        Ok(game_log::get_session_events_for_range(
            self.db.as_ref(),
            owner,
            after_date,
            before_date,
        )?)
    }

    fn session_player_duration_rows(
        &self,
        owner: &OwnerId,
        locations: &[String],
    ) -> Result<Vec<SessionPlayerDurationRow>> {
        Ok(game_log::get_session_player_duration_rows(
            self.db.as_ref(),
            owner,
            locations,
        )?)
    }
}

impl InstanceHistoryQueries for PersistenceGameStateStore {
    fn previous_instance_events(
        &self,
        owner: &OwnerId,
        user_id: &str,
        date_from: &str,
        date_to: &str,
        limit: usize,
    ) -> Result<Vec<PreviousInstanceEventRow>> {
        Ok(game_log::previous_instance_event_rows_query(
            self.db.as_ref(),
            owner,
            user_id,
            date_from,
            date_to,
            limit,
        )?)
    }
}
