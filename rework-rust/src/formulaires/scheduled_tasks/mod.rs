//! What the bot does at set times: `/dashboard/{guild_id}/schedules`. Written by
//! hand: the bot, which holds the timers, saves the tasks.
mod task_details;

pub use task_details::{BACKUP, KINDS, MESSAGE, TaskDetails};
