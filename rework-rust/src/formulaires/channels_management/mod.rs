//! The channels of a server: `/dashboard/{guild_id}/channels-management`. The
//! two that rename one are written by hand: only Discord keeps its name.
mod channel_health_settings;
mod new_thread_panel;
mod renamed_channel;
mod renamed_open_channel;
mod resolved_alert;

pub use channel_health_settings::ChannelHealthSettings;
pub use new_thread_panel::NewThreadPanel;
pub use renamed_channel::RenamedChannel;
pub use renamed_open_channel::RenamedOpenChannel;
pub use resolved_alert::ResolvedAlert;

/// What Discord allows.
const LONGEST_NAME: usize = 100;
