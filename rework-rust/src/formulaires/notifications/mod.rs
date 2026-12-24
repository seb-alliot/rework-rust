//! What Kotbo tells a member: `/dashboard/{guild_id}/notifications`.
mod notification_change;
mod notification_preference;

pub use notification_change::NotificationChange;
pub use notification_preference::NotificationPreference;
