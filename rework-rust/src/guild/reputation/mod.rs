//! `/api/dashboard/guilds/{guild_id}/reputation`: who is thanked, and by whom.
//! Changing a vote moves roles, experience and coins: the bot does it.
pub mod member_summary;
pub mod overview;
pub mod settings;
pub mod votes;

use chrono::{NaiveDateTime, TimeDelta};

use crate::common::db::now;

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
