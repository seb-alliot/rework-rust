//! `/api/dashboard/guilds/{guild_id}/reputation`: who is thanked, and by whom.
//! Changing a vote moves roles, experience and coins.
pub mod formulaires;
pub mod kept_settings;
pub mod member_summary;
pub mod overview;
mod routes;
pub mod settings;
pub mod staff_changes;
pub mod standings;
pub mod thanks;
pub mod tier_roles;
pub mod votes;

pub use routes::routes;
use runique::chrono::{NaiveDateTime, TimeDelta};

use base_database::db::now;

/// The module, and its section.
const REPUTATION: &str = "reputation";
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

/// When the `period` asked started; `None` since ever, as for any other word.
fn start_of(period: Option<&str>) -> Option<NaiveDateTime> {
    let days = match period? {
        "week" => 7,
        "month" => 30,
        _ => return None,
    };
    Some(now() - TimeDelta::days(days))
}
