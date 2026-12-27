//! What the bot does at set times: `/dashboard/{guild_id}/schedules`. Written by
//! hand: the bot, which holds the timers, saves the tasks.
mod task_details;
mod task_kinds;
mod task_paces;

pub use task_details::TaskDetails;
pub use task_kinds::{ChannelUse, GIVEAWAY, KINDS, MESSAGE, RESET, XP_BOOST};
pub use task_paces::{DAILY, PACES};
