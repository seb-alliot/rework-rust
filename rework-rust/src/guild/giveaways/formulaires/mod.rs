//! The draws: `/dashboard/{guild_id}/giveaways`.
mod announcement_look;
mod giveaway_template;
mod saved_configuration;

pub use announcement_look::LOOK;
pub use giveaway_template::{Ending, GiveawayTemplate};
pub use saved_configuration::{SavedConfiguration, renamed_field};
