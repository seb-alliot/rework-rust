//! The draws: `/dashboard/{guild_id}/giveaways`.
mod giveaway_template;
mod page_parts;
mod saved_configuration;

pub use giveaway_template::GiveawayTemplate;
pub use page_parts::{ContestSettings, ContestWindow, Ending, LOOK, renamed_field};
pub use saved_configuration::SavedConfiguration;
