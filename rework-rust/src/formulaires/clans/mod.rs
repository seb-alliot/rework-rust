//! The clans and their bets: `/dashboard/{guild_id}/clans`.
mod clan_actions;
mod clan_details;
mod clan_settings_parts;
mod clans_settings;

pub use clan_actions::{DebtClearing, HandGivenPoints, Rebalancing};
pub use clan_details::ClanDetails;
pub use clan_settings_parts::{ClanBets, ClanGains, ClanSharing, SeasonPlan};
pub use clans_settings::ClansSettings;
