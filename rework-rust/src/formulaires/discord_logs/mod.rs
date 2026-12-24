//! What the bot writes of Discord, and what it keeps of the changes:
//! `/dashboard/{guild_id}/logs`.
mod change_recording;
mod event_routing;
mod log_places;

pub use change_recording::ChangeRecording;
pub use event_routing::EventRouting;
pub use log_places::LogPlaces;
