//! The ranking: `/dashboard/{guild_id}/prestige`.
mod ranking_event;
mod ranking_parts;
mod ranking_settings;

pub use ranking_event::RankingEvent;
pub use ranking_parts::{MemberPoints, RankingPreset, TierRoleLink};
pub use ranking_settings::{Part, RankingSettings, SHOWN_IN_PERCENT};
