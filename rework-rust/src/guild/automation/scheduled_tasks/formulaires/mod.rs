//! What the bot does at set times: `/dashboard/{guild_id}/schedules`. Written by
//! hand: the kind of a task decides of its fields.
mod cleaning_pace;
mod task_details;
mod task_kinds;
mod task_paces;

pub use cleaning_pace::CleaningPace;
pub use task_details::{GREATEST_MULTIPLIER, LEAST_MULTIPLIER, LONGEST_BOOST, TaskDetails};
pub use task_kinds::{ChannelUse, GIVEAWAY, KINDS, MESSAGE, RESET, XP_BOOST};
pub use task_paces::{DAILY, PACES};
