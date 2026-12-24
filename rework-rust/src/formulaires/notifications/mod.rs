//! What Kotbo tells a member: `/dashboard/{guild_id}/notifications`.
mod categories;
mod notification_preference;

pub use categories::{CATEGORIES, is_category};
pub use notification_preference::NotificationPreference;
