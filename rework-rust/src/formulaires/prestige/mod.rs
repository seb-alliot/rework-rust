//! The ranking: `/dashboard/{guild_id}/prestige`.
mod ranking_event;
mod ranking_parts;
mod ranking_settings;

pub use ranking_event::RankingEvent;
pub use ranking_parts::{
    AnnouncementPlace, MemberPoints, PointGains, RankingPreset, SHOWN_IN_PERCENT, TierLadder,
    TierMessages, TierRoleLink, TierRoleSwitches,
};
pub use ranking_settings::RankingSettings;
