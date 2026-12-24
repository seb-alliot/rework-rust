//! The reputation: `/dashboard/{guild_id}/reputation`.
mod page_parts;
mod reputation_settings;

pub use page_parts::{MemberReset, PointsAdjustment, ThanksRules, TierEditor};
pub use reputation_settings::ReputationSettings;
