//! The file of a member of the staff: who enters and leaves it, their grade and
//! the Discord roles that go with it, their trial, their warnings.
//!
//! It is what the pages of the staff, the training and the recruitment share. The
//! rights are checked by who calls, and so are the journal and
//! `forget_server_at_once`, once everything is written.
mod bulk;
mod discipline;
mod discord_roles;
mod grade_history;
mod membership;
mod people;
mod recruits;
mod role_plan;
mod rows;
mod trial_periods;

use runique::{prelude::*, translation::t};

use base_web::response::Failure;
use entities_team::staff_member;
use guild_core::network::data_server_of;

pub use bulk::{Arrival, bring_in};
pub use discipline::{NewWarning, blacklist, warn};
pub use discord_roles::follow_grade_aside;
pub use membership::{NewMember, add, change_grade, line_of, reinstate, remove, suspend};
pub use people::{Known, on_server};
pub use recruits::{Recruit, recruit};
pub use rows::{line_named, write_pole_grade};
pub use trial_periods::{NewTrial, end_trial, open_trial, report_on_trial};

/// The staff of the server `guild_id`. Its lines, its grades and its poles are under
/// `data_id`; the roles and the settings are those of the server itself.
#[derive(Clone)]
pub struct Team {
    pub engine: AEngine,
    pub guild_id: String,
    pub data_id: String,
}

impl Team {
    pub async fn of(engine: &AEngine, guild_id: &str) -> Self {
        Self {
            engine: Arc::clone(engine),
            guild_id: guild_id.to_string(),
            data_id: data_server_of(&engine.db, guild_id, staff_member::Entity).await,
        }
    }

    pub fn db(&self) -> &ADb {
        &self.engine.db
    }
}

/// What the bot answers to who names someone or something that isn't there, in the
/// middle of a write: its own words, as an error of the server.
pub fn stopped(why: &str) -> Failure {
    let status = StatusCode::INTERNAL_SERVER_ERROR;
    Failure::refused_with(status, &t(why), Some("internal_error"))
}

/// The row a change was for is gone.
fn gone() -> Failure {
    Failure::named(StatusCode::NOT_FOUND, "fail_not_found", &[])
}
